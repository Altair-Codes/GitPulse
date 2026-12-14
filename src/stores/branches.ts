import { defineStore } from "pinia";
import { ref } from "vue";
import { branchesApi } from "@/api/branches";
import type { BranchItem, BranchQuery, WorktreeGroup } from "@/types/ipc";

export const useBranchesStore = defineStore("branches", () => {
  const branches = ref<BranchItem[]>([]);
  const worktreeGroups = ref<WorktreeGroup[]>([]);
  const loadingBranches = ref(false);
  const loadingWorktrees = ref(false);
  const onlyExtraWorktrees = ref(true);

  const query = ref<BranchQuery>({
    search: "",
    filter: "all",
    includeRemote: false,
  });

  async function loadBranches(patch?: Partial<BranchQuery>) {
    if (patch) {
      query.value = { ...query.value, ...patch };
    }
    loadingBranches.value = true;
    try {
      branches.value = await branchesApi.listBranches(query.value);
    } finally {
      loadingBranches.value = false;
    }
  }

  async function loadWorktrees(repoId?: string | null) {
    loadingWorktrees.value = true;
    try {
      worktreeGroups.value = await branchesApi.listWorktrees(
        repoId,
        onlyExtraWorktrees.value
      );
    } finally {
      loadingWorktrees.value = false;
    }
  }

  return {
    branches,
    worktreeGroups,
    loadingBranches,
    loadingWorktrees,
    onlyExtraWorktrees,
    query,
    loadBranches,
    loadWorktrees,
  };
});
