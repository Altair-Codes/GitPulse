use crate::database::Database;
use crate::error::AppResult;
use crate::models::{BranchItem, BranchQuery, WorktreeGroup};
use tauri::State;

#[tauri::command]
pub async fn list_branches(
    db: State<'_, Database>,
    query: BranchQuery,
) -> AppResult<Vec<BranchItem>> {
    db.list_branches(&query)
}

#[tauri::command]
pub async fn list_worktrees(
    db: State<'_, Database>,
    repo_id: Option<String>,
    only_extra: Option<bool>,
) -> AppResult<Vec<WorktreeGroup>> {
    db.list_worktree_groups(repo_id.as_deref(), only_extra.unwrap_or(true))
}
