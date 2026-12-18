import { browserMock, invokeCommand } from "./client";
import type {
  DashboardSummary,
  DeleteRepositoryRequest,
  DeleteRepositoryResult,
  FetchResult,
  PendingOverview,
  RefreshAllResult,
  RepoDetail,
  RepoGroup,
  RepoListQuery,
  RepoSummary,
  ScanResult,
} from "@/types/ipc";

export const repositoriesApi = {
  getDashboardSummary: () =>
    invokeCommand<DashboardSummary>("get_dashboard_summary", undefined, browserMock.dashboard),

  listRepositories: (query: RepoListQuery = {}) =>
    invokeCommand<RepoSummary[]>("list_repositories", { query }, browserMock.repos),

  getRepositoryDetail: (repoId: string) =>
    invokeCommand<RepoDetail>("get_repository_detail", { repoId }, () =>
      browserMock.repoDetail(repoId)
    ),

  scanRepositories: (paths?: string[]) =>
    invokeCommand<ScanResult>("scan_repositories", { paths: paths ?? null }, () => ({
      scannedDirs: 120,
      discoveredRepos: 4,
      skippedInaccessible: 0,
      markedMissing: 0,
      durationMs: 320,
    })),

  refreshRepository: (repoId: string) =>
    invokeCommand<RepoDetail>("refresh_repository", { repoId }, () =>
      browserMock.repoDetail(repoId)
    ),

  refreshAllRepositories: (repositoryIds?: string[] | null) =>
    invokeCommand<RefreshAllResult>(
      "refresh_all_repositories",
      { repositoryIds: repositoryIds ?? null },
      () => ({
        totalRepos: browserMock.repos().length,
        refreshedRepos: browserMock.repos().length,
        changedRepos: 0,
        removedMissing: 0,
        failedRepos: 0,
        durationMs: 120,
      })
    ),

  manualFetchRepository: (repoId: string) =>
    invokeCommand<FetchResult>("manual_fetch_repository", { repoId }, () => ({
      repositoryId: repoId,
      success: true,
      message: "已完成远端状态同步",
      lastFetchAt: new Date().toISOString(),
    })),

  toggleFavorite: (repoId: string, isFavorite: boolean) =>
    invokeCommand<void>("toggle_repository_favorite", { repoId, isFavorite }, () => undefined),

  togglePinned: (repoId: string, isPinned: boolean) =>
    invokeCommand<void>("toggle_repository_pinned", { repoId, isPinned }, () => undefined),

  setGroup: (repoId: string, groupId: string | null) =>
    invokeCommand<void>("set_repository_group", { repoId, groupId }, () => undefined),

  renameRepository: (repoId: string, customName: string | null) =>
    invokeCommand<void>("rename_repository", { repoId, customName }, () => undefined),

  listGroups: () =>
    invokeCommand<RepoGroup[]>("list_groups", undefined, browserMock.groups),

  createGroup: (name: string, color: string) =>
    invokeCommand<RepoGroup>("create_group", { name, color }, () => ({
      id: `grp-${Date.now()}`,
      name,
      color,
      icon: "folder",
      sortOrder: 99,
      createdAt: new Date().toISOString(),
      repoCount: 0,
    })),

  deleteGroup: (groupId: string) =>
    invokeCommand<void>("delete_group", { groupId }, () => undefined),

  getPendingOverview: () =>
    invokeCommand<PendingOverview>("get_pending_overview", undefined, browserMock.pending),

  pruneMissingRepositories: () =>
    invokeCommand<number>("prune_missing_repositories", undefined, () => 0),

  deleteRepository: (request: DeleteRepositoryRequest) =>
    invokeCommand<DeleteRepositoryResult>("delete_repository", { request }, () => ({
      repositoryId: request.repoId,
      repositoryName: request.confirmName || "repo",
      rootPath: "/mock/repo",
      mode: request.mode,
      deletedDiskPath: request.mode === "record_only" ? null : "/mock/repo",
      addedExclusion: Boolean(request.addToExclusions),
      message: "已执行删除操作（预览模式）",
    })),
};
