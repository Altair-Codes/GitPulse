export type RepoType =
  | "normal"
  | "worktree"
  | "submodule"
  | "nested"
  | "bare"
  | "unborn";

export interface WorkspaceFileItem {
  path: string;
  state: "staged" | "unstaged" | "untracked" | "conflicted";
  statusCode: string;
}

export interface RepoTag {
  id: string;
  name: string;
  color: string;
  source: "manual" | "auto" | "defined";
}

export interface ClassificationRule {
  id: string;
  name: string;
  enabled: boolean;
  priority: number;
  matchType: "path_contains" | "name_regex" | "remote_contains" | "marker_file";
  pattern: string;
  targetGroupId: string | null;
  targetTagName: string | null;
  targetTagColor: string;
  isBuiltin: boolean;
  createdAt: string;
}

export interface ClassificationRuleInput {
  id?: string | null;
  name: string;
  enabled: boolean;
  priority: number;
  matchType: "path_contains" | "name_regex" | "remote_contains" | "marker_file";
  pattern: string;
  targetGroupId?: string | null;
  targetTagName?: string | null;
  targetTagColor?: string | null;
}

export interface ClassificationPreviewItem {
  repositoryId: string;
  repositoryName: string;
  rootPath: string;
  currentGroupId: string | null;
  currentGroupName: string | null;
  proposedGroupId: string | null;
  proposedGroupName: string | null;
  groupLocked: boolean;
  groupSkippedByLock: boolean;
  currentTags: RepoTag[];
  proposedTags: string[];
  matchedRuleNames: string[];
}

export interface ClassificationPreview {
  totalRepositories: number;
  willUpdateGroups: number;
  lockedGroupSkips: number;
  willUpdateTags: number;
  items: ClassificationPreviewItem[];
}

export interface ClassificationApplyResult {
  updatedGroups: number;
  updatedTags: number;
  skippedLocked: number;
}

export interface DiagnosticLogItem {
  id: string;
  level: string;
  category: string;
  repositoryId: string | null;
  repositoryName: string | null;
  message: string;
  durationMs: number | null;
  createdAt: string;
}

export interface FailedRepoInfo {
  id: string;
  name: string;
  rootPath: string;
  isMissing: boolean;
  isAccessible: boolean;
  accessError: string | null;
}

export interface DiagnosticsSnapshot {
  paused: boolean;
  totalWatchedGit: number;
  activeWorkspaceWatches: number;
  activeGitProcesses: number;
  lastSyncAt: string | null;
  lastScanDurationMs: number;
  dbSizeBytes: number;
  totalRepositories: number;
  failedRepositories: FailedRepoInfo[];
  recentLogs: DiagnosticLogItem[];
}

export interface RepoGroup {
  id: string;
  name: string;
  color: string;
  icon: string;
  sortOrder: number;
  createdAt: string;
  repoCount: number;
}

export interface RepoStatus {
  repositoryId: string;
  currentBranch: string | null;
  headOid: string | null;
  isDetached: boolean;
  upstreamBranch: string | null;
  aheadCount: number;
  behindCount: number;
  stagedCount: number;
  unstagedCount: number;
  untrackedCount: number;
  conflictedCount: number;
  isMerging: boolean;
  isRebasing: boolean;
  isCherryPicking: boolean;
  lastFetchAt: string | null;
  latestCommitHash: string | null;
  latestCommitMessage: string | null;
  latestCommitAuthor: string | null;
  workspaceItems: WorkspaceFileItem[];
  updatedAt: string;
}

export interface RepoSummary {
  id: string;
  name: string;
  customName: string | null;
  rootPath: string;
  gitDir: string;
  commonGitDir: string;
  repoType: RepoType;
  remoteUrlSanitized: string | null;
  remotePlatform: string | null;
  groupId: string | null;
  groupName: string | null;
  groupLocked: boolean;
  isFavorite: boolean;
  isPinned: boolean;
  isMissing: boolean;
  isAccessible: boolean;
  accessError: string | null;
  lastCommitAt: string | null;
  lastActivityAt: string | null;
  lastModifiedAt: string | null;
  lastScannedAt: string;
  watchTier: string;
  status: RepoStatus;
  worktreeCount: number;
  branchCount: number;
  tags: RepoTag[];
  branchBadges: CommitRefBadge[];
}

export interface BranchItem {
  id: string;
  repositoryId: string;
  repositoryName: string | null;
  name: string;
  isRemote: boolean;
  isCurrent: boolean;
  upstream: string | null;
  headOid: string | null;
  ahead: number;
  behind: number;
  lastCommitAt: string | null;
  lastCommitSubject: string | null;
  agentHint: string | null;
}

export interface CommitItem {
  id: string;
  repositoryId: string;
  repositoryName: string;
  commonGitDir: string;
  commitHash: string;
  shortHash: string;
  authorName: string;
  authorEmail: string;
  authoredAt: string;
  committedAt: string;
  subject: string;
  body: string;
  branchHint: string | null;
  filesChanged: number;
  insertions: number;
  deletions: number;
  sourceHint: string | null;
  parentHashes: string;
  isMerge: boolean;
  originKind: "local_unpushed" | "local_synced" | "remote_fetched" | "imported" | string;
  effectiveFilesChanged: number;
  effectiveInsertions: number;
  effectiveDeletions: number;
  isOutlier: boolean;
}

export interface CommitFileItem {
  id: string;
  commitId: string;
  filePath: string;
  status: string;
  insertions: number;
  deletions: number;
  isGenerated: boolean;
}

export interface CommitDetail {
  commit: CommitItem;
  files: CommitFileItem[];
}

export interface DiffPayload {
  commitHash: string;
  filePath: string | null;
  diffText: string;
  truncated: boolean;
}

export interface GitEventItem {
  id: string;
  repositoryId: string;
  repositoryName: string;
  eventType: string;
  refName: string | null;
  commitHash: string | null;
  summary: string;
  occurredAt: string;
}

export interface WorktreeItem {
  id: string;
  repositoryId: string;
  commonGitDir: string;
  worktreePath: string;
  branch: string | null;
  headOid: string | null;
  isMain: boolean;
  isDetached: boolean;
  isBare: boolean;
  isLocked: boolean;
  isPrunable: boolean;
  dirtyCount: number;
  agentHint: string | null;
  updatedAt: string;
}

export interface WorktreeGroup {
  commonGitDir: string;
  repositoryId: string;
  repositoryName: string;
  items: WorktreeItem[];
}

export interface RepoDetail {
  summary: RepoSummary;
  branches: BranchItem[];
  recentCommits: CommitItem[];
  worktrees: WorktreeItem[];
  recentEvents: GitEventItem[];
}

export interface DashboardSummary {
  totalRepositories: number;
  todayCommits: number;
  dirtyRepositories: number;
  unpushedRepositories: number;
  anomalyRepositories: number;
  activeWorktrees: number;
  recentRepositories: RepoSummary[];
}

export interface RepoListQuery {
  search?: string | null;
  groupId?: string | null;
  tagId?: string | null;
  statusFilter?: string | null;
  repoType?: string | null;
  sortBy?: "last_commit_at" | "last_activity_at" | "last_modified_at" | "name";
  limit?: number | null;
}

export interface TimelineQuery {
  search?: string | null;
  repositoryId?: string | null;
  branch?: string | null;
  author?: string | null;
  onlyLocalUnpushed?: boolean;
  originKind?: string | null;
  excludeMerges?: boolean;
  rangeDays?: number | null;
  limit?: number;
  offset?: number;
}

export interface TimelinePage {
  items: CommitItem[];
  total: number;
  hasMore: boolean;
}

export interface BranchQuery {
  search?: string | null;
  filter?: "all" | "ahead" | "behind" | "no_upstream" | "agent";
  includeRemote?: boolean;
}

export interface PendingOverview {
  dirty: RepoSummary[];
  unpushed: RepoSummary[];
  anomalies: RepoSummary[];
}

export interface NamedCount {
  name: string;
  count: number;
}

export interface HeatmapDayPoint {
  date: string;
  commits: number;
  insertions: number;
  deletions: number;
  effectiveInsertions: number;
  effectiveDeletions: number;
}

export interface DailyCommitPoint {
  date: string;
  commits: number;
  filesChanged: number;
  insertions: number;
  deletions: number;
  effectiveInsertions: number;
  effectiveDeletions: number;
}

export interface RepoActivityStat {
  repositoryId: string;
  repositoryName: string;
  commits: number;
  filesChanged: number;
  insertions: number;
  deletions: number;
  effectiveInsertions: number;
  effectiveDeletions: number;
}

export interface StatisticsSummary {
  days: number;
  activeProjects: number;
  totalCommits: number;
  totalFilesChanged: number;
  totalInsertions: number;
  totalDeletions: number;
  effectiveFilesChanged: number;
  effectiveInsertions: number;
  effectiveDeletions: number;
  effectiveNetLines: number;
  rawInsertions: number;
  rawDeletions: number;
  outlierCommitCount: number;
  mergeCommitCount: number;
  commitTypeBreakdown: NamedCount[];
  originBreakdown: NamedCount[];
  heatmapSeries: HeatmapDayPoint[];
  dailySeries: DailyCommitPoint[];
  topRepositories: RepoActivityStat[];
}

export interface ScanPath {
  id: string;
  path: string;
  enabled: boolean;
  maxDepth: number;
  createdAt: string;
}

export interface SuggestedScanPath {
  path: string;
  label: string;
  exists: boolean;
  recommended: boolean;
}

export interface ScanExclusion {
  id: string;
  pattern: string;
  isDefault: boolean;
  enabled: boolean;
}

export interface ScanResult {
  scannedDirs: number;
  discoveredRepos: number;
  skippedInaccessible: number;
  markedMissing: number;
  durationMs: number;
}

export interface FetchResult {
  repositoryId: string;
  success: boolean;
  message: string;
  lastFetchAt: string | null;
}

export interface RefreshAllResult {
  totalRepos: number;
  refreshedRepos: number;
  changedRepos: number;
  removedMissing: number;
  failedRepos: number;
  durationMs: number;
}

export type DeleteRepositoryMode = "record_only" | "delete_git_only" | "delete_folder";

export interface DeleteRepositoryRequest {
  repoId: string;
  mode: DeleteRepositoryMode;
  confirmName: string;
  confirmedTwice: boolean;
  addToExclusions?: boolean;
}

export interface DeleteRepositoryResult {
  repositoryId: string;
  repositoryName: string;
  rootPath: string;
  mode: DeleteRepositoryMode;
  deletedDiskPath: string | null;
  addedExclusion: boolean;
  message: string;
}

export interface WatcherStatus {
  paused: boolean;
  totalWatchedGit: number;
  activeWorkspaceWatches: number;
  lastSyncAt: string | null;
  pollIntervalSecs: number;
}

export type ThemeMode = "system" | "light" | "dark";
export type LayoutDensity = "compact" | "normal" | "relaxed";
export type VibrancyMode = "auto" | "enabled" | "disabled";

export interface PlatformCapabilities {
  os: string;
  supportsVibrancy: boolean;
  reduceTransparency: boolean;
  vibrancyActive: boolean;
  gitAvailable: boolean;
  gitVersion: string | null;
}

export interface ExternalTool {
  id: string;
  name: string;
  kind: "file_manager" | "terminal" | "ide" | "ai_cli";
  available: boolean;
  executable: string | null;
}

export interface ColorSchemeSettings {
  pathColor: string;
  branchCurrentColor: string;
  branchLocalColor: string;
  branchRemoteColor: string;
  commitConventionEnabled: boolean;
  commitFeatColor: string;
  commitFixColor: string;
  commitRefactorColor: string;
  commitPerfColor: string;
  commitDocsColor: string;
  commitChoreColor: string;
  commitStyleColor: string;
  commitTestColor: string;
  commitMergeColor: string;
}

export interface CommitConventionRule {
  id: string;
  prefix: string;
  label: string;
  description: string;
  example: string;
  template: string;
  scopes: string[];
  color: string | null;
  enabled: boolean;
}

export interface AppSettings {
  theme: ThemeMode;
  themePreset: string;
  layoutDensity: LayoutDensity;
  vibrancyMode: VibrancyMode;
  pollIntervalSecs: number;
  debounceMs: number;
  activeWorkspaceLimit: number;
  closeToTray: boolean;
  launchAtLogin: boolean;
  notificationsEnabled: boolean;
  doNotDisturb: boolean;
  notifyOnCommit: boolean;
  notifyOnBranchChange: boolean;
  notifyOnAnomaly: boolean;
  preferredTerminal: string;
  preferredIde: string;
  customCliCommand: string;
  onboardingCompleted: boolean;
  allowForcePush: boolean;
  snapshotRetentionDays: number;
  snapshotMaxMb: number;
  protectedBranches: string[];
  colorScheme: ColorSchemeSettings;
  commitConventions: CommitConventionRule[];
  commitGuidelineNotes: string;
}

export interface ScanProgressPayload {
  phase: string;
  scannedDirs: number;
  foundRepos: number;
  currentPath: string;
}

export interface SkippedLargeFile {
  path: string;
  sizeBytes: number;
  reason: string;
}

export interface SafetySnapshot {
  id: string;
  repositoryId: string;
  repositoryName: string;
  rootPath: string;
  commonGitDir: string;
  triggerOp: string;
  label: string;
  branchName: string | null;
  headOid: string | null;
  gitRef: string | null;
  treeOid: string | null;
  untrackedBackupDir: string | null;
  untrackedFileCount: number;
  untrackedFiles: string[];
  skippedLargeFiles: SkippedLargeFile[];
  stagedCount: number;
  unstagedCount: number;
  sizeBytes: number;
  isPinned: boolean;
  expiresAt: string | null;
  createdAt: string;
}

export interface SafetyOverview {
  totalSnapshots: number;
  pinnedSnapshots: number;
  protectedRepositories: number;
  totalSizeBytes: number;
  retentionDays: number;
  maxMb: number;
  allowForcePush: boolean;
}

export interface SnapshotRestorePreview {
  snapshot: SafetySnapshot;
  currentBranch: string | null;
  currentHead: string | null;
  currentDirtyCount: number;
  trackedDiffSummary: string[];
  untrackedFilesToRestore: string[];
  warnings: string[];
  isSharedBranchWarning: boolean;
}

export interface SnapshotDiffPayload {
  snapshotId: string;
  diffText: string;
  truncated: boolean;
  untrackedFiles: string[];
}

export interface SnapshotCleanupResult {
  deletedCount: number;
  freedBytes: number;
}

export interface OperationHistoryItem {
  id: string;
  repositoryId: string;
  repositoryName: string;
  operationType: string;
  argsSummary: string;
  beforeBranch: string | null;
  beforeHead: string | null;
  afterBranch: string | null;
  afterHead: string | null;
  snapshotId: string | null;
  status: "success" | "failed" | "aborted" | string;
  errorMessage: string | null;
  durationMs: number;
  createdAt: string;
}

export interface OperationResult {
  success: boolean;
  operationType: string;
  message: string;
  beforeBranch: string | null;
  afterBranch: string | null;
  beforeHead: string | null;
  afterHead: string | null;
  snapshotId: string | null;
  historyId: string;
}

export interface GitSyncResult {
  repositoryId: string;
  status: "pulled" | "up_to_date" | "fetched_only" | "skipped" | string;
  fetched: boolean;
  pulled: boolean;
  pulledCommits: number;
  aheadCount: number;
  behindCount: number;
  message: string;
  beforeHead: string | null;
  afterHead: string | null;
  snapshotId: string | null;
  historyId: string;
}

export interface StashItem {
  index: number;
  reference: string;
  branch: string | null;
  message: string;
  createdAt: string | null;
}

export interface GlobalStashItem {
  repositoryId: string;
  repositoryName: string;
  index: number;
  reference: string;
  branch: string | null;
  message: string;
  createdAt: string | null;
}

export interface CommitRefBadge {
  name: string;
  shortName: string;
  kind: "head" | "local" | "remote" | "tag" | string;
  isCurrent: boolean;
}

export interface CommitGraphNode {
  hash: string;
  shortHash: string;
  parents: string[];
  refs: CommitRefBadge[];
  authorName: string;
  authorEmail: string;
  authoredAt: string;
  committedAt: string;
  subject: string;
  isMerge: boolean;
}

export interface CommitGraphPage {
  repositoryId: string;
  repositoryName: string;
  currentBranch: string | null;
  headOid: string | null;
  nodes: CommitGraphNode[];
  hasMore: boolean;
}

export interface BranchCompareFile {
  path: string;
  status: string;
  insertions: number;
  deletions: number;
}

export interface BranchCompareResult {
  baseRef: string;
  targetRef: string;
  mergeBase: string | null;
  aheadCount: number;
  behindCount: number;
  commits: CommitGraphNode[];
  files: BranchCompareFile[];
}

export interface DiffHunk {
  header: string;
  oldStart: number;
  oldLines: number;
  newStart: number;
  newLines: number;
  patch: string;
  lines: string[];
}

export interface RichDiffPayload {
  title: string;
  filePath: string | null;
  diffText: string;
  truncated: boolean;
  hunks: DiffHunk[];
}

export interface ConflictBlock {
  index: number;
  startLine: number;
  endLine: number;
  oursLabel: string;
  theirsLabel: string;
  oursText: string;
  baseText: string | null;
  theirsText: string;
}

export interface ConflictFileDetail {
  filePath: string;
  rawContent: string;
  baseContent: string | null;
  oursContent: string | null;
  theirsContent: string | null;
  blocks: ConflictBlock[];
}

export interface GitTagItem {
  name: string;
  targetHash: string;
  shortHash: string;
  message: string | null;
  taggerName: string | null;
  createdAt: string | null;
  isAnnotated: boolean;
}

// =========================================================================
// Phase 4 (v0.5.0): Batch Repository Operations & Custom Release Pipelines
// =========================================================================

export type BatchOperationType =
  | "fetch"
  | "pull"
  | "sync"
  | "push"
  | "switch_branch"
  | "create_branch"
  | "snapshot"
  | "health_check";

export interface BatchOperationParams {
  operationType: BatchOperationType | string;
  repositoryIds: string[];
  branchName?: string | null;
  startPoint?: string | null;
  checkoutAfterCreate?: boolean | null;
  pullRebase?: boolean | null;
  setUpstream?: boolean | null;
  snapshotLabel?: string | null;
  maxConcurrency?: number | null;
}

export interface BatchPreviewItem {
  repositoryId: string;
  repositoryName: string;
  currentBranch: string | null;
  commonGitDir: string;
  readiness: "ready" | "warning" | "skip" | string;
  reason: string;
  isProtectedBranch: boolean;
  aheadCount: number;
  behindCount: number;
  dirtyCount: number;
}

export interface BatchPreviewResult {
  operationType: string;
  totalCount: number;
  readyCount: number;
  warningCount: number;
  skipCount: number;
  hasProtectedBranchTarget: boolean;
  items: BatchPreviewItem[];
}

export interface BatchJobItemResult {
  id: string;
  jobId: string;
  repositoryId: string;
  repositoryName: string;
  status: "pending" | "running" | "succeeded" | "skipped" | "failed" | "cancelled" | string;
  message: string;
  snapshotId: string | null;
  durationMs: number;
  createdAt: string;
}

export interface BatchJobSummary {
  id: string;
  operationType: string;
  status: "running" | "completed" | "partial_failed" | "cancelled" | string;
  totalCount: number;
  succeededCount: number;
  skippedCount: number;
  failedCount: number;
  cancelledCount: number;
  durationMs: number;
  createdAt: string;
  finishedAt: string | null;
  items: BatchJobItemResult[];
}

export interface BatchProgressPayload {
  jobId: string;
  operationType: string;
  status: string;
  totalCount: number;
  completedCount: number;
  succeededCount: number;
  skippedCount: number;
  failedCount: number;
  cancelledCount: number;
  latestItem: BatchJobItemResult | null;
}

export interface HealthCheckIssue {
  code: string;
  severity: "error" | "warning" | "info" | string;
  title: string;
  detail: string;
}

export interface RepoHealthReport {
  repositoryId: string;
  repositoryName: string;
  rootPath: string;
  currentBranch: string | null;
  healthStatus: "healthy" | "warning" | "critical" | string;
  issues: HealthCheckIssue[];
}

export interface BatchHealthCheckResult {
  totalChecked: number;
  healthyCount: number;
  warningCount: number;
  criticalCount: number;
  reports: RepoHealthReport[];
}

export interface PipelineStageConfig {
  id: string;
  name: string;
  sourceBranch: string;
  targetBranch: string;
  noFf: boolean;
  pushAfterMerge: boolean;
  requireCleanWorkspace: boolean;
  requireSourcePushed: boolean;
  createSnapshotBefore: boolean;
}

export interface ReleasePipeline {
  id: string;
  name: string;
  description: string;
  repositoryIds: string[];
  stages: PipelineStageConfig[];
  createdAt: string;
  updatedAt: string;
}

export interface SaveReleasePipelineInput {
  id?: string | null;
  name: string;
  description: string;
  repositoryIds: string[];
  stages: PipelineStageConfig[];
}

export interface PipelineRepoPreflight {
  repositoryId: string;
  repositoryName: string;
  currentBranch: string | null;
  sourceExists: boolean;
  targetExists: boolean;
  dirtyCount: number;
  sourceAheadOfTarget: number;
  sourceUnpushed: number;
  targetBehindRemote: number;
  changedFilesCount: number;
  commitSubjects: string[];
  mergeConflictLikely: boolean | null;
  conflictFiles: string[];
  isProtectedTarget: boolean;
  readiness: "ready" | "warning" | "blocked" | "noop" | string;
  blockers: string[];
}

export interface PipelinePreflightResult {
  pipelineId: string;
  pipelineName: string;
  stage: PipelineStageConfig;
  totalCount: number;
  readyCount: number;
  noopCount: number;
  blockedCount: number;
  requiresProtectedConfirm: boolean;
  protectedTargets: string[];
  items: PipelineRepoPreflight[];
}

export interface PipelineRepoRunResult {
  repositoryId: string;
  repositoryName: string;
  status: "succeeded" | "skipped" | "failed" | "conflict" | string;
  message: string;
  snapshotId: string | null;
  mergedCommits: number;
  pushed: boolean;
  durationMs: number;
}

export interface PipelineRunRecord {
  id: string;
  pipelineId: string;
  pipelineName: string;
  stageName: string;
  sourceBranch: string;
  targetBranch: string;
  status: "running" | "completed" | "partial_failed" | "cancelled" | string;
  totalCount: number;
  succeededCount: number;
  skippedCount: number;
  failedCount: number;
  results: PipelineRepoRunResult[];
  durationMs: number;
  createdAt: string;
  finishedAt: string | null;
}

export interface PipelineProgressPayload {
  runId: string;
  pipelineId: string;
  stageName: string;
  totalCount: number;
  completedCount: number;
  latestResult: PipelineRepoRunResult | null;
}
