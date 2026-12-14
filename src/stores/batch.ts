import { defineStore } from "pinia";
import { ref } from "vue";
import { batchApi } from "@/api/batch";
import { listenEvent } from "@/api/client";
import { pushToast } from "@/composables/useToast";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import { useTimelineStore } from "@/stores/timeline";
import type {
  BatchHealthCheckResult,
  BatchJobItemResult,
  BatchJobSummary,
  BatchOperationParams,
  BatchPreviewResult,
  BatchProgressPayload,
} from "@/types/ipc";

export const useBatchStore = defineStore("batch", () => {
  const selectedIds = ref<string[]>([]);
  const previewing = ref(false);
  const previewResult = ref<BatchPreviewResult | null>(null);
  const pendingParams = ref<BatchOperationParams | null>(null);

  const running = ref(false);
  const activeProgress = ref<BatchProgressPayload | null>(null);
  const liveItems = ref<BatchJobItemResult[]>([]);
  const lastJob = ref<BatchJobSummary | null>(null);
  const jobHistory = ref<BatchJobSummary[]>([]);
  const loadingHistory = ref(false);

  const checkingHealth = ref(false);
  const healthResult = ref<BatchHealthCheckResult | null>(null);

  const syncPanelOpen = ref(false);
  const lastSyncJob = ref<BatchJobSummary | null>(null);
  const syncRebase = ref<boolean>(
    typeof localStorage !== "undefined" && localStorage.getItem("gp-sync-rebase") === "true"
  );

  function setSyncRebase(val: boolean) {
    syncRebase.value = val;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("gp-sync-rebase", String(val));
    }
  }

  let eventBound = false;

  async function ensureListeners() {
    if (eventBound) return;
    eventBound = true;
    await listenEvent<BatchProgressPayload>("gitpulse://batch-progress", (payload) => {
      activeProgress.value = payload;
      if (payload.latestItem) {
        const idx = liveItems.value.findIndex((i) => i.id === payload.latestItem!.id);
        if (idx >= 0) liveItems.value[idx] = payload.latestItem;
        else liveItems.value.unshift(payload.latestItem);
      }
    });
  }

  function toggleSelection(repoId: string) {
    if (selectedIds.value.includes(repoId)) {
      selectedIds.value = selectedIds.value.filter((id) => id !== repoId);
    } else {
      selectedIds.value = [...selectedIds.value, repoId];
    }
  }

  function setSelection(ids: string[]) {
    selectedIds.value = Array.from(new Set(ids));
  }

  function clearSelection() {
    selectedIds.value = [];
  }

  async function previewOperation(params: BatchOperationParams) {
    previewing.value = true;
    pendingParams.value = params;
    previewResult.value = null;
    try {
      previewResult.value = await batchApi.previewBatchOperation(params);
      return previewResult.value;
    } catch (err) {
      pushToast("批量预检失败", "error", String(err));
      throw err;
    } finally {
      previewing.value = false;
    }
  }

  function closePreview() {
    previewResult.value = null;
    pendingParams.value = null;
  }

  async function executeOperation(params: BatchOperationParams) {
    await ensureListeners();
    running.value = true;
    liveItems.value = [];
    activeProgress.value = {
      jobId: "",
      operationType: params.operationType,
      status: "running",
      totalCount: params.repositoryIds.length,
      completedCount: 0,
      succeededCount: 0,
      skippedCount: 0,
      failedCount: 0,
      cancelledCount: 0,
      latestItem: null,
    };

    try {
      const summary = await batchApi.executeBatchOperation(params);
      lastJob.value = summary;
      if (summary.operationType === "sync") {
        lastSyncJob.value = summary;
      }
      liveItems.value = summary.items;
      await loadJobHistory();
      const repoStore = useRepositoriesStore();
      const safetyStore = useSafetyStore();
      const timelineStore = useTimelineStore();
      void Promise.all([
        repoStore.loadRepositories(),
        repoStore.loadDashboard(),
        repoStore.loadPending(),
        timelineStore.loadCommits(true),
      ]);
      void safetyStore.loadOverview();

      const tone =
        summary.failedCount > 0
          ? "warning"
          : summary.status === "cancelled"
            ? "info"
            : "success";
      pushToast(
        summary.status === "cancelled" ? "批量任务已取消" : "批量操作执行完成",
        tone,
        `成功 ${summary.succeededCount} · 跳过 ${summary.skippedCount} · 失败 ${summary.failedCount}${
          summary.cancelledCount > 0 ? ` · 取消 ${summary.cancelledCount}` : ""
        }`
      );
      return summary;
    } catch (err) {
      pushToast("批量任务启动失败", "error", String(err));
      throw err;
    } finally {
      running.value = false;
    }
  }

  async function cancelActiveJob() {
    const jobId = activeProgress.value?.jobId;
    if (!jobId) return;
    const ok = await batchApi.cancelBatchJob(jobId);
    if (ok) {
      pushToast("已请求取消待执行仓库", "info", "当前正在执行的仓库将安全完成后停止队列");
    }
  }

  async function retryFailedItems(job: BatchJobSummary, baseParams?: Partial<BatchOperationParams>) {
    const failedIds = job.items
      .filter((it) => it.status === "failed")
      .map((it) => it.repositoryId);
    if (failedIds.length === 0) return;
    await executeOperation({
      operationType: job.operationType,
      repositoryIds: failedIds,
      ...baseParams,
    });
  }

  async function loadJobHistory(limit = 20) {
    loadingHistory.value = true;
    try {
      jobHistory.value = await batchApi.listBatchJobs(limit);
    } finally {
      loadingHistory.value = false;
    }
  }

  async function oneClickSyncAll(options?: {
    repositoryIds?: string[] | null;
    pullRebase?: boolean;
    maxConcurrency?: number;
    openPanel?: boolean;
  }) {
    if (running.value) {
      syncPanelOpen.value = true;
      return lastSyncJob.value;
    }

    await ensureListeners();
    const repoStore = useRepositoriesStore();
    const safetyStore = useSafetyStore();
    const timelineStore = useTimelineStore();

    const targetCount =
      options?.repositoryIds && options.repositoryIds.length > 0
        ? options.repositoryIds.length
        : repoStore.repositories.filter((r) => !r.isMissing).length ||
          repoStore.dashboard.totalRepositories;

    running.value = true;
    liveItems.value = [];
    if (options?.openPanel !== false) {
      syncPanelOpen.value = true;
    }
    activeProgress.value = {
      jobId: "",
      operationType: "sync",
      status: "running",
      totalCount: targetCount,
      completedCount: 0,
      succeededCount: 0,
      skippedCount: 0,
      failedCount: 0,
      cancelledCount: 0,
      latestItem: null,
    };

    try {
      const summary = await batchApi.syncAllRepositories({
        repositoryIds: options?.repositoryIds ?? null,
        pullRebase: options?.pullRebase ?? syncRebase.value,
        maxConcurrency: options?.maxConcurrency ?? 4,
      });
      lastJob.value = summary;
      lastSyncJob.value = summary;
      liveItems.value = summary.items;
      await loadJobHistory();

      await Promise.all([
        repoStore.loadRepositories().catch(() => {}),
        repoStore.loadDashboard().catch(() => {}),
        repoStore.loadPending().catch(() => {}),
        safetyStore.loadOverview().catch(() => {}),
        timelineStore.loadCommits(true).catch(() => {}),
        repoStore.selectedRepoId ? repoStore.refreshSelectedRepo().catch(() => {}) : Promise.resolve(),
      ]);

      const tone =
        summary.failedCount > 0
          ? "warning"
          : summary.status === "cancelled"
            ? "info"
            : "success";
      pushToast(
        summary.status === "cancelled" ? "一键同步已取消" : "一键同步完成",
        tone,
        `同步 ${summary.succeededCount} · 跳过 ${summary.skippedCount} · 失败 ${summary.failedCount}${
          summary.cancelledCount > 0 ? ` · 取消 ${summary.cancelledCount}` : ""
        }`
      );
      return summary;
    } catch (err) {
      pushToast("一键同步失败", "error", String(err));
      return null;
    } finally {
      running.value = false;
    }
  }

  async function runHealthCheck(ids?: string[] | null) {
    checkingHealth.value = true;
    try {
      healthResult.value = await batchApi.runBatchHealthCheck(ids);
      pushToast(
        "批量健康体检完成",
        healthResult.value.criticalCount > 0 ? "warning" : "success",
        `检查 ${healthResult.value.totalChecked} 个仓库：严重 ${healthResult.value.criticalCount} · 关注 ${healthResult.value.warningCount} · 健康 ${healthResult.value.healthyCount}`
      );
      return healthResult.value;
    } catch (err) {
      pushToast("健康体检失败", "error", String(err));
      throw err;
    } finally {
      checkingHealth.value = false;
    }
  }

  return {
    selectedIds,
    previewing,
    previewResult,
    pendingParams,
    running,
    activeProgress,
    liveItems,
    lastJob,
    jobHistory,
    loadingHistory,
    checkingHealth,
    healthResult,
    syncPanelOpen,
    lastSyncJob,
    syncRebase,
    setSyncRebase,
    ensureListeners,
    toggleSelection,
    setSelection,
    clearSelection,
    previewOperation,
    closePreview,
    executeOperation,
    oneClickSyncAll,
    cancelActiveJob,
    retryFailedItems,
    loadJobHistory,
    runHealthCheck,
  };
});
