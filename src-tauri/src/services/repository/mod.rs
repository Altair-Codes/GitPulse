use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::events::{
    RepositoriesChangedPayload, ScanProgressPayload, TimelineUpdatedPayload,
    EVENT_REPOSITORIES_CHANGED, EVENT_SCAN_PROGRESS, EVENT_TIMELINE_UPDATED,
};
use crate::models::{
    DiffPayload, EventQuery, FetchResult, RepoDetail, RepoType, ScanResult, TimelineQuery,
};
use crate::services::git::inspector::inspect_repository_with_options;
use crate::services::git::parser::parse_numstat;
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

impl RepositoryCoordinator {
    pub fn new(db: Database, notifier: Arc<NotificationService>) -> Self {
        Self {
            db,
            notifier,
            repo_locks: Arc::new(Mutex::new(std::collections::HashMap::new())),
            last_scan_duration_ms: Arc::new(AtomicU64::new(0)),
            poll_in_progress: Arc::new(AtomicBool::new(false)),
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
        let dirty_now = snapshot.status.staged_count
            + snapshot.status.unstaged_count
            + snapshot.status.untracked_count
            + snapshot.status.conflicted_count;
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
                let prev_dirty = prev.status.staged_count
                    + prev.status.unstaged_count
                    + prev.status.untracked_count
                    + prev.status.conflicted_count;
                new_commits > 0
                    || prev.status.current_branch != branch_now
                    || prev.status.head_oid != head_now
                    || prev_dirty != dirty_now
                    || prev.status.ahead_count != snapshot.status.ahead_count
                    || prev.status.behind_count != snapshot.status.behind_count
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
        if !path.exists() {
            let _ = self.db.mark_missing_repositories(&[]);
            return Err(AppError::NotFound(format!(
                "仓库目录已不存在: {}",
                summary.root_path
            )));
        }
        let synced_id = self
            .sync_repository_path(&path, Some(summary.repo_type), app, reason, false)
            .await?;
        self.get_repository_detail(&synced_id)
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

        for (_id, root_path, git_dir, common_git_dir, last_scanned_at, is_dirty_or_anomaly) in repos
        {
            if !seen_paths.insert(root_path.clone()) {
                continue;
            }
            let p = PathBuf::from(&root_path);
            if !p.exists() {
                continue;
            }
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
}

#[cfg(test)]
mod tests {
    use super::*;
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

        // Verify customizable ColorSchemeSettings, themePreset & commitConventions persist round-trip
        let mut settings = db.get_app_settings().unwrap();
        assert!(!settings.commit_conventions.is_empty());
        settings.theme_preset = "idea-darcula".to_string();
        settings.color_scheme.path_color = "#3b82f6".to_string();
        settings.color_scheme.commit_fix_color = "#ef4444".to_string();
        settings.commit_guideline_notes = "team rule v1".to_string();
        db.save_app_settings(&settings).unwrap();
        let reloaded = db.get_app_settings().unwrap();
        assert_eq!(reloaded.theme_preset, "idea-darcula");
        assert_eq!(reloaded.color_scheme.path_color, "#3b82f6");
        assert_eq!(reloaded.color_scheme.commit_fix_color, "#ef4444");
        assert_eq!(reloaded.commit_guideline_notes, "team rule v1");
    }
}
