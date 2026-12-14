use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoType {
    Normal,
    Worktree,
    Submodule,
    Nested,
    Bare,
    Unborn,
}

impl RepoType {
    pub fn as_str(&self) -> &'static str {
        match self {
            RepoType::Normal => "normal",
            RepoType::Worktree => "worktree",
            RepoType::Submodule => "submodule",
            RepoType::Nested => "nested",
            RepoType::Bare => "bare",
            RepoType::Unborn => "unborn",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "worktree" => RepoType::Worktree,
            "submodule" => RepoType::Submodule,
            "nested" => RepoType::Nested,
            "bare" => RepoType::Bare,
            "unborn" => RepoType::Unborn,
            _ => RepoType::Normal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileItem {
    pub path: String,
    pub state: String, // staged | unstaged | untracked | conflicted
    pub status_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoTag {
    pub id: String,
    pub name: String,
    pub color: String,
    pub source: String, // manual | auto
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassificationRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub priority: i64,
    pub match_type: String, // path_contains | name_regex | remote_contains | marker_file
    pub pattern: String,
    pub target_group_id: Option<String>,
    pub target_tag_name: Option<String>,
    pub target_tag_color: String,
    pub is_builtin: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassificationRuleInput {
    pub id: Option<String>,
    pub name: String,
    pub enabled: bool,
    pub priority: i64,
    pub match_type: String,
    pub pattern: String,
    pub target_group_id: Option<String>,
    pub target_tag_name: Option<String>,
    pub target_tag_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassificationPreviewItem {
    pub repository_id: String,
    pub repository_name: String,
    pub root_path: String,
    pub current_group_id: Option<String>,
    pub current_group_name: Option<String>,
    pub proposed_group_id: Option<String>,
    pub proposed_group_name: Option<String>,
    pub group_locked: bool,
    pub group_skipped_by_lock: bool,
    pub current_tags: Vec<RepoTag>,
    pub proposed_tags: Vec<String>,
    pub matched_rule_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassificationPreview {
    pub total_repositories: usize,
    pub will_update_groups: usize,
    pub locked_group_skips: usize,
    pub will_update_tags: usize,
    pub items: Vec<ClassificationPreviewItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassificationApplyResult {
    pub updated_groups: usize,
    pub updated_tags: usize,
    pub skipped_locked: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticLogItem {
    pub id: String,
    pub level: String,
    pub category: String,
    pub repository_id: Option<String>,
    pub repository_name: Option<String>,
    pub message: String,
    pub duration_ms: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailedRepoInfo {
    pub id: String,
    pub name: String,
    pub root_path: String,
    pub is_missing: bool,
    pub is_accessible: bool,
    pub access_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsSnapshot {
    pub paused: bool,
    pub total_watched_git: usize,
    pub active_workspace_watches: usize,
    pub active_git_processes: usize,
    pub last_sync_at: Option<String>,
    pub last_scan_duration_ms: u64,
    pub db_size_bytes: u64,
    pub total_repositories: i64,
    pub failed_repositories: Vec<FailedRepoInfo>,
    pub recent_logs: Vec<DiagnosticLogItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoGroup {
    pub id: String,
    pub name: String,
    pub color: String,
    pub icon: String,
    pub sort_order: i64,
    pub created_at: String,
    pub repo_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoStatus {
    pub repository_id: String,
    pub current_branch: Option<String>,
    pub head_oid: Option<String>,
    pub is_detached: bool,
    pub upstream_branch: Option<String>,
    pub ahead_count: i64,
    pub behind_count: i64,
    pub staged_count: i64,
    pub unstaged_count: i64,
    pub untracked_count: i64,
    pub conflicted_count: i64,
    pub is_merging: bool,
    pub is_rebasing: bool,
    pub is_cherry_picking: bool,
    pub last_fetch_at: Option<String>,
    pub latest_commit_hash: Option<String>,
    pub latest_commit_message: Option<String>,
    pub latest_commit_author: Option<String>,
    pub workspace_items: Vec<WorkspaceFileItem>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoSummary {
    pub id: String,
    pub name: String,
    pub custom_name: Option<String>,
    pub root_path: String,
    pub git_dir: String,
    pub common_git_dir: String,
    pub repo_type: RepoType,
    pub remote_url_sanitized: Option<String>,
    pub remote_platform: Option<String>,
    pub group_id: Option<String>,
    pub group_name: Option<String>,
    pub group_locked: bool,
    pub is_favorite: bool,
    pub is_pinned: bool,
    pub is_missing: bool,
    pub is_accessible: bool,
    pub access_error: Option<String>,
    pub last_commit_at: Option<String>,
    pub last_activity_at: Option<String>,
    pub last_modified_at: Option<String>,
    pub last_scanned_at: String,
    pub watch_tier: String,
    pub status: RepoStatus,
    pub worktree_count: i64,
    pub branch_count: i64,
    pub tags: Vec<RepoTag>,
    pub branch_badges: Vec<CommitRefBadge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchItem {
    pub id: String,
    pub repository_id: String,
    pub repository_name: Option<String>,
    pub name: String,
    pub is_remote: bool,
    pub is_current: bool,
    pub upstream: Option<String>,
    pub head_oid: Option<String>,
    pub ahead: i64,
    pub behind: i64,
    pub last_commit_at: Option<String>,
    pub last_commit_subject: Option<String>,
    pub agent_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitItem {
    pub id: String,
    pub repository_id: String,
    pub repository_name: String,
    pub common_git_dir: String,
    pub commit_hash: String,
    pub short_hash: String,
    pub author_name: String,
    pub author_email: String,
    pub authored_at: String,
    pub committed_at: String,
    pub subject: String,
    pub body: String,
    pub branch_hint: Option<String>,
    pub files_changed: i64,
    pub insertions: i64,
    pub deletions: i64,
    pub source_hint: Option<String>,
    pub parent_hashes: String,
    pub is_merge: bool,
    pub origin_kind: String,
    pub effective_files_changed: i64,
    pub effective_insertions: i64,
    pub effective_deletions: i64,
    pub is_outlier: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitFileItem {
    pub id: String,
    pub commit_id: String,
    pub file_path: String,
    pub status: String,
    pub insertions: i64,
    pub deletions: i64,
    pub is_generated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    pub commit: CommitItem,
    pub files: Vec<CommitFileItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffPayload {
    pub commit_hash: String,
    pub file_path: Option<String>,
    pub diff_text: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitEventItem {
    pub id: String,
    pub repository_id: String,
    pub repository_name: String,
    pub event_type: String,
    pub ref_name: Option<String>,
    pub commit_hash: Option<String>,
    pub summary: String,
    pub occurred_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeItem {
    pub id: String,
    pub repository_id: String,
    pub common_git_dir: String,
    pub worktree_path: String,
    pub branch: Option<String>,
    pub head_oid: Option<String>,
    pub is_main: bool,
    pub is_detached: bool,
    pub is_bare: bool,
    pub is_locked: bool,
    pub is_prunable: bool,
    pub dirty_count: i64,
    pub agent_hint: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeGroup {
    pub common_git_dir: String,
    pub repository_id: String,
    pub repository_name: String,
    pub items: Vec<WorktreeItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoDetail {
    pub summary: RepoSummary,
    pub branches: Vec<BranchItem>,
    pub recent_commits: Vec<CommitItem>,
    pub worktrees: Vec<WorktreeItem>,
    pub recent_events: Vec<GitEventItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub total_repositories: i64,
    pub today_commits: i64,
    pub dirty_repositories: i64,
    pub unpushed_repositories: i64,
    pub anomaly_repositories: i64,
    pub active_worktrees: i64,
    pub recent_repositories: Vec<RepoSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoListQuery {
    pub search: Option<String>,
    pub group_id: Option<String>,
    pub tag_id: Option<String>,
    pub status_filter: Option<String>, // all | dirty | unpushed | anomaly | favorite | missing
    pub repo_type: Option<String>,
    pub sort_by: Option<String>,       // last_commit_at | last_activity_at | last_modified_at | name
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineQuery {
    pub search: Option<String>,
    pub repository_id: Option<String>,
    pub branch: Option<String>,
    pub author: Option<String>,
    pub only_local_unpushed: Option<bool>,
    pub origin_kind: Option<String>, // all | local | local_unpushed | remote_fetched | imported
    pub exclude_merges: Option<bool>,
    pub range_days: Option<i64>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePage {
    pub items: Vec<CommitItem>,
    pub total: i64,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventQuery {
    pub repository_id: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchQuery {
    pub search: Option<String>,
    pub filter: Option<String>, // all | ahead | behind | no_upstream | agent
    pub include_remote: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingOverview {
    pub dirty: Vec<RepoSummary>,
    pub unpushed: Vec<RepoSummary>,
    pub anomalies: Vec<RepoSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedCount {
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeatmapDayPoint {
    pub date: String,
    pub commits: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyCommitPoint {
    pub date: String,
    pub commits: i64,
    pub files_changed: i64,
    pub insertions: i64,
    pub deletions: i64,
    pub effective_insertions: i64,
    pub effective_deletions: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoActivityStat {
    pub repository_id: String,
    pub repository_name: String,
    pub commits: i64,
    pub files_changed: i64,
    pub insertions: i64,
    pub deletions: i64,
    pub effective_insertions: i64,
    pub effective_deletions: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsSummary {
    pub days: i64,
    pub active_projects: i64,
    pub total_commits: i64,
    pub total_files_changed: i64,
    pub total_insertions: i64,
    pub total_deletions: i64,
    pub effective_files_changed: i64,
    pub effective_insertions: i64,
    pub effective_deletions: i64,
    pub effective_net_lines: i64,
    pub raw_insertions: i64,
    pub raw_deletions: i64,
    pub outlier_commit_count: i64,
    pub merge_commit_count: i64,
    pub commit_type_breakdown: Vec<NamedCount>,
    pub origin_breakdown: Vec<NamedCount>,
    pub heatmap_series: Vec<HeatmapDayPoint>,
    pub daily_series: Vec<DailyCommitPoint>,
    pub top_repositories: Vec<RepoActivityStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanPath {
    pub id: String,
    pub path: String,
    pub enabled: bool,
    pub max_depth: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedScanPath {
    pub path: String,
    pub label: String,
    pub exists: bool,
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanExclusion {
    pub id: String,
    pub pattern: String,
    pub is_default: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub scanned_dirs: usize,
    pub discovered_repos: usize,
    pub skipped_inaccessible: usize,
    pub marked_missing: usize,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchResult {
    pub repository_id: String,
    pub success: bool,
    pub message: String,
    pub last_fetch_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatcherStatus {
    pub paused: bool,
    pub total_watched_git: usize,
    pub active_workspace_watches: usize,
    pub last_sync_at: Option<String>,
    pub poll_interval_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformCapabilities {
    pub os: String,
    pub supports_vibrancy: bool,
    pub reduce_transparency: bool,
    pub vibrancy_active: bool,
    pub git_available: bool,
    pub git_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalTool {
    pub id: String,
    pub name: String,
    pub kind: String, // file_manager | terminal | ide | ai_cli
    pub available: bool,
    pub executable: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ColorSchemeSettings {
    pub path_color: String,
    pub branch_current_color: String,
    pub branch_local_color: String,
    pub branch_remote_color: String,
    pub commit_convention_enabled: bool,
    pub commit_feat_color: String,
    pub commit_fix_color: String,
    pub commit_refactor_color: String,
    pub commit_perf_color: String,
    pub commit_docs_color: String,
    pub commit_chore_color: String,
    pub commit_style_color: String,
    pub commit_test_color: String,
    pub commit_merge_color: String,
}

impl Default for ColorSchemeSettings {
    fn default() -> Self {
        Self {
            path_color: "#4da3ff".to_string(),
            branch_current_color: "#eab308".to_string(),
            branch_local_color: "#10b981".to_string(),
            branch_remote_color: "#a78bfa".to_string(),
            commit_convention_enabled: true,
            commit_feat_color: "#10b981".to_string(),
            commit_fix_color: "#f43f5e".to_string(),
            commit_refactor_color: "#a855f7".to_string(),
            commit_perf_color: "#f59e0b".to_string(),
            commit_docs_color: "#38bdf8".to_string(),
            commit_chore_color: "#818cf8".to_string(),
            commit_style_color: "#ec4899".to_string(),
            commit_test_color: "#84cc16".to_string(),
            commit_merge_color: "#06b6d4".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,                 // system | light | dark
    pub vibrancy_mode: String,         // auto | enabled | disabled
    pub poll_interval_secs: u64,       // default 60
    pub debounce_ms: u64,              // default 700
    pub active_workspace_limit: usize, // default 30
    pub close_to_tray: bool,           // default true
    pub launch_at_login: bool,         // default false
    pub notifications_enabled: bool,   // default true
    pub do_not_disturb: bool,          // default false
    pub notify_on_commit: bool,        // default true
    pub notify_on_branch_change: bool, // default true
    pub notify_on_anomaly: bool,       // default true
    pub preferred_terminal: String,    // auto or tool id
    pub preferred_ide: String,         // auto or tool id
    pub custom_cli_command: String,    // e.g. "codex"
    pub onboarding_completed: bool,
    pub allow_force_push: bool,        // default false (disabled by default)
    pub snapshot_retention_days: u64,  // default 30
    pub snapshot_max_mb: u64,          // default 500
    pub protected_branches: Vec<String>,
    pub color_scheme: ColorSchemeSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            vibrancy_mode: "auto".to_string(),
            poll_interval_secs: 60,
            debounce_ms: 700,
            active_workspace_limit: 30,
            close_to_tray: true,
            launch_at_login: false,
            notifications_enabled: true,
            do_not_disturb: false,
            notify_on_commit: true,
            notify_on_branch_change: true,
            notify_on_anomaly: true,
            preferred_terminal: "auto".to_string(),
            preferred_ide: "auto".to_string(),
            custom_cli_command: "codex".to_string(),
            onboarding_completed: false,
            allow_force_push: false,
            snapshot_retention_days: 30,
            snapshot_max_mb: 500,
            protected_branches: vec![
                "main".to_string(),
                "master".to_string(),
                "master_sq".to_string(),
                "release/*".to_string(),
            ],
            color_scheme: ColorSchemeSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedLargeFile {
    pub path: String,
    pub size_bytes: u64,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetySnapshot {
    pub id: String,
    pub repository_id: String,
    pub repository_name: String,
    pub root_path: String,
    pub common_git_dir: String,
    pub trigger_op: String,
    pub label: String,
    pub branch_name: Option<String>,
    pub head_oid: Option<String>,
    pub git_ref: Option<String>,
    pub tree_oid: Option<String>,
    pub untracked_backup_dir: Option<String>,
    pub untracked_file_count: i64,
    pub untracked_files: Vec<String>,
    pub skipped_large_files: Vec<SkippedLargeFile>,
    pub staged_count: i64,
    pub unstaged_count: i64,
    pub size_bytes: u64,
    pub is_pinned: bool,
    pub expires_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyOverview {
    pub total_snapshots: i64,
    pub pinned_snapshots: i64,
    pub protected_repositories: i64,
    pub total_size_bytes: u64,
    pub retention_days: u64,
    pub max_mb: u64,
    pub allow_force_push: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotRestorePreview {
    pub snapshot: SafetySnapshot,
    pub current_branch: Option<String>,
    pub current_head: Option<String>,
    pub current_dirty_count: i64,
    pub tracked_diff_summary: Vec<String>,
    pub untracked_files_to_restore: Vec<String>,
    pub warnings: Vec<String>,
    pub is_shared_branch_warning: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDiffPayload {
    pub snapshot_id: String,
    pub diff_text: String,
    pub truncated: bool,
    pub untracked_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotCleanupResult {
    pub deleted_count: usize,
    pub freed_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationHistoryItem {
    pub id: String,
    pub repository_id: String,
    pub repository_name: String,
    pub operation_type: String,
    pub args_summary: String,
    pub before_branch: Option<String>,
    pub before_head: Option<String>,
    pub after_branch: Option<String>,
    pub after_head: Option<String>,
    pub snapshot_id: Option<String>,
    pub status: String, // success | failed | aborted
    pub error_message: Option<String>,
    pub duration_ms: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationResult {
    pub success: bool,
    pub operation_type: String,
    pub message: String,
    pub before_branch: Option<String>,
    pub after_branch: Option<String>,
    pub before_head: Option<String>,
    pub after_head: Option<String>,
    pub snapshot_id: Option<String>,
    pub history_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StashItem {
    pub index: usize,
    pub reference: String,
    pub branch: Option<String>,
    pub message: String,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalStashItem {
    pub repository_id: String,
    pub repository_name: String,
    pub index: usize,
    pub reference: String,
    pub branch: Option<String>,
    pub message: String,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRefBadge {
    pub name: String,
    pub short_name: String,
    pub kind: String, // head | local | remote | tag
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitGraphNode {
    pub hash: String,
    pub short_hash: String,
    pub parents: Vec<String>,
    pub refs: Vec<CommitRefBadge>,
    pub author_name: String,
    pub author_email: String,
    pub authored_at: String,
    pub committed_at: String,
    pub subject: String,
    pub is_merge: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitGraphPage {
    pub repository_id: String,
    pub repository_name: String,
    pub current_branch: Option<String>,
    pub head_oid: Option<String>,
    pub nodes: Vec<CommitGraphNode>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchCompareFile {
    pub path: String,
    pub status: String,
    pub insertions: i64,
    pub deletions: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchCompareResult {
    pub base_ref: String,
    pub target_ref: String,
    pub merge_base: Option<String>,
    pub ahead_count: i64,
    pub behind_count: i64,
    pub commits: Vec<CommitGraphNode>,
    pub files: Vec<BranchCompareFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffHunk {
    pub header: String,
    pub old_start: i64,
    pub old_lines: i64,
    pub new_start: i64,
    pub new_lines: i64,
    pub patch: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RichDiffPayload {
    pub title: String,
    pub file_path: Option<String>,
    pub diff_text: String,
    pub truncated: bool,
    pub hunks: Vec<DiffHunk>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictBlock {
    pub index: usize,
    pub start_line: usize,
    pub end_line: usize,
    pub ours_label: String,
    pub theirs_label: String,
    pub ours_text: String,
    pub base_text: Option<String>,
    pub theirs_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictFileDetail {
    pub file_path: String,
    pub raw_content: String,
    pub base_content: Option<String>,
    pub ours_content: Option<String>,
    pub theirs_content: Option<String>,
    pub blocks: Vec<ConflictBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitTagItem {
    pub name: String,
    pub target_hash: String,
    pub short_hash: String,
    pub message: Option<String>,
    pub tagger_name: Option<String>,
    pub created_at: Option<String>,
    pub is_annotated: bool,
}
