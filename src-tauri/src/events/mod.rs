use serde::Serialize;

pub const EVENT_SCAN_PROGRESS: &str = "gitpulse://scan-progress";
pub const EVENT_REPOSITORIES_CHANGED: &str = "gitpulse://repositories-changed";
pub const EVENT_TIMELINE_UPDATED: &str = "gitpulse://timeline-updated";
pub const EVENT_WATCHER_STATE: &str = "gitpulse://watcher-state";
pub const EVENT_PLATFORM_CAPABILITIES: &str = "gitpulse://platform-capabilities";
pub const EVENT_NAVIGATE: &str = "gitpulse://navigate";
pub const EVENT_SAFETY_CHANGED: &str = "gitpulse://safety-changed";
pub const EVENT_BATCH_PROGRESS: &str = "gitpulse://batch-progress";
pub const EVENT_PIPELINE_PROGRESS: &str = "gitpulse://pipeline-progress";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgressPayload {
    pub phase: String,
    pub scanned_dirs: usize,
    pub found_repos: usize,
    pub current_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoriesChangedPayload {
    pub repository_ids: Vec<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineUpdatedPayload {
    pub repository_id: String,
    pub new_commit_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NavigatePayload {
    pub route: String,
}
