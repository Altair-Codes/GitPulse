use crate::error::AppResult;
use crate::models::{GitSyncResult, OperationResult, StashItem};
use crate::services::git_write::GitWriteEngine;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn git_stage_files(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    paths: Vec<String>,
    all: bool,
) -> AppResult<OperationResult> {
    writer.stage_files(&repository_id, paths, all, Some(&app)).await
}

#[tauri::command]
pub async fn git_unstage_files(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    paths: Vec<String>,
    all: bool,
) -> AppResult<OperationResult> {
    writer.unstage_files(&repository_id, paths, all, Some(&app)).await
}

#[tauri::command]
pub async fn git_commit(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    message: String,
    amend: bool,
    confirm_branch_name: Option<String>,
) -> AppResult<OperationResult> {
    writer
        .commit(
            &repository_id,
            &message,
            amend,
            confirm_branch_name.as_deref(),
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn git_switch_branch(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    branch: String,
) -> AppResult<OperationResult> {
    writer.switch_branch(&repository_id, &branch, Some(&app)).await
}

#[tauri::command]
pub async fn git_create_branch(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    name: String,
    start_point: Option<String>,
    checkout: bool,
) -> AppResult<OperationResult> {
    writer
        .create_branch(
            &repository_id,
            &name,
            start_point.as_deref(),
            checkout,
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn git_delete_branch(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    name: String,
    force: bool,
    confirm_branch_name: Option<String>,
) -> AppResult<OperationResult> {
    writer
        .delete_branch(
            &repository_id,
            &name,
            force,
            confirm_branch_name.as_deref(),
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn git_reset(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    mode: String,
    target: String,
    confirmed: bool,
    confirm_branch_name: Option<String>,
) -> AppResult<OperationResult> {
    writer
        .reset(
            &repository_id,
            &mode,
            &target,
            confirmed,
            confirm_branch_name.as_deref(),
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn git_revert(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    commit_hash: String,
) -> AppResult<OperationResult> {
    writer.revert_commit(&repository_id, &commit_hash, Some(&app)).await
}

#[tauri::command]
pub async fn git_merge(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    source_branch: String,
    no_ff: bool,
) -> AppResult<OperationResult> {
    writer
        .merge_branch(&repository_id, &source_branch, no_ff, Some(&app))
        .await
}

#[tauri::command]
pub async fn git_rebase(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    onto_branch: String,
    confirm_branch_name: Option<String>,
) -> AppResult<OperationResult> {
    writer
        .rebase_branch(
            &repository_id,
            &onto_branch,
            confirm_branch_name.as_deref(),
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn git_cherry_pick(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    commit_hash: String,
) -> AppResult<OperationResult> {
    writer
        .cherry_pick(&repository_id, &commit_hash, Some(&app))
        .await
}

#[tauri::command]
pub async fn git_list_stashes(
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
) -> AppResult<Vec<StashItem>> {
    writer.list_stashes(&repository_id).await
}

#[tauri::command]
pub async fn git_stash_save(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    message: Option<String>,
    include_untracked: bool,
) -> AppResult<OperationResult> {
    writer
        .stash_save(
            &repository_id,
            message.as_deref(),
            include_untracked,
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn git_stash_pop(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    index: usize,
) -> AppResult<OperationResult> {
    writer.stash_pop(&repository_id, index, Some(&app)).await
}

#[tauri::command]
pub async fn git_stash_apply(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    index: usize,
) -> AppResult<OperationResult> {
    writer.stash_apply(&repository_id, index, Some(&app)).await
}

#[tauri::command]
pub async fn git_stash_drop(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    index: usize,
) -> AppResult<OperationResult> {
    writer.stash_drop(&repository_id, index, Some(&app)).await
}

#[tauri::command]
pub async fn git_clean_untracked(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    paths: Vec<String>,
    confirmed: bool,
) -> AppResult<OperationResult> {
    writer
        .clean_untracked(&repository_id, paths, confirmed, Some(&app))
        .await
}

#[tauri::command]
pub async fn git_pull(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    rebase: bool,
) -> AppResult<OperationResult> {
    writer.pull(&repository_id, rebase, Some(&app)).await
}

#[tauri::command]
pub async fn git_sync_repository(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    rebase: Option<bool>,
) -> AppResult<GitSyncResult> {
    writer
        .sync_repository(&repository_id, rebase.unwrap_or(false), Some(&app))
        .await
}

#[tauri::command]
pub async fn git_push(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
    force: bool,
    force_with_lease: bool,
    set_upstream: bool,
    confirm_branch_name: Option<String>,
) -> AppResult<OperationResult> {
    writer
        .push(
            &repository_id,
            force,
            force_with_lease,
            set_upstream,
            confirm_branch_name.as_deref(),
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn git_abort_operation(
    app: AppHandle,
    writer: State<'_, GitWriteEngine>,
    repository_id: String,
) -> AppResult<OperationResult> {
    writer.abort_in_progress(&repository_id, Some(&app)).await
}
