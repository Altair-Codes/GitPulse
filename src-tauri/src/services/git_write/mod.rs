pub mod locks;

use crate::database::safety::InsertOperationHistoryInput;
use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::events::EVENT_SAFETY_CHANGED;
use crate::models::{
    GitSyncResult, GitTagItem, GlobalStashItem, OperationResult, RepoListQuery, RepoSummary,
    RepoType, StashItem,
};
use crate::services::git::parser::parse_status_porcelain_v2;
use crate::services::git::{
    matches_protected_branch, run_git_raw, run_git_write_raw, validate_commit_hash,
    validate_ref_name, validate_relative_path,
};
use crate::services::git_write::locks::RepoWriteLockPool;
use crate::services::repository::RepositoryCoordinator;
use crate::services::safety::SnapshotService;
use chrono::Utc;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

#[derive(Clone)]
pub struct GitWriteEngine {
    pub db: Database,
    pub coordinator: RepositoryCoordinator,
    pub snapshots: SnapshotService,
    pub lock_pool: RepoWriteLockPool,
}

enum PreSnapshotMode {
    None,
    Workspace { trigger_op: String, label: String },
    BranchTip {
        trigger_op: String,
        branch_name: String,
        branch_oid: String,
        label: String,
    },
}

impl GitWriteEngine {
    pub fn new(
        db: Database,
        coordinator: RepositoryCoordinator,
        snapshots: SnapshotService,
        lock_pool: RepoWriteLockPool,
    ) -> Self {
        Self {
            db,
            coordinator,
            snapshots,
            lock_pool,
        }
    }

    async fn load_repo_and_check(&self, repo_id: &str) -> AppResult<(RepoSummary, PathBuf)> {
        let repo = self.db.get_repository_summary(repo_id)?;
        let root = PathBuf::from(&repo.root_path);
        if !root.exists() {
            return Err(AppError::NotFound(format!(
                "仓库目录不存在: {}",
                repo.root_path
            )));
        }
        if matches!(repo.repo_type, crate::models::RepoType::Bare) {
            return Err(AppError::InvalidInput(
                "Bare 仓库不支持工作区写操作".to_string(),
            ));
        }
        Ok((repo, root))
    }

    async fn record_and_finish(
        &self,
        repo: &RepoSummary,
        root: &Path,
        operation_type: &str,
        args_summary: &str,
        pre_mode: PreSnapshotMode,
        op_future: impl std::future::Future<Output = AppResult<String>>,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let started = Instant::now();
        let history_id = Uuid::new_v4().to_string();
        let before_branch = live_branch(root).await;
        let before_head = live_head(root).await;

        let snapshot_id = match pre_mode {
            PreSnapshotMode::None => None,
            PreSnapshotMode::Workspace { trigger_op, label } => {
                match self
                    .snapshots
                    .create_snapshot_locked(repo, &trigger_op, &label)
                    .await
                {
                    Ok(snap) => Some(snap.id),
                    Err(err) => {
                        let _ = self.db.insert_operation_history(&InsertOperationHistoryInput {
                            id: history_id,
                            repository_id: repo.id.clone(),
                            operation_type: operation_type.to_string(),
                            args_summary: args_summary.to_string(),
                            before_branch,
                            before_head,
                            after_branch: None,
                            after_head: None,
                            snapshot_id: None,
                            status: "aborted".to_string(),
                            error_message: Some(format!("写前快照失败，已中止操作: {err}")),
                            duration_ms: started.elapsed().as_millis() as i64,
                            created_at: Utc::now().to_rfc3339(),
                        });
                        return Err(AppError::SafetyGuard(format!(
                            "强制安全快照创建失败，操作已中止，未改动工作区或历史: {err}"
                        )));
                    }
                }
            }
            PreSnapshotMode::BranchTip {
                trigger_op,
                branch_name,
                branch_oid,
                label,
            } => {
                match self
                    .snapshots
                    .create_branch_backup_snapshot_locked(
                        repo,
                        &trigger_op,
                        &branch_name,
                        &branch_oid,
                        &label,
                    )
                    .await
                {
                    Ok(snap) => Some(snap.id),
                    Err(err) => {
                        let _ = self.db.insert_operation_history(&InsertOperationHistoryInput {
                            id: history_id,
                            repository_id: repo.id.clone(),
                            operation_type: operation_type.to_string(),
                            args_summary: args_summary.to_string(),
                            before_branch,
                            before_head,
                            after_branch: None,
                            after_head: None,
                            snapshot_id: None,
                            status: "aborted".to_string(),
                            error_message: Some(format!("分支保护快照失败，已中止操作: {err}")),
                            duration_ms: started.elapsed().as_millis() as i64,
                            created_at: Utc::now().to_rfc3339(),
                        });
                        return Err(AppError::SafetyGuard(format!(
                            "强制分支保护快照创建失败，操作已中止: {err}"
                        )));
                    }
                }
            }
        };

        let res = op_future.await;
        let after_branch = live_branch(root).await;
        let after_head = live_head(root).await;
        let duration_ms = started.elapsed().as_millis() as i64;

        match res {
            Ok(msg) => {
                let _ = self.db.insert_operation_history(&InsertOperationHistoryInput {
                    id: history_id.clone(),
                    repository_id: repo.id.clone(),
                    operation_type: operation_type.to_string(),
                    args_summary: args_summary.to_string(),
                    before_branch: before_branch.clone(),
                    before_head: before_head.clone(),
                    after_branch: after_branch.clone(),
                    after_head: after_head.clone(),
                    snapshot_id: snapshot_id.clone(),
                    status: "success".to_string(),
                    error_message: None,
                    duration_ms,
                    created_at: Utc::now().to_rfc3339(),
                });

                let _ = self
                    .coordinator
                    .sync_repository_path(
                        root,
                        Some(repo.repo_type.clone()),
                        app,
                        operation_type,
                        false,
                    )
                    .await;
                if let Some(handle) = app {
                    let _ = handle.emit(EVENT_SAFETY_CHANGED, &repo.id);
                }

                Ok(OperationResult {
                    success: true,
                    operation_type: operation_type.to_string(),
                    message: msg,
                    before_branch,
                    after_branch,
                    before_head,
                    after_head,
                    snapshot_id,
                    history_id,
                })
            }
            Err(err) => {
                let _ = self.db.insert_operation_history(&InsertOperationHistoryInput {
                    id: history_id,
                    repository_id: repo.id.clone(),
                    operation_type: operation_type.to_string(),
                    args_summary: args_summary.to_string(),
                    before_branch,
                    before_head,
                    after_branch,
                    after_head,
                    snapshot_id,
                    status: "failed".to_string(),
                    error_message: Some(err.to_string()),
                    duration_ms,
                    created_at: Utc::now().to_rfc3339(),
                });
                let _ = self
                    .coordinator
                    .sync_repository_path(
                        root,
                        Some(repo.repo_type.clone()),
                        app,
                        operation_type,
                        false,
                    )
                    .await;
                if let Some(handle) = app {
                    let _ = handle.emit(EVENT_SAFETY_CHANGED, &repo.id);
                }
                Err(err)
            }
        }
    }

    pub async fn stage_files(
        &self,
        repo_id: &str,
        paths: Vec<String>,
        all: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        if !all {
            if paths.is_empty() {
                return Err(AppError::InvalidInput("请选择要暂存的文件".to_string()));
            }
            for p in &paths {
                validate_relative_path(p)?;
            }
        }
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let summary = if all {
            "git add -A".to_string()
        } else {
            format!("git add {} file(s)", paths.len())
        };
        let root_ref = root.clone();
        self.record_and_finish(
            &repo,
            &root,
            "stage",
            &summary,
            PreSnapshotMode::None,
            async move {
                let out = if all {
                    run_git_write_raw(&root_ref, &["add", "-A"], &[], 20).await?
                } else {
                    let mut args = vec!["add", "--"];
                    for p in &paths {
                        args.push(p.as_str());
                    }
                    run_git_write_raw(&root_ref, &args, &[], 20).await?
                };
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(if all {
                    "已暂存工作区全部改动".to_string()
                } else {
                    format!("已暂存 {} 个文件", paths.len())
                })
            },
            app,
        )
        .await
    }

    pub async fn unstage_files(
        &self,
        repo_id: &str,
        paths: Vec<String>,
        all: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        if !all {
            if paths.is_empty() {
                return Err(AppError::InvalidInput("请选择要取消暂存的文件".to_string()));
            }
            for p in &paths {
                validate_relative_path(p)?;
            }
        }
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let summary = if all {
            "unstage all".to_string()
        } else {
            format!("unstage {} file(s)", paths.len())
        };
        let root_ref = root.clone();
        self.record_and_finish(
            &repo,
            &root,
            "unstage",
            &summary,
            PreSnapshotMode::None,
            async move {
                let has_head = live_head(&root_ref).await.is_some();
                let out = if has_head {
                    let mut args = vec!["reset", "HEAD", "--"];
                    if !all {
                        for p in &paths {
                            args.push(p.as_str());
                        }
                    } else {
                        args.push(".");
                    }
                    run_git_write_raw(&root_ref, &args, &[], 20).await?
                } else {
                    let mut args = vec!["rm", "--cached", "-r", "--"];
                    if !all {
                        for p in &paths {
                            args.push(p.as_str());
                        }
                    } else {
                        args.push(".");
                    }
                    run_git_write_raw(&root_ref, &args, &[], 20).await?
                };
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(if all {
                    "已取消暂存全部文件".to_string()
                } else {
                    format!("已取消暂存 {} 个文件", paths.len())
                })
            },
            app,
        )
        .await
    }

    pub async fn commit(
        &self,
        repo_id: &str,
        message: &str,
        amend: bool,
        confirm_branch_name: Option<&str>,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let trimmed = message.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput("提交说明不能为空".to_string()));
        }
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let settings = self.db.get_app_settings().unwrap_or_default();
        let current_branch = live_branch(&root).await;
        if amend {
            if let Some(ref br) = current_branch {
                if matches_protected_branch(br, &settings.protected_branches)
                    && confirm_branch_name.map(str::trim) != Some(br.as_str())
                {
                    return Err(AppError::SafetyGuard(format!(
                        "当前分支「{br}」受保护，执行 Amend 修改最近提交前请输入分支名确认"
                    )));
                }
            }
        }

        let pre_mode = if amend {
            PreSnapshotMode::Workspace {
                trigger_op: "reset".to_string(),
                label: "Amend 最近提交前自动快照".to_string(),
            }
        } else {
            PreSnapshotMode::None
        };

        let first_line = trimmed.lines().next().unwrap_or(trimmed).to_string();
        let summary = if amend {
            format!("git commit --amend: {first_line}")
        } else {
            format!("git commit: {first_line}")
        };
        let msg_owned = trimmed.to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            if amend { "commit_amend" } else { "commit" },
            &summary,
            pre_mode,
            async move {
                let mut args = vec!["commit", "-m", msg_owned.as_str()];
                if amend {
                    args.push("--amend");
                }
                let out = run_git_write_raw(&root_ref, &args, &[], 30).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(if out.stderr.is_empty() {
                        out.stdout_lossy()
                    } else {
                        out.stderr
                    }));
                }
                Ok(format!("已创建提交: {first_line}"))
            },
            app,
        )
        .await
    }

    pub async fn switch_branch(
        &self,
        repo_id: &str,
        branch: &str,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let target = branch.trim();
        validate_ref_name(&root, target).await?;

        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let dirty = live_dirty_count(&root).await;
        let pre_mode = if dirty > 0 {
            PreSnapshotMode::Workspace {
                trigger_op: "switch_branch".to_string(),
                label: format!("工作区有 {dirty} 项改动，切换至 {target} 前自动快照"),
            }
        } else {
            PreSnapshotMode::None
        };

        let target_owned = target.to_string();
        let root_ref = root.clone();
        self.record_and_finish(
            &repo,
            &root,
            "switch_branch",
            &format!("git checkout {target}"),
            pre_mode,
            async move {
                let out = run_git_write_raw(&root_ref, &["checkout", &target_owned], &[], 20).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已切换到分支「{target_owned}」"))
            },
            app,
        )
        .await
    }

    pub async fn create_branch(
        &self,
        repo_id: &str,
        name: &str,
        start_point: Option<&str>,
        checkout: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let target = name.trim();
        validate_ref_name(&root, target).await?;
        if let Some(sp) = start_point.map(str::trim).filter(|s| !s.is_empty()) {
            if sp.starts_with('-') || sp.contains('\0') {
                return Err(AppError::InvalidInput("无效的起点引用".to_string()));
            }
        }

        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let name_owned = target.to_string();
        let sp_owned = start_point.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "create_branch",
            &format!("create branch {target} (checkout={checkout})"),
            PreSnapshotMode::None,
            async move {
                let mut args: Vec<String> = if checkout {
                    vec!["checkout".into(), "-b".into(), name_owned.clone()]
                } else {
                    vec!["branch".into(), name_owned.clone()]
                };
                if let Some(sp) = sp_owned {
                    args.push(sp);
                }
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                let out = run_git_write_raw(&root_ref, &refs, &[], 20).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(if checkout {
                    format!("已创建并切换至分支「{name_owned}」")
                } else {
                    format!("已创建分支「{name_owned}」")
                })
            },
            app,
        )
        .await
    }

    pub async fn delete_branch(
        &self,
        repo_id: &str,
        name: &str,
        force: bool,
        confirm_branch_name: Option<&str>,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let target = name.trim();
        validate_ref_name(&root, target).await?;

        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let current_branch = live_branch(&root).await;
        if current_branch.as_deref() == Some(target) {
            return Err(AppError::SafetyGuard(format!(
                "无法删除当前检出的分支「{target}」，请先切换到其他分支"
            )));
        }

        let settings = self.db.get_app_settings().unwrap_or_default();
        if matches_protected_branch(target, &settings.protected_branches)
            && confirm_branch_name.map(str::trim) != Some(target)
        {
            return Err(AppError::SafetyGuard(format!(
                "「{target}」匹配受保护分支规则，删除前必须输入完整分支名确认"
            )));
        }

        let full_ref = format!("refs/heads/{target}");
        let oid_out = run_git_raw(&root, &["rev-parse", "--verify", &full_ref], 10).await?;
        if oid_out.status_code != 0 {
            return Err(AppError::NotFound(format!("本地分支不存在: {target}")));
        }
        let branch_oid = oid_out.stdout_lossy().trim().to_string();
        let short_oid = &branch_oid[..7.min(branch_oid.len())];

        let target_owned = target.to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "delete_branch",
            &format!("delete branch {target} (tip={short_oid}, force={force})"),
            PreSnapshotMode::BranchTip {
                trigger_op: "delete_branch".to_string(),
                branch_name: target.to_string(),
                branch_oid: branch_oid.clone(),
                label: format!("删除分支 {target} (Commit {short_oid}) 前自动保护"),
            },
            async move {
                let flag = if force { "-D" } else { "-d" };
                let out = run_git_write_raw(&root_ref, &["branch", flag, &target_owned], &[], 15)
                    .await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!(
                    "已删除分支「{target_owned}」，原提交 {short_oid} 已生成安全恢复点"
                ))
            },
            app,
        )
        .await
    }

    pub async fn reset(
        &self,
        repo_id: &str,
        mode: &str,
        target: &str,
        confirmed: bool,
        confirm_branch_name: Option<&str>,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let reset_flag = match mode {
            "soft" => "--soft",
            "mixed" => "--mixed",
            "hard" => "--hard",
            other => {
                return Err(AppError::InvalidInput(format!("不支持的 Reset 模式: {other}")));
            }
        };
        if mode == "hard" && !confirmed {
            return Err(AppError::SafetyGuard(
                "Reset Hard 会丢弃工作区未提交改动，必须经过显式二次确认".to_string(),
            ));
        }

        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let target_trimmed = target.trim();
        if target_trimmed.is_empty() || target_trimmed.starts_with('-') {
            return Err(AppError::InvalidInput("无效的 Reset 目标引用".to_string()));
        }

        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let settings = self.db.get_app_settings().unwrap_or_default();
        if let Some(br) = live_branch(&root).await {
            if matches_protected_branch(&br, &settings.protected_branches)
                && mode != "soft"
                && confirm_branch_name.map(str::trim) != Some(br.as_str())
            {
                return Err(AppError::SafetyGuard(format!(
                    "当前分支「{br}」受保护，执行 Reset ({mode}) 前请输入分支名确认；若已推送建议改用 Revert"
                )));
            }
        }

        let target_owned = target_trimmed.to_string();
        let mode_owned = mode.to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            &format!("reset_{mode_owned}"),
            &format!("git reset {reset_flag} {target_trimmed}"),
            PreSnapshotMode::Workspace {
                trigger_op: "reset".to_string(),
                label: format!("Reset ({mode}) 至 {target_trimmed} 前自动保护"),
            },
            async move {
                let out = run_git_write_raw(
                    &root_ref,
                    &["reset", reset_flag, &target_owned],
                    &[],
                    20,
                )
                .await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已执行 Reset ({mode_owned}) 至 {target_owned}"))
            },
            app,
        )
        .await
    }

    pub async fn revert_commit(
        &self,
        repo_id: &str,
        commit_hash: &str,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        validate_commit_hash(commit_hash)?;
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let hash_owned = commit_hash.trim().to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "revert",
            &format!("git revert --no-edit {hash_owned}"),
            PreSnapshotMode::None,
            async move {
                let out = run_git_write_raw(
                    &root_ref,
                    &["revert", "--no-edit", &hash_owned],
                    &[],
                    30,
                )
                .await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已通过新提交安全撤销 {hash_owned}"))
            },
            app,
        )
        .await
    }

    pub async fn merge_branch(
        &self,
        repo_id: &str,
        source_branch: &str,
        no_ff: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let src = source_branch.trim();
        validate_ref_name(&root, src).await?;

        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let src_owned = src.to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "merge",
            &format!("git merge {} {src}", if no_ff { "--no-ff" } else { "" }),
            PreSnapshotMode::Workspace {
                trigger_op: "merge".to_string(),
                label: format!("合并分支 {src} 前自动保护"),
            },
            async move {
                let mut args = vec!["merge", "--no-edit"];
                if no_ff {
                    args.push("--no-ff");
                }
                args.push(&src_owned);
                let out = run_git_write_raw(&root_ref, &args, &[], 30).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(if out.stderr.is_empty() {
                        out.stdout_lossy()
                    } else {
                        out.stderr
                    }));
                }
                Ok(format!("已合并分支「{src_owned}」到当前分支"))
            },
            app,
        )
        .await
    }

    pub async fn rebase_branch(
        &self,
        repo_id: &str,
        onto_branch: &str,
        confirm_branch_name: Option<&str>,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let onto = onto_branch.trim();
        validate_ref_name(&root, onto).await?;

        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let settings = self.db.get_app_settings().unwrap_or_default();
        if let Some(br) = live_branch(&root).await {
            if matches_protected_branch(&br, &settings.protected_branches)
                && confirm_branch_name.map(str::trim) != Some(br.as_str())
            {
                return Err(AppError::SafetyGuard(format!(
                    "当前分支「{br}」受保护，执行 Rebase 改写提交历史前请输入分支名确认"
                )));
            }
        }

        let onto_owned = onto.to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "rebase",
            &format!("git rebase {onto}"),
            PreSnapshotMode::Workspace {
                trigger_op: "rebase".to_string(),
                label: format!("变基至 {onto} 前自动保护"),
            },
            async move {
                let out = run_git_write_raw(&root_ref, &["rebase", &onto_owned], &[], 30).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(if out.stderr.is_empty() {
                        out.stdout_lossy()
                    } else {
                        out.stderr
                    }));
                }
                Ok(format!("已完成变基到「{onto_owned}」"))
            },
            app,
        )
        .await
    }

    pub async fn cherry_pick(
        &self,
        repo_id: &str,
        commit_hash: &str,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        validate_commit_hash(commit_hash)?;
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let hash_owned = commit_hash.trim().to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "cherry_pick",
            &format!("git cherry-pick {hash_owned}"),
            PreSnapshotMode::Workspace {
                trigger_op: "cherry_pick".to_string(),
                label: format!("Cherry-pick {hash_owned} 前自动保护"),
            },
            async move {
                let out = run_git_write_raw(&root_ref, &["cherry-pick", &hash_owned], &[], 30).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已拣选提交 {hash_owned} 到当前分支"))
            },
            app,
        )
        .await
    }

    pub async fn list_stashes(&self, repo_id: &str) -> AppResult<Vec<StashItem>> {
        let (_, root) = self.load_repo_and_check(repo_id).await?;
        let out = run_git_raw(
            &root,
            &["stash", "list", "--format=%gd%x1f%gs%x1f%cI"],
            10,
        )
        .await?;
        if out.status_code != 0 {
            return Ok(Vec::new());
        }
        let mut items = Vec::new();
        for (idx, line) in out.stdout_lossy().lines().enumerate() {
            let parts: Vec<&str> = line.split('\x1f').collect();
            if parts.is_empty() || parts[0].trim().is_empty() {
                continue;
            }
            let reference = parts[0].trim().to_string();
            let msg = parts.get(1).copied().unwrap_or("").trim().to_string();
            let branch = extract_stash_branch(&msg);
            let created_at = parts.get(2).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            items.push(StashItem {
                index: idx,
                reference,
                branch,
                message: msg,
                created_at,
            });
        }
        Ok(items)
    }

    pub async fn stash_save(
        &self,
        repo_id: &str,
        message: Option<&str>,
        include_untracked: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let msg_clean = message.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let root_ref = root.clone();
        let summary = format!(
            "git stash push {}",
            msg_clean.as_deref().unwrap_or("(default)")
        );

        self.record_and_finish(
            &repo,
            &root,
            "stash_save",
            &summary,
            PreSnapshotMode::None,
            async move {
                let mut args = vec!["stash", "push"];
                if include_untracked {
                    args.push("--include-untracked");
                }
                if let Some(ref m) = msg_clean {
                    args.push("-m");
                    args.push(m.as_str());
                }
                let out = run_git_write_raw(&root_ref, &args, &[], 20).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok("已暂存工作区修改到 Stash".to_string())
            },
            app,
        )
        .await
    }

    pub async fn stash_pop(
        &self,
        repo_id: &str,
        index: usize,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let stash_ref = format!("stash@{{{index}}}");
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "stash_pop",
            &format!("git stash pop {stash_ref}"),
            PreSnapshotMode::Workspace {
                trigger_op: "stash_pop".to_string(),
                label: format!("Pop {stash_ref} 前自动保护"),
            },
            async move {
                let out =
                    run_git_write_raw(&root_ref, &["stash", "pop", &stash_ref], &[], 20).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已应用并移除 {stash_ref}"))
            },
            app,
        )
        .await
    }

    pub async fn stash_apply(
        &self,
        repo_id: &str,
        index: usize,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let stash_ref = format!("stash@{{{index}}}");
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "stash_apply",
            &format!("git stash apply {stash_ref}"),
            PreSnapshotMode::None,
            async move {
                let out =
                    run_git_write_raw(&root_ref, &["stash", "apply", &stash_ref], &[], 20).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已应用 {stash_ref}（保留记录）"))
            },
            app,
        )
        .await
    }

    pub async fn stash_drop(
        &self,
        repo_id: &str,
        index: usize,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let stash_ref = format!("stash@{{{index}}}");
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "stash_drop",
            &format!("git stash drop {stash_ref}"),
            PreSnapshotMode::Workspace {
                trigger_op: "stash_pop".to_string(),
                label: format!("丢弃 {stash_ref} 前工作区快照"),
            },
            async move {
                let out =
                    run_git_write_raw(&root_ref, &["stash", "drop", &stash_ref], &[], 15).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已丢弃 {stash_ref}"))
            },
            app,
        )
        .await
    }

    pub async fn clean_untracked(
        &self,
        repo_id: &str,
        paths: Vec<String>,
        confirmed: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        if !confirmed {
            return Err(AppError::SafetyGuard(
                "清理未跟踪文件需要确认，并将在执行前自动创建快照备份".to_string(),
            ));
        }
        if paths.is_empty() {
            return Err(AppError::InvalidInput("请选择需要清理的未跟踪文件".to_string()));
        }
        for p in &paths {
            validate_relative_path(p)?;
        }

        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        // Verify targets against actual untracked files before cleaning
        let ls_out = run_git_raw(
            &root,
            &["ls-files", "--others", "--exclude-standard", "-z"],
            15,
        )
        .await?;
        if ls_out.status_code != 0 {
            return Err(AppError::Git(ls_out.stderr));
        }
        let actual_untracked: HashSet<String> = ls_out
            .stdout
            .split(|b| *b == 0)
            .filter(|b| !b.is_empty())
            .map(|b| String::from_utf8_lossy(b).to_string())
            .collect();

        let targets: Vec<String> = paths
            .into_iter()
            .filter(|p| actual_untracked.contains(p))
            .collect();
        if targets.is_empty() {
            return Err(AppError::InvalidInput(
                "选中的文件不再是未跟踪状态，已放弃清理".to_string(),
            ));
        }

        let count = targets.len();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "clean_untracked",
            &format!("clean {count} untracked file(s)"),
            PreSnapshotMode::Workspace {
                trigger_op: "clean_untracked".to_string(),
                label: format!("清理 {count} 个未跟踪文件前自动备份"),
            },
            async move {
                let mut removed = 0usize;
                for rel in targets {
                    let full = root_ref.join(&rel);
                    if full.is_file() || full.is_symlink() {
                        std::fs::remove_file(&full)?;
                        removed += 1;
                    } else if full.is_dir() {
                        std::fs::remove_dir_all(&full)?;
                        removed += 1;
                    }
                }
                Ok(format!("已安全清理 {removed} 个未跟踪文件（原文件已存入安全快照）"))
            },
            app,
        )
        .await
    }

    pub async fn pull(
        &self,
        repo_id: &str,
        rebase: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let root_ref = root.clone();
        self.record_and_finish(
            &repo,
            &root,
            "pull",
            if rebase {
                "git pull --rebase"
            } else {
                "git pull --no-rebase --no-edit"
            },
            PreSnapshotMode::None,
            async move {
                let args: &[&str] = if rebase {
                    &["pull", "--rebase"]
                } else {
                    &["pull", "--no-rebase", "--no-edit"]
                };
                let out =
                    run_git_write_raw(&root_ref, args, &[("GIT_EDITOR", "true")], 60).await?;
                let stdout = out.stdout_lossy();
                if out.status_code != 0 {
                    return Err(AppError::Git(format_git_pull_error(
                        &out.stderr,
                        &stdout,
                        out.status_code,
                        rebase,
                    )));
                }
                if stdout.contains("Already up to date.")
                    || out.stderr.contains("Already up to date.")
                {
                    Ok("当前分支已是最新，无需更新".to_string())
                } else {
                    Ok("已从远端拉取并更新当前分支".to_string())
                }
            },
            app,
        )
        .await
    }

    fn record_sync_history(
        &self,
        repo_id: &str,
        history_id: &str,
        args_summary: &str,
        before_branch: Option<String>,
        before_head: Option<String>,
        after_branch: Option<String>,
        after_head: Option<String>,
        snapshot_id: Option<String>,
        status: &str,
        error_message: Option<String>,
        duration_ms: i64,
        app: Option<&AppHandle>,
    ) {
        let _ = self.db.insert_operation_history(&InsertOperationHistoryInput {
            id: history_id.to_string(),
            repository_id: repo_id.to_string(),
            operation_type: "sync".to_string(),
            args_summary: args_summary.to_string(),
            before_branch,
            before_head,
            after_branch,
            after_head,
            snapshot_id,
            status: status.to_string(),
            error_message,
            duration_ms,
            created_at: Utc::now().to_rfc3339(),
        });
        if let Some(handle) = app {
            let _ = handle.emit(EVENT_SAFETY_CHANGED, repo_id);
        }
    }

    /// One-click sync: non-interactive fetch from remote, then safely update local branch
    /// (`merge --ff-only` when clean behind, or snapshot + `merge --no-edit` / `rebase` when diverged).
    pub async fn sync_repository(
        &self,
        repo_id: &str,
        rebase: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<GitSyncResult> {
        let repo = self.db.get_repository_summary(repo_id)?;
        let root = PathBuf::from(&repo.root_path);
        if !root.exists() {
            return Err(AppError::NotFound(format!(
                "仓库目录不存在: {}",
                repo.root_path
            )));
        }
        if !repo.is_accessible {
            return Err(AppError::SafetyGuard(
                repo.access_error
                    .clone()
                    .unwrap_or_else(|| "仓库访问受限，无法执行同步".to_string()),
            ));
        }

        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let started = Instant::now();
        let history_id = Uuid::new_v4().to_string();
        let before_branch = live_branch(&root).await;
        let before_head = live_head(&root).await;
        let args_summary = if rebase {
            "git fetch --prune && git sync --rebase"
        } else {
            "git fetch --prune && git sync"
        };

        // Check configured remotes directly via git so non-origin remotes also work
        let remotes_out = run_git_raw(&root, &["remote"], 8).await?;
        let remotes: Vec<String> = if remotes_out.status_code == 0 {
            remotes_out
                .stdout_lossy()
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        } else {
            Vec::new()
        };

        if remotes.is_empty() {
            return Ok(GitSyncResult {
                repository_id: repo.id.clone(),
                status: "skipped".to_string(),
                fetched: false,
                pulled: false,
                pulled_commits: 0,
                ahead_count: repo.status.ahead_count,
                behind_count: repo.status.behind_count,
                message: "未配置远程仓库，跳过同步".to_string(),
                before_head: before_head.clone(),
                after_head: before_head,
                snapshot_id: None,
                history_id,
            });
        }

        // Step A: Non-interactive fetch
        let has_upstream_ref = run_git_raw(
            &root,
            &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
            5,
        )
        .await
        .map(|o| o.status_code == 0)
        .unwrap_or(false);

        let fetch_args: Vec<&str> = if remotes.len() == 1 {
            vec!["fetch", remotes[0].as_str(), "--prune", "--no-tags"]
        } else if has_upstream_ref {
            vec!["fetch", "--prune", "--no-tags"]
        } else if remotes.iter().any(|r| r == "origin") {
            vec!["fetch", "origin", "--prune", "--no-tags"]
        } else {
            vec!["fetch", "--all", "--prune", "--no-tags"]
        };

        let fetch_out = run_git_write_raw(&root, &fetch_args, &[], 30).await?;
        if fetch_out.status_code != 0 {
            let err_msg = if fetch_out.stderr.is_empty() {
                let stdout = fetch_out.stdout_lossy();
                if stdout.trim().is_empty() {
                    "远端同步失败（可能需要配置凭证或网络不可达）".to_string()
                } else {
                    stdout
                }
            } else {
                fetch_out.stderr
            };
            self.record_sync_history(
                &repo.id,
                &history_id,
                args_summary,
                before_branch,
                before_head,
                None,
                None,
                None,
                "failed",
                Some(err_msg.clone()),
                started.elapsed().as_millis() as i64,
                app,
            );
            return Err(AppError::Git(err_msg));
        }

        // Step B: Bare repositories only refresh remote refs
        if matches!(repo.repo_type, RepoType::Bare) {
            let _ = self
                .coordinator
                .sync_repository_path(&root, Some(repo.repo_type.clone()), app, "sync", false)
                .await;
            let after_head = live_head(&root).await;
            let msg = "已同步远端引用（Bare 仓库无需工作区拉取）".to_string();
            self.record_sync_history(
                &repo.id,
                &history_id,
                args_summary,
                before_branch.clone(),
                before_head.clone(),
                before_branch,
                after_head.clone(),
                None,
                "success",
                None,
                started.elapsed().as_millis() as i64,
                app,
            );
            return Ok(GitSyncResult {
                repository_id: repo.id.clone(),
                status: "up_to_date".to_string(),
                fetched: true,
                pulled: false,
                pulled_commits: 0,
                ahead_count: 0,
                behind_count: 0,
                message: msg,
                before_head,
                after_head,
                snapshot_id: None,
                history_id,
            });
        }

        // Step C: Inspect post-fetch live workspace & tracking status
        let status_out = run_git_raw(
            &root,
            &["--no-optional-locks", "status", "--porcelain=v2", "--branch", "-z"],
            10,
        )
        .await?;
        let st = if status_out.status_code == 0 {
            parse_status_porcelain_v2(&status_out.stdout)
        } else {
            let _ = self
                .coordinator
                .sync_repository_path(&root, Some(repo.repo_type.clone()), app, "sync", false)
                .await;
            let after_head = live_head(&root).await;
            let msg = "已同步远端引用，当前无法读取分支状态".to_string();
            self.record_sync_history(
                &repo.id,
                &history_id,
                args_summary,
                before_branch.clone(),
                before_head.clone(),
                before_branch,
                after_head.clone(),
                None,
                "success",
                None,
                started.elapsed().as_millis() as i64,
                app,
            );
            return Ok(GitSyncResult {
                repository_id: repo.id.clone(),
                status: "fetched_only".to_string(),
                fetched: true,
                pulled: false,
                pulled_commits: 0,
                ahead_count: 0,
                behind_count: 0,
                message: msg,
                before_head,
                after_head,
                snapshot_id: None,
                history_id,
            });
        };

        let dirty =
            st.staged_count + st.unstaged_count + st.untracked_count + st.conflicted_count;
        let git_dir = PathBuf::from(&repo.git_dir);

        // Helper closure-like decision for non-pullable states after successful fetch
        let fetched_only_reason: Option<(&str, String)> =
            if st.conflicted_count > 0 {
                Some((
                    "fetched_only",
                    format!(
                        "已同步远端引用，但存在 {} 个未解决冲突文件，已跳过本地拉取",
                        st.conflicted_count
                    ),
                ))
            } else if let Some(in_prog) = has_in_progress_git_op(&git_dir) {
                Some((
                    "fetched_only",
                    format!("已同步远端引用，存在未完成的 {in_prog}，已跳过本地拉取"),
                ))
            } else if st.is_detached || st.current_branch.is_none() {
                Some((
                    "fetched_only",
                    "已同步远端引用，当前处于游离头指针 (Detached HEAD)，跳过本地拉取".to_string(),
                ))
            } else if st.upstream_branch.is_none() {
                Some((
                    "fetched_only",
                    "已同步远端引用，当前分支未设置上游跟踪分支，跳过本地拉取".to_string(),
                ))
            } else {
                let upstream_exists =
                    run_git_raw(&root, &["rev-parse", "--verify", "--quiet", "@{u}"], 5)
                        .await
                        .map(|o| o.status_code == 0)
                        .unwrap_or(false);
                if !upstream_exists {
                    Some((
                        "fetched_only",
                        "已同步远端引用，关联的上游分支已在远端删除，跳过本地拉取".to_string(),
                    ))
                } else if st.behind_count == 0 {
                    let msg = if dirty > 0 {
                        format!(
                            "已同步远端，当前分支已是最新（工作区有 {} 项未提交修改）",
                            dirty
                        )
                    } else if st.ahead_count > 0 {
                        format!("远端已是最新（本地领先 {} 条待推送提交）", st.ahead_count)
                    } else {
                        "已是最新（已同步远端，无新增提交）".to_string()
                    };
                    Some(("up_to_date", msg))
                } else if dirty > 0 {
                    Some((
                        "fetched_only",
                        format!(
                            "已拉取远端引用（落后 {} 条提交），因工作区有 {} 项未提交修改，已跳过自动合并以防覆盖",
                            st.behind_count, dirty
                        ),
                    ))
                } else {
                    None
                }
            };

        if let Some((status_tag, msg)) = fetched_only_reason {
            let _ = self
                .coordinator
                .sync_repository_path(&root, Some(repo.repo_type.clone()), app, "sync", false)
                .await;
            let after_branch = live_branch(&root).await;
            let after_head = live_head(&root).await;
            self.record_sync_history(
                &repo.id,
                &history_id,
                args_summary,
                before_branch,
                before_head.clone(),
                after_branch,
                after_head.clone(),
                None,
                "success",
                None,
                started.elapsed().as_millis() as i64,
                app,
            );
            return Ok(GitSyncResult {
                repository_id: repo.id.clone(),
                status: status_tag.to_string(),
                fetched: true,
                pulled: false,
                pulled_commits: 0,
                ahead_count: st.ahead_count,
                behind_count: st.behind_count,
                message: msg,
                before_head,
                after_head,
                snapshot_id: None,
                history_id,
            });
        }

        // Step D: Clean workspace and behind > 0 -> fast-forward or diverged merge/rebase
        let cur_branch = st.current_branch.clone().unwrap_or_else(|| "HEAD".to_string());
        let behind = st.behind_count;
        let snapshot_id = if st.ahead_count > 0 {
            self.snapshots
                .create_snapshot_locked(
                    &repo,
                    "sync",
                    &format!("一键同步分叉合并前快照 ({cur_branch})"),
                )
                .await
                .ok()
                .map(|s| s.id)
        } else {
            None
        };

        let update_args: Vec<&str> = if st.ahead_count == 0 {
            vec!["merge", "--ff-only", "@{u}"]
        } else if rebase {
            vec!["rebase", "@{u}"]
        } else {
            vec!["merge", "--no-edit", "@{u}"]
        };

        let update_out = run_git_write_raw(&root, &update_args, &[], 45).await?;
        if update_out.status_code != 0 {
            let _ = self
                .coordinator
                .sync_repository_path(&root, Some(repo.repo_type.clone()), app, "sync", false)
                .await;
            let detail = if update_out.stderr.is_empty() {
                update_out.stdout_lossy()
            } else {
                update_out.stderr
            };
            let err_msg = format!(
                "拉取同步失败（可能存在冲突，可在冲突中心处理或通过快照恢复）: {detail}"
            );
            let after_branch = live_branch(&root).await;
            let after_head = live_head(&root).await;
            self.record_sync_history(
                &repo.id,
                &history_id,
                args_summary,
                before_branch,
                before_head,
                after_branch,
                after_head,
                snapshot_id,
                "failed",
                Some(err_msg.clone()),
                started.elapsed().as_millis() as i64,
                app,
            );
            return Err(AppError::Git(err_msg));
        }

        let _ = self
            .coordinator
            .sync_repository_path(&root, Some(repo.repo_type.clone()), app, "sync", false)
            .await;

        let after_branch = live_branch(&root).await;
        let after_head = live_head(&root).await;
        let post_status = run_git_raw(
            &root,
            &["--no-optional-locks", "status", "--porcelain=v2", "--branch", "-z"],
            8,
        )
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| parse_status_porcelain_v2(&o.stdout));
        let after_ahead = post_status.as_ref().map(|s| s.ahead_count).unwrap_or(0);
        let after_behind = post_status.as_ref().map(|s| s.behind_count).unwrap_or(0);

        let msg = format!("已同步远端并拉取 {behind} 条新提交至「{cur_branch}」");
        self.record_sync_history(
            &repo.id,
            &history_id,
            args_summary,
            before_branch,
            before_head.clone(),
            after_branch,
            after_head.clone(),
            snapshot_id.clone(),
            "success",
            None,
            started.elapsed().as_millis() as i64,
            app,
        );

        Ok(GitSyncResult {
            repository_id: repo.id.clone(),
            status: "pulled".to_string(),
            fetched: true,
            pulled: true,
            pulled_commits: behind,
            ahead_count: after_ahead,
            behind_count: after_behind,
            message: msg,
            before_head,
            after_head,
            snapshot_id,
            history_id,
        })
    }

    pub async fn push(
        &self,
        repo_id: &str,
        force: bool,
        force_with_lease: bool,
        set_upstream: bool,
        confirm_branch_name: Option<&str>,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let settings = self.db.get_app_settings().unwrap_or_default();
        let current_branch = live_branch(&root).await;

        if force || force_with_lease {
            if !settings.allow_force_push {
                return Err(AppError::SafetyGuard(
                    "系统默认禁用强制推送（Force Push）。如需启用，请前往「偏好设置 -> 安全快照与写操作护栏」开启开关"
                        .to_string(),
                ));
            }
            let expected = current_branch.as_deref().unwrap_or("HEAD");
            if confirm_branch_name.map(str::trim) != Some(expected) {
                return Err(AppError::SafetyGuard(format!(
                    "执行强制推送前必须输入当前分支名「{expected}」进行二次确认"
                )));
            }
        } else if let Some(ref br) = current_branch {
            if matches_protected_branch(br, &settings.protected_branches)
                && confirm_branch_name.map(str::trim) != Some(br.as_str())
            {
                return Err(AppError::SafetyGuard(format!(
                    "当前分支「{br}」受保护，推送前请输入分支名确认"
                )));
            }
        }

        let br_owned = current_branch.clone();
        let root_ref = root.clone();
        let summary = if force {
            "git push --force".to_string()
        } else if force_with_lease {
            "git push --force-with-lease".to_string()
        } else if set_upstream {
            format!(
                "git push -u origin {}",
                current_branch.as_deref().unwrap_or("HEAD")
            )
        } else {
            "git push".to_string()
        };

        self.record_and_finish(
            &repo,
            &root,
            if force || force_with_lease {
                "push_force"
            } else {
                "push"
            },
            &summary,
            PreSnapshotMode::None,
            async move {
                let mut args: Vec<String> = vec!["push".into()];
                if force {
                    args.push("--force".into());
                } else if force_with_lease {
                    args.push("--force-with-lease".into());
                }
                if set_upstream {
                    let br = br_owned.ok_or_else(|| {
                        AppError::InvalidInput("当前处于 Detached HEAD，无法设置上游推送".into())
                    })?;
                    args.push("-u".into());
                    args.push("origin".into());
                    args.push(br);
                }
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                let out = run_git_write_raw(&root_ref, &refs, &[], 45).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(if out.stderr.is_empty() {
                        out.stdout_lossy()
                    } else {
                        out.stderr
                    }));
                }
                Ok("已成功推送到远程仓库".to_string())
            },
            app,
        )
        .await
    }

    pub async fn abort_in_progress(
        &self,
        repo_id: &str,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let git_dir = PathBuf::from(&repo.git_dir);
        let op = if git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists() {
            "rebase"
        } else if git_dir.join("MERGE_HEAD").exists() {
            "merge"
        } else if git_dir.join("CHERRY_PICK_HEAD").exists() {
            "cherry-pick"
        } else {
            return Err(AppError::InvalidInput(
                "当前仓库不存在进行中的合并、变基或拣选操作".to_string(),
            ));
        };

        let root_ref = root.clone();
        self.record_and_finish(
            &repo,
            &root,
            "abort_operation",
            &format!("git {op} --abort"),
            PreSnapshotMode::None,
            async move {
                let out = run_git_write_raw(&root_ref, &[op, "--abort"], &[], 20).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已中止进行中的 {op} 操作"))
            },
            app,
        )
        .await
    }

    pub async fn stage_hunk(
        &self,
        repo_id: &str,
        patch_text: &str,
        reverse: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        if patch_text.trim().is_empty() {
            return Err(AppError::InvalidInput("补丁内容不能为空".to_string()));
        }
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let patch_owned = if patch_text.ends_with('\n') {
            patch_text.to_string()
        } else {
            format!("{patch_text}\n")
        };
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            if reverse { "unstage_hunk" } else { "stage_hunk" },
            if reverse {
                "git apply --cached --reverse (hunk)"
            } else {
                "git apply --cached (hunk)"
            },
            PreSnapshotMode::None,
            async move {
                let tmp_patch = std::env::temp_dir()
                    .join(format!("gitpulse-hunk-{}.patch", Uuid::new_v4()));
                std::fs::write(&tmp_patch, patch_owned.as_bytes())?;
                let tmp_str = tmp_patch.to_string_lossy().to_string();
                let args: Vec<&str> = if reverse {
                    vec!["apply", "--cached", "--reverse", "--whitespace=nowarn", &tmp_str]
                } else {
                    vec!["apply", "--cached", "--whitespace=nowarn", &tmp_str]
                };
                let out = run_git_write_raw(&root_ref, &args, &[], 15).await;
                let _ = std::fs::remove_file(&tmp_patch);
                let out = out?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(if reverse {
                    "已取消暂存该代码块".to_string()
                } else {
                    "已暂存该代码块".to_string()
                })
            },
            app,
        )
        .await
    }

    pub async fn discard_hunk(
        &self,
        repo_id: &str,
        patch_text: &str,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        if patch_text.trim().is_empty() {
            return Err(AppError::InvalidInput("补丁内容不能为空".to_string()));
        }
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let patch_owned = if patch_text.ends_with('\n') {
            patch_text.to_string()
        } else {
            format!("{patch_text}\n")
        };
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "discard_hunk",
            "git apply --reverse (hunk)",
            PreSnapshotMode::Workspace {
                trigger_op: "reset".to_string(),
                label: "撤销单个代码块改动前自动保护".to_string(),
            },
            async move {
                let tmp_patch = std::env::temp_dir()
                    .join(format!("gitpulse-discard-{}.patch", Uuid::new_v4()));
                std::fs::write(&tmp_patch, patch_owned.as_bytes())?;
                let tmp_str = tmp_patch.to_string_lossy().to_string();
                let out = run_git_write_raw(
                    &root_ref,
                    &["apply", "--reverse", "--whitespace=nowarn", &tmp_str],
                    &[],
                    15,
                )
                .await;
                let _ = std::fs::remove_file(&tmp_patch);
                let out = out?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok("已撤销该代码块修改（原状态已存入安全快照）".to_string())
            },
            app,
        )
        .await
    }

    pub async fn discard_file(
        &self,
        repo_id: &str,
        file_path: &str,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        validate_relative_path(file_path)?;
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let fp_owned = file_path.to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "discard_file",
            &format!("git checkout -- {file_path}"),
            PreSnapshotMode::Workspace {
                trigger_op: "reset".to_string(),
                label: format!("放弃文件 {file_path} 修改前自动保护"),
            },
            async move {
                let out =
                    run_git_write_raw(&root_ref, &["checkout", "--", &fp_owned], &[], 15).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已还原文件「{fp_owned}」（原状态已存入安全快照）"))
            },
            app,
        )
        .await
    }

    pub async fn resolve_conflict_file(
        &self,
        repo_id: &str,
        file_path: &str,
        resolved_content: &str,
        mark_staged: bool,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        validate_relative_path(file_path)?;
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let fp_owned = file_path.to_string();
        let content_owned = resolved_content.to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "resolve_conflict",
            &format!("resolve conflict: {file_path} (stage={mark_staged})"),
            PreSnapshotMode::Workspace {
                trigger_op: "merge".to_string(),
                label: format!("解决冲突文件 {file_path} 前自动保护"),
            },
            async move {
                let target = root_ref.join(&fp_owned);
                std::fs::write(&target, content_owned.as_bytes())?;
                if mark_staged {
                    let out =
                        run_git_write_raw(&root_ref, &["add", "--", &fp_owned], &[], 15).await?;
                    if out.status_code != 0 {
                        return Err(AppError::Git(out.stderr));
                    }
                }
                Ok(if mark_staged {
                    format!("已保存冲突文件「{fp_owned}」并标记为已解决")
                } else {
                    format!("已保存冲突文件「{fp_owned}」")
                })
            },
            app,
        )
        .await
    }

    pub async fn list_tags(&self, repo_id: &str) -> AppResult<Vec<GitTagItem>> {
        let (_, root) = self.load_repo_and_check(repo_id).await?;
        let out = run_git_raw(
            &root,
            &[
                "for-each-ref",
                "--sort=-creatordate",
                "--format=%(refname:short)%1f%(objecttype)%1f%(*objectname)%1f%(objectname)%1f%(taggername)%1f%(creatordate:iso-strict)%1f%(contents:subject)",
                "refs/tags",
            ],
            15,
        )
        .await?;
        if out.status_code != 0 {
            return Ok(Vec::new());
        }
        let mut tags = Vec::new();
        for line in out.stdout_lossy().lines() {
            let parts: Vec<&str> = line.split('\x1f').collect();
            if parts.len() < 4 || parts[0].trim().is_empty() {
                continue;
            }
            let name = parts[0].trim().to_string();
            let obj_type = parts[1].trim();
            let peeled = parts[2].trim();
            let raw_oid = parts[3].trim();
            let target_hash = if !peeled.is_empty() {
                peeled.to_string()
            } else {
                raw_oid.to_string()
            };
            let short_hash = target_hash[..7.min(target_hash.len())].to_string();
            let tagger_name = parts
                .get(4)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let created_at = parts
                .get(5)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let message = parts
                .get(6)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            tags.push(GitTagItem {
                name,
                target_hash,
                short_hash,
                message,
                tagger_name,
                created_at,
                is_annotated: obj_type == "tag",
            });
        }
        Ok(tags)
    }

    pub async fn create_tag(
        &self,
        repo_id: &str,
        name: &str,
        target: Option<&str>,
        message: Option<&str>,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let tag_name = name.trim();
        validate_ref_name(&root, tag_name).await?;
        let target_clean = target
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(ref t) = target_clean {
            if t.starts_with('-') || t.contains('\0') {
                return Err(AppError::InvalidInput("无效的目标引用".to_string()));
            }
        }
        let msg_clean = message
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let tag_owned = tag_name.to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "create_tag",
            &format!("git tag {tag_name}"),
            PreSnapshotMode::None,
            async move {
                let mut args: Vec<String> = vec!["tag".into()];
                if let Some(ref m) = msg_clean {
                    args.push("-a".into());
                    args.push(tag_owned.clone());
                    args.push("-m".into());
                    args.push(m.clone());
                } else {
                    args.push(tag_owned.clone());
                }
                if let Some(ref t) = target_clean {
                    args.push(t.clone());
                }
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                let out = run_git_write_raw(&root_ref, &refs, &[], 15).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已创建版本标签「{tag_owned}」"))
            },
            app,
        )
        .await
    }

    pub async fn delete_tag(
        &self,
        repo_id: &str,
        name: &str,
        app: Option<&AppHandle>,
    ) -> AppResult<OperationResult> {
        let (repo, root) = self.load_repo_and_check(repo_id).await?;
        let tag_name = name.trim();
        validate_ref_name(&root, tag_name).await?;

        let lock = self.lock_pool.lock_for_common_dir(&repo.common_git_dir).await;
        let _guard = lock.lock().await;

        let tag_owned = tag_name.to_string();
        let root_ref = root.clone();

        self.record_and_finish(
            &repo,
            &root,
            "delete_tag",
            &format!("git tag -d {tag_name}"),
            PreSnapshotMode::None,
            async move {
                let out = run_git_write_raw(&root_ref, &["tag", "-d", &tag_owned], &[], 15).await?;
                if out.status_code != 0 {
                    return Err(AppError::Git(out.stderr));
                }
                Ok(format!("已删除本地标签「{tag_owned}」"))
            },
            app,
        )
        .await
    }

    /// Fast cross-repository stash aggregation: only forks `git stash list` when `refs/stash` exists.
    pub async fn list_all_stashes(&self) -> AppResult<Vec<GlobalStashItem>> {
        let repos = self.db.list_repositories(&RepoListQuery {
            search: None,
            group_id: None,
            tag_id: None,
            status_filter: None,
            repo_type: None,
            sort_by: Some("last_activity_at".to_string()),
            limit: Some(1000),
        })?;

        let mut seen_common = HashSet::new();
        let mut results = Vec::new();
        for repo in repos {
            if repo.is_missing || !repo.is_accessible {
                continue;
            }
            if !seen_common.insert(repo.common_git_dir.clone()) {
                continue;
            }
            let common = Path::new(&repo.common_git_dir);
            let has_loose_stash = common.join("refs").join("stash").exists()
                || common.join("logs").join("refs").join("stash").exists();
            if !has_loose_stash {
                continue;
            }
            if let Ok(items) = self.list_stashes(&repo.id).await {
                let display_name = repo.custom_name.clone().unwrap_or_else(|| repo.name.clone());
                for item in items {
                    results.push(GlobalStashItem {
                        repository_id: repo.id.clone(),
                        repository_name: display_name.clone(),
                        index: item.index,
                        reference: item.reference,
                        branch: item.branch,
                        message: item.message,
                        created_at: item.created_at,
                    });
                }
            }
        }
        Ok(results)
    }
}

fn extract_stash_branch(msg: &str) -> Option<String> {
    if let Some(rest) = msg.strip_prefix("WIP on ") {
        return rest.split(':').next().map(|s| s.trim().to_string());
    }
    if let Some(rest) = msg.strip_prefix("On ") {
        return rest.split(':').next().map(|s| s.trim().to_string());
    }
    None
}

fn has_in_progress_git_op(git_dir: &Path) -> Option<&'static str> {
    if git_dir.join("MERGE_HEAD").exists() {
        Some("合并 (Merge)")
    } else if git_dir.join("REBASE_HEAD").exists()
        || git_dir.join("rebase-merge").exists()
        || git_dir.join("rebase-apply").exists()
    {
        Some("变基 (Rebase)")
    } else if git_dir.join("CHERRY_PICK_HEAD").exists() {
        Some("提取 (Cherry-pick)")
    } else {
        None
    }
}

async fn live_branch(root: &Path) -> Option<String> {
    run_git_raw(root, &["branch", "--show-current"], 5)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| o.stdout_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
}

async fn live_head(root: &Path) -> Option<String> {
    run_git_raw(root, &["rev-parse", "--verify", "HEAD"], 5)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| o.stdout_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
}

async fn live_dirty_count(root: &Path) -> usize {
    run_git_raw(root, &["status", "--porcelain=v2", "-z"], 10)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| o.stdout.split(|b| *b == 0).filter(|b| !b.is_empty()).count())
        .unwrap_or(0)
}

fn combine_git_output(stderr: &str, stdout: &str, fallback: &str) -> String {
    let err = stderr.trim();
    let out = stdout.trim();
    match (err.is_empty(), out.is_empty()) {
        (true, true) => fallback.to_string(),
        (false, true) => err.to_string(),
        (true, false) => out.to_string(),
        (false, false) => {
            if err == out || out.contains(err) {
                out.to_string()
            } else if err.contains(out) {
                err.to_string()
            } else {
                format!("{err}\n{out}")
            }
        }
    }
}

fn compact_git_detail(raw: &str) -> String {
    let all_lines: Vec<&str> = raw
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .collect();
    if all_lines.is_empty() {
        return String::new();
    }

    let filtered: Vec<&str> = all_lines
        .iter()
        .copied()
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.starts_with("From ")
                && !trimmed.starts_with("* [")
                && !trimmed.starts_with("= [up to date]")
        })
        .collect();

    let chosen = if filtered.is_empty() {
        all_lines
    } else {
        filtered
    };
    let joined = chosen.into_iter().take(6).collect::<Vec<_>>().join("\n");
    if joined.chars().count() > 420 {
        let truncated: String = joined.chars().take(417).collect();
        format!("{truncated}...")
    } else {
        joined
    }
}

fn format_git_pull_error(stderr: &str, stdout: &str, status_code: i32, rebase: bool) -> String {
    let combined = combine_git_output(stderr, stdout, &format!("git pull 退出码 {status_code}"));
    let lower = combined.to_ascii_lowercase();

    let hint = if lower.contains("your local changes to the following files would be overwritten")
        || lower.contains("untracked working tree files would be overwritten")
    {
        "工作区存在未提交修改或未跟踪文件，将与远端更新发生冲突；请先提交、暂存 (Stash) 或清理后再拉取"
    } else if lower.contains("cannot pull with rebase: you have unstaged changes")
        || lower.contains("your index contains uncommitted changes")
    {
        "工作区或暂存区存在未提交改动，无法执行 Rebase 拉取；请先提交或暂存后再试"
    } else if lower.contains("conflict")
        || lower.contains("automatic merge failed")
        || lower.contains("fix conflicts")
    {
        "拉取时发生代码冲突，请前往「工作区」解决冲突后再提交，或点击中止操作回退"
    } else if lower.contains("there is no tracking information")
        || lower.contains("no upstream branch")
        || lower.contains("specify which branch you want to merge")
    {
        "当前分支尚未绑定远端上游分支，请先设置上游跟踪分支或确认远端分支是否存在"
    } else if lower.contains("you are not currently on a branch") {
        "当前处于游离头指针 (Detached HEAD) 状态，请先切换到本地分支后再拉取"
    } else if lower.contains("need to specify how to reconcile divergent branches")
        || lower.contains("not possible to fast-forward")
    {
        "本地分支与远端已分叉，无法直接快进；请使用普通拉取合并或先暂存本地修改"
    } else if lower.contains("authentication failed")
        || lower.contains("could not read username")
        || lower.contains("could not read password")
        || lower.contains("permission denied (publickey)")
        || lower.contains("terminal prompts disabled")
    {
        "远端认证失败或缺少非交互凭证，请检查 SSH 密钥或 Git Credential 凭证配置"
    } else if lower.contains("could not resolve host")
        || lower.contains("failed to connect")
        || lower.contains("connection timed out")
        || lower.contains("unable to access")
    {
        "无法连接远程仓库，请检查网络、代理设置或远端地址是否可达"
    } else if rebase {
        "变基拉取失败"
    } else {
        "拉取更新失败"
    };

    let detail = compact_git_detail(&combined);
    if detail.is_empty() {
        hint.to_string()
    } else {
        format!("{hint}\n{detail}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::git::inspector::inspect_repository_with_options;
    use crate::services::notification::NotificationService;
    use std::sync::Arc;
    use tempfile::TempDir;

    async fn setup_fixture() -> (
        TempDir,
        PathBuf,
        Database,
        SnapshotService,
        GitWriteEngine,
        String,
    ) {
        let dir = TempDir::new().expect("temp dir");
        let repo_root = dir.path().join("demo-repo");
        std::fs::create_dir_all(&repo_root).unwrap();
        let snap_root = dir.path().join("snapshots");
        std::fs::create_dir_all(&snap_root).unwrap();

        let _ = run_git_write_raw(&repo_root, &["init"], &[], 10).await.unwrap();
        let _ = run_git_write_raw(&repo_root, &["checkout", "-B", "main"], &[], 10)
            .await
            .unwrap();
        let _ = run_git_write_raw(&repo_root, &["config", "user.name", "GitPulse Test"], &[], 5)
            .await
            .unwrap();
        let _ = run_git_write_raw(
            &repo_root,
            &["config", "user.email", "test@gitpulse.local"],
            &[],
            5,
        )
        .await
        .unwrap();
        let _ = run_git_write_raw(&repo_root, &["config", "core.autocrlf", "false"], &[], 5)
            .await
            .unwrap();

        std::fs::write(repo_root.join(".gitignore"), "ignored.log\n").unwrap();
        std::fs::write(repo_root.join("README.md"), "hello v1\n").unwrap();
        let _ = run_git_write_raw(&repo_root, &["add", "README.md", ".gitignore"], &[], 10)
            .await
            .unwrap();
        let commit_out = run_git_write_raw(&repo_root, &["commit", "-m", "init"], &[], 10)
            .await
            .unwrap();
        assert_eq!(commit_out.status_code, 0, "initial commit failed");

        let db = Database::open_in_memory_with_snapshot_dir(snap_root.clone()).unwrap();
        let inspected = inspect_repository_with_options(&repo_root, None, 0)
            .await
            .unwrap();
        let repo_id = db
            .upsert_repository_and_status(&inspected.repo, &inspected.status)
            .unwrap();

        let lock_pool = RepoWriteLockPool::new();
        let notifier = Arc::new(NotificationService::new());
        let coordinator = RepositoryCoordinator::new(db.clone(), notifier);
        let snapshots = SnapshotService::new(db.clone(), lock_pool.clone());
        let writer = GitWriteEngine::new(db.clone(), coordinator, snapshots.clone(), lock_pool);

        (dir, repo_root, db, snapshots, writer, repo_id)
    }

    #[tokio::test]
    async fn snapshot_non_intrusive_and_untracked_large_file_skip() {
        let (_dir, repo_root, db, snapshots, _writer, repo_id) = setup_fixture().await;
        // Stage a tracked modification vs real index, leave another tracked change unstaged, plus untracked + ignored + >10MB files
        std::fs::write(repo_root.join("staged.txt"), "staged\n").unwrap();
        let _ = run_git_write_raw(&repo_root, &["add", "staged.txt"], &[], 5)
            .await
            .unwrap();
        std::fs::write(repo_root.join("README.md"), "modified unstaged\n").unwrap();
        std::fs::write(repo_root.join("notes.txt"), "important untracked\n").unwrap();
        std::fs::write(repo_root.join("ignored.log"), "do not copy\n").unwrap();
        // 10.5 MB binary file
        std::fs::write(repo_root.join("huge.bin"), vec![1u8; 10 * 1024 * 1024 + 512 * 1024])
            .unwrap();

        let real_index_before = std::fs::read(repo_root.join(".git/index")).unwrap();
        let head_before = live_head(&repo_root).await;

        let repo = db.get_repository_summary(&repo_id).unwrap();
        let snap = snapshots
            .create_snapshot(&repo, "manual", "测试非侵入快照", None)
            .await
            .expect("create snapshot");

        let real_index_after = std::fs::read(repo_root.join(".git/index")).unwrap();
        assert_eq!(real_index_before, real_index_after, "real .git/index must remain untouched");
        assert_eq!(head_before, live_head(&repo_root).await, "HEAD must remain untouched");

        assert!(snap.untracked_files.contains(&"notes.txt".to_string()));
        assert!(!snap.untracked_files.contains(&"ignored.log".to_string()));
        assert!(!snap.untracked_files.contains(&"huge.bin".to_string()));
        assert_eq!(snap.skipped_large_files.len(), 1);
        assert_eq!(snap.skipped_large_files[0].path, "huge.bin");
    }

    #[tokio::test]
    async fn dangerous_op_aborted_when_snapshot_fails() {
        let dir = TempDir::new().unwrap();
        let repo_root = dir.path().join("demo-abort");
        std::fs::create_dir_all(&repo_root).unwrap();
        let _ = run_git_write_raw(&repo_root, &["init"], &[], 10).await.unwrap();
        let _ = run_git_write_raw(&repo_root, &["checkout", "-B", "feature/test"], &[], 10)
            .await
            .unwrap();
        let _ = run_git_write_raw(&repo_root, &["config", "user.name", "GitPulse Test"], &[], 5)
            .await
            .unwrap();
        let _ = run_git_write_raw(
            &repo_root,
            &["config", "user.email", "test@gitpulse.local"],
            &[],
            5,
        )
        .await
        .unwrap();
        let _ = run_git_write_raw(&repo_root, &["config", "core.autocrlf", "false"], &[], 5)
            .await
            .unwrap();
        std::fs::write(repo_root.join("README.md"), "v1\n").unwrap();
        let _ = run_git_write_raw(&repo_root, &["add", "README.md"], &[], 10).await.unwrap();
        let _ = run_git_write_raw(&repo_root, &["commit", "-m", "c1"], &[], 10)
            .await
            .unwrap();
        std::fs::write(repo_root.join("untracked.txt"), "keep me\n").unwrap();

        // Point snapshot root to an existing regular FILE so create_dir_all for backup fails
        let blocker_file = dir.path().join("snapshot-blocker-file");
        std::fs::write(&blocker_file, "blocker").unwrap();

        let db = Database::open_in_memory_with_snapshot_dir(blocker_file).unwrap();
        let inspected = inspect_repository_with_options(&repo_root, None, 0)
            .await
            .unwrap();
        let repo_id = db
            .upsert_repository_and_status(&inspected.repo, &inspected.status)
            .unwrap();

        let lock_pool = RepoWriteLockPool::new();
        let notifier = Arc::new(NotificationService::new());
        let coordinator = RepositoryCoordinator::new(db.clone(), notifier);
        let snapshots = SnapshotService::new(db.clone(), lock_pool.clone());
        let writer = GitWriteEngine::new(db.clone(), coordinator, snapshots, lock_pool);

        let err = writer
            .reset(&repo_id, "hard", "HEAD", true, None, None)
            .await
            .expect_err("reset must abort when snapshot creation fails");
        assert!(matches!(err, AppError::SafetyGuard(_)));
        assert!(repo_root.join("untracked.txt").exists(), "workspace must not be touched");

        let history = db
            .list_operation_history(Some(&repo_id), None, Some("aborted"), 10)
            .unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].status, "aborted");
    }

    #[tokio::test]
    async fn write_ops_end_to_end_and_snapshot_restore() {
        let (_dir, repo_root, _db, snapshots, writer, repo_id) = setup_fixture().await;

        // Create and switch to feature branch
        let br_res = writer
            .create_branch(&repo_id, "feature/e2e", None, true, None)
            .await
            .expect("create branch");
        assert!(br_res.success);

        // Stage & commit a file
        std::fs::write(repo_root.join("app.txt"), "base line\n").unwrap();
        writer
            .stage_files(&repo_id, vec!["app.txt".into()], false, None)
            .await
            .expect("stage");
        writer
            .commit(&repo_id, "feat: add app.txt", false, None, None)
            .await
            .expect("commit");
        let commit_before_reset = live_head(&repo_root).await.unwrap();

        // Make tracked modification + untracked scratch file, then reset --hard (triggers auto-snapshot)
        std::fs::write(repo_root.join("app.txt"), "wip uncommitted edit\n").unwrap();
        std::fs::write(repo_root.join("wip-untracked.md"), "lost on hard reset? no!\n").unwrap();

        let reset_res = writer
            .reset(&repo_id, "hard", "HEAD~1", true, None, None)
            .await
            .expect("reset hard");
        let auto_snap_id = reset_res.snapshot_id.expect("auto pre-reset snapshot id");
        assert!(!repo_root.join("app.txt").exists(), "app.txt removed by reset HEAD~1");

        // Restore full workspace from pre-reset snapshot
        snapshots
            .restore_snapshot(&auto_snap_id, "workspace", None, None, &writer.coordinator, None)
            .await
            .expect("restore workspace");
        assert_eq!(
            std::fs::read_to_string(repo_root.join("app.txt"))
                .unwrap()
                .replace("\r\n", "\n"),
            "wip uncommitted edit\n"
        );
        assert_eq!(
            std::fs::read_to_string(repo_root.join("wip-untracked.md"))
                .unwrap()
                .replace("\r\n", "\n"),
            "lost on hard reset? no!\n"
        );
        assert_eq!(live_head(&repo_root).await.unwrap(), commit_before_reset);

        // Clean up working tree and test revert + delete_branch + recover_branch
        let _ = writer
            .reset(&repo_id, "hard", "HEAD", true, None, None)
            .await
            .unwrap();
        writer
            .revert_commit(&repo_id, &commit_before_reset, None)
            .await
            .expect("revert");
        assert!(!repo_root.join("app.txt").exists());

        writer.switch_branch(&repo_id, "main", None).await.unwrap();
        let del_res = writer
            .delete_branch(&repo_id, "feature/e2e", true, Some("feature/e2e"), None)
            .await
            .expect("delete branch");
        let del_snap_id = del_res.snapshot_id.expect("delete branch snapshot");

        // Recover deleted branch
        snapshots
            .restore_snapshot(
                &del_snap_id,
                "recover_branch",
                None,
                Some("feature/e2e"),
                &writer.coordinator,
                None,
            )
            .await
            .expect("recover branch");

        let check_ref = run_git_raw(&repo_root, &["show-ref", "--verify", "refs/heads/feature/e2e"], 5)
            .await
            .unwrap();
        assert_eq!(check_ref.status_code, 0, "deleted branch should be restored");
    }

    #[tokio::test]
    async fn force_push_blocked_by_default_and_protected_branch_guard() {
        let (_dir, _repo_root, db, _snapshots, writer, repo_id) = setup_fixture().await;

        // Default allow_force_push == false
        let err = writer
            .push(&repo_id, true, false, false, Some("main"), None)
            .await
            .expect_err("force push must be blocked by default");
        assert!(matches!(err, AppError::SafetyGuard(_)));

        // Protected branch ('main') hard reset without confirm_branch_name must be blocked
        let err_reset = writer
            .reset(&repo_id, "hard", "HEAD", true, None, None)
            .await
            .expect_err("protected branch reset without branch confirmation must be blocked");
        assert!(matches!(err_reset, AppError::SafetyGuard(_)));

        // Deleting protected branch ('main') after switching away requires confirm_branch_name
        writer
            .create_branch(&repo_id, "other", None, true, None)
            .await
            .unwrap();
        let err_del = writer
            .delete_branch(&repo_id, "main", true, Some("wrong-name"), None)
            .await
            .expect_err("protected branch delete without matching confirmation must be blocked");
        assert!(matches!(err_del, AppError::SafetyGuard(_)));

        let history = db
            .list_operation_history(Some(&repo_id), None, None, 10)
            .unwrap();
        assert!(!history.is_empty());
    }

    #[tokio::test]
    async fn retention_cleanup_preserves_pinned_snapshots() {
        let (_dir, repo_root, db, snapshots, _writer, repo_id) = setup_fixture().await;
        let repo = db.get_repository_summary(&repo_id).unwrap();

        // Create two snapshots and mark the first pinned, both expired in the past
        let s1 = snapshots
            .create_snapshot(&repo, "manual", "pinned-snap", None)
            .await
            .unwrap();
        let s2 = snapshots
            .create_snapshot(&repo, "manual", "expired-snap", None)
            .await
            .unwrap();

        snapshots.toggle_pinned(&s1.id, true, None).unwrap();
        db.with_conn(|c| {
            c.execute(
                "UPDATE safety_snapshots SET expires_at = '2020-01-01T00:00:00Z'",
                [],
            )?;
            Ok(())
        })
        .unwrap();

        let res = snapshots.cleanup_expired_snapshots(None).await.unwrap();
        assert_eq!(res.deleted_count, 1);

        assert!(db.get_snapshot(&s1.id).is_ok(), "pinned snapshot must be preserved");
        assert!(db.get_snapshot(&s2.id).is_err(), "expired non-pinned snapshot must be removed");
        assert!(live_head(&repo_root).await.is_some());
    }

    #[tokio::test]
    async fn custom_name_graph_compare_tags_stashes_and_hunk_ops() {
        use crate::services::git::diff::get_workspace_file_diff;
        use crate::services::git::graph::{compare_branches, load_commit_graph};

        let (_dir, repo_root, db, snapshots, writer, repo_id) = setup_fixture().await;

        // 1. Custom display name (alias) persists across re-scans & search matches alias
        db.set_repository_custom_name(&repo_id, Some("核心业务前端"))
            .unwrap();
        let renamed = db.get_repository_summary(&repo_id).unwrap();
        assert_eq!(renamed.custom_name.as_deref(), Some("核心业务前端"));
        let searched = db
            .list_repositories(&RepoListQuery {
                search: Some("核心业务".to_string()),
                group_id: None,
                tag_id: None,
                status_filter: None,
                repo_type: None,
                sort_by: None,
                limit: None,
            })
            .unwrap();
        assert_eq!(searched.len(), 1);

        // 2. Create a snapshot ref and verify Commit DAG excludes internal refs/gitpulse/*
        let _snap = snapshots
            .create_snapshot(&renamed, "manual", "不应出现在拓扑图", None)
            .await
            .unwrap();

        // Create feature branch with 2 commits
        writer
            .create_branch(&repo_id, "feature/graph", None, true, None)
            .await
            .unwrap();
        std::fs::write(repo_root.join("README.md"), "line1\nline2\nline3\nline4\n").unwrap();
        writer
            .stage_files(&repo_id, vec!["README.md".into()], false, None)
            .await
            .unwrap();
        writer
            .commit(&repo_id, "feat: add lines", false, None, None)
            .await
            .unwrap();

        // Tag creation & listing
        writer
            .create_tag(&repo_id, "v0.4.0-rc1", None, Some("release candidate"), None)
            .await
            .unwrap();
        let tags = writer.list_tags(&repo_id).await.unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].name, "v0.4.0-rc1");
        assert!(tags[0].is_annotated);

        let graph = load_commit_graph(&repo_root, &repo_id, "核心业务前端", None, false, None, 50, 0)
            .await
            .unwrap();
        assert_eq!(graph.nodes.len(), 2);
        assert!(
            graph
                .nodes
                .iter()
                .all(|n| n.refs.iter().all(|r| !r.name.contains("gitpulse"))),
            "internal snapshot refs must not appear in user commit graph"
        );
        assert!(graph.nodes[0].refs.iter().any(|r| r.kind == "tag" && r.name == "v0.4.0-rc1"));

        // 3. Branch compare between main and feature/graph
        let cmp = compare_branches(&repo_root, "main", "feature/graph")
            .await
            .unwrap();
        assert_eq!(cmp.ahead_count, 1);
        assert_eq!(cmp.behind_count, 0);
        assert_eq!(cmp.files.len(), 1);
        assert_eq!(cmp.files[0].path, "README.md");

        // 4. Hunk-level diff, stage_hunk & discard_hunk
        std::fs::write(repo_root.join("README.md"), "line1\nline2-edited\nline3\nline4\n").unwrap();
        let diff = get_workspace_file_diff(&repo_root, "README.md", false)
            .await
            .unwrap();
        assert_eq!(diff.hunks.len(), 1);
        writer
            .stage_hunk(&repo_id, &diff.hunks[0].patch, false, None)
            .await
            .unwrap();
        let staged_diff = get_workspace_file_diff(&repo_root, "README.md", true)
            .await
            .unwrap();
        assert_eq!(staged_diff.hunks.len(), 1);
        writer
            .stage_hunk(&repo_id, &staged_diff.hunks[0].patch, true, None)
            .await
            .unwrap();
        writer
            .discard_hunk(&repo_id, &diff.hunks[0].patch, None)
            .await
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(repo_root.join("README.md"))
                .unwrap()
                .replace("\r\n", "\n"),
            "line1\nline2\nline3\nline4\n"
        );

        // 5. Global Stash aggregation
        std::fs::write(repo_root.join("README.md"), "stash test\n").unwrap();
        writer
            .stash_save(&repo_id, Some("wip stash"), false, None)
            .await
            .unwrap();
        let all_stashes = writer.list_all_stashes().await.unwrap();
        assert_eq!(all_stashes.len(), 1);
        assert_eq!(all_stashes[0].repository_name, "核心业务前端");

        // Delete tag
        writer.delete_tag(&repo_id, "v0.4.0-rc1", None).await.unwrap();
        assert!(writer.list_tags(&repo_id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn three_way_conflict_detection_and_resolution() {
        use crate::services::git::conflicts::{get_conflict_file_detail, list_conflict_files};

        let (_dir, repo_root, _db, _snapshots, writer, repo_id) = setup_fixture().await;

        // Diverge two branches on the same line of README.md
        writer
            .create_branch(&repo_id, "branch-b", None, true, None)
            .await
            .unwrap();
        std::fs::write(repo_root.join("README.md"), "from branch-b\n").unwrap();
        writer
            .stage_files(&repo_id, vec!["README.md".into()], false, None)
            .await
            .unwrap();
        writer
            .commit(&repo_id, "feat: b change", false, None, None)
            .await
            .unwrap();

        writer.switch_branch(&repo_id, "main", None).await.unwrap();
        std::fs::write(repo_root.join("README.md"), "from main\n").unwrap();
        writer
            .stage_files(&repo_id, vec!["README.md".into()], false, None)
            .await
            .unwrap();
        writer
            .commit(&repo_id, "feat: main change", false, None, None)
            .await
            .unwrap();

        // Trigger merge conflict
        let merge_res = writer.merge_branch(&repo_id, "branch-b", false, None).await;
        assert!(merge_res.is_err(), "conflicting merge should return error");

        let conflicts = list_conflict_files(&repo_root).await.unwrap();
        assert_eq!(conflicts, vec!["README.md".to_string()]);

        let detail = get_conflict_file_detail(&repo_root, "README.md")
            .await
            .unwrap();
        assert_eq!(detail.blocks.len(), 1);
        assert_eq!(detail.ours_content.as_deref(), Some("from main\n"));
        assert_eq!(detail.theirs_content.as_deref(), Some("from branch-b\n"));

        // Resolve conflict and stage
        writer
            .resolve_conflict_file(&repo_id, "README.md", "merged cleanly\n", true, None)
            .await
            .expect("resolve conflict");
        assert!(list_conflict_files(&repo_root).await.unwrap().is_empty());
        assert_eq!(
            std::fs::read_to_string(repo_root.join("README.md")).unwrap(),
            "merged cleanly\n"
        );
    }

    #[tokio::test]
    async fn pull_handles_fast_forward_diverged_dirty_and_conflict() {
        let dir = TempDir::new().expect("temp dir");
        let bare_remote = dir.path().join("remote.git");
        let peer_root = dir.path().join("peer");
        let local_root = dir.path().join("local");
        let snap_root = dir.path().join("snapshots");
        std::fs::create_dir_all(&bare_remote).unwrap();
        std::fs::create_dir_all(&snap_root).unwrap();

        let init_bare = run_git_write_raw(&bare_remote, &["init", "--bare"], &[], 10)
            .await
            .unwrap();
        assert_eq!(init_bare.status_code, 0);

        let clone_peer = run_git_write_raw(
            dir.path(),
            &[
                "clone",
                "-c",
                "core.autocrlf=false",
                bare_remote.to_str().unwrap(),
                "peer",
            ],
            &[],
            10,
        )
        .await
        .unwrap();
        assert_eq!(clone_peer.status_code, 0);

        for root in [&peer_root] {
            run_git_write_raw(root, &["checkout", "-B", "main"], &[], 5)
                .await
                .unwrap();
            run_git_write_raw(root, &["config", "user.name", "GitPulse Test"], &[], 5)
                .await
                .unwrap();
            run_git_write_raw(root, &["config", "user.email", "test@gitpulse.local"], &[], 5)
                .await
                .unwrap();
            run_git_write_raw(root, &["config", "core.autocrlf", "false"], &[], 5)
                .await
                .unwrap();
        }

        std::fs::write(peer_root.join("README.md"), "base\n").unwrap();
        run_git_write_raw(&peer_root, &["add", "README.md"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(&peer_root, &["commit", "-m", "init"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(&peer_root, &["push", "-u", "origin", "main"], &[], 10)
            .await
            .unwrap();

        let clone_local = run_git_write_raw(
            dir.path(),
            &[
                "clone",
                "-c",
                "core.autocrlf=false",
                "-b",
                "main",
                bare_remote.to_str().unwrap(),
                "local",
            ],
            &[],
            10,
        )
        .await
        .unwrap();
        assert_eq!(clone_local.status_code, 0);

        run_git_write_raw(&local_root, &["config", "user.name", "GitPulse Local"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(
            &local_root,
            &["config", "user.email", "local@gitpulse.local"],
            &[],
            5,
        )
        .await
        .unwrap();
        run_git_write_raw(&local_root, &["config", "core.autocrlf", "false"], &[], 5)
            .await
            .unwrap();

        let db = Database::open_in_memory_with_snapshot_dir(snap_root).unwrap();
        let inspected = inspect_repository_with_options(&local_root, None, 0)
            .await
            .unwrap();
        let repo_id = db
            .upsert_repository_and_status(&inspected.repo, &inspected.status)
            .unwrap();
        let lock_pool = RepoWriteLockPool::new();
        let notifier = Arc::new(NotificationService::new());
        let coordinator = RepositoryCoordinator::new(db.clone(), notifier);
        let snapshots = SnapshotService::new(db.clone(), lock_pool.clone());
        let writer = GitWriteEngine::new(db.clone(), coordinator, snapshots, lock_pool);

        // 1. Fast-forward pull succeeds
        std::fs::write(peer_root.join("README.md"), "remote v2\n").unwrap();
        run_git_write_raw(&peer_root, &["add", "README.md"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(&peer_root, &["commit", "-m", "remote v2"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(&peer_root, &["push"], &[], 10)
            .await
            .unwrap();

        let ff_res = writer.pull(&repo_id, false, None).await.unwrap();
        assert!(ff_res.success);
        assert_eq!(
            std::fs::read_to_string(local_root.join("README.md"))
                .unwrap()
                .replace("\r\n", "\n"),
            "remote v2\n"
        );

        // 2. Diverged non-conflicting pull (--no-rebase --no-edit) succeeds without pull.rebase config
        std::fs::write(local_root.join("local.txt"), "local side\n").unwrap();
        run_git_write_raw(&local_root, &["add", "local.txt"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(&local_root, &["commit", "-m", "local side"], &[], 5)
            .await
            .unwrap();

        std::fs::write(peer_root.join("peer.txt"), "peer side\n").unwrap();
        run_git_write_raw(&peer_root, &["add", "peer.txt"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(&peer_root, &["commit", "-m", "peer side"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(&peer_root, &["push"], &[], 10)
            .await
            .unwrap();

        let diverged_res = writer.pull(&repo_id, false, None).await.unwrap();
        assert!(diverged_res.success);
        assert!(local_root.join("local.txt").exists());
        assert!(local_root.join("peer.txt").exists());

        // 3. Dirty working tree overwritten error returns clear Chinese hint and filename
        std::fs::write(peer_root.join("README.md"), "remote v3\n").unwrap();
        run_git_write_raw(&peer_root, &["add", "README.md"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(&peer_root, &["commit", "-m", "remote v3"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(&peer_root, &["push"], &[], 10)
            .await
            .unwrap();

        std::fs::write(local_root.join("README.md"), "dirty local edit\n").unwrap();
        let dirty_err = writer
            .pull(&repo_id, false, None)
            .await
            .expect_err("dirty file blocking merge should error");
        let dirty_msg = dirty_err.to_string();
        assert!(
            dirty_msg.contains("工作区存在未提交修改"),
            "unexpected dirty pull msg: {dirty_msg}"
        );
        assert!(
            dirty_msg.contains("README.md"),
            "dirty pull msg should mention file name: {dirty_msg}"
        );

        // 4. Real merge conflict surfaces stdout CONFLICT message and syncs conflicted_count into DB
        run_git_write_raw(&local_root, &["add", "README.md"], &[], 5)
            .await
            .unwrap();
        run_git_write_raw(&local_root, &["commit", "-m", "local conflict edit"], &[], 5)
            .await
            .unwrap();

        let conflict_err = writer
            .pull(&repo_id, false, None)
            .await
            .expect_err("conflicting pull should error");
        let conflict_msg = conflict_err.to_string();
        assert!(
            conflict_msg.contains("发生代码冲突"),
            "unexpected conflict pull msg: {conflict_msg}"
        );
        assert!(
            conflict_msg.contains("CONFLICT"),
            "conflict pull msg should preserve stdout CONFLICT details: {conflict_msg}"
        );

        let updated_summary = db.get_repository_summary(&repo_id).unwrap();
        assert!(
            updated_summary.status.conflicted_count >= 1,
            "failed pull must sync conflicted_count into DB, got {}",
            updated_summary.status.conflicted_count
        );
    }
}
