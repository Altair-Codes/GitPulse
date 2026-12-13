use crate::database::Database;
use crate::error::AppResult;
use crate::models::{CommitDetail, DiffPayload, EventQuery, GitEventItem, TimelinePage, TimelineQuery};
use crate::services::repository::RepositoryCoordinator;
use tauri::State;

#[tauri::command]
pub async fn list_commits(
    db: State<'_, Database>,
    query: TimelineQuery,
) -> AppResult<TimelinePage> {
    db.list_commits(&query)
}

#[tauri::command]
pub async fn list_git_events(
    db: State<'_, Database>,
    query: EventQuery,
) -> AppResult<Vec<GitEventItem>> {
    db.list_git_events(&query)
}

#[tauri::command]
pub async fn get_commit_detail(
    db: State<'_, Database>,
    coord: State<'_, RepositoryCoordinator>,
    commit_id: String,
) -> AppResult<CommitDetail> {
    coord.ensure_commit_files_loaded(&commit_id).await?;
    db.get_commit_detail(&commit_id)
}

#[tauri::command]
pub async fn get_commit_file_diff(
    coord: State<'_, RepositoryCoordinator>,
    repo_id: String,
    commit_hash: String,
    file_path: Option<String>,
) -> AppResult<DiffPayload> {
    coord
        .get_commit_file_diff(&repo_id, &commit_hash, file_path.as_deref())
        .await
}
