use crate::database::repositories::is_repo_present_on_disk;
use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::events::{
    RepositoriesChangedPayload, ScanProgressPayload, TimelineUpdatedPayload,
    EVENT_REPOSITORIES_CHANGED, EVENT_SCAN_PROGRESS, EVENT_TIMELINE_UPDATED,
};
use crate::models::{
    DeleteRepositoryMode, DeleteRepositoryRequest, DeleteRepositoryResult, DiffPayload, EventQuery,
    FetchResult, RefreshAllResult, RepoDetail, RepoListQuery, RepoSummary, RepoType, ScanResult,
    TimelineQuery,
};
use crate::services::git::inspector::{file_mtime_rfc3339, inspect_repository_with_options};
use crate::services::git::parser::{parse_numstat, parse_status_porcelain_v2, ParsedStatus};
use crate::services::git::run_git_raw;
use crate::services::notification::NotificationService;
use crate::services::scanner::discover_repositories_in_paths;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tokio::sync::{Mutex, Semaphore};

#[derive(Clone)]
pub struct RepositoryCoordinator {
    pub db: Database,
    pub notifier: Arc<NotificationService>,
    repo_locks: Arc<Mutex<std::collections::HashMap<String, Arc<Mutex<()>>>>>,
    last_scan_duration_ms: Arc<AtomicU64>,
    poll_in_progress: Arc<AtomicBool>,
    refresh_all_in_progress: Arc<AtomicBool>,
    last_poll_epoch_ms: Arc<AtomicU64>,
}

struct PollGuard {
    flag: Arc<AtomicBool>,
}

impl Drop for PollGuard {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn has_git_metadata_changed_since(
    git_dir: &Path,
    common_git_dir: &Path,
    last_scanned_rfc3339: &str,
) -> bool {
    let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(last_scanned_rfc3339) else {
        return true;
    };
    let baseline: SystemTime = parsed.into();
    let check_from = baseline
        .checked_sub(Duration::from_secs(1))
        .unwrap_or(baseline);

    let candidates = [
        git_dir.join("HEAD"),
        git_dir.join("index"),
        git_dir.join("MERGE_HEAD"),
        git_dir.join("REBASE_HEAD"),
        common_git_dir.join("packed-refs"),
        common_git_dir.join("FETCH_HEAD"),
        common_git_dir.join("refs").join("heads"),
    ];
    for p in candidates {
        if let Ok(meta) = std::fs::metadata(&p) {
            if let Ok(modified) = meta.modified() {
                if modified > check_from {
                    return true;
                }
            }
        }
    }
    false
}

fn dir_has_mtime_after(
    dir: &Path,
    check_from: SystemTime,
    max_depth: usize,
    remaining_budget: &mut usize,
) -> bool {
    if !dir.exists() {
        return false;
    }
    if let Ok(meta) = std::fs::metadata(dir) {
        if let Ok(modified) = meta.modified() {
            if modified > check_from {
                return true;
            }
        }
    }
    if max_depth == 0 {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return true;
    };
    for entry in entries.flatten() {
        if *remaining_budget == 0 {
            return true;
        }
        *remaining_budget -= 1;
        if let Ok(meta) = entry.metadata() {
            if let Ok(modified) = meta.modified() {
                if modified > check_from {
                    return true;
                }
            }
            if meta.is_dir()
                && dir_has_mtime_after(&entry.path(), check_from, max_depth - 1, remaining_budget)
            {
                return true;
            }
        }
    }
    false
}

fn has_git_metadata_changed_deep(
    git_dir: &Path,
    common_git_dir: &Path,
    last_scanned_rfc3339: &str,
) -> bool {
    let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(last_scanned_rfc3339) else {
        return true;
    };
    let baseline: SystemTime = parsed.into();
    let check_from = baseline
        .checked_sub(Duration::from_secs(1))
        .unwrap_or(baseline);

    let candidates = [
        git_dir.join("HEAD"),
        git_dir.join("index"),
        git_dir.join("MERGE_HEAD"),
        git_dir.join("REBASE_HEAD"),
        git_dir.join("CHERRY_PICK_HEAD"),
        git_dir.join("logs").join("HEAD"),
        common_git_dir.join("packed-refs"),
        common_git_dir.join("FETCH_HEAD"),
        common_git_dir.join("config"),
        common_git_dir.join("worktrees"),
    ];
    for p in candidates {
        if let Ok(meta) = std::fs::metadata(&p) {
            if let Ok(modified) = meta.modified() {
                if modified > check_from {
                    return true;
                }
            }
        }
    }

    let mut budget = 256usize;
    for ref_dir in [
        common_git_dir.join("refs").join("heads"),
        common_git_dir.join("refs").join("remotes"),
        common_git_dir.join("refs").join("tags"),
    ] {
        if dir_has_mtime_after(&ref_dir, check_from, 3, &mut budget) {
            return true;
        }
    }
    false
}

fn is_fast_status_unchanged(
    prev: &RepoSummary,
    parsed: &ParsedStatus,
    is_merging: bool,
    is_rebasing: bool,
    is_cherry_picking: bool,
    last_fetch_at: &Option<String>,
    root_path: &Path,
) -> bool {
    let prev_branch = prev
        .status
        .current_branch
        .as_deref()
        .filter(|s| !s.is_empty());
    let now_branch = parsed
        .current_branch
        .as_deref()
        .filter(|s| !s.is_empty());

    if prev_branch != now_branch
        || prev.status.head_oid != parsed.head_oid
        || prev.status.is_detached != parsed.is_detached
        || prev.status.upstream_branch != parsed.upstream_branch
        || prev.status.ahead_count != parsed.ahead_count
        || prev.status.behind_count != parsed.behind_count
        || prev.status.staged_count != parsed.staged_count
        || prev.status.unstaged_count != parsed.unstaged_count
        || prev.status.untracked_count != parsed.untracked_count
        || prev.status.conflicted_count != parsed.conflicted_count
        || prev.status.is_merging != is_merging
        || prev.status.is_rebasing != is_rebasing
        || prev.status.is_cherry_picking != is_cherry_picking
        || &prev.status.last_fetch_at != last_fetch_at
    {
        return false;
    }

    if prev.status.workspace_items.len() != parsed.workspace_items.len() {
        return false;
    }
    for (a, b) in prev
        .status
        .workspace_items
        .iter()
        .zip(parsed.workspace_items.iter())
    {
        if a.path != b.path || a.state != b.state || a.status_code != b.status_code {
            return false;
        }
    }

    if !parsed.workspace_items.is_empty() {
        if let Some(ref prev_mod) = prev.last_modified_at {
            for item in parsed.workspace_items.iter().take(20) {
                if let Some(mt) = file_mtime_rfc3339(&root_path.join(&item.path)) {
                    if mt > *prev_mod {
                        return false;
                    }
                }
            }
        }
    }

    true
}

fn normalize_path_key(p: &Path) -> String {
    crate::platform::normalize_path(p)
        .to_string_lossy()
        .trim_end_matches(['/', '\\'])
        .to_lowercase()
}

fn is_path_descendant(candidate: &Path, parent: &Path) -> bool {
    let cand_norm = crate::platform::normalize_path(candidate);
    let parent_norm = crate::platform::normalize_path(parent);
    if cand_norm == parent_norm {
        return false;
    }
    #[cfg(windows)]
    {
        let c = normalize_path_key(&cand_norm);
        let p = normalize_path_key(&parent_norm);
        c.starts_with(&format!("{p}\\")) || c.starts_with(&format!("{p}/"))
    }
    #[cfg(not(windows))]
    {
        cand_norm.starts_with(&parent_norm)
    }
}

fn validate_safe_deletion_target(target: &Path, scan_roots: &[String]) -> AppResult<()> {
    if !target.is_absolute() {
        return Err(AppError::InvalidInput("仅允许删除绝对路径下的本地仓库目录".to_string()));
    }
    let norm = crate::platform::normalize_path(target);
    if norm.parent().is_none() || norm.components().count() < 3 {
        return Err(AppError::InvalidInput(format!(
            "安全保护：禁止删除系统根层级目录 ({})",
            norm.display()
        )));
    }

    let target_key = normalize_path_key(&norm);
    if let Some(home) = dirs::home_dir() {
        let home_norm = crate::platform::normalize_path(&home);
        if target_key == normalize_path_key(&home_norm) {
            return Err(AppError::InvalidInput(
                "安全保护：禁止删除用户主目录".to_string(),
            ));
        }
        for protected in [
            "Desktop",
            "Documents",
            "Downloads",
            "Pictures",
            "Movies",
            "Music",
            "Applications",
            "Library",
            "Public",
        ] {
            if target_key == normalize_path_key(&home_norm.join(protected)) {
                return Err(AppError::InvalidInput(format!(
                    "安全保护：禁止删除系统标准目录 ({protected})"
                )));
            }
        }
    }

    for root in scan_roots {
        let root_path = Path::new(root);
        let root_norm = crate::platform::normalize_path(root_path);
        let root_key = normalize_path_key(&root_norm);
        if target_key == root_key || is_path_descendant(&root_norm, &norm) {
            return Err(AppError::InvalidInput(format!(
                "安全保护：目标路径命中或包含已配置的扫描根目录 ({})",
                root_norm.display()
            )));
        }
    }

    Ok(())
}

fn remove_path_force(path: &Path) -> AppResult<()> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(AppError::Io(err)),
    };

    if meta.file_type().is_symlink() || meta.is_file() {
        if let Ok(mut perms) = std::fs::symlink_metadata(path).map(|m| m.permissions()) {
            if perms.readonly() {
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(path, perms);
            }
        }
        std::fs::remove_file(path)?;
        return Ok(());
    }

    for entry in walkdir::WalkDir::new(path).follow_links(false).into_iter().flatten() {
        if let Ok(m) = entry.metadata() {
            let mut perms = m.permissions();
            if perms.readonly() {
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(entry.path(), perms);
            }
        }
    }
    std::fs::remove_dir_all(path)?;
    Ok(())
}

impl RepositoryCoordinator {
    pub fn new(db: Database, notifier: Arc<NotificationService>) -> Self {
        Self {
            db,
            notifier,
            repo_locks: Arc::new(Mutex::new(std::collections::HashMap::new())),
            last_scan_duration_ms: Arc::new(AtomicU64::new(0)),
            poll_in_progress: Arc::new(AtomicBool::new(false)),
            refresh_all_in_progress: Arc::new(AtomicBool::new(false)),
            last_poll_epoch_ms: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn last_scan_duration_ms(&self) -> u64 {
        self.last_scan_duration_ms.load(Ordering::Relaxed)
    }

    async fn lock_for_path(&self, path: &str) -> Arc<Mutex<()>> {
        let mut map = self.repo_locks.lock().await;
        map.entry(path.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    pub async fn sync_repository_path(
        &self,
        path: &Path,
        hint_type: Option<RepoType>,
        app: Option<&AppHandle>,
        reason: &str,
        notify_changes: bool,
    ) -> AppResult<String> {
        let (repo_id, _) = self
            .sync_repository_path_inner(path, hint_type, app, reason, notify_changes, 20, true)
            .await?;
        Ok(repo_id)
    }

    async fn sync_repository_path_inner(
        &self,
        path: &Path,
        hint_type: Option<RepoType>,
        app: Option<&AppHandle>,
        reason: &str,
        notify_changes: bool,
        max_merge_diffs: usize,
        emit_ui_and_tray: bool,
    ) -> AppResult<(String, bool)> {
        let key = path.to_string_lossy().to_string();
        let path_lock = self.lock_for_path(&key).await;
        let _guard = path_lock.lock().await;

        let prev_summary = self
            .db
            .get_repository_summary_by_path(&key)
            .ok()
            .flatten();

        if let Some(ref prev) = prev_summary {
            if !is_repo_present_on_disk(&prev.root_path, &prev.git_dir, prev.repo_type.as_str()) {
                let _ = self.db.delete_repository_record(&prev.id);
                let _ = self.db.append_diagnostic_log(
                    "info",
                    "prune",
                    Some(&prev.id),
                    &format!("检测到本地目录或 .git 已删除，自动移除仓库记录: {}", prev.root_path),
                    None,
                );
                if let Some(handle) = app {
                    if emit_ui_and_tray {
                        let _ = handle.emit(
                            EVENT_REPOSITORIES_CHANGED,
                            RepositoriesChangedPayload {
                                repository_ids: vec![prev.id.clone()],
                                reason: "pruned_missing".to_string(),
                            },
                        );
                        crate::tray::refresh_tray_menu(handle, &self.db);
                    }
                }
                return Ok((prev.id.clone(), true));
            }
        }

        let snapshot = match inspect_repository_with_options(path, hint_type, max_merge_diffs).await
        {
            Ok(s) => s,
            Err(err) => {
                let _ = self.db.append_diagnostic_log(
                    "warn",
                    "git",
                    prev_summary.as_ref().map(|r| r.id.as_str()),
                    &format!("仓库状态采集失败 ({key}): {err}"),
                    None,
                );
                return Err(err);
            }
        };
        let repo_name = snapshot.repo.name.clone();
        let common_git_dir = snapshot.repo.common_git_dir.clone();
        let branch_now = snapshot.status.current_branch.clone();
        let head_now = snapshot.status.head_oid.clone();
        let has_anomaly = snapshot.status.conflicted_count > 0
            || snapshot.status.is_detached
            || snapshot.status.is_merging
            || snapshot.status.is_rebasing;

        let repo_id = self
            .db
            .upsert_repository_and_status(&snapshot.repo, &snapshot.status)?;

        self.db
            .replace_repository_branches(&repo_id, &snapshot.branches)?;
        self.db
            .sync_worktrees_for_common_dir(&repo_id, &common_git_dir, &snapshot.worktrees)?;

        let new_commits =
            self.db
                .upsert_commits_batch(&repo_id, &common_git_dir, &snapshot.commits)?;
        self.db
            .insert_git_events_batch(&repo_id, &snapshot.events)?;

        let state_changed = match prev_summary.as_ref() {
            None => true,
            Some(prev) => {
                let prev_branch = prev
                    .status
                    .current_branch
                    .as_deref()
                    .filter(|s| !s.is_empty());
                let now_branch = branch_now.as_deref().filter(|s| !s.is_empty());
                let local_branch_count =
                    snapshot.branches.iter().filter(|b| !b.is_remote).count() as i64;
                new_commits > 0
                    || prev_branch != now_branch
                    || prev.status.head_oid != head_now
                    || prev.status.is_detached != snapshot.status.is_detached
                    || prev.status.upstream_branch != snapshot.status.upstream_branch
                    || prev.status.ahead_count != snapshot.status.ahead_count
                    || prev.status.behind_count != snapshot.status.behind_count
                    || prev.status.staged_count != snapshot.status.staged_count
                    || prev.status.unstaged_count != snapshot.status.unstaged_count
                    || prev.status.untracked_count != snapshot.status.untracked_count
                    || prev.status.conflicted_count != snapshot.status.conflicted_count
                    || prev.status.is_merging != snapshot.status.is_merging
                    || prev.status.is_rebasing != snapshot.status.is_rebasing
                    || prev.status.is_cherry_picking != snapshot.status.is_cherry_picking
                    || prev.status.last_fetch_at != snapshot.status.last_fetch_at
                    || prev.branch_count != local_branch_count
                    || prev.worktree_count != snapshot.worktrees.len() as i64
            }
        };

        if let Some(handle) = app {
            if emit_ui_and_tray {
                let _ = handle.emit(
                    EVENT_REPOSITORIES_CHANGED,
                    RepositoriesChangedPayload {
                        repository_ids: vec![repo_id.clone()],
                        reason: reason.to_string(),
                    },
                );
                crate::tray::refresh_tray_menu(handle, &self.db);
            }
            if new_commits > 0 {
                let _ = handle.emit(
                    EVENT_TIMELINE_UPDATED,
                    TimelineUpdatedPayload {
                        repository_id: repo_id.clone(),
                        new_commit_count: new_commits,
                    },
                );
            }
        }

        if notify_changes {
            if new_commits > 0 {
                let msg = snapshot
                    .commits
                    .first()
                    .map(|c| format!("{}: {}", c.short_hash, c.subject))
                    .unwrap_or_else(|| format!("新增 {new_commits} 次提交"));
                self.notifier.notify_if_allowed(
                    app,
                    &self.db,
                    Some(&repo_id),
                    "commit",
                    &format!("{repo_name} 有新提交"),
                    &msg,
                );
            } else if let Some(prev) = prev_summary {
                if prev.status.current_branch != branch_now {
                    if let Some(b) = branch_now {
                        self.notifier.notify_if_allowed(
                            app,
                            &self.db,
                            Some(&repo_id),
                            "branch_change",
                            &format!("{repo_name} 切换分支"),
                            &format!("当前分支：{b}"),
                        );
                    }
                } else if has_anomaly
                    && prev.status.conflicted_count == 0
                    && !prev.status.is_merging
                    && !prev.status.is_rebasing
                {
                    self.notifier.notify_if_allowed(
                        app,
                        &self.db,
                        Some(&repo_id),
                        "anomaly",
                        &format!("{repo_name} 状态异常"),
                        "检测到冲突、Detached HEAD 或未完成合并/变基",
                    );
                }
            }
        }

        Ok((repo_id, state_changed))
    }

    pub async fn refresh_repository_by_id(
        &self,
        repo_id: &str,
        app: Option<&AppHandle>,
        reason: &str,
    ) -> AppResult<RepoDetail> {
        let summary = self.db.get_repository_summary(repo_id)?;
        let path = PathBuf::from(&summary.root_path);
        if !is_repo_present_on_disk(&summary.root_path, &summary.git_dir, summary.repo_type.as_str())
        {
            let _ = self.db.delete_repository_record(&summary.id);
            let _ = self.db.append_diagnostic_log(
                "info",
                "prune",
                Some(&summary.id),
                &format!("刷新时发现仓库目录或 .git 已不存在，已自动移除记录: {}", summary.root_path),
                None,
            );
            if let Some(handle) = app {
                let _ = handle.emit(
                    EVENT_REPOSITORIES_CHANGED,
                    RepositoriesChangedPayload {
                        repository_ids: vec![summary.id.clone()],
                        reason: "pruned_missing".to_string(),
                    },
                );
                crate::tray::refresh_tray_menu(handle, &self.db);
            }
            return Err(AppError::NotFound(format!(
                "仓库目录或 .git 已不存在，已自动从列表移除: {}",
                summary.root_path
            )));
        }
        let synced_id = self
            .sync_repository_path(&path, Some(summary.repo_type), app, reason, false)
            .await?;
        self.get_repository_detail(&synced_id)
    }

    pub fn prune_missing(&self, app: Option<&AppHandle>) -> AppResult<usize> {
        let removed = self.db.prune_missing_repositories()?;
        if removed.is_empty() {
            return Ok(0);
        }
        let removed_ids: Vec<String> = removed.iter().map(|(id, _, _)| id.clone()).collect();
        let _ = self.db.append_diagnostic_log(
            "info",
            "prune",
            None,
            &format!("自动清理 {} 个已不存在的本地仓库记录", removed.len()),
            None,
        );
        if let Some(handle) = app {
            let _ = handle.emit(
                EVENT_REPOSITORIES_CHANGED,
                RepositoriesChangedPayload {
                    repository_ids: removed_ids,
                    reason: "pruned_missing".to_string(),
                },
            );
            crate::tray::refresh_tray_menu(handle, &self.db);
        }
        Ok(removed.len())
    }

    pub async fn delete_repository(
        &self,
        req: &DeleteRepositoryRequest,
        app: Option<&AppHandle>,
    ) -> AppResult<DeleteRepositoryResult> {
        if !req.confirmed_twice {
            return Err(AppError::InvalidInput(
                "删除操作必须完成双重确认".to_string(),
            ));
        }

        let summary = self.db.get_repository_summary(&req.repo_id)?;
        let path_lock = self.lock_for_path(&summary.root_path).await;
        let _guard = path_lock.lock().await;

        if req.mode != DeleteRepositoryMode::RecordOnly
            && req.confirm_name.trim() != summary.name.trim()
        {
            return Err(AppError::InvalidInput(
                "二次确认输入的仓库目录名不匹配，已取消删除".to_string(),
            ));
        }

        let scan_roots: Vec<String> = self
            .db
            .list_scan_paths()?
            .into_iter()
            .map(|p| p.path)
            .collect();
        let root = PathBuf::from(&summary.root_path);
        let mut deleted_disk_path: Option<String> = None;
        let mut added_exclusion = false;

        match req.mode {
            DeleteRepositoryMode::RecordOnly => {
                if req.add_to_exclusions {
                    self.db.add_scan_exclusion(&summary.root_path)?;
                    added_exclusion = true;
                }
            }
            DeleteRepositoryMode::DeleteGitOnly => {
                if matches!(summary.repo_type, RepoType::Worktree | RepoType::Bare) {
                    return Err(AppError::InvalidInput(
                        "Worktree 或 Bare 仓库不支持仅删除 .git 记录，请改用「仅移除监控记录」或「删除本地文件夹」"
                            .to_string(),
                    ));
                }
                let shared = self
                    .db
                    .list_repositories_sharing_common_dir(&summary.common_git_dir, &summary.id)?;
                if !shared.is_empty() {
                    let names: Vec<String> = shared.into_iter().map(|(_, n, _)| n).collect();
                    return Err(AppError::InvalidInput(format!(
                        "仍有其他 Worktree 共享该 .git 目录（{}），请先清理关联 Worktree",
                        names.join("、")
                    )));
                }
                if root.exists() {
                    validate_safe_deletion_target(&root, &scan_roots)?;
                    let dot_git = root.join(".git");
                    if dot_git.exists() {
                        remove_path_force(&dot_git)?;
                        deleted_disk_path = Some(dot_git.to_string_lossy().to_string());
                    }
                }
            }
            DeleteRepositoryMode::DeleteFolder => {
                if summary.repo_type != RepoType::Worktree {
                    let shared = self.db.list_repositories_sharing_common_dir(
                        &summary.common_git_dir,
                        &summary.id,
                    )?;
                    if !shared.is_empty() {
                        let names: Vec<String> = shared.into_iter().map(|(_, n, _)| n).collect();
                        return Err(AppError::InvalidInput(format!(
                            "仍有其他 Worktree 共享该仓库 .git（{}），请先删除关联 Worktree",
                            names.join("、")
                        )));
                    }
                }
                let all_repos = self.db.list_all_repo_root_paths()?;
                let nested_children: Vec<String> = all_repos
                    .into_iter()
                    .filter(|(other_id, _, other_root)| {
                        other_id != &summary.id && is_path_descendant(Path::new(other_root), &root)
                    })
                    .map(|(_, other_name, _)| other_name)
                    .collect();
                if !nested_children.is_empty() {
                    return Err(AppError::InvalidInput(format!(
                        "当前目录下还包含其他被监控的子仓库（{}），请先处理子仓库再删除该文件夹",
                        nested_children.join("、")
                    )));
                }
                if root.exists() {
                    validate_safe_deletion_target(&root, &scan_roots)?;
                    remove_path_force(&root)?;
                    deleted_disk_path = Some(summary.root_path.clone());
                }
                if summary.repo_type == RepoType::Worktree {
                    let common_dir = Path::new(&summary.common_git_dir);
                    if common_dir.exists() {
                        let _ = run_git_raw(common_dir, &["worktree", "prune"], 10).await;
                    }
                }
            }
        }

        self.db.delete_repository_record(&summary.id)?;

        let message = match req.mode {
            DeleteRepositoryMode::RecordOnly => {
                if added_exclusion {
                    format!("已移除仓库「{}」监控记录并加入扫描排除规则", summary.name)
                } else {
                    format!("已移除仓库「{}」监控记录（本地目录保留）", summary.name)
                }
            }
            DeleteRepositoryMode::DeleteGitOnly => {
                if deleted_disk_path.is_some() {
                    format!(
                        "已删除仓库「{}」的 .git 记录并移出监控列表（业务文件已保留）",
                        summary.name
                    )
                } else {
                    format!("「{}」的 .git 目录已不存在，已清理监控记录", summary.name)
                }
            }
            DeleteRepositoryMode::DeleteFolder => {
                if deleted_disk_path.is_some() {
                    format!("已彻底删除本地文件夹「{}」及 Git 记录", summary.name)
                } else {
                    format!("本地文件夹「{}」已不存在，已清理监控记录", summary.name)
                }
            }
        };

        let _ = self.db.append_diagnostic_log(
            "warn",
            "delete_repo",
            Some(&summary.id),
            &message,
            None,
        );

        if let Some(handle) = app {
            let _ = handle.emit(
                EVENT_REPOSITORIES_CHANGED,
                RepositoriesChangedPayload {
                    repository_ids: vec![summary.id.clone()],
                    reason: "deleted".to_string(),
                },
            );
            crate::tray::refresh_tray_menu(handle, &self.db);
        }

        Ok(DeleteRepositoryResult {
            repository_id: summary.id,
            repository_name: summary.name,
            root_path: summary.root_path,
            mode: req.mode,
            deleted_disk_path,
            added_exclusion,
            message,
        })
    }

    pub fn get_repository_detail(&self, repo_id: &str) -> AppResult<RepoDetail> {
        let summary = self.db.get_repository_summary(repo_id)?;
        let branches = self.db.list_branches_for_repo(repo_id)?;
        let commits = self
            .db
            .list_commits(&TimelineQuery {
                search: None,
                repository_id: Some(repo_id.to_string()),
                branch: None,
                author: None,
                only_local_unpushed: None,
                origin_kind: None,
                exclude_merges: None,
                range_days: None,
                limit: Some(40),
                offset: Some(0),
            })?
            .items;
        let worktrees = self
            .db
            .list_worktrees_for_common_dir(&summary.common_git_dir)?;
        let recent_events = self.db.list_git_events(&EventQuery {
            repository_id: Some(repo_id.to_string()),
            limit: Some(30),
        })?;

        Ok(RepoDetail {
            summary,
            branches,
            recent_commits: commits,
            worktrees,
            recent_events,
        })
    }

    pub async fn scan_all(
        &self,
        override_paths: Option<Vec<String>>,
        app: Option<&AppHandle>,
    ) -> AppResult<ScanResult> {
        let start = Instant::now();
        let roots: Vec<(String, usize)> = if let Some(paths) = override_paths {
            paths.into_iter().map(|p| (p, 6usize)).collect()
        } else {
            self.db
                .list_scan_paths()?
                .into_iter()
                .filter(|p| p.enabled)
                .map(|p| (p.path, p.max_depth.clamp(1, 16) as usize))
                .collect()
        };

        let exclusions: Vec<String> = self
            .db
            .list_scan_exclusions()?
            .into_iter()
            .filter(|e| e.enabled)
            .map(|e| e.pattern)
            .collect();

        if let Some(handle) = app {
            let _ = handle.emit(
                EVENT_SCAN_PROGRESS,
                ScanProgressPayload {
                    phase: "discovering".to_string(),
                    scanned_dirs: 0,
                    found_repos: 0,
                    current_path: String::new(),
                },
            );
        }

        let roots_clone = roots.clone();
        let exclusions_clone = exclusions.clone();
        let app_for_scan = app.cloned();
        let discovery = tokio::task::spawn_blocking(move || {
            discover_repositories_in_paths(&roots_clone, &exclusions_clone, |dirs, repos, p| {
                if let Some(ref handle) = app_for_scan {
                    let _ = handle.emit(
                        EVENT_SCAN_PROGRESS,
                        ScanProgressPayload {
                            phase: "discovering".to_string(),
                            scanned_dirs: dirs,
                            found_repos: repos,
                            current_path: p.to_string_lossy().to_string(),
                        },
                    );
                }
            })
        })
        .await
        .map_err(|e| AppError::Internal(format!("扫描任务异常退出: {e}")))?;

        let total_found = discovery.discovered.len();
        let semaphore = Arc::new(Semaphore::new(4));
        let mut handles = Vec::with_capacity(total_found);
        let active_paths: Vec<String> = discovery
            .discovered
            .iter()
            .map(|d| d.path.to_string_lossy().to_string())
            .collect();

        for item in discovery.discovered {
            let permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;
            let coord = self.clone();
            let app_clone = app.cloned();
            handles.push(tokio::spawn(async move {
                let _p = permit;
                coord
                    .sync_repository_path_inner(
                        &item.path,
                        Some(item.hint_type),
                        app_clone.as_ref(),
                        "scan",
                        false,
                        5,
                        false,
                    )
                    .await
                    .map(|(id, _)| id)
            }));
        }

        let mut synced_ids = Vec::new();
        for (idx, h) in handles.into_iter().enumerate() {
            if let Ok(Ok(id)) = h.await {
                synced_ids.push(id);
            }
            if let Some(handle) = app {
                if idx % 5 == 0 || idx + 1 == total_found {
                    let _ = handle.emit(
                        EVENT_SCAN_PROGRESS,
                        ScanProgressPayload {
                            phase: "inspecting".to_string(),
                            scanned_dirs: discovery.scanned_dirs,
                            found_repos: idx + 1,
                            current_path: String::new(),
                        },
                    );
                }
            }
        }

        let marked_missing = self.db.mark_missing_repositories(&active_paths)?;
        let elapsed_ms = start.elapsed().as_millis() as u64;
        self.last_scan_duration_ms
            .store(elapsed_ms, Ordering::Relaxed);
        let _ = self.db.append_diagnostic_log(
            "info",
            "scan",
            None,
            &format!(
                "完成全量扫描：发现 {} 个仓库（遍历 {} 个目录，跳过受限 {} 个，标记离线 {} 个）",
                total_found, discovery.scanned_dirs, discovery.skipped_inaccessible, marked_missing
            ),
            Some(elapsed_ms as i64),
        );

        if let Some(handle) = app {
            let _ = handle.emit(
                EVENT_SCAN_PROGRESS,
                ScanProgressPayload {
                    phase: "done".to_string(),
                    scanned_dirs: discovery.scanned_dirs,
                    found_repos: total_found,
                    current_path: String::new(),
                },
            );
            let _ = handle.emit(
                EVENT_REPOSITORIES_CHANGED,
                RepositoriesChangedPayload {
                    repository_ids: synced_ids,
                    reason: "scan".to_string(),
                },
            );
            crate::tray::refresh_tray_menu(handle, &self.db);
        }

        Ok(ScanResult {
            scanned_dirs: discovery.scanned_dirs,
            discovered_repos: total_found,
            skipped_inaccessible: discovery.skipped_inaccessible,
            marked_missing,
            duration_ms: elapsed_ms,
        })
    }

    pub async fn manual_fetch_repository(
        &self,
        repo_id: &str,
        app: Option<&AppHandle>,
    ) -> AppResult<FetchResult> {
        let summary = self.db.get_repository_summary(repo_id)?;
        let path = PathBuf::from(&summary.root_path);
        if !path.exists() {
            return Err(AppError::NotFound("仓库目录不存在，无法执行检查".to_string()));
        }

        // Strict non-interactive fetch only on explicit user click
        let out = run_git_raw(&path, &["fetch", "--prune", "--no-tags"], 20).await;
        match out {
            Ok(res) if res.status_code == 0 => {
                let _ = self
                    .sync_repository_path(&path, Some(summary.repo_type), app, "fetch", false)
                    .await;
                let updated = self.db.get_repository_summary(repo_id)?;
                Ok(FetchResult {
                    repository_id: repo_id.to_string(),
                    success: true,
                    message: "已完成远端状态同步".to_string(),
                    last_fetch_at: updated.status.last_fetch_at,
                })
            }
            Ok(res) => Ok(FetchResult {
                repository_id: repo_id.to_string(),
                success: false,
                message: if res.stderr.is_empty() {
                    "远端同步失败（可能需要配置凭证或网络不可达）".to_string()
                } else {
                    res.stderr
                },
                last_fetch_at: summary.status.last_fetch_at,
            }),
            Err(err) => Ok(FetchResult {
                repository_id: repo_id.to_string(),
                success: false,
                message: err.to_string(),
                last_fetch_at: summary.status.last_fetch_at,
            }),
        }
    }

    pub async fn ensure_commit_files_loaded(&self, commit_id: &str) -> AppResult<()> {
        let detail = self.db.get_commit_detail(commit_id)?;
        if !detail.files.is_empty() || (detail.commit.files_changed == 0 && !detail.commit.is_merge) {
            return Ok(());
        }
        let repo = self.db.get_repository_summary(&detail.commit.repository_id)?;
        let path = PathBuf::from(&repo.root_path);
        let out = run_git_raw(
            &path,
            &[
                "show",
                "-m",
                "--first-parent",
                "--format=",
                "--numstat",
                &detail.commit.commit_hash,
            ],
            10,
        )
        .await?;
        if out.status_code == 0 {
            let files = parse_numstat(&out.stdout_lossy());
            self.db.update_commit_files_stats(commit_id, &files)?;
        }
        Ok(())
    }

    pub async fn get_commit_file_diff(
        &self,
        repo_id: &str,
        commit_hash: &str,
        file_path: Option<&str>,
    ) -> AppResult<DiffPayload> {
        let repo = self.db.get_repository_summary(repo_id)?;
        let root = PathBuf::from(&repo.root_path);
        // Validate hash characters to guarantee safe argument usage
        if !commit_hash
            .chars()
            .all(|c| c.is_ascii_hexdigit())
            || commit_hash.len() < 4
        {
            return Err(AppError::InvalidInput("无效的 Commit Hash".to_string()));
        }

        let mut args = vec![
            "show",
            "-m",
            "--first-parent",
            "--format=",
            "--patch",
            "--unified=3",
            commit_hash,
        ];
        if let Some(fp) = file_path.filter(|s| !s.is_empty()) {
            args.push("--");
            args.push(fp);
        }

        let out = run_git_raw(&root, &args, 10).await?;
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

        Ok(DiffPayload {
            commit_hash: commit_hash.to_string(),
            file_path: file_path.map(|s| s.to_string()),
            diff_text: String::from_utf8_lossy(slice).to_string(),
            truncated,
        })
    }

    pub async fn poll_if_due(&self, app: Option<&AppHandle>, min_interval_secs: u64) -> bool {
        let now = now_epoch_ms();
        let last = self.last_poll_epoch_ms.load(Ordering::Relaxed);
        if last > 0 && now.saturating_sub(last) < min_interval_secs.saturating_mul(1000) {
            return false;
        }
        if self.poll_in_progress.load(Ordering::SeqCst) {
            return false;
        }
        match self.poll_all_repositories_limited(app).await {
            Ok(ran) => ran,
            Err(_) => false,
        }
    }

    pub async fn poll_all_repositories_limited(&self, app: Option<&AppHandle>) -> AppResult<bool> {
        if self
            .poll_in_progress
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Ok(false);
        }
        let _poll_guard = PollGuard {
            flag: self.poll_in_progress.clone(),
        };
        self.last_poll_epoch_ms
            .store(now_epoch_ms(), Ordering::Relaxed);

        let repos = self.db.get_poll_candidates()?;
        let semaphore = Arc::new(Semaphore::new(2));
        let mut seen_paths = HashSet::new();
        let mut handles = Vec::new();

        for (_id, root_path, git_dir, common_git_dir, repo_type, last_scanned_at, is_dirty_or_anomaly) in repos
        {
            if !is_repo_present_on_disk(&root_path, &git_dir, &repo_type) {
                continue;
            }
            if !seen_paths.insert(root_path.clone()) {
                continue;
            }
            let p = PathBuf::from(&root_path);
            if !is_dirty_or_anomaly
                && !has_git_metadata_changed_since(
                    Path::new(&git_dir),
                    Path::new(&common_git_dir),
                    &last_scanned_at,
                )
            {
                continue;
            }
            let permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;
            let coord = self.clone();
            let app_clone = app.cloned();
            handles.push(tokio::spawn(async move {
                let _p = permit;
                let res = coord
                    .sync_repository_path_inner(
                        &p,
                        None,
                        app_clone.as_ref(),
                        "poll",
                        true,
                        2,
                        false,
                    )
                    .await;
                tokio::time::sleep(Duration::from_millis(20)).await;
                res
            }));
        }

        let mut updated_ids = Vec::new();
        for h in handles {
            if let Ok(Ok((id, changed))) = h.await {
                if changed {
                    updated_ids.push(id);
                }
            }
        }
        let marked_missing = self
            .db
            .mark_missing_repositories(&seen_paths.into_iter().collect::<Vec<_>>())?;

        if let Some(handle) = app {
            if !updated_ids.is_empty() || marked_missing > 0 {
                let _ = handle.emit(
                    EVENT_REPOSITORIES_CHANGED,
                    RepositoriesChangedPayload {
                        repository_ids: updated_ids,
                        reason: "poll".to_string(),
                    },
                );
                crate::tray::refresh_tray_menu(handle, &self.db);
            }
        }
        Ok(true)
    }

    pub async fn refresh_all_repositories(
        &self,
        repository_ids: Option<Vec<String>>,
        app: Option<&AppHandle>,
    ) -> AppResult<RefreshAllResult> {
        if self
            .refresh_all_in_progress
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(AppError::InvalidInput(
                "正在刷新仓库状态，请稍候".to_string(),
            ));
        }
        let _refresh_guard = PollGuard {
            flag: self.refresh_all_in_progress.clone(),
        };

        let start = Instant::now();
        let all_repos = self.db.list_repositories(&RepoListQuery::default())?;
        let targets: Vec<RepoSummary> = match repository_ids {
            Some(ids) if !ids.is_empty() => {
                let id_set: HashSet<String> = ids.into_iter().collect();
                all_repos
                    .into_iter()
                    .filter(|r| id_set.contains(&r.id))
                    .collect()
            }
            _ => all_repos,
        };

        let total_repos = targets.len();
        if total_repos == 0 {
            return Ok(RefreshAllResult {
                total_repos: 0,
                refreshed_repos: 0,
                changed_repos: 0,
                removed_missing: 0,
                failed_repos: 0,
                duration_ms: start.elapsed().as_millis() as u64,
            });
        }

        enum RefreshItemOutcome {
            Unchanged,
            Changed(String),
            Removed(String),
            Failed,
        }

        let semaphore = Arc::new(Semaphore::new(6));
        let mut handles = Vec::with_capacity(total_repos);

        for summary in targets {
            let permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;
            let coord = self.clone();
            let app_clone = app.cloned();
            handles.push(tokio::spawn(async move {
                let _p = permit;
                if !is_repo_present_on_disk(
                    &summary.root_path,
                    &summary.git_dir,
                    summary.repo_type.as_str(),
                ) {
                    let path_lock = coord.lock_for_path(&summary.root_path).await;
                    let _guard = path_lock.lock().await;
                    if !is_repo_present_on_disk(
                        &summary.root_path,
                        &summary.git_dir,
                        summary.repo_type.as_str(),
                    ) {
                        let _ = coord.db.delete_repository_record(&summary.id);
                        let _ = coord.db.append_diagnostic_log(
                            "info",
                            "prune",
                            Some(&summary.id),
                            &format!(
                                "手动刷新时检测到目录或 .git 已删除，自动移除仓库记录: {}",
                                summary.root_path
                            ),
                            None,
                        );
                        return RefreshItemOutcome::Removed(summary.id);
                    }
                }

                let path = PathBuf::from(&summary.root_path);
                let mut fast_status_diff = false;

                if summary.repo_type != RepoType::Bare && summary.is_accessible {
                    if let Ok(out) = run_git_raw(
                        &path,
                        &[
                            "--no-optional-locks",
                            "status",
                            "--porcelain=v2",
                            "--branch",
                            "-z",
                        ],
                        10,
                    )
                    .await
                    {
                        if out.status_code == 0 {
                            let parsed = parse_status_porcelain_v2(&out.stdout);
                            let git_dir_path = Path::new(&summary.git_dir);
                            let common_git_dir_path = Path::new(&summary.common_git_dir);
                            let is_merging = git_dir_path.join("MERGE_HEAD").exists();
                            let is_rebasing = git_dir_path.join("REBASE_HEAD").exists()
                                || git_dir_path.join("rebase-merge").exists()
                                || git_dir_path.join("rebase-apply").exists();
                            let is_cherry_picking =
                                git_dir_path.join("CHERRY_PICK_HEAD").exists();
                            let last_fetch_at =
                                file_mtime_rfc3339(&common_git_dir_path.join("FETCH_HEAD"));

                            let status_unchanged = is_fast_status_unchanged(
                                &summary,
                                &parsed,
                                is_merging,
                                is_rebasing,
                                is_cherry_picking,
                                &last_fetch_at,
                                &path,
                            );
                            fast_status_diff = !status_unchanged;

                            if status_unchanged
                                && !has_git_metadata_changed_deep(
                                    git_dir_path,
                                    common_git_dir_path,
                                    &summary.last_scanned_at,
                                )
                            {
                                return RefreshItemOutcome::Unchanged;
                            }
                        }
                    }
                }

                match coord
                    .sync_repository_path_inner(
                        &path,
                        Some(summary.repo_type.clone()),
                        app_clone.as_ref(),
                        "manual_refresh",
                        false,
                        2,
                        false,
                    )
                    .await
                {
                    Ok((id, state_changed)) => {
                        if !is_repo_present_on_disk(
                            &summary.root_path,
                            &summary.git_dir,
                            summary.repo_type.as_str(),
                        ) {
                            RefreshItemOutcome::Removed(id)
                        } else if state_changed || fast_status_diff {
                            RefreshItemOutcome::Changed(id)
                        } else {
                            RefreshItemOutcome::Unchanged
                        }
                    }
                    Err(_) => RefreshItemOutcome::Failed,
                }
            }));
        }

        let mut refreshed_repos = 0usize;
        let mut changed_ids = Vec::new();
        let mut removed_ids = Vec::new();
        let mut failed_repos = 0usize;

        for h in handles {
            match h.await {
                Ok(RefreshItemOutcome::Unchanged) => {
                    refreshed_repos += 1;
                }
                Ok(RefreshItemOutcome::Changed(id)) => {
                    refreshed_repos += 1;
                    changed_ids.push(id);
                }
                Ok(RefreshItemOutcome::Removed(id)) => {
                    removed_ids.push(id);
                }
                Ok(RefreshItemOutcome::Failed) | Err(_) => {
                    failed_repos += 1;
                }
            }
        }

        let changed_repos = changed_ids.len();
        let removed_missing = removed_ids.len();
        let elapsed_ms = start.elapsed().as_millis() as u64;

        self.last_poll_epoch_ms
            .store(now_epoch_ms(), Ordering::Relaxed);

        let _ = self.db.append_diagnostic_log(
            "info",
            "refresh",
            None,
            &format!(
                "手动全量刷新完成：共 {} 个仓库，状态更新 {} 个，移除失效 {} 个，失败 {} 个",
                total_repos, changed_repos, removed_missing, failed_repos
            ),
            Some(elapsed_ms as i64),
        );

        if let Some(handle) = app {
            if !changed_ids.is_empty() || !removed_ids.is_empty() {
                let mut affected_ids = changed_ids;
                affected_ids.extend(removed_ids);
                let _ = handle.emit(
                    EVENT_REPOSITORIES_CHANGED,
                    RepositoriesChangedPayload {
                        repository_ids: affected_ids,
                        reason: "manual_refresh".to_string(),
                    },
                );
                crate::tray::refresh_tray_menu(handle, &self.db);
            }
        }

        Ok(RefreshAllResult {
            total_repos,
            refreshed_repos,
            changed_repos,
            removed_missing,
            failed_repos,
            duration_ms: elapsed_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RepoListQuery;
    use std::process::Command;
    use tempfile::TempDir;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .current_dir(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "tester@example.com")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "tester@example.com")
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }

    #[tokio::test]
    async fn end_to_end_scan_inspect_dirty_and_diff() {
        let tmp = TempDir::new().unwrap();
        let repo_dir = tmp.path().join("pulse-sample");
        std::fs::create_dir_all(&repo_dir).unwrap();
        git(&repo_dir, &["init", "-b", "main"]);
        std::fs::write(repo_dir.join("hello.txt"), "line1\n").unwrap();
        git(&repo_dir, &["add", "hello.txt"]);
        git(&repo_dir, &["commit", "-m", "feat: first commit"]);
        // Add an unstaged dirty change
        std::fs::write(repo_dir.join("hello.txt"), "line1\nline2\n").unwrap();

        let db = Database::open_in_memory().unwrap();
        let notifier = Arc::new(NotificationService::new());
        let coord = RepositoryCoordinator::new(db.clone(), notifier);

        let scan_res = coord
            .scan_all(Some(vec![tmp.path().to_string_lossy().to_string()]), None)
            .await
            .unwrap();
        assert_eq!(scan_res.discovered_repos, 1);

        let dash = db.get_dashboard_summary().unwrap();
        assert_eq!(dash.total_repositories, 1);
        assert_eq!(dash.dirty_repositories, 1);
        let repo = &dash.recent_repositories[0];
        assert_eq!(repo.status.current_branch.as_deref(), Some("main"));
        assert_eq!(repo.status.unstaged_count, 1);

        let detail = coord.get_repository_detail(&repo.id).unwrap();
        assert!(!detail.branches.is_empty());

        let timeline = db
            .list_commits(&TimelineQuery {
                search: None,
                repository_id: Some(repo.id.clone()),
                branch: None,
                author: None,
                only_local_unpushed: None,
                origin_kind: None,
                exclude_merges: None,
                range_days: None,
                limit: Some(10),
                offset: Some(0),
            })
            .unwrap();
        assert_eq!(timeline.total, 1);
        assert_eq!(timeline.items[0].origin_kind, "local_unpushed");

        let only_groups = db.list_worktree_groups(None, true).unwrap();
        assert!(only_groups.is_empty());
        let all_groups = db.list_worktree_groups(None, false).unwrap();
        assert_eq!(all_groups.len(), 1);

        let diff = coord
            .get_commit_file_diff(&repo.id, &timeline.items[0].commit_hash, Some("hello.txt"))
            .await
            .unwrap();
        assert!(diff.diff_text.contains("+line1"));

        // Verify metadata mtime guard detects idle vs newly touched files
        let future_ts = (chrono::Utc::now() + chrono::Duration::seconds(10)).to_rfc3339();
        let git_dir = PathBuf::from(&repo.git_dir);
        assert!(!has_git_metadata_changed_since(&git_dir, &git_dir, &future_ts));
        let past_ts = (chrono::Utc::now() - chrono::Duration::seconds(60)).to_rfc3339();
        assert!(has_git_metadata_changed_since(&git_dir, &git_dir, &past_ts));
    }

    #[tokio::test]
    async fn merge_commit_first_parent_numstat_and_diff_non_empty() {
        let tmp = TempDir::new().unwrap();
        let repo_dir = tmp.path().join("merge-sample");
        std::fs::create_dir_all(&repo_dir).unwrap();
        git(&repo_dir, &["init", "-b", "master_sq"]);
        std::fs::write(repo_dir.join("base.txt"), "base\n").unwrap();
        git(&repo_dir, &["add", "base.txt"]);
        git(&repo_dir, &["commit", "-m", "chore: init"]);

        git(&repo_dir, &["checkout", "-b", "develop_sq"]);
        std::fs::write(repo_dir.join("feature.txt"), "feat line 1\nfeat line 2\n").unwrap();
        git(&repo_dir, &["add", "feature.txt"]);
        git(&repo_dir, &["commit", "-m", "feat: add feature file"]);

        git(&repo_dir, &["checkout", "master_sq"]);
        git(
            &repo_dir,
            &[
                "merge",
                "--no-ff",
                "develop_sq",
                "-m",
                "Merge branch 'develop_sq' into master_sq",
            ],
        );

        let db = Database::open_in_memory().unwrap();
        let notifier = Arc::new(NotificationService::new());
        let coord = RepositoryCoordinator::new(db.clone(), notifier);

        let repo_id = coord
            .sync_repository_path(&repo_dir, None, None, "test", false)
            .await
            .unwrap();
        let detail = coord.get_repository_detail(&repo_id).unwrap();
        let merge_commit = detail
            .recent_commits
            .iter()
            .find(|c| c.is_merge)
            .expect("should find merge commit");

        assert!(
            merge_commit.files_changed >= 1,
            "merge commit should report >= 1 changed file via -m --first-parent, got {}",
            merge_commit.files_changed
        );
        assert!(merge_commit.insertions >= 2);

        let diff = coord
            .get_commit_file_diff(&repo_id, &merge_commit.commit_hash, None)
            .await
            .unwrap();
        assert!(
            diff.diff_text.contains("feature.txt") && diff.diff_text.contains("+feat line 1"),
            "merge commit diff should include first-parent file diff, got: {}",
            diff.diff_text
        );

        // Verify RepoSummary.branch_badges returns both master_sq (current) and develop_sq for dual-capsule rendering
        let badge_names: Vec<&str> = detail
            .summary
            .branch_badges
            .iter()
            .map(|b| b.short_name.as_str())
            .collect();
        assert!(
            badge_names.contains(&"master_sq") && badge_names.contains(&"develop_sq"),
            "expected both master_sq and develop_sq in branch_badges, got: {:?}",
            badge_names
        );

        // Verify customizable ColorSchemeSettings, themePreset, layoutDensity & commitConventions persist round-trip
        let mut settings = db.get_app_settings().unwrap();
        assert!(!settings.commit_conventions.is_empty());
        assert_eq!(settings.layout_density, "normal");
        settings.theme_preset = "idea-darcula".to_string();
        settings.layout_density = "relaxed".to_string();
        settings.color_scheme.path_color = "#3b82f6".to_string();
        settings.color_scheme.commit_fix_color = "#ef4444".to_string();
        settings.commit_guideline_notes = "team rule v1".to_string();
        db.save_app_settings(&settings).unwrap();
        let reloaded = db.get_app_settings().unwrap();
        assert_eq!(reloaded.theme_preset, "idea-darcula");
        assert_eq!(reloaded.layout_density, "relaxed");
        assert_eq!(reloaded.color_scheme.path_color, "#3b82f6");
        assert_eq!(reloaded.color_scheme.commit_fix_color, "#ef4444");
        assert_eq!(reloaded.commit_guideline_notes, "team rule v1");
    }

    #[tokio::test]
    async fn prune_removes_deleted_folder_and_removed_dot_git() {
        let tmp = TempDir::new().unwrap();
        let repo_deleted = tmp.path().join("deleted-repo");
        let repo_no_git = tmp.path().join("no-git-repo");
        let repo_alive = tmp.path().join("alive-repo");

        for dir in [&repo_deleted, &repo_no_git, &repo_alive] {
            std::fs::create_dir_all(dir).unwrap();
            git(dir, &["init", "-b", "main"]);
            std::fs::write(dir.join("README.md"), "# hi\n").unwrap();
            git(dir, &["add", "."]);
            git(dir, &["commit", "-m", "chore: init"]);
        }

        let db = Database::open_in_memory().unwrap();
        let coord = RepositoryCoordinator::new(db.clone(), Arc::new(NotificationService::new()));
        coord
            .scan_all(Some(vec![tmp.path().to_string_lossy().to_string()]), None)
            .await
            .unwrap();
        assert_eq!(db.list_repositories(&RepoListQuery::default()).unwrap().len(), 3);

        // Simulate external folder deletion and `.git` deletion
        remove_path_force(&repo_deleted).unwrap();
        remove_path_force(&repo_no_git.join(".git")).unwrap();

        let pruned = coord.prune_missing(None).unwrap();
        assert_eq!(pruned, 2);

        let remaining = db.list_repositories(&RepoListQuery::default()).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].name, "alive-repo");
    }

    #[tokio::test]
    async fn delete_repository_enforces_double_confirm_and_three_modes() {
        let tmp = TempDir::new().unwrap();
        let r_record = tmp.path().join("repo-record");
        let r_git = tmp.path().join("repo-git-only");
        let r_folder = tmp.path().join("repo-folder");

        for dir in [&r_record, &r_git, &r_folder] {
            std::fs::create_dir_all(dir).unwrap();
            git(dir, &["init", "-b", "main"]);
            std::fs::write(dir.join("app.txt"), "hello\n").unwrap();
            git(dir, &["add", "."]);
            git(dir, &["commit", "-m", "feat: init"]);
        }

        let db = Database::open_in_memory().unwrap();
        let root_str = tmp.path().to_string_lossy().to_string();
        db.add_scan_path(&root_str, 4).unwrap();
        let coord = RepositoryCoordinator::new(db.clone(), Arc::new(NotificationService::new()));
        coord.scan_all(None, None).await.unwrap();

        let list = db.list_repositories(&RepoListQuery::default()).unwrap();
        assert_eq!(list.len(), 3);
        let id_record = list.iter().find(|r| r.name == "repo-record").unwrap().id.clone();
        let id_git = list.iter().find(|r| r.name == "repo-git-only").unwrap().id.clone();
        let id_folder = list.iter().find(|r| r.name == "repo-folder").unwrap().id.clone();

        // 1. Must enforce double confirmation and name match
        let err_twice = coord
            .delete_repository(
                &DeleteRepositoryRequest {
                    repo_id: id_git.clone(),
                    mode: DeleteRepositoryMode::DeleteGitOnly,
                    confirm_name: "repo-git-only".to_string(),
                    confirmed_twice: false,
                    add_to_exclusions: false,
                },
                None,
            )
            .await
            .unwrap_err();
        assert!(err_twice.to_string().contains("双重确认"));

        let err_name = coord
            .delete_repository(
                &DeleteRepositoryRequest {
                    repo_id: id_git.clone(),
                    mode: DeleteRepositoryMode::DeleteGitOnly,
                    confirm_name: "wrong-name".to_string(),
                    confirmed_twice: true,
                    add_to_exclusions: false,
                },
                None,
            )
            .await
            .unwrap_err();
        assert!(err_name.to_string().contains("不匹配"));

        // 2. RecordOnly + add_to_exclusions
        let res_record = coord
            .delete_repository(
                &DeleteRepositoryRequest {
                    repo_id: id_record,
                    mode: DeleteRepositoryMode::RecordOnly,
                    confirm_name: String::new(),
                    confirmed_twice: true,
                    add_to_exclusions: true,
                },
                None,
            )
            .await
            .unwrap();
        assert!(res_record.added_exclusion);
        assert!(r_record.exists() && r_record.join(".git").exists());

        // 3. DeleteGitOnly keeps business files, removes `.git`
        let res_git = coord
            .delete_repository(
                &DeleteRepositoryRequest {
                    repo_id: id_git,
                    mode: DeleteRepositoryMode::DeleteGitOnly,
                    confirm_name: "repo-git-only".to_string(),
                    confirmed_twice: true,
                    add_to_exclusions: false,
                },
                None,
            )
            .await
            .unwrap();
        assert!(res_git.deleted_disk_path.is_some());
        assert!(r_git.exists());
        assert!(r_git.join("app.txt").exists());
        assert!(!r_git.join(".git").exists());

        // 4. DeleteFolder removes folder completely
        let res_folder = coord
            .delete_repository(
                &DeleteRepositoryRequest {
                    repo_id: id_folder,
                    mode: DeleteRepositoryMode::DeleteFolder,
                    confirm_name: "repo-folder".to_string(),
                    confirmed_twice: true,
                    add_to_exclusions: false,
                },
                None,
            )
            .await
            .unwrap();
        assert!(res_folder.deleted_disk_path.is_some());
        assert!(!r_folder.exists());

        // Rescan should NOT rediscover excluded `repo-record`
        let scan_after = coord.scan_all(None, None).await.unwrap();
        assert_eq!(scan_after.discovered_repos, 0);
        assert!(db.list_repositories(&RepoListQuery::default()).unwrap().is_empty());
    }

    #[tokio::test]
    async fn manual_refresh_all_detects_dirty_branch_commit_and_missing() {
        let tmp = TempDir::new().unwrap();
        let repo_a = tmp.path().join("repo-a");
        let repo_b = tmp.path().join("repo-b");
        for dir in [&repo_a, &repo_b] {
            std::fs::create_dir_all(dir).unwrap();
            git(dir, &["init", "-b", "main"]);
            std::fs::write(dir.join("file.txt"), "v1\n").unwrap();
            git(dir, &["add", "file.txt"]);
            git(dir, &["commit", "-m", "init"]);
        }

        let db = Database::open_in_memory().unwrap();
        let notifier = Arc::new(NotificationService::new());
        let coord = RepositoryCoordinator::new(db.clone(), notifier);
        let id_a = coord
            .sync_repository_path(&repo_a, None, None, "test", false)
            .await
            .unwrap();
        let id_b = coord
            .sync_repository_path(&repo_b, None, None, "test", false)
            .await
            .unwrap();

        // 1. Clean state -> no changes reported
        let res_clean = coord.refresh_all_repositories(None, None).await.unwrap();
        assert_eq!(res_clean.total_repos, 2);
        assert_eq!(res_clean.refreshed_repos, 2);
        assert_eq!(res_clean.changed_repos, 0);
        assert_eq!(res_clean.removed_missing, 0);
        assert_eq!(res_clean.failed_repos, 0);

        // 2. Dirty workspace + untracked file in repo_a (does not touch .git/index)
        std::fs::write(repo_a.join("file.txt"), "v1\nv2\n").unwrap();
        std::fs::write(repo_a.join("untracked.txt"), "hello\n").unwrap();

        let res_dirty = coord.refresh_all_repositories(None, None).await.unwrap();
        assert_eq!(res_dirty.total_repos, 2);
        assert_eq!(res_dirty.changed_repos, 1);
        let sum_a = db.get_repository_summary(&id_a).unwrap();
        assert_eq!(sum_a.status.unstaged_count, 1);
        assert_eq!(sum_a.status.untracked_count, 1);

        // 3. Commit in repo_a & switch branch in repo_b
        git(&repo_a, &["add", "."]);
        git(&repo_a, &["commit", "-m", "feat: update"]);
        git(&repo_b, &["checkout", "-b", "feat/refresh"]);

        let res_commit_branch = coord.refresh_all_repositories(None, None).await.unwrap();
        assert_eq!(res_commit_branch.changed_repos, 2);
        let sum_a2 = db.get_repository_summary(&id_a).unwrap();
        assert_eq!(sum_a2.status.unstaged_count, 0);
        assert_eq!(sum_a2.status.untracked_count, 0);
        assert_eq!(sum_a2.status.latest_commit_message.as_deref(), Some("feat: update"));
        let sum_b2 = db.get_repository_summary(&id_b).unwrap();
        assert_eq!(sum_b2.status.current_branch.as_deref(), Some("feat/refresh"));

        // 4. Delete repo_b from disk -> detected as missing and removed
        std::fs::remove_dir_all(&repo_b).unwrap();
        let res_missing = coord.refresh_all_repositories(None, None).await.unwrap();
        assert_eq!(res_missing.removed_missing, 1);
        assert!(db.get_repository_summary(&id_b).is_err());
        assert_eq!(db.list_repositories(&RepoListQuery::default()).unwrap().len(), 1);
    }
}
