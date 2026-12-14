use crate::error::AppResult;
use crate::models::{
    BatchHealthCheckResult, BatchJobSummary, BatchOperationParams, BatchPreviewResult,
};
use crate::services::batch::BatchService;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn preview_batch_operation(
    batch: State<'_, BatchService>,
    params: BatchOperationParams,
) -> AppResult<BatchPreviewResult> {
    batch.preview_batch_operation(&params).await
}

#[tauri::command]
pub async fn execute_batch_operation(
    app: AppHandle,
    batch: State<'_, BatchService>,
    params: BatchOperationParams,
) -> AppResult<BatchJobSummary> {
    batch.execute_batch_operation(&params, Some(&app)).await
}

#[tauri::command]
pub async fn cancel_batch_job(
    batch: State<'_, BatchService>,
    job_id: String,
) -> AppResult<bool> {
    Ok(batch.cancel_batch_job(&job_id))
}

#[tauri::command]
pub async fn list_batch_jobs(
    batch: State<'_, BatchService>,
    limit: Option<usize>,
) -> AppResult<Vec<BatchJobSummary>> {
    batch.list_batch_jobs(limit.unwrap_or(20))
}

#[tauri::command]
pub async fn run_batch_health_check(
    batch: State<'_, BatchService>,
    repository_ids: Option<Vec<String>>,
) -> AppResult<BatchHealthCheckResult> {
    batch.run_batch_health_check(repository_ids).await
}

#[tauri::command]
pub async fn sync_all_repositories(
    app: AppHandle,
    batch: State<'_, BatchService>,
    repository_ids: Option<Vec<String>>,
    pull_rebase: Option<bool>,
    max_concurrency: Option<usize>,
) -> AppResult<BatchJobSummary> {
    batch
        .sync_all_repositories(
            repository_ids,
            pull_rebase.unwrap_or(false),
            max_concurrency,
            Some(&app),
        )
        .await
}
