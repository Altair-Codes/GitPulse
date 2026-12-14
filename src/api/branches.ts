import { browserMock, invokeCommand } from "./client";
import type { BranchItem, BranchQuery, WorktreeGroup } from "@/types/ipc";

export const branchesApi = {
  listBranches: (query: BranchQuery = {}) =>
    invokeCommand<BranchItem[]>("list_branches", { query }, browserMock.branches),

  listWorktrees: (repoId?: string | null, onlyExtra = true) =>
    invokeCommand<WorktreeGroup[]>(
      "list_worktrees",
      { repoId: repoId ?? null, onlyExtra },
      browserMock.worktrees
    ),
};
