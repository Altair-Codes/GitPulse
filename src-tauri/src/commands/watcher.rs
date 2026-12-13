use crate::error::AppResult;
use crate::models::WatcherStatus;
use crate::services::watcher::WatcherEngine;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn get_watcher_status(watcher: State<'_, WatcherEngine>) -> AppResult<WatcherStatus> {
    Ok(watcher.status().await)
}

#[tauri::command]
pub async fn set_watcher_paused(
    app: AppHandle,
    watcher: State<'_, WatcherEngine>,
    paused: bool,
) -> AppResult<WatcherStatus> {
    Ok(watcher.set_paused(paused, Some(&app)).await)
}

#[tauri::command]
pub async fn set_active_repository_watch(
    app: AppHandle,
    watcher: State<'_, WatcherEngine>,
    repo_id: Option<String>,
) -> AppResult<()> {
    let _ = watcher.set_active_repository(repo_id, Some(&app)).await;
    Ok(())
}
