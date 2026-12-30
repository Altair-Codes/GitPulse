import { defineStore } from "pinia";
import { ref } from "vue";
import { formatErrorMessage } from "@/api/client";
import { gitWriteApi } from "@/api/gitWrite";
import { repositoriesApi } from "@/api/repositories";
import { classificationApi } from "@/api/classification";
import { watcherApi } from "@/api/watcher";
import { pushToast } from "@/composables/useToast";
import { useAppStore } from "@/stores/app";
import { useSafetyStore } from "@/stores/safety";
import { useStatisticsStore } from "@/stores/statistics";
import { useTimelineStore } from "@/stores/timeline";
import type {
  DashboardSummary,
  DeleteRepositoryRequest,
  DeleteRepositoryResult,
  GitSyncResult,
  PendingOverview,
  RefreshAllResult,
  RepoDetail,
  RepoGroup,
  RepoListQuery,
  RepoSummary,
  RepoTag,
} from "@/types/ipc";

const DRAWER_WIDTH_KEY = "gp-drawer-width-v2";

function loadInitialDrawerWidth(): number {
  if (typeof localStorage === "undefined") return 520;
  const savedV2 = Number(localStorage.getItem(DRAWER_WIDTH_KEY));
  if (!Number.isNaN(savedV2) && savedV2 >= 400 && savedV2 <= 980) {
    return savedV2;
  }
  const legacy = Number(localStorage.getItem("gp-drawer-width"));
  if (!Number.isNaN(legacy) && legacy > 520 && legacy <= 980) {
    return legacy;
  }
  return 520;
}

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
  const tags = ref<RepoTag[]>([]);
  const pending = ref<PendingOverview>({ dirty: [], unpushed: [], anomalies: [] });

  const selectedRepoId = ref<string | null>(null);
  const selectedDetail = ref<RepoDetail | null>(null);
  const detailExpanded = ref(false);
  const drawerWidth = ref<number>(loadInitialDrawerWidth());
  const loadingList = ref(false);
  const loadingDetail = ref(false);
  const refreshingAll = ref(false);
  const fetchingRemote = ref(false);
  const syncingRepoIds = ref<Record<string, boolean>>({});
  const deleteModalRepo = ref<RepoSummary | null>(null);

  function openDeleteModal(repo: RepoSummary) {
    deleteModalRepo.value = repo;
  }

  function closeDeleteModal() {
    deleteModalRepo.value = null;
  }

  function isRepoSyncing(repoId: string): boolean {
    return Boolean(syncingRepoIds.value[repoId]);
  }

  const activeQuery = ref<RepoListQuery>({
    search: "",
    groupId: null,
    tagId: null,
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

  async function loadTags() {
    tags.value = await classificationApi.listTags();
  }

  function setDrawerWidth(w: number) {
    const clamped = Math.max(400, Math.min(980, Math.round(w)));
    drawerWidth.value = clamped;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem(DRAWER_WIDTH_KEY, String(clamped));
    }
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

  async function renameRepo(repoId: string, customName: string | null) {
    const cleaned = customName?.trim() ? customName.trim() : null;
    await repositoriesApi.renameRepository(repoId, cleaned);
    await Promise.all([loadRepositories(), loadDashboard()]);
    if (selectedDetail.value?.summary.id === repoId) {
      selectedDetail.value.summary.customName = cleaned;
    }
    pushToast(cleaned ? `已命名仓库为「${cleaned}」` : "已恢复仓库默认目录名", "success");
  }

  async function createGroup(name: string, color = "teal") {
    const created = await repositoriesApi.createGroup(name, color);
    await loadGroups();
    return created;
  }

  async function refreshSingleRepo(repoId: string) {
    const detail = await repositoriesApi.refreshRepository(repoId);
    if (selectedRepoId.value === repoId) {
      selectedDetail.value = detail;
    }
    await Promise.all([loadDashboard(), loadRepositories(), loadPending()]);
    return detail;
  }

  async function refreshAllRepositories(
    repositoryIds?: string[] | null
  ): Promise<RefreshAllResult | null> {
    if (refreshingAll.value) return null;
    refreshingAll.value = true;
    const appStore = useAppStore();
    const timelineStore = useTimelineStore();
    try {
      const res = await repositoriesApi.refreshAllRepositories(repositoryIds);
      const refreshTasks: Promise<unknown>[] = [
        loadDashboard().catch(() => {}),
        loadRepositories().catch(() => {}),
        loadGroups().catch(() => {}),
        loadTags().catch(() => {}),
        loadPending().catch(() => {}),
        watcherApi
          .getStatus()
          .then((st) => {
            appStore.watcherStatus = st;
          })
          .catch(() => {}),
      ];
      if (res.changedRepos > 0) {
        refreshTasks.push(timelineStore.loadCommits(true).catch(() => {}));
      }
      if (selectedRepoId.value) {
        const currentId = selectedRepoId.value;
        refreshTasks.push(
          repositoriesApi
            .getRepositoryDetail(currentId)
            .then((detail) => {
              if (selectedRepoId.value === currentId) {
                selectedDetail.value = detail;
              }
            })
            .catch(() => closeRepoDetail().catch(() => {}))
        );
      }
      await Promise.all(refreshTasks);

      const durationSec = (res.durationMs / 1000).toFixed(2);
      if (res.totalRepos === 0) {
        pushToast("暂无纳管仓库", "info", "请先添加或扫描本地 Git 项目目录");
      } else if (res.changedRepos > 0 || res.removedMissing > 0) {
        const parts = [`更新 ${res.changedRepos} 个仓库状态`];
        if (res.removedMissing > 0) parts.push(`移除 ${res.removedMissing} 个失效目录`);
        if (res.failedRepos > 0) parts.push(`失败 ${res.failedRepos} 个`);
        pushToast(
          "Git 状态已刷新",
          res.failedRepos > 0 ? "warning" : "success",
          `${parts.join(" · ")}（${durationSec}s）`
        );
      } else if (res.failedRepos > 0) {
        pushToast(
          "部分仓库状态刷新失败",
          "warning",
          `共检查 ${res.totalRepos} 个仓库 · 失败 ${res.failedRepos} 个`
        );
      } else {
        pushToast(
          "Git 状态已是最新",
          "info",
          `已检查 ${res.refreshedRepos} 个仓库（${durationSec}s）`
        );
      }
      return res;
    } catch (err) {
      pushToast("刷新 Git 状态失败", "error", formatErrorMessage(err));
      return null;
    } finally {
      refreshingAll.value = false;
    }
  }

  async function fetchSingleRepo(repoId: string) {
    if (fetchingRemote.value) return;
    fetchingRemote.value = true;
    try {
      const res = await repositoriesApi.manualFetchRepository(repoId);
      if (res.success) {
        pushToast("远端状态已更新", "success", res.message);
        await refreshSingleRepo(repoId);
      } else {
        pushToast("远端检查未完成", "warning", res.message);
      }
      return res;
    } catch (err) {
      pushToast("远端状态同步失败", "error", formatErrorMessage(err));
      return undefined;
    } finally {
      fetchingRemote.value = false;
    }
  }

  async function syncSingleRepo(repoId: string, rebase = false): Promise<GitSyncResult | null> {
    if (syncingRepoIds.value[repoId]) return null;
    syncingRepoIds.value = { ...syncingRepoIds.value, [repoId]: true };
    const safetyStore = useSafetyStore();
    const timelineStore = useTimelineStore();
    try {
      const res = await gitWriteApi.syncRepository(repoId, rebase);
      await Promise.all([
        refreshSingleRepo(repoId).catch(() => {}),
        safetyStore.loadOverview().catch(() => {}),
        timelineStore.loadCommits(true).catch(() => {}),
      ]);

      if (res.status === "pulled") {
        pushToast("一键同步完成", "success", res.message);
      } else if (res.status === "up_to_date") {
        pushToast("仓库已是最新", "success", res.message);
      } else if (res.status === "fetched_only") {
        pushToast("已同步远端引用", "info", res.message);
      } else {
        pushToast("已跳过同步", "warning", res.message);
      }
      return res;
    } catch (err) {
      pushToast("一键同步失败", "error", formatErrorMessage(err));
      return null;
    } finally {
      const next = { ...syncingRepoIds.value };
      delete next[repoId];
      syncingRepoIds.value = next;
    }
  }

  async function addTagToRepo(repoId: string, name: string, color = "cobalt") {
    const updated = await classificationApi.addRepositoryTag(repoId, name, color);
    if (selectedDetail.value?.summary.id === repoId) {
      selectedDetail.value.summary.tags = updated;
    }
    await Promise.all([loadTags(), loadRepositories(), loadDashboard()]);
    return updated;
  }

  async function removeTagFromRepo(repoId: string, tagId: string) {
    const updated = await classificationApi.removeRepositoryTag(repoId, tagId);
    if (selectedDetail.value?.summary.id === repoId) {
      selectedDetail.value.summary.tags = updated;
    }
    await Promise.all([loadTags(), loadRepositories(), loadDashboard()]);
    return updated;
  }

  async function deleteGroup(groupId: string) {
    await repositoriesApi.deleteGroup(groupId);
    await Promise.all([loadGroups(), loadRepositories()]);
  }

  async function deleteRepository(
    request: DeleteRepositoryRequest
  ): Promise<DeleteRepositoryResult> {
    const res = await repositoriesApi.deleteRepository(request);
    if (selectedRepoId.value === request.repoId) {
      await closeRepoDetail();
    }
    const appStore = useAppStore();
    const statsStore = useStatisticsStore();
    const tasks: Promise<unknown>[] = [
      loadDashboard(),
      loadRepositories(),
      loadGroups(),
      loadTags(),
      loadPending(),
      statsStore.load().catch(() => {}),
    ];
    if (res.addedExclusion) {
      tasks.push(appStore.loadExclusions().catch(() => {}));
    }
    await Promise.all(tasks);
    pushToast("仓库删除完成", "success", res.message);
    return res;
  }

  async function pruneMissingRepositories(): Promise<number> {
    const removed = await repositoriesApi.pruneMissingRepositories();
    await Promise.all([loadDashboard(), loadRepositories(), loadGroups(), loadPending()]);
    if (removed > 0) {
      pushToast(`已清理 ${removed} 个已删除/失效目录记录`, "success");
    } else {
      pushToast("所有纳管仓库目录均正常存在，无需清理", "info");
    }
    return removed;
  }

  return {
    dashboard,
    repositories,
    groups,
    tags,
    pending,
    selectedRepoId,
    selectedDetail,
    detailExpanded,
    drawerWidth,
    loadingList,
    loadingDetail,
    refreshingAll,
    fetchingRemote,
    syncingRepoIds,
    deleteModalRepo,
    isRepoSyncing,
    activeQuery,
    loadDashboard,
    loadGroups,
    loadTags,
    loadRepositories,
    loadPending,
    openRepoDetail,
    closeRepoDetail,
    openDeleteModal,
    closeDeleteModal,
    refreshSelectedRepo,
    manualFetchSelectedRepo,
    refreshSingleRepo,
    refreshAllRepositories,
    fetchSingleRepo,
    syncSingleRepo,
    addTagToRepo,
    removeTagFromRepo,
    setDrawerWidth,
    toggleFavorite,
    togglePinned,
    assignGroup,
    renameRepo,
    createGroup,
    deleteGroup,
    deleteRepository,
    pruneMissingRepositories,
  };
});
