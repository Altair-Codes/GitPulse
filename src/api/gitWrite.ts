import { invokeCommand } from "@/api/client";
import type { GitSyncResult, OperationResult, StashItem } from "@/types/ipc";

export const gitWriteApi = {
  stageFiles: (repositoryId: string, paths: string[], all = false) =>
    invokeCommand<OperationResult>("git_stage_files", { repositoryId, paths, all }),

  unstageFiles: (repositoryId: string, paths: string[], all = false) =>
    invokeCommand<OperationResult>("git_unstage_files", { repositoryId, paths, all }),

  commit: (
    repositoryId: string,
    message: string,
    amend = false,
    confirmBranchName?: string | null
  ) =>
    invokeCommand<OperationResult>("git_commit", {
      repositoryId,
      message,
      amend,
      confirmBranchName: confirmBranchName ?? null,
    }),

  switchBranch: (repositoryId: string, branch: string) =>
    invokeCommand<OperationResult>("git_switch_branch", { repositoryId, branch }),

  createBranch: (
    repositoryId: string,
    name: string,
    startPoint?: string | null,
    checkout = true
  ) =>
    invokeCommand<OperationResult>("git_create_branch", {
      repositoryId,
      name,
      startPoint: startPoint ?? null,
      checkout,
    }),

  deleteBranch: (
    repositoryId: string,
    name: string,
    force = false,
    confirmBranchName?: string | null
  ) =>
    invokeCommand<OperationResult>("git_delete_branch", {
      repositoryId,
      name,
      force,
      confirmBranchName: confirmBranchName ?? null,
    }),

  reset: (params: {
    repositoryId: string;
    mode: "soft" | "mixed" | "hard";
    target: string;
    confirmed: boolean;
    confirmBranchName?: string | null;
  }) =>
    invokeCommand<OperationResult>("git_reset", {
      repositoryId: params.repositoryId,
      mode: params.mode,
      target: params.target,
      confirmed: params.confirmed,
      confirmBranchName: params.confirmBranchName ?? null,
    }),

  revertCommit: (repositoryId: string, commitHash: string) =>
    invokeCommand<OperationResult>("git_revert", { repositoryId, commitHash }),

  mergeBranch: (repositoryId: string, sourceBranch: string, noFf = false) =>
    invokeCommand<OperationResult>("git_merge", { repositoryId, sourceBranch, noFf }),

  rebaseBranch: (
    repositoryId: string,
    ontoBranch: string,
    confirmBranchName?: string | null
  ) =>
    invokeCommand<OperationResult>("git_rebase", {
      repositoryId,
      ontoBranch,
      confirmBranchName: confirmBranchName ?? null,
    }),

  cherryPick: (repositoryId: string, commitHash: string) =>
    invokeCommand<OperationResult>("git_cherry_pick", { repositoryId, commitHash }),

  listStashes: (repositoryId: string) =>
    invokeCommand<StashItem[]>("git_list_stashes", { repositoryId }, () => []),

  stashSave: (repositoryId: string, message?: string | null, includeUntracked = true) =>
    invokeCommand<OperationResult>("git_stash_save", {
      repositoryId,
      message: message ?? null,
      includeUntracked,
    }),

  stashPop: (repositoryId: string, index: number) =>
    invokeCommand<OperationResult>("git_stash_pop", { repositoryId, index }),

  stashApply: (repositoryId: string, index: number) =>
    invokeCommand<OperationResult>("git_stash_apply", { repositoryId, index }),

  stashDrop: (repositoryId: string, index: number) =>
    invokeCommand<OperationResult>("git_stash_drop", { repositoryId, index }),

  cleanUntracked: (repositoryId: string, paths: string[], confirmed = true) =>
    invokeCommand<OperationResult>("git_clean_untracked", {
      repositoryId,
      paths,
      confirmed,
    }),

  pull: (repositoryId: string, rebase = false) =>
    invokeCommand<OperationResult>("git_pull", { repositoryId, rebase }),

  syncRepository: (repositoryId: string, rebase = false) =>
    invokeCommand<GitSyncResult>(
      "git_sync_repository",
      { repositoryId, rebase },
      () => ({
        repositoryId,
        status: "up_to_date",
        fetched: true,
        pulled: false,
        pulledCommits: 0,
        aheadCount: 0,
        behindCount: 0,
        message: "已是最新（预览模式）",
        beforeHead: null,
        afterHead: null,
        snapshotId: null,
        historyId: `mock-sync-${Date.now()}`,
      })
    ),

  push: (params: {
    repositoryId: string;
    force?: boolean;
    forceWithLease?: boolean;
    setUpstream?: boolean;
    confirmBranchName?: string | null;
  }) =>
    invokeCommand<OperationResult>("git_push", {
      repositoryId: params.repositoryId,
      force: params.force ?? false,
      forceWithLease: params.forceWithLease ?? false,
      setUpstream: params.setUpstream ?? false,
      confirmBranchName: params.confirmBranchName ?? null,
    }),

  abortOperation: (repositoryId: string) =>
    invokeCommand<OperationResult>("git_abort_operation", { repositoryId }),
};
