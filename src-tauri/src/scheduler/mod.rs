use crate::services::repository::RepositoryCoordinator;
use crate::services::watcher::WatcherEngine;
use std::time::Duration;
use tauri::AppHandle;

pub fn spawn_background_scheduler(
    coordinator: RepositoryCoordinator,
    watcher: WatcherEngine,
    app: AppHandle,
) {
    tauri::async_runtime::spawn(async move {
        // Initial gentle delay after window startup so cold start stays < 3s
        tokio::time::sleep(Duration::from_secs(4)).await;
        let _ = watcher.rebuild_watches(Some(&app)).await;

        loop {
            let interval_secs = coordinator
                .db
                .get_app_settings()
                .map(|s| s.poll_interval_secs.clamp(15, 600))
                .unwrap_or(60);

            tokio::time::sleep(Duration::from_secs(interval_secs)).await;

            let status = watcher.status().await;
            if status.paused {
                continue;
            }

            let _ = coordinator.poll_all_repositories_limited(Some(&app)).await;
            let _ = watcher.rebuild_watches(Some(&app)).await;
            watcher.mark_synced(Some(&app)).await;
        }
    });
}
