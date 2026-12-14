use crate::database::Database;
use crate::error::AppResult;
use crate::models::{
    OperationHistoryItem, OperationResult, SafetyOverview, SafetySnapshot, SnapshotCleanupResult,
    SnapshotDiffPayload, SnapshotRestorePreview,
};
use crate::services::repository::RepositoryCoordinator;
use crate::services::safety::SnapshotService;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn get_safety_overview(snapshots: State<'_, SnapshotService>) -> AppResult<SafetyOverview> {
    snapshots.get_overview()
}

#[tauri::command]
pub async fn list_snapshots(
    db: State<'_, Database>,
    repository_id: Option<String>,
    trigger_op: Option<String>,
    limit: Option<i64>,
) -> AppResult<Vec<SafetySnapshot>> {
    db.list_snapshots(
        repository_id.as_deref(),
        trigger_op.as_deref(),
        limit.unwrap_or(100),
    )
}

#[tauri::command]
pub async fn create_manual_snapshot(
    app: AppHandle,
    db: State<'_, Database>,
    snapshots: State<'_, SnapshotService>,
    repository_id: String,
    trigger_op: Option<String>,
    label: String,
) -> AppResult<SafetySnapshot> {
    let repo = db.get_repository_summary(&repository_id)?;
    let op = trigger_op
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("manual");
    let label_trimmed = if label.trim().is_empty() {
        "手动安全快照".to_string()
    } else {
        label.trim().to_string()
    };
    snapshots
        .create_snapshot(&repo, op, &label_trimmed, Some(&app))
        .await
}

#[tauri::command]
pub async fn preview_snapshot_restore(
    snapshots: State<'_, SnapshotService>,
    snapshot_id: String,
) -> AppResult<SnapshotRestorePreview> {
    snapshots.preview_restore(&snapshot_id).await
}

#[tauri::command]
pub async fn get_snapshot_diff(
    snapshots: State<'_, SnapshotService>,
    snapshot_id: String,
    file_path: Option<String>,
) -> AppResult<SnapshotDiffPayload> {
    snapshots
        .get_snapshot_diff(&snapshot_id, file_path.as_deref())
        .await
}

#[tauri::command]
pub async fn restore_snapshot(
    app: AppHandle,
    snapshots: State<'_, SnapshotService>,
    coord: State<'_, RepositoryCoordinator>,
    snapshot_id: String,
    mode: String,
    file_path: Option<String>,
    target_branch_name: Option<String>,
) -> AppResult<OperationResult> {
    snapshots
        .restore_snapshot(
            &snapshot_id,
            &mode,
            file_path.as_deref(),
            target_branch_name.as_deref(),
            &coord,
            Some(&app),
        )
        .await
}

#[tauri::command]
pub async fn toggle_snapshot_pinned(
    app: AppHandle,
    snapshots: State<'_, SnapshotService>,
    snapshot_id: String,
    is_pinned: bool,
) -> AppResult<()> {
    snapshots.toggle_pinned(&snapshot_id, is_pinned, Some(&app))
}

#[tauri::command]
pub async fn delete_snapshot(
    app: AppHandle,
    snapshots: State<'_, SnapshotService>,
    snapshot_id: String,
) -> AppResult<()> {
    snapshots.delete_snapshot(&snapshot_id, Some(&app)).await
}

#[tauri::command]
pub async fn cleanup_expired_snapshots(
    app: AppHandle,
    snapshots: State<'_, SnapshotService>,
) -> AppResult<SnapshotCleanupResult> {
    snapshots.cleanup_expired_snapshots(Some(&app)).await
}

#[tauri::command]
pub async fn list_operation_history(
    db: State<'_, Database>,
    repository_id: Option<String>,
    operation_type: Option<String>,
    status: Option<String>,
    limit: Option<i64>,
) -> AppResult<Vec<OperationHistoryItem>> {
    db.list_operation_history(
        repository_id.as_deref(),
        operation_type.as_deref(),
        status.as_deref(),
        limit.unwrap_or(150),
    )
}
