use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{
    BranchCompareResult, CommitGraphNode, CommitGraphPage, ConflictFileDetail, GitTagItem,
    GlobalStashItem, OperationResult, RichDiffPayload,
};
use crate::services::git::conflicts::{get_conflict_file_detail, list_conflict_files};
use crate::services::git::diff::{get_file_history, get_range_diff, get_workspace_file_diff};
use crate::services::git::graph::{compare_branches, load_commit_graph};
use crate::services::git_write::GitWriteEngine;
use std::path::PathBuf;
use tauri::{AppHandle, State};

fn load_existing_root(db: &Database, repo_id: &str) -> AppResult<(String, PathBuf)> {
    let repo = db.get_repository_summary(repo_id)?;
    let root = PathBuf::from(&repo.root_path);
    if !root.exists() {
        return Err(AppError::NotFound(format!("仓库路径不存在: {}", repo.root_path)));
    }
    let display_name = repo.custom_name.unwrap_or(repo.name);
    Ok((display_name, root))
}

#[tauri::command]
pub async fn get_commit_graph(
    db: State<'_, Database>,
    repository_id: String,
    branch_filter: Option<String>,
    only_local: Option<bool>,
    search: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> AppResult<CommitGraphPage> {
    let (display_name, root) = load_existing_root(&db, &repository_id)?;
    load_commit_graph(
        &root,
        &repository_id,
        &display_name,
        branch_filter.as_deref(),
        only_local.unwrap_or(false),
        search.as_deref(),
        limit.unwrap_or(120),
        offset.unwrap_or(0),
    )
    .await
}

#[tauri::command]
pub async fn compare_repository_branches(
    db: State<'_, Database>,
    repository_id: String,
    base_ref: String,
    target_ref: String,
) -> AppResult<BranchCompareResult> {
    let (_, root) = load_existing_root(&db, &repository_id)?;
    compare_branches(&root, &base_ref, &target_ref).await
}

#[tauri::command]
pub async fn get_workspace_diff(
    db: State<'_, Database>,
    repository_id: String,
    file_path: String,
    staged: bool,
) -> AppResult<RichDiffPayload> {
    let (_, root) = load_existing_root(&db, &repository_id)?;
    get_workspace_file_diff(&root, &file_path, staged).await
}

#[tauri::command]
pub async fn get_branches_range_diff(
    db: State<'_, Database>,
    repository_id: String,
    base_ref: String,
    target_ref: String,
    file_path: Option<String>,
) -> AppResult<RichDiffPayload> {
    let (_, root) = load_existing_root(&db, &repository_id)?;
    get_range_diff(&root, &base_ref, &target_ref, file_path.as_deref()).await
}

#[tauri::command]
pub async fn get_repository_file_history(
    db: State<'_, Database>,
    repository_id: String,
    file_path: String,
    limit: Option<usize>,
) -> AppResult<Vec<CommitGraphNode>> {
    let (_, root) = load_existing_root(&db, &repository_id)?;
    get_file_history(&root, &file_path, limit.unwrap_or(50)).await
}

#[tauri::command]
pub async fn git_stage_hunk(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    patch_text: String,
    reverse: bool,
) -> AppResult<OperationResult> {
    writer
        .stage_hunk(&repository_id, &patch_text, reverse, Some(&app))
        .await
}

#[tauri::command]
pub async fn git_discard_hunk(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    patch_text: String,
) -> AppResult<OperationResult> {
    writer
        .discard_hunk(&repository_id, &patch_text, Some(&app))
        .await
}

#[tauri::command]
pub async fn git_discard_file(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    file_path: String,
) -> AppResult<OperationResult> {
    writer
        .discard_file(&repository_id, &file_path, Some(&app))
        .await
}

#[tauri::command]
pub async fn list_repository_conflicts(
    db: State<'_, Database>,
    repository_id: String,
) -> AppResult<Vec<String>> {
    let (_, root) = load_existing_root(&db, &repository_id)?;
    list_conflict_files(&root).await
}

#[tauri::command]
pub async fn get_repository_conflict_detail(
    db: State<'_, Database>,
    repository_id: String,
    file_path: String,
) -> AppResult<ConflictFileDetail> {
    let (_, root) = load_existing_root(&db, &repository_id)?;
    get_conflict_file_detail(&root, &file_path).await
}

#[tauri::command]
pub async fn resolve_repository_conflict(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    file_path: String,
    resolved_content: String,
    mark_staged: bool,
) -> AppResult<OperationResult> {
    writer
        .resolve_conflict_file(
            &repository_id,
            &file_path,
            &resolved_content,
            mark_staged,
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn git_list_tags(
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
) -> AppResult<Vec<GitTagItem>> {
    writer.list_tags(&repository_id).await
}

#[tauri::command]
pub async fn git_create_tag(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    name: String,
    target: Option<String>,
    message: Option<String>,
) -> AppResult<OperationResult> {
    writer
        .create_tag(
            &repository_id,
            &name,
            target.as_deref(),
            message.as_deref(),
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn git_delete_tag(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    name: String,
) -> AppResult<OperationResult> {
    writer.delete_tag(&repository_id, &name, Some(&app)).await
}

#[tauri::command]
pub async fn list_all_stashes(
    writer: State<'_, GitWriteEngine>,
) -> AppResult<Vec<GlobalStashItem>> {
    writer.list_all_stashes().await
}
