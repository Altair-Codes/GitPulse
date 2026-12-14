use crate::database::safety::{InsertOperationHistoryInput, InsertSnapshotInput};
use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::events::EVENT_SAFETY_CHANGED;
use crate::models::{
    OperationResult, RepoSummary, SafetyOverview, SafetySnapshot, SkippedLargeFile,
    SnapshotCleanupResult, SnapshotDiffPayload, SnapshotRestorePreview,
};
use crate::services::git::{
    run_git_raw, run_git_write_raw, validate_ref_name, validate_relative_path,
};
use crate::services::git_write::locks::RepoWriteLockPool;
use crate::services::repository::RepositoryCoordinator;
use chrono::{Duration as ChronoDuration, Utc};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;
use walkdir::WalkDir;

pub const MAX_SINGLE_UNTRACKED_BYTES: u64 = 10 * 1024 * 1024; // 10 MB
pub const MAX_TOTAL_UNTRACKED_BYTES: u64 = 100 * 1024 * 1024; // 100 MB

struct TempIndexGuard {
    path: PathBuf,
}

impl Drop for TempIndexGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let lock_path = PathBuf::from(format!("{}.lock", self.path.to_string_lossy()));
        let _ = std::fs::remove_file(lock_path);
    }
}

#[derive(Clone)]
pub struct SnapshotService {
    pub db: Database,
    pub lock_pool: RepoWriteLockPool,
}

impl SnapshotService {
    pub fn new(db: Database, lock_pool: RepoWriteLockPool) -> Self {
        Self { db, lock_pool }
    }

    pub fn get_overview(&self) -> AppResult<SafetyOverview> {
        let settings = self.db.get_app_settings()?;
        self.db.get_safety_overview(&settings)
    }

    pub async fn create_snapshot(
        &self,
        repo: &RepoSummary,
        trigger_op: &str,
        label: &str,
        app: Option<&AppHandle>,
    ) -> AppResult<SafetySnapshot> {
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;
        let snapshot = self.create_snapshot_locked(repo, trigger_op, label).await?;
        if let Some(handle) = app {
            let _ = handle.emit(EVENT_SAFETY_CHANGED, &snapshot.repository_id);
        }
        Ok(snapshot)
    }

    /// Create a snapshot while caller already holds the common_git_dir write lock.
    pub async fn create_snapshot_locked(
        &self,
        repo: &RepoSummary,
        trigger_op: &str,
        label: &str,
    ) -> AppResult<SafetySnapshot> {
        let root = PathBuf::from(&repo.root_path);
        if !root.exists() {
            return Err(AppError::NotFound(format!(
                "仓库路径不存在，无法创建安全快照: {}",
                repo.root_path
            )));
        }
        if matches!(repo.repo_type, crate::models::RepoType::Bare) {
            return Err(AppError::InvalidInput(
                "Bare 仓库不包含工作区，无法创建工作区快照".to_string(),
            ));
        }

        let snapshot_id = Uuid::new_v4().to_string();
        let git_ref = format!("refs/gitpulse/snapshots/{snapshot_id}");

        // Collect live HEAD and branch
        let head_out = run_git_write_raw(&root, &["rev-parse", "--verify", "HEAD"], &[], 10).await?;
        let head_oid = if head_out.status_code == 0 {
            let val = head_out.stdout_lossy().trim().to_string();
            if val.is_empty() { None } else { Some(val) }
        } else {
            None
        };

        let branch_out = run_git_write_raw(&root, &["branch", "--show-current"], &[], 10).await?;
        let branch_name = if branch_out.status_code == 0 {
            let val = branch_out.stdout_lossy().trim().to_string();
            if val.is_empty() { None } else { Some(val) }
        } else {
            None
        };

        // Live staged/unstaged counts
        let status_out =
            run_git_write_raw(&root, &["status", "--porcelain=v2", "-z"], &[], 15).await?;
        let (staged_count, unstaged_count) = if status_out.status_code == 0 {
            count_porcelain_changes(&status_out.stdout)
        } else {
            (repo.status.staged_count, repo.status.unstaged_count)
        };

        // Prepare temporary GIT_INDEX_FILE so the user's real .git/index is NEVER mutated
        let tmp_index = std::env::temp_dir().join(format!("gitpulse-idx-{snapshot_id}.tmp"));
        let _tmp_guard = TempIndexGuard {
            path: tmp_index.clone(),
        };
        let tmp_index_str = tmp_index.to_string_lossy().to_string();
        let idx_envs = [("GIT_INDEX_FILE", tmp_index_str.as_str())];

        let real_index = PathBuf::from(&repo.git_dir).join("index");
        let had_real_index = real_index.exists();
        if had_real_index {
            std::fs::copy(&real_index, &tmp_index)?;
            let add_out = run_git_write_raw(&root, &["add", "-u"], &idx_envs, 20).await?;
            if add_out.status_code != 0 {
                return Err(AppError::SafetyGuard(format!(
                    "临时索引刷新受跟踪文件失败: {}",
                    add_out.stderr
                )));
            }
        } else {
            // Unborn repo without an index yet: initialize a valid empty temp index
            let init_out =
                run_git_write_raw(&root, &["read-tree", "--empty"], &idx_envs, 10).await?;
            if init_out.status_code != 0 {
                return Err(AppError::SafetyGuard(format!(
                    "初始化临时快照索引失败: {}",
                    init_out.stderr
                )));
            }
        }

        let mut tree_out = run_git_write_raw(&root, &["write-tree"], &idx_envs, 15).await?;
        if tree_out.status_code != 0 {
            // Retry once after staging modified/conflicted tracked paths into temp index
            let _ = run_git_write_raw(&root, &["add", "-u"], &idx_envs, 20).await;
            tree_out = run_git_write_raw(&root, &["write-tree"], &idx_envs, 15).await?;
        }
        if tree_out.status_code != 0 {
            return Err(AppError::SafetyGuard(format!(
                "无法生成安全快照树对象: {}",
                tree_out.stderr
            )));
        }
        let tree_oid = tree_out.stdout_lossy().trim().to_string();

        // Build commit-tree with fallback author/committer identity
        let commit_msg = format!("GitPulse snapshot [{trigger_op}]: {label}");
        let mut commit_args: Vec<&str> = vec!["commit-tree", &tree_oid];
        if let Some(ref parent) = head_oid {
            commit_args.push("-p");
            commit_args.push(parent);
        }
        commit_args.push("-m");
        commit_args.push(&commit_msg);

        let commit_envs = [
            ("GIT_AUTHOR_NAME", "GitPulse"),
            ("GIT_AUTHOR_EMAIL", "snapshot@gitpulse.local"),
            ("GIT_COMMITTER_NAME", "GitPulse"),
            ("GIT_COMMITTER_EMAIL", "snapshot@gitpulse.local"),
        ];
        let commit_out = run_git_write_raw(&root, &commit_args, &commit_envs, 15).await?;
        if commit_out.status_code != 0 {
            return Err(AppError::SafetyGuard(format!(
                "创建快照提交对象失败: {}",
                commit_out.stderr
            )));
        }
        let commit_oid = commit_out.stdout_lossy().trim().to_string();

        let ref_out =
            run_git_write_raw(&root, &["update-ref", &git_ref, &commit_oid], &[], 10).await?;
        if ref_out.status_code != 0 {
            return Err(AppError::SafetyGuard(format!(
                "写入 Git 保护引用失败: {}",
                ref_out.stderr
            )));
        }

        // Untracked incremental backup (respects .gitignore via --exclude-standard)
        let backup_dir = self
            .db
            .snapshot_root_dir()
            .join(&repo.id)
            .join(&snapshot_id);
        let backup_result = backup_untracked_files(&root, &backup_dir).await;
        let (untracked_backup_dir, untracked_file_count, skipped_large_files, size_bytes) =
            match backup_result {
                Ok(res) => res,
                Err(err) => {
                    // Clean up partial ref & backup dir on failure
                    let _ =
                        run_git_write_raw(&root, &["update-ref", "-d", &git_ref], &[], 10).await;
                    let _ = std::fs::remove_dir_all(&backup_dir);
                    return Err(AppError::SafetyGuard(format!(
                        "备份未跟踪文件失败，快照创建已中止: {err}"
                    )));
                }
            };

        let settings = self.db.get_app_settings().unwrap_or_default();
        let now = Utc::now();
        let expires_at = (now + ChronoDuration::days(settings.snapshot_retention_days.max(1) as i64))
            .to_rfc3339();
        let created_at = now.to_rfc3339();

        let insert_res = self.db.insert_snapshot(&InsertSnapshotInput {
            id: snapshot_id.clone(),
            repository_id: repo.id.clone(),
            common_git_dir: repo.common_git_dir.clone(),
            trigger_op: trigger_op.to_string(),
            label: label.to_string(),
            branch_name,
            head_oid,
            git_ref: Some(git_ref.clone()),
            tree_oid: Some(tree_oid),
            untracked_backup_dir,
            untracked_file_count,
            skipped_large_files,
            staged_count,
            unstaged_count,
            size_bytes,
            is_pinned: false,
            expires_at: Some(expires_at),
            created_at,
        });

        if let Err(err) = insert_res {
            let _ = run_git_write_raw(&root, &["update-ref", "-d", &git_ref], &[], 10).await;
            let _ = std::fs::remove_dir_all(&backup_dir);
            return Err(err);
        }

        // Best-effort retention cleanup (ignore errors so a valid snapshot still succeeds)
        let _ = self.cleanup_expired_snapshots_internal(None).await;

        self.db.get_snapshot(&snapshot_id)
    }

    /// Create a protection ref pinning a target branch's tip commit before deleting that branch.
    pub async fn create_branch_backup_snapshot_locked(
        &self,
        repo: &RepoSummary,
        trigger_op: &str,
        branch_name: &str,
        branch_oid: &str,
        label: &str,
    ) -> AppResult<SafetySnapshot> {
        let root = PathBuf::from(&repo.root_path);
        if !root.exists() {
            return Err(AppError::NotFound(format!(
                "仓库路径不存在，无法创建分支快照: {}",
                repo.root_path
            )));
        }
        let snapshot_id = Uuid::new_v4().to_string();
        let git_ref = format!("refs/gitpulse/snapshots/{snapshot_id}");

        let tree_spec = format!("{branch_oid}^{{tree}}");
        let tree_out = run_git_write_raw(&root, &["rev-parse", "--verify", &tree_spec], &[], 10).await?;
        let tree_oid = if tree_out.status_code == 0 {
            Some(tree_out.stdout_lossy().trim().to_string())
        } else {
            None
        };

        let ref_out =
            run_git_write_raw(&root, &["update-ref", &git_ref, branch_oid], &[], 10).await?;
        if ref_out.status_code != 0 {
            return Err(AppError::SafetyGuard(format!(
                "锁定被删分支引用失败: {}",
                ref_out.stderr
            )));
        }

        let settings = self.db.get_app_settings().unwrap_or_default();
        let now = Utc::now();
        let expires_at = (now + ChronoDuration::days(settings.snapshot_retention_days.max(1) as i64))
            .to_rfc3339();

        self.db.insert_snapshot(&InsertSnapshotInput {
            id: snapshot_id.clone(),
            repository_id: repo.id.clone(),
            common_git_dir: repo.common_git_dir.clone(),
            trigger_op: trigger_op.to_string(),
            label: label.to_string(),
            branch_name: Some(branch_name.to_string()),
            head_oid: Some(branch_oid.to_string()),
            git_ref: Some(git_ref),
            tree_oid,
            untracked_backup_dir: None,
            untracked_file_count: 0,
            skipped_large_files: Vec::new(),
            staged_count: 0,
            unstaged_count: 0,
            size_bytes: 0,
            is_pinned: false,
            expires_at: Some(expires_at),
            created_at: now.to_rfc3339(),
        })?;

        self.db.get_snapshot(&snapshot_id)
    }

    pub async fn preview_restore(&self, snapshot_id: &str) -> AppResult<SnapshotRestorePreview> {
        let snapshot = self.db.get_snapshot(snapshot_id)?;
        let repo = self.db.get_repository_summary(&snapshot.repository_id)?;
        let root = PathBuf::from(&repo.root_path);
        if !root.exists() {
            return Err(AppError::NotFound("仓库目录不存在，无法预览恢复".to_string()));
        }

        let current_branch = run_git_raw(&root, &["branch", "--show-current"], 5)
            .await
            .ok()
            .filter(|o| o.status_code == 0)
            .map(|o| o.stdout_lossy().trim().to_string())
            .filter(|s| !s.is_empty());

        let current_head = run_git_raw(&root, &["rev-parse", "--verify", "HEAD"], 5)
            .await
            .ok()
            .filter(|o| o.status_code == 0)
            .map(|o| o.stdout_lossy().trim().to_string())
            .filter(|s| !s.is_empty());

        let status_out = run_git_raw(&root, &["status", "--porcelain=v2", "-z"], 10).await?;
        let (st, unst, untr) = if status_out.status_code == 0 {
            let (s, u) = count_porcelain_changes(&status_out.stdout);
            let unt = count_untracked(&status_out.stdout);
            (s, u, unt)
        } else {
            (0, 0, 0)
        };
        let current_dirty_count = st + unst + untr;

        let mut tracked_diff_summary = Vec::new();
        if let Some(ref git_ref) = snapshot.git_ref {
            if let Ok(stat_out) = run_git_raw(&root, &["diff", "--stat", git_ref], 10).await {
                if stat_out.status_code == 0 {
                    for line in stat_out.stdout_lossy().lines() {
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            tracked_diff_summary.push(trimmed.to_string());
                        }
                    }
                }
            }
        }

        let mut warnings = Vec::new();
        if current_dirty_count > 0 {
            warnings.push(format!(
                "当前工作区存在 {current_dirty_count} 项未提交或未跟踪改动；执行全量恢复前将先自动创建恢复前快照 (pre_restore)"
            ));
        }
        if !snapshot.skipped_large_files.is_empty() {
            warnings.push(format!(
                "该快照创建时因体积限制跳过了 {} 个超大未跟踪文件，这些文件无法从本快照找回",
                snapshot.skipped_large_files.len()
            ));
        }

        let is_shared_branch_warning = repo.status.upstream_branch.is_some();
        if is_shared_branch_warning {
            warnings.push(
                "当前分支已关联远程上游；若要撤销已推送到共享分支的提交，推荐使用 Revert 生成新提交而非 Reset 重写历史"
                    .to_string(),
            );
        }

        let untracked_files_to_restore = snapshot.untracked_files.clone();

        Ok(SnapshotRestorePreview {
            snapshot,
            current_branch,
            current_head,
            current_dirty_count,
            tracked_diff_summary,
            untracked_files_to_restore,
            warnings,
            is_shared_branch_warning,
        })
    }

    pub async fn get_snapshot_diff(
        &self,
        snapshot_id: &str,
        file_path: Option<&str>,
    ) -> AppResult<SnapshotDiffPayload> {
        let snapshot = self.db.get_snapshot(snapshot_id)?;
        let repo = self.db.get_repository_summary(&snapshot.repository_id)?;
        let root = PathBuf::from(&repo.root_path);
        if !root.exists() {
            return Err(AppError::NotFound("仓库目录不存在，无法对比快照差异".to_string()));
        }

        let git_ref = snapshot
            .git_ref
            .clone()
            .ok_or_else(|| AppError::InvalidInput("该快照未包含 Git 引用".to_string()))?;

        if let Some(fp) = file_path.filter(|s| !s.is_empty()) {
            validate_relative_path(fp)?;
        }

        let mut args = vec!["diff", "--patch", "--unified=3", git_ref.as_str()];
        if let Some(fp) = file_path.filter(|s| !s.is_empty()) {
            args.push("--");
            args.push(fp);
        }

        let out = run_git_raw(&root, &args, 15).await?;
        if out.status_code != 0 {
            return Err(AppError::Git(out.stderr));
        }

        const MAX_DIFF_BYTES: usize = 200 * 1024;
        let truncated = out.stdout.len() > MAX_DIFF_BYTES;
        let slice = if truncated {
            &out.stdout[..MAX_DIFF_BYTES]
        } else {
            &out.stdout[..]
        };

        Ok(SnapshotDiffPayload {
            snapshot_id: snapshot.id,
            diff_text: String::from_utf8_lossy(slice).to_string(),
            truncated,
            untracked_files: snapshot.untracked_files,
        })
    }

    pub async fn restore_snapshot(
        &self,
        snapshot_id: &str,
        mode: &str,
        file_path: Option<&str>,
        target_branch_name: Option<&str>,
        coordinator: &RepositoryCoordinator,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let snapshot = self.db.get_snapshot(snapshot_id)?;
        let repo = self.db.get_repository_summary(&snapshot.repository_id)?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let root = PathBuf::from(&repo.root_path);
        if !root.exists() {
            return Err(AppError::NotFound("仓库目录不存在，无法执行快照恢复".to_string()));
        }

        let started = Instant::now();
        let before_branch = current_branch_live(&root).await;
        let before_head = current_head_live(&root).await;
        let history_id = Uuid::new_v4().to_string();

        let pre_snap = match mode {
            "workspace" | "single_file" => {
                match self
                    .create_snapshot_locked(
                        &repo,
                        "pre_restore",
                        &format!("恢复快照 [{}] 前自动保护", snapshot.label),
                    )
                    .await
                {
                    Ok(s) => Some(s.id),
                    Err(err) => {
                        let _ = self.db.insert_operation_history(&InsertOperationHistoryInput {
                            id: history_id,
                            repository_id: repo.id.clone(),
                            operation_type: format!("restore_{mode}"),
                            args_summary: format!("snapshot={snapshot_id}"),
                            before_branch,
                            before_head,
                            after_branch: None,
                            after_head: None,
                            snapshot_id: None,
                            status: "aborted".to_string(),
                            error_message: Some(err.to_string()),
                            duration_ms: started.elapsed().as_millis() as i64,
                            created_at: Utc::now().to_rfc3339(),
                        });
                        return Err(AppError::SafetyGuard(format!(
                            "恢复前创建保护快照失败，已中止恢复操作: {err}"
                        )));
                    }
                }
            }
            "recover_branch" => None,
            other => {
                return Err(AppError::InvalidInput(format!("不支持的恢复模式: {other}")));
            }
        };

        let op_res: AppResult<String> = match mode {
            "workspace" => self.restore_workspace_locked(&root, &snapshot).await,
            "single_file" => {
                let fp = file_path
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| AppError::InvalidInput("请指定要恢复的相对文件路径".to_string()))?;
                validate_relative_path(fp)?;
                self.restore_single_file_locked(&root, &snapshot, fp).await
            }
            "recover_branch" => {
                let name = target_branch_name
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or(snapshot.branch_name.as_deref())
                    .ok_or_else(|| {
                        AppError::InvalidInput("快照未关联原分支名，请手动指定恢复后的分支名称".to_string())
                    })?;
                validate_ref_name(&root, name).await?;
                self.recover_branch_locked(&root, &snapshot, name).await
            }
            _ => unreachable!(),
        };

        let after_branch = current_branch_live(&root).await;
        let after_head = current_head_live(&root).await;
        let duration_ms = started.elapsed().as_millis() as i64;

        match op_res {
            Ok(msg) => {
                let _ = self.db.insert_operation_history(&InsertOperationHistoryInput {
                    id: history_id.clone(),
                    repository_id: repo.id.clone(),
                    operation_type: format!("restore_{mode}"),
                    args_summary: format!("snapshot={snapshot_id}"),
                    before_branch: before_branch.clone(),
                    before_head: before_head.clone(),
                    after_branch: after_branch.clone(),
                    after_head: after_head.clone(),
                    snapshot_id: pre_snap.clone().or_else(|| Some(snapshot.id.clone())),
                    status: "success".to_string(),
                    error_message: None,
                    duration_ms,
                    created_at: Utc::now().to_rfc3339(),
                });
                let _ = coordinator
                    .sync_repository_path(&root, Some(repo.repo_type.clone()), app, "restore_snapshot", false)
                    .await;
                if let Some(handle) = app {
                    let _ = handle.emit(EVENT_SAFETY_CHANGED, &repo.id);
                }
                Ok(OperationResult {
                    success: true,
                    operation_type: format!("restore_{mode}"),
                    message: msg,
                    before_branch,
                    after_branch,
                    before_head,
                    after_head,
                    snapshot_id: pre_snap,
                    history_id,
                })
            }
            Err(err) => {
                let _ = self.db.insert_operation_history(&InsertOperationHistoryInput {
                    id: history_id,
                    repository_id: repo.id.clone(),
                    operation_type: format!("restore_{mode}"),
                    args_summary: format!("snapshot={snapshot_id}"),
                    before_branch,
                    before_head,
                    after_branch,
                    after_head,
                    snapshot_id: pre_snap,
                    status: "failed".to_string(),
                    error_message: Some(err.to_string()),
                    duration_ms,
                    created_at: Utc::now().to_rfc3339(),
                });
                Err(err)
            }
        }
    }

    async fn restore_workspace_locked(
        &self,
        root: &Path,
        snapshot: &SafetySnapshot,
    ) -> AppResult<String> {
        // Abort any leftover merge/rebase/cherry-pick state first if present
        let _ = run_git_write_raw(root, &["merge", "--abort"], &[], 10).await;
        let _ = run_git_write_raw(root, &["rebase", "--abort"], &[], 10).await;
        let _ = run_git_write_raw(root, &["cherry-pick", "--abort"], &[], 10).await;

        if let Some(ref head_oid) = snapshot.head_oid {
            if let Some(ref branch) = snapshot.branch_name {
                let out =
                    run_git_write_raw(root, &["checkout", "-B", branch, head_oid], &[], 20).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
            } else {
                let out =
                    run_git_write_raw(root, &["checkout", "--detach", head_oid], &[], 20).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
            }
        }

        if let Some(ref tree_oid) = snapshot.tree_oid {
            let read_out =
                run_git_write_raw(root, &["read-tree", "--reset", "-u", tree_oid], &[], 20).await?;
            if read_out.status_code != 0 {
                return Err(AppError::Git(format!(
                    "恢复受跟踪文件树失败: {}",
                    read_out.stderr
                )));
            }
            if snapshot.head_oid.is_some() {
                let _ = run_git_write_raw(root, &["reset", "--mixed", "HEAD"], &[], 15).await;
            }
        }

        // Restore backed-up untracked files
        let mut restored_untracked = 0usize;
        if let Some(ref backup_dir_str) = snapshot.untracked_backup_dir {
            let backup_root = Path::new(backup_dir_str);
            if backup_root.exists() {
                for entry in WalkDir::new(backup_root).into_iter().filter_map(Result::ok) {
                    if !entry.file_type().is_file() {
                        continue;
                    }
                    let Ok(rel) = entry.path().strip_prefix(backup_root) else {
                        continue;
                    };
                    let target = root.join(rel);
                    if let Some(parent) = target.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::copy(entry.path(), &target)?;
                    restored_untracked += 1;
                }
            }
        }

        Ok(format!(
            "已从快照「{}」恢复工作区（含 {} 个未跟踪文件）",
            snapshot.label, restored_untracked
        ))
    }

    async fn restore_single_file_locked(
        &self,
        root: &Path,
        snapshot: &SafetySnapshot,
        rel_path: &str,
    ) -> AppResult<String> {
        if let Some(ref backup_dir_str) = snapshot.untracked_backup_dir {
            let candidate = Path::new(backup_dir_str).join(rel_path);
            if candidate.is_file() {
                let target = root.join(rel_path);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(&candidate, &target)?;
                return Ok(format!("已从快照未跟踪备份恢复文件: {rel_path}"));
            }
        }

        let source_ref = snapshot
            .tree_oid
            .as_deref()
            .or(snapshot.git_ref.as_deref())
            .ok_or_else(|| AppError::NotFound("快照中未找到对应 Git 树对象".to_string()))?;

        let out =
            run_git_write_raw(root, &["checkout", source_ref, "--", rel_path], &[], 15).await?;
        if out.status_code != 0 {
            return Err(AppError::Git(format!(
                "从快照恢复单文件失败 ({rel_path}): {}",
                out.stderr
            )));
        }
        Ok(format!("已从快照恢复文件: {rel_path}"))
    }

    async fn recover_branch_locked(
        &self,
        root: &Path,
        snapshot: &SafetySnapshot,
        branch_name: &str,
    ) -> AppResult<String> {
        let check_ref = format!("refs/heads/{branch_name}");
        let exists = run_git_raw(root, &["show-ref", "--verify", "--quiet", &check_ref], 5).await?;
        if exists.status_code == 0 {
            return Err(AppError::InvalidInput(format!(
                "分支「{branch_name}」已存在，请指定一个新分支名称以恢复"
            )));
        }

        let target_commit = snapshot
            .head_oid
            .as_deref()
            .or(snapshot.git_ref.as_deref())
            .ok_or_else(|| AppError::NotFound("快照中未记录原始 Commit，无法恢复分支".to_string()))?;

        let out = run_git_write_raw(root, &["branch", branch_name, target_commit], &[], 10).await?;
        if out.status_code != 0 {
            return Err(AppError::Git(format!(
                "恢复分支失败: {}",
                out.stderr
            )));
        }
        Ok(format!("已恢复分支「{branch_name}」到提交 {target_commit}"))
    }

    pub async fn delete_snapshot(
        &self,
        snapshot_id: &str,
        app: Option<&AppHandle>,
    ) -> AppResult<()> {
        let Some(existing) = self.db.delete_snapshot_record(snapshot_id)? else {
            return Ok(());
        };
        remove_snapshot_artifacts(&existing).await;
        if let Some(handle) = app {
            let _ = handle.emit(EVENT_SAFETY_CHANGED, &existing.repository_id);
        }
        Ok(())
    }

    pub fn toggle_pinned(
        &self,
        snapshot_id: &str,
        is_pinned: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<()> {
        self.db.set_snapshot_pinned(snapshot_id, is_pinned)?;
        if let Some(handle) = app {
            let _ = handle.emit(EVENT_SAFETY_CHANGED, snapshot_id);
        }
        Ok(())
    }

    pub async fn cleanup_expired_snapshots(
        &self,
        app: Option<&AppHandle>,
    ) -> AppResult<SnapshotCleanupResult> {
        self.cleanup_expired_snapshots_internal(app).await
    }

    async fn cleanup_expired_snapshots_internal(
        &self,
        app: Option<&AppHandle>,
    ) -> AppResult<SnapshotCleanupResult> {
        let settings = self.db.get_app_settings().unwrap_or_default();
        let max_bytes = settings.snapshot_max_mb.saturating_mul(1024 * 1024);
        let now = Utc::now().to_rfc3339();
        let victims = self.db.list_snapshots_to_cleanup(&now, max_bytes)?;

        let mut deleted_count = 0usize;
        let mut freed_bytes = 0u64;
        for snap in victims {
            if snap.is_pinned {
                continue;
            }
            freed_bytes = freed_bytes.saturating_add(snap.size_bytes);
            if self.db.delete_snapshot_record(&snap.id).is_ok() {
                remove_snapshot_artifacts(&snap).await;
                deleted_count += 1;
            }
        }
        if deleted_count > 0 {
            if let Some(handle) = app {
                let _ = handle.emit(EVENT_SAFETY_CHANGED, "cleanup");
            }
        }
        Ok(SnapshotCleanupResult {
            deleted_count,
            freed_bytes,
        })
    }
}

async fn remove_snapshot_artifacts(snap: &SafetySnapshot) {
    if let (Some(ref git_ref), false) = (&snap.git_ref, snap.root_path.is_empty()) {
        let root = Path::new(&snap.root_path);
        if root.exists() {
            let _ = run_git_write_raw(root, &["update-ref", "-d", git_ref], &[], 10).await;
        }
    }
    if let Some(ref backup_dir) = snap.untracked_backup_dir {
        let p = Path::new(backup_dir);
        if p.exists() {
            let _ = std::fs::remove_dir_all(p);
        }
    }
}

async fn backup_untracked_files(
    repo_root: &Path,
    backup_dir: &Path,
) -> AppResult<(Option<String>, i64, Vec<SkippedLargeFile>, u64)> {
    let ls_out = run_git_write_raw(
        repo_root,
        &["ls-files", "--others", "--exclude-standard", "-z"],
        &[],
        15,
    )
    .await?;
    if ls_out.status_code != 0 {
        return Err(AppError::Git(format!(
            "列举未跟踪文件失败: {}",
            ls_out.stderr
        )));
    }

    let mut skipped_large_files = Vec::new();
    let mut backed_up_count: i64 = 0;
    let mut total_bytes: u64 = 0;
    let mut dir_created = false;

    for raw_entry in ls_out.stdout.split(|b| *b == 0) {
        if raw_entry.is_empty() {
            continue;
        }
        let rel_str = String::from_utf8_lossy(raw_entry).to_string();
        if validate_relative_path(&rel_str).is_err() {
            continue;
        }
        let src = repo_root.join(&rel_str);
        let Ok(meta) = std::fs::symlink_metadata(&src) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }

        let file_size = meta.len();
        if file_size > MAX_SINGLE_UNTRACKED_BYTES {
            skipped_large_files.push(SkippedLargeFile {
                path: rel_str,
                size_bytes: file_size,
                reason: "超过 10MB 单文件上限".to_string(),
            });
            continue;
        }
        if total_bytes.saturating_add(file_size) > MAX_TOTAL_UNTRACKED_BYTES {
            skipped_large_files.push(SkippedLargeFile {
                path: rel_str,
                size_bytes: file_size,
                reason: "超过单次快照 100MB 未跟踪备份上限".to_string(),
            });
            continue;
        }

        if !dir_created {
            std::fs::create_dir_all(backup_dir)?;
            dir_created = true;
        }
        let dst = backup_dir.join(&rel_str);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&src, &dst)?;
        backed_up_count += 1;
        total_bytes = total_bytes.saturating_add(file_size);
    }

    Ok((
        if dir_created {
            Some(backup_dir.to_string_lossy().to_string())
        } else {
            None
        },
        backed_up_count,
        skipped_large_files,
        total_bytes,
    ))
}

fn count_porcelain_changes(stdout: &[u8]) -> (i64, i64) {
    let mut staged = 0i64;
    let mut unstaged = 0i64;
    for rec in stdout.split(|b| *b == 0) {
        let line = String::from_utf8_lossy(rec);
        if line.starts_with("1 ") || line.starts_with("2 ") {
            let xy = line.split_whitespace().nth(1).unwrap_or("..");
            let mut chars = xy.chars();
            let x = chars.next().unwrap_or('.');
            let y = chars.next().unwrap_or('.');
            if x != '.' && x != ' ' {
                staged += 1;
            }
            if y != '.' && y != ' ' {
                unstaged += 1;
            }
        } else if line.starts_with("u ") {
            unstaged += 1;
        }
    }
    (staged, unstaged)
}

fn count_untracked(stdout: &[u8]) -> i64 {
    stdout
        .split(|b| *b == 0)
        .filter(|rec| String::from_utf8_lossy(rec).starts_with("? "))
        .count() as i64
}

async fn current_branch_live(root: &Path) -> Option<String> {
    run_git_raw(root, &["branch", "--show-current"], 5)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| o.stdout_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
}

async fn current_head_live(root: &Path) -> Option<String> {
    run_git_raw(root, &["rev-parse", "--verify", "HEAD"], 5)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| o.stdout_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
}
