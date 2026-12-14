# GitPulse 前后端统一 IPC 契约

所有 Rust `#[tauri::command]` 统一返回 `Result<T, AppError>`，前端 TS 定义位于 `src/types/ipc.ts`。

## 1. Commands（Invoke）

### 仓库、分组与扫描
- `get_dashboard_summary() -> DashboardSummary`
- `list_repositories(query: RepoListQuery) -> RepoSummary[]`
- `get_repository_detail(repoId: string) -> RepoDetail`
- `scan_repositories(paths?: string[]) -> ScanResult`
- `refresh_repository(repoId: string) -> RepoDetail`
- `manual_fetch_repository(repoId: string) -> FetchResult`
- `toggle_repository_favorite(repoId: string, isFavorite: boolean) -> void`
- `toggle_repository_pinned(repoId: string, isPinned: boolean) -> void`
- `set_repository_group(repoId: string, groupId: string | null) -> void`
- `list_groups() -> RepoGroup[]`
- `create_group(name: string, color: string) -> RepoGroup`
- `delete_group(groupId: string) -> void`

### 提交时间线、变更文件与 Diff
- `list_commits(query: TimelineQuery) -> TimelinePage`
- `list_git_events(query: EventQuery) -> GitEvent[]`
- `get_commit_detail(commitId: string) -> CommitDetail`
- `get_commit_file_diff(repoId: string, commitHash: string, filePath?: string) -> DiffPayload`

### 分支、Worktree 与统计
- `list_branches(query: BranchQuery) -> BranchItem[]`
- `list_worktrees(repoId?: string) -> WorktreeGroup[]`
- `get_pending_overview() -> PendingOverview`
- `get_statistics(days: number) -> StatisticsSummary`

### 监听、平台能力、外部工具与设置
- `get_watcher_status() -> WatcherStatus`
- `set_watcher_paused(paused: boolean) -> WatcherStatus`
- `set_active_repository_watch(repoId: string | null) -> void`
- `get_platform_capabilities() -> PlatformCapabilities`
- `set_vibrancy_preference(mode: VibrancyMode) -> PlatformCapabilities`
- `detect_external_tools() -> ExternalTool[]`
- `open_in_external_tool(repoPath: string, toolId: string, customCommand?: string) -> void`
- `detect_default_scan_paths() -> SuggestedScanPath[]`
- `get_app_settings() -> AppSettings`
- `update_app_settings(patch: Partial<AppSettings>) -> AppSettings`
- `list_scan_paths() -> ScanPath[]`
- `add_scan_path(path: string, maxDepth?: number) -> ScanPath`
- `remove_scan_path(id: string) -> void`
- `list_scan_exclusions() -> ScanExclusion[]`
- `add_scan_exclusion(pattern: string) -> ScanExclusion`
- `toggle_scan_exclusion(id: string, enabled: boolean) -> void`
- `complete_onboarding(selectedPaths: string[]) -> ScanResult`

### 一键同步与批量同步
- `git_sync_repository(repositoryId: string, rebase?: boolean) -> GitSyncResult`
- `sync_all_repositories(repositoryIds?: string[] | null, pullRebase?: boolean, maxConcurrency?: number) -> BatchJobSummary`

## 2. Events（Rust -> Frontend）

- `gitpulse://scan-progress` -> `{ phase: string, scannedDirs: number, foundRepos: number, currentPath: string }`
- `gitpulse://repositories-changed` -> `{ repositoryIds: string[], reason: string }`
- `gitpulse://timeline-updated` -> `{ repositoryId: string, newCommitCount: number }`
- `gitpulse://watcher-state` -> `WatcherStatus`
- `gitpulse://platform-capabilities` -> `PlatformCapabilities`
- `gitpulse://navigate` -> `{ route: string }`（托盘菜单触发页面跳转）
- `gitpulse://batch-progress` -> `BatchProgressPayload`（批量操作及全局一键同步实时进度）
