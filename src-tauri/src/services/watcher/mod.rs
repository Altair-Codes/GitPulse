use crate::events::EVENT_WATCHER_STATE;
use crate::models::WatcherStatus;
use crate::services::repository::RepositoryCoordinator;
use chrono::Utc;
use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, RwLock};
use tokio::task::JoinHandle;

#[derive(Clone)]
struct WatchedTarget {
    repo_id: String,
    root_path: PathBuf,
    git_dir: PathBuf,
    common_git_dir: PathBuf,
}

#[derive(Clone)]
pub struct WatcherEngine {
    coordinator: RepositoryCoordinator,
    paused_flag: Arc<AtomicBool>,
    state: Arc<RwLock<WatcherInternal>>,
}

struct WatcherInternal {
    paused: bool,
    active_repo_id: Option<String>,
    watched_git_dirs: usize,
    watched_workspace_dirs: usize,
    last_sync_at: Option<String>,
    poll_interval_secs: u64,
    watcher: Option<RecommendedWatcher>,
    tx_stop: Option<mpsc::Sender<()>>,
    debounce_tasks: Arc<Mutex<HashMap<String, JoinHandle<()>>>>,
}

impl WatcherEngine {
    pub fn new(coordinator: RepositoryCoordinator) -> Self {
        let poll_secs = coordinator
            .db
            .get_app_settings()
            .map(|s| s.poll_interval_secs)
            .unwrap_or(60);
        Self {
            coordinator,
            paused_flag: Arc::new(AtomicBool::new(false)),
            state: Arc::new(RwLock::new(WatcherInternal {
                paused: false,
                active_repo_id: None,
                watched_git_dirs: 0,
                watched_workspace_dirs: 0,
                last_sync_at: None,
                poll_interval_secs: poll_secs,
                watcher: None,
                tx_stop: None,
                debounce_tasks: Arc::new(Mutex::new(HashMap::new())),
            })),
        }
    }

    pub fn is_paused_sync(&self) -> bool {
        self.paused_flag.load(Ordering::Relaxed)
    }

    pub async fn status(&self) -> WatcherStatus {
        let guard = self.state.read().await;
        WatcherStatus {
            paused: guard.paused,
            total_watched_git: guard.watched_git_dirs,
            active_workspace_watches: guard.watched_workspace_dirs,
            last_sync_at: guard.last_sync_at.clone(),
            poll_interval_secs: guard.poll_interval_secs,
        }
    }

    pub async fn mark_synced(&self, app: Option<&AppHandle>) {
        {
            let mut guard = self.state.write().await;
            guard.last_sync_at = Some(Utc::now().to_rfc3339());
        }
        if let Some(handle) = app {
            let _ = handle.emit(EVENT_WATCHER_STATE, self.status().await);
        }
    }

    pub async fn set_paused(&self, paused: bool, app: Option<&AppHandle>) -> WatcherStatus {
        self.paused_flag.store(paused, Ordering::Relaxed);
        {
            let mut guard = self.state.write().await;
            guard.paused = paused;
        }
        if paused {
            self.stop_watcher().await;
        } else {
            let _ = self.rebuild_watches(app).await;
        }
        let st = self.status().await;
        if let Some(handle) = app {
            let _ = handle.emit(EVENT_WATCHER_STATE, st.clone());
            crate::tray::refresh_tray_menu(handle, &self.coordinator.db);
        }
        st
    }

    pub async fn set_active_repository(
        &self,
        repo_id: Option<String>,
        app: Option<&AppHandle>,
    ) -> WatcherStatus {
        {
            let mut guard = self.state.write().await;
            if guard.active_repo_id == repo_id {
                return WatcherStatus {
                    paused: guard.paused,
                    total_watched_git: guard.watched_git_dirs,
                    active_workspace_watches: guard.watched_workspace_dirs,
                    last_sync_at: guard.last_sync_at.clone(),
                    poll_interval_secs: guard.poll_interval_secs,
                };
            }
            guard.active_repo_id = repo_id;
        }
        let _ = self.rebuild_watches(app).await;
        self.status().await
    }

    pub async fn release_watches_temporarily(&self) {
        self.stop_watcher().await;
    }

    async fn stop_watcher(&self) {
        let mut guard = self.state.write().await;
        guard.watcher = None;
        guard.watched_git_dirs = 0;
        guard.watched_workspace_dirs = 0;
        if let Some(tx) = guard.tx_stop.take() {
            let _ = tx.try_send(());
        }
        if let Ok(mut tasks) = guard.debounce_tasks.lock() {
            for (_, handle) in tasks.drain() {
                handle.abort();
            }
        };
    }

    pub async fn rebuild_watches(&self, app: Option<&AppHandle>) -> crate::error::AppResult<()> {
        let settings = self.coordinator.db.get_app_settings()?;
        let exclusions: HashSet<String> = self
            .coordinator
            .db
            .list_scan_exclusions()?
            .into_iter()
            .filter(|e| e.enabled)
            .map(|e| e.pattern.to_lowercase())
            .collect();

        let (paused, active_repo_id) = {
            let mut guard = self.state.write().await;
            guard.poll_interval_secs = settings.poll_interval_secs;
            (guard.paused, guard.active_repo_id.clone())
        };

        self.stop_watcher().await;
        if paused {
            return Ok(());
        }

        let repos = self.coordinator.db.get_all_repo_paths()?;
        if repos.is_empty() {
            if let Some(handle) = app {
                let _ = handle.emit(EVENT_WATCHER_STATE, self.status().await);
            }
            return Ok(());
        }

        // Determine Tier 2 active workspace repositories: active detail + pinned/favorite + recent top N
        let mut tier2_ids: HashSet<String> = HashSet::new();
        if let Some(ref aid) = active_repo_id {
            tier2_ids.insert(aid.clone());
        }
        let max_tier2 = settings.active_workspace_limit.clamp(5, 15);
        for (id, _, _, _, is_pinned, is_fav) in &repos {
            if *is_pinned || *is_fav || tier2_ids.len() < max_tier2 {
                tier2_ids.insert(id.clone());
            }
        }
        let tier2_vec: Vec<String> = tier2_ids.iter().cloned().collect();
        let _ = self.coordinator.db.update_watch_tiers(&tier2_vec);

        let targets: Vec<WatchedTarget> = repos
            .into_iter()
            .map(|(id, root, git_dir, common_git_dir, _, _)| WatchedTarget {
                repo_id: id,
                root_path: PathBuf::from(root),
                git_dir: PathBuf::from(git_dir),
                common_git_dir: PathBuf::from(common_git_dir),
            })
            .collect();

        let (tx_ev, mut rx_ev) = mpsc::channel::<PathBuf>(1024);
        let (tx_stop, mut rx_stop) = mpsc::channel::<()>(1);

        let exclusions_arc = Arc::new(exclusions);
        let mut watcher = RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                if let Ok(event) = res {
                    for path in event.paths {
                        let _ = tx_ev.try_send(path);
                    }
                }
            },
            Config::default(),
        )
        .map_err(|e| crate::error::AppError::Internal(format!("初始化文件监听失败: {e}")))?;

        let mut git_watch_count = 0usize;
        let mut ws_watch_count = 0usize;
        let mut watched_dirs_dedupe = HashSet::new();

        for t in &targets {
            // Tier 1: watch git_dir & common_git_dir
            if t.git_dir.exists() && watched_dirs_dedupe.insert(t.git_dir.clone()) {
                if watcher
                    .watch(&t.git_dir, RecursiveMode::Recursive)
                    .is_ok()
                {
                    git_watch_count += 1;
                }
            }
            if t.common_git_dir != t.git_dir
                && t.common_git_dir.exists()
                && watched_dirs_dedupe.insert(t.common_git_dir.clone())
            {
                if watcher
                    .watch(&t.common_git_dir, RecursiveMode::Recursive)
                    .is_ok()
                {
                    git_watch_count += 1;
                }
            }

            // Tier 2: active workspace root watch (non-dotgit filtered on callback)
            if tier2_ids.contains(&t.repo_id)
                && t.root_path.exists()
                && watched_dirs_dedupe.insert(t.root_path.clone())
            {
                if watcher
                    .watch(&t.root_path, RecursiveMode::Recursive)
                    .is_ok()
                {
                    ws_watch_count += 1;
                }
            }
        }

        let debounce_ms = settings.debounce_ms.clamp(500, 1500);
        let debounce_tasks = {
            let mut guard = self.state.write().await;
            guard.watcher = Some(watcher);
            guard.watched_git_dirs = git_watch_count;
            guard.watched_workspace_dirs = ws_watch_count;
            guard.tx_stop = Some(tx_stop);
            guard.last_sync_at = Some(Utc::now().to_rfc3339());
            guard.debounce_tasks.clone()
        };

        let coordinator = self.coordinator.clone();
        let app_clone = app.cloned();
        let state_arc = self.state.clone();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = rx_stop.recv() => {
                        break;
                    }
                    maybe_path = rx_ev.recv() => {
                        let Some(raw_changed_path) = maybe_path else { break; };
                        if is_high_frequency_noise_path(&raw_changed_path) {
                            continue;
                        }
                        let changed_path = crate::platform::normalize_path(&raw_changed_path);

                        // Match affected repositories first, then apply exclusion filtering ONLY to relative paths
                        let matched: Vec<WatchedTarget> = targets
                            .iter()
                            .filter(|t| {
                                matches_watched_target(
                                    t,
                                    &changed_path,
                                    tier2_ids.contains(&t.repo_id),
                                    &exclusions_arc,
                                )
                            })
                            .cloned()
                            .collect();

                        for target in matched {
                            let repo_id = target.repo_id.clone();
                            let root_path = target.root_path.clone();
                            let coord_inner = coordinator.clone();
                            let app_inner = app_clone.clone();
                            let state_inner = state_arc.clone();

                            if let Ok(mut map) = debounce_tasks.lock() {
                                if let Some(prev) = map.remove(&repo_id) {
                                    prev.abort();
                                }
                                let handle = tokio::spawn(async move {
                                    tokio::time::sleep(Duration::from_millis(debounce_ms)).await;
                                    let _ = coord_inner
                                        .sync_repository_path(
                                            &root_path,
                                            None,
                                            app_inner.as_ref(),
                                            "watcher",
                                            true,
                                        )
                                        .await;
                                    {
                                        let mut g = state_inner.write().await;
                                        g.last_sync_at = Some(Utc::now().to_rfc3339());
                                    }
                                    if let Some(ref h) = app_inner {
                                        let g = state_inner.read().await;
                                        let _ = h.emit(EVENT_WATCHER_STATE, WatcherStatus {
                                            paused: g.paused,
                                            total_watched_git: g.watched_git_dirs,
                                            active_workspace_watches: g.watched_workspace_dirs,
                                            last_sync_at: g.last_sync_at.clone(),
                                            poll_interval_secs: g.poll_interval_secs,
                                        });
                                    }
                                });
                                map.insert(repo_id, handle);
                            }
                        }
                    }
                }
            }
        });

        if let Some(handle) = app {
            let _ = handle.emit(EVENT_WATCHER_STATE, self.status().await);
        }

        Ok(())
    }
}

fn is_high_frequency_noise_path(raw: &Path) -> bool {
    let s = raw.to_string_lossy().to_lowercase();
    if s.ends_with(".lock") {
        return true;
    }
    for noise in [
        "/.git/objects/",
        "\\.git\\objects\\",
        "/.git/logs/refs/remotes/",
        "\\.git\\logs\\refs\\remotes\\",
        "/node_modules/",
        "\\node_modules\\",
        "/target/",
        "\\target\\",
        "/dist/",
        "\\dist\\",
        "/.next/",
        "\\.next\\",
        "/.gradle/",
        "\\.gradle\\",
    ] {
        if s.contains(noise) {
            return true;
        }
    }
    false
}

fn strip_path_prefix(path: &Path, base: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let p_str = path.to_string_lossy();
        let b_str = base.to_string_lossy();
        let p_lower = p_str.to_lowercase();
        let b_lower = b_str.to_lowercase().trim_end_matches(['\\', '/']).to_string();
        if p_lower == b_lower {
            return Some(PathBuf::new());
        }
        let rest_len = if p_lower.starts_with(&format!("{b_lower}\\"))
            || p_lower.starts_with(&format!("{b_lower}/"))
        {
            b_lower.len() + 1
        } else {
            return None;
        };
        Some(PathBuf::from(&p_str[rest_len..]))
    }
    #[cfg(not(windows))]
    {
        path.strip_prefix(base).ok().map(Path::to_path_buf)
    }
}

fn is_git_lock_only(rel_git_path: &Path) -> bool {
    rel_git_path.components().any(|comp| {
        comp.as_os_str()
            .to_string_lossy()
            .to_lowercase()
            .ends_with(".lock")
    })
}

fn should_ignore_relative_workspace_path(rel_path: &Path, exclusions: &HashSet<String>) -> bool {
    let mut inside_git = false;
    for comp in rel_path.components() {
        let name = comp.as_os_str().to_string_lossy().to_lowercase();
        if name == ".git" {
            inside_git = true;
            continue;
        }
        if inside_git {
            if name.ends_with(".lock") {
                return true;
            }
            return false;
        }
        if exclusions.contains(&name) {
            return true;
        }
    }
    false
}

fn matches_watched_target(
    target: &WatchedTarget,
    changed_path: &Path,
    is_tier2: bool,
    exclusions: &HashSet<String>,
) -> bool {
    if let Some(rel_git) = strip_path_prefix(changed_path, &target.git_dir)
        .or_else(|| strip_path_prefix(changed_path, &target.common_git_dir))
    {
        return !is_git_lock_only(&rel_git);
    }

    if is_tier2 {
        if let Some(rel_ws) = strip_path_prefix(changed_path, &target.root_path) {
            return !should_ignore_relative_workspace_path(&rel_ws, exclusions);
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Database;
    use crate::services::notification::NotificationService;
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
    async fn watcher_detects_workspace_change_and_updates_sqlite() {
        let tmp = TempDir::new().unwrap();
        let repo_dir = tmp.path().join("watch-sample");
        std::fs::create_dir_all(&repo_dir).unwrap();
        git(&repo_dir, &["init", "-b", "main"]);
        std::fs::write(repo_dir.join("a.txt"), "v1\n").unwrap();
        git(&repo_dir, &["add", "a.txt"]);
        git(&repo_dir, &["commit", "-m", "init"]);

        let db = Database::open_in_memory().unwrap();
        let notifier = Arc::new(NotificationService::new());
        let coord = RepositoryCoordinator::new(db.clone(), notifier);
        let repo_id = coord
            .sync_repository_path(&repo_dir, None, None, "test", false)
            .await
            .unwrap();

        let watcher = WatcherEngine::new(coord);
        watcher.rebuild_watches(None).await.unwrap();
        let st = watcher.status().await;
        assert!(!st.paused);
        assert!(st.total_watched_git >= 1);
        assert!(st.active_workspace_watches >= 1);

        // Give OS watcher background thread (e.g. ReadDirectoryChangesW on Windows) a moment to register
        tokio::time::sleep(Duration::from_millis(300)).await;

        // Trigger a real file change in watched workspace
        std::fs::write(repo_dir.join("a.txt"), "v1\nv2\n").unwrap();

        // Wait up to 10s for debounce + git inspection on slower CI VMs
        let mut detected = false;
        for _ in 0..40 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let summary = db.get_repository_summary(&repo_id).unwrap();
            if summary.status.unstaged_count > 0 {
                detected = true;
                break;
            }
        }
        assert!(detected, "WatcherEngine should detect workspace edit and update SQLite");
        watcher.set_paused(true, None).await;
    }

    #[test]
    fn ignores_only_relative_exclusions_not_ancestor_dirs() {
        let target = WatchedTarget {
            repo_id: "r1".to_string(),
            root_path: PathBuf::from("/Users/dev/AppData/Local/Temp/my-repo"),
            git_dir: PathBuf::from("/Users/dev/AppData/Local/Temp/my-repo/.git"),
            common_git_dir: PathBuf::from("/Users/dev/AppData/Local/Temp/my-repo/.git"),
        };
        let mut exclusions = HashSet::new();
        exclusions.insert("appdata".to_string());
        exclusions.insert("node_modules".to_string());
        exclusions.insert("build".to_string());

        // File inside repo under ancestor "AppData" must NOT be ignored
        assert!(matches_watched_target(
            &target,
            Path::new("/Users/dev/AppData/Local/Temp/my-repo/src/main.rs"),
            true,
            &exclusions
        ));
        // node_modules inside repo MUST be ignored
        assert!(!matches_watched_target(
            &target,
            Path::new("/Users/dev/AppData/Local/Temp/my-repo/node_modules/pkg/index.js"),
            true,
            &exclusions
        ));
        // .git metadata change allowed, .git/*.lock ignored
        assert!(matches_watched_target(
            &target,
            Path::new("/Users/dev/AppData/Local/Temp/my-repo/.git/HEAD"),
            false,
            &exclusions
        ));
        assert!(!matches_watched_target(
            &target,
            Path::new("/Users/dev/AppData/Local/Temp/my-repo/.git/index.lock"),
            false,
            &exclusions
        ));
    }
}
