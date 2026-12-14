use crate::database::Database;
use crate::error::AppResult;
use crate::models::{
    DashboardSummary, FetchResult, PendingOverview, RepoDetail, RepoGroup, RepoListQuery,
    RepoSummary, ScanResult,
};
use crate::services::repository::RepositoryCoordinator;
use crate::services::watcher::WatcherEngine;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn get_dashboard_summary(db: State<'_, Database>) -> AppResult<DashboardSummary> {
    db.get_dashboard_summary()
}

#[tauri::command]
pub async fn list_repositories(
    db: State<'_, Database>,
    query: RepoListQuery,
) -> AppResult<Vec<RepoSummary>> {
    db.list_repositories(&query)
}

#[tauri::command]
pub async fn get_repository_detail(
    coord: State<'_, RepositoryCoordinator>,
    repo_id: String,
) -> AppResult<RepoDetail> {
    coord.get_repository_detail(&repo_id)
}

#[tauri::command]
pub async fn scan_repositories(
    app: AppHandle,
    coord: State<'_, RepositoryCoordinator>,
    watcher: State<'_, WatcherEngine>,
    paths: Option<Vec<String>>,
) -> AppResult<ScanResult> {
    let result = coord.scan_all(paths, Some(&app)).await?;
    let _ = watcher.rebuild_watches(Some(&app)).await;
    Ok(result)
}

#[tauri::command]
pub async fn refresh_repository(
    app: AppHandle,
    coord: State<'_, RepositoryCoordinator>,
    repo_id: String,
) -> AppResult<RepoDetail> {
    coord
        .refresh_repository_by_id(&repo_id, Some(&app), "manual")
        .await
}

#[tauri::command]
pub async fn manual_fetch_repository(
    app: AppHandle,
    coord: State<'_, RepositoryCoordinator>,
    repo_id: String,
) -> AppResult<FetchResult> {
    coord.manual_fetch_repository(&repo_id, Some(&app)).await
}

#[tauri::command]
pub async fn toggle_repository_favorite(
    app: AppHandle,
    db: State<'_, Database>,
    watcher: State<'_, WatcherEngine>,
    repo_id: String,
    is_favorite: bool,
) -> AppResult<()> {
    db.set_repository_favorite(&repo_id, is_favorite)?;
    let _ = watcher.rebuild_watches(Some(&app)).await;
    Ok(())
}

#[tauri::command]
pub async fn toggle_repository_pinned(
    app: AppHandle,
    db: State<'_, Database>,
    watcher: State<'_, WatcherEngine>,
    repo_id: String,
    is_pinned: bool,
) -> AppResult<()> {
    db.set_repository_pinned(&repo_id, is_pinned)?;
    let _ = watcher.rebuild_watches(Some(&app)).await;
    Ok(())
}

#[tauri::command]
pub async fn set_repository_group(
    db: State<'_, Database>,
    repo_id: String,
    group_id: Option<String>,
) -> AppResult<()> {
    db.set_repository_group(&repo_id, group_id.as_deref())
}

#[tauri::command]
pub async fn rename_repository(
    db: State<'_, Database>,
    repo_id: String,
    custom_name: Option<String>,
) -> AppResult<()> {
    db.set_repository_custom_name(&repo_id, custom_name.as_deref())
}

#[tauri::command]
pub async fn list_groups(db: State<'_, Database>) -> AppResult<Vec<RepoGroup>> {
    db.list_groups()
}

#[tauri::command]
pub async fn create_group(
    db: State<'_, Database>,
    name: String,
    color: String,
) -> AppResult<RepoGroup> {
    db.create_group(&name, &color)
}

#[tauri::command]
pub async fn delete_group(db: State<'_, Database>, group_id: String) -> AppResult<()> {
    db.delete_group(&group_id)
}

#[tauri::command]
pub async fn get_pending_overview(db: State<'_, Database>) -> AppResult<PendingOverview> {
    db.get_pending_overview()
}
