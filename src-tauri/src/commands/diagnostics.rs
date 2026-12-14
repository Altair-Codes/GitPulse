use crate::database::Database;
use crate::error::AppResult;
use crate::models::DiagnosticsSnapshot;
use crate::services::git::active_git_process_count;
use crate::services::repository::RepositoryCoordinator;
use crate::services::watcher::WatcherEngine;
use tauri::State;

#[tauri::command]
pub async fn get_diagnostics_snapshot(
    db: State<'_, Database>,
    coord: State<'_, RepositoryCoordinator>,
    watcher: State<'_, WatcherEngine>,
) -> AppResult<DiagnosticsSnapshot> {
    let w_status = watcher.status().await;
    let (total_repositories, failed_repositories) = db.list_failed_repositories()?;
    let recent_logs = db.list_diagnostic_logs(80)?;
    Ok(DiagnosticsSnapshot {
        paused: w_status.paused,
        total_watched_git: w_status.total_watched_git,
        active_workspace_watches: w_status.active_workspace_watches,
        active_git_processes: active_git_process_count(),
        last_sync_at: w_status.last_sync_at,
        last_scan_duration_ms: coord.last_scan_duration_ms(),
        db_size_bytes: db.db_size_bytes(),
        total_repositories,
        failed_repositories,
        recent_logs,
    })
}

#[tauri::command]
pub async fn clear_diagnostic_logs(db: State<'_, Database>) -> AppResult<()> {
    db.clear_diagnostic_logs()
}
