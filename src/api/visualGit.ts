import { invokeCommand } from "@/api/client";
import type {
  BranchCompareResult,
  CommitGraphNode,
  CommitGraphPage,
  ConflictFileDetail,
  GitTagItem,
  GlobalStashItem,
  OperationResult,
  RichDiffPayload,
} from "@/types/ipc";

export const visualGitApi = {
  getCommitGraph: (params: {
    repositoryId: string;
    branchFilter?: string | null;
    onlyLocal?: boolean;
    search?: string | null;
    limit?: number;
    offset?: number;
  }) =>
    invokeCommand<CommitGraphPage>(
      "get_commit_graph",
      {
        repositoryId: params.repositoryId,
        branchFilter: params.branchFilter ?? null,
        onlyLocal: params.onlyLocal ?? false,
        search: params.search ?? null,
        limit: params.limit ?? 120,
        offset: params.offset ?? 0,
      },
      () => ({
        repositoryId: params.repositoryId,
        repositoryName: "demo",
        currentBranch: "main",
        headOid: null,
        nodes: [],
        hasMore: false,
      })
    ),

  compareBranches: (repositoryId: string, baseRef: string, targetRef: string) =>
    invokeCommand<BranchCompareResult>("compare_repository_branches", {
      repositoryId,
      baseRef,
      targetRef,
    }),

  getWorkspaceDiff: (repositoryId: string, filePath: string, staged: boolean) =>
    invokeCommand<RichDiffPayload>("get_workspace_diff", {
      repositoryId,
      filePath,
      staged,
    }),

  getRangeDiff: (
    repositoryId: string,
    baseRef: string,
    targetRef: string,
    filePath?: string | null
  ) =>
    invokeCommand<RichDiffPayload>("get_branches_range_diff", {
      repositoryId,
      baseRef,
      targetRef,
      filePath: filePath ?? null,
    }),

  getFileHistory: (repositoryId: string, filePath: string, limit = 50) =>
    invokeCommand<CommitGraphNode[]>(
      "get_repository_file_history",
      { repositoryId, filePath, limit },
      () => []
    ),

  stageHunk: (repositoryId: string, patchText: string, reverse = false) =>
    invokeCommand<OperationResult>("git_stage_hunk", {
      repositoryId,
      patchText,
      reverse,
    }),

  discardHunk: (repositoryId: string, patchText: string) =>
    invokeCommand<OperationResult>("git_discard_hunk", {
      repositoryId,
      patchText,
    }),

  discardFile: (repositoryId: string, filePath: string) =>
    invokeCommand<OperationResult>("git_discard_file", {
      repositoryId,
      filePath,
    }),

  listConflictFiles: (repositoryId: string) =>
    invokeCommand<string[]>("list_repository_conflicts", { repositoryId }, () => []),

  getConflictDetail: (repositoryId: string, filePath: string) =>
    invokeCommand<ConflictFileDetail>("get_repository_conflict_detail", {
      repositoryId,
      filePath,
    }),

  resolveConflict: (
    repositoryId: string,
    filePath: string,
    resolvedContent: string,
    markStaged = true
  ) =>
    invokeCommand<OperationResult>("resolve_repository_conflict", {
      repositoryId,
      filePath,
      resolvedContent,
      markStaged,
    }),

  listTags: (repositoryId: string) =>
    invokeCommand<GitTagItem[]>("git_list_tags", { repositoryId }, () => []),

  createTag: (
    repositoryId: string,
    name: string,
    target?: string | null,
    message?: string | null
  ) =>
    invokeCommand<OperationResult>("git_create_tag", {
      repositoryId,
      name,
      target: target ?? null,
      message: message ?? null,
    }),

  deleteTag: (repositoryId: string, name: string) =>
    invokeCommand<OperationResult>("git_delete_tag", { repositoryId, name }),

  listAllStashes: () =>
    invokeCommand<GlobalStashItem[]>("list_all_stashes", undefined, () => []),
};
