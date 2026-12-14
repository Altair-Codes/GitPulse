use crate::error::AppResult;
use crate::models::{
    PipelinePreflightResult, PipelineRunRecord, ReleasePipeline, SaveReleasePipelineInput,
};
use crate::services::pipeline::PipelineService;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn list_release_pipelines(
    pipelines: State<'_, PipelineService>,
) -> AppResult<Vec<ReleasePipeline>> {
    pipelines.list_pipelines()
}

#[tauri::command]
pub async fn save_release_pipeline(
    pipelines: State<'_, PipelineService>,
    input: SaveReleasePipelineInput,
) -> AppResult<ReleasePipeline> {
    pipelines.save_pipeline(&input)
}

#[tauri::command]
pub async fn delete_release_pipeline(
    pipelines: State<'_, PipelineService>,
    pipeline_id: String,
) -> AppResult<()> {
    pipelines.delete_pipeline(&pipeline_id)
}

#[tauri::command]
pub async fn preflight_pipeline_stage(
    pipelines: State<'_, PipelineService>,
    pipeline_id: String,
    stage_id: String,
    repository_ids: Option<Vec<String>>,
) -> AppResult<PipelinePreflightResult> {
    pipelines
        .preflight_stage(&pipeline_id, &stage_id, repository_ids)
        .await
}

#[tauri::command]
pub async fn execute_pipeline_stage(
    app: AppHandle,
    pipelines: State<'_, PipelineService>,
    pipeline_id: String,
    stage_id: String,
    repository_ids: Option<Vec<String>>,
    confirm_protected_branch: Option<String>,
) -> AppResult<PipelineRunRecord> {
    pipelines
        .execute_stage(
            &pipeline_id,
            &stage_id,
            repository_ids,
            confirm_protected_branch.as_deref(),
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn list_pipeline_runs(
    pipelines: State<'_, PipelineService>,
    pipeline_id: Option<String>,
    limit: Option<usize>,
) -> AppResult<Vec<PipelineRunRecord>> {
    pipelines.list_runs(pipeline_id.as_deref(), limit.unwrap_or(20))
}
