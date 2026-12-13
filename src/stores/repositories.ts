import { defineStore } from "pinia";
import { ref } from "vue";
import { repositoriesApi } from "@/api/repositories";
import { watcherApi } from "@/api/watcher";
import { pushToast } from "@/composables/useToast";
import type {
  DashboardSummary,
  PendingOverview,
  RepoDetail,
  RepoGroup,
  RepoListQuery,
  RepoSummary,
} from "@/types/ipc";

export const useRepositoriesStore = defineStore("repositories", () => {
  const dashboard = ref<DashboardSummary>({
    totalRepositories: 0,
    todayCommits: 0,
    dirtyRepositories: 0,
    unpushedRepositories: 0,
    anomalyRepositories: 0,
    activeWorktrees: 0,
    recentRepositories: [],
  });
  const repositories = ref<RepoSummary[]>([]);
  const groups = ref<RepoGroup[]>([]);
  const pending = ref<PendingOverview>({ dirty: [], unpushed: [], anomalies: [] });

  const selectedRepoId = ref<string | null>(null);
  const selectedDetail = ref<RepoDetail | null>(null);
  const detailExpanded = ref(false);
  const loadingList = ref(false);
  const loadingDetail = ref(false);
  const fetchingRemote = ref(false);

  const activeQuery = ref<RepoListQuery>({
    search: "",
    groupId: null,
    statusFilter: "all",
    repoType: "all",
    sortBy: "last_commit_at",
  });

  async function loadDashboard() {
    dashboard.value = await repositoriesApi.getDashboardSummary();
  }

  async function loadGroups() {
    groups.value = await repositoriesApi.listGroups();
  }

  async function loadRepositories(patch?: Partial<RepoListQuery>) {
    if (patch) {
      activeQuery.value = { ...activeQuery.value, ...patch };
    }
    loadingList.value = true;
    try {
      repositories.value = await repositoriesApi.listRepositories(activeQuery.value);
    } finally {
      loadingList.value = false;
    }
  }

  async function loadPending() {
    pending.value = await repositoriesApi.getPendingOverview();
  }

  async function openRepoDetail(repoId: string) {
    selectedRepoId.value = repoId;
    loadingDetail.value = true;
    try {
      await watcherApi.setActiveRepository(repoId).catch(() => {});
      selectedDetail.value = await repositoriesApi.getRepositoryDetail(repoId);
    } finally {
      loadingDetail.value = false;
    }
  }

  async function closeRepoDetail() {
    selectedRepoId.value = null;
    selectedDetail.value = null;
    detailExpanded.value = false;
    await watcherApi.setActiveRepository(null).catch(() => {});
  }

  async function refreshSelectedRepo() {
    if (!selectedRepoId.value) return;
    loadingDetail.value = true;
    try {
      selectedDetail.value = await repositoriesApi.refreshRepository(selectedRepoId.value);
      await Promise.all([loadDashboard(), loadRepositories(), loadPending()]);
    } finally {
      loadingDetail.value = false;
    }
  }

  async function manualFetchSelectedRepo() {
    if (!selectedRepoId.value || fetchingRemote.value) return;
    fetchingRemote.value = true;
    try {
      const res = await repositoriesApi.manualFetchRepository(selectedRepoId.value);
      if (res.success) {
        pushToast("远端状态已更新", "success", res.message);
        await refreshSelectedRepo();
      } else {
        pushToast("远端检查未完成", "warning", res.message);
      }
    } finally {
      fetchingRemote.value = false;
    }
  }

  async function toggleFavorite(repo: RepoSummary) {
    const next = !repo.isFavorite;
    await repositoriesApi.toggleFavorite(repo.id, next);
    repo.isFavorite = next;
    if (selectedDetail.value?.summary.id === repo.id) {
      selectedDetail.value.summary.isFavorite = next;
    }
  }

  async function togglePinned(repo: RepoSummary) {
    const next = !repo.isPinned;
    await repositoriesApi.togglePinned(repo.id, next);
    repo.isPinned = next;
    await loadRepositories();
    await loadDashboard();
  }

  async function assignGroup(repoId: string, groupId: string | null) {
    await repositoriesApi.setGroup(repoId, groupId);
    await Promise.all([loadGroups(), loadRepositories(), loadDashboard()]);
    if (selectedRepoId.value === repoId) {
      selectedDetail.value = await repositoriesApi.getRepositoryDetail(repoId);
    }
  }

  async function createGroup(name: string, color = "teal") {
    const created = await repositoriesApi.createGroup(name, color);
    await loadGroups();
    return created;
  }

  async function deleteGroup(groupId: string) {
    await repositoriesApi.deleteGroup(groupId);
    await Promise.all([loadGroups(), loadRepositories()]);
  }

  return {
    dashboard,
    repositories,
    groups,
    pending,
    selectedRepoId,
    selectedDetail,
    detailExpanded,
    loadingList,
    loadingDetail,
    fetchingRemote,
    activeQuery,
    loadDashboard,
    loadGroups,
    loadRepositories,
    loadPending,
    openRepoDetail,
    closeRepoDetail,
    refreshSelectedRepo,
    manualFetchSelectedRepo,
    toggleFavorite,
    togglePinned,
    assignGroup,
    createGroup,
    deleteGroup,
  };
});
