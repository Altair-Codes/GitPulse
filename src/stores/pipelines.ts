import { defineStore } from "pinia";
import { ref } from "vue";
import { listenEvent } from "@/api/client";
import { pipelinesApi } from "@/api/pipelines";
import { pushToast } from "@/composables/useToast";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import type {
  PipelinePreflightResult,
  PipelineProgressPayload,
  PipelineRepoRunResult,
  PipelineRunRecord,
  ReleasePipeline,
  SaveReleasePipelineInput,
} from "@/types/ipc";

export const usePipelinesStore = defineStore("pipelines", () => {
  const pipelines = ref<ReleasePipeline[]>([]);
  const selectedPipelineId = ref<string | null>(null);
  const loading = ref(false);

  const preflighting = ref(false);
  const preflightResult = ref<PipelinePreflightResult | null>(null);

  const executing = ref(false);
  const liveProgress = ref<PipelineProgressPayload | null>(null);
  const liveResults = ref<PipelineRepoRunResult[]>([]);
  const lastRun = ref<PipelineRunRecord | null>(null);
  const runHistory = ref<PipelineRunRecord[]>([]);

  let eventBound = false;

  async function ensureListeners() {
    if (eventBound) return;
    eventBound = true;
    await listenEvent<PipelineProgressPayload>("gitpulse://pipeline-progress", (payload) => {
      liveProgress.value = payload;
      if (payload.latestResult) {
        liveResults.value = [...liveResults.value, payload.latestResult];
      }
    });
  }

  async function loadPipelines() {
    loading.value = true;
    try {
      pipelines.value = await pipelinesApi.listPipelines();
      if (
        (!selectedPipelineId.value ||
          !pipelines.value.some((p) => p.id === selectedPipelineId.value)) &&
        pipelines.value.length > 0
      ) {
        selectedPipelineId.value = pipelines.value[0].id;
      }
    } finally {
      loading.value = false;
    }
  }

  async function savePipeline(input: SaveReleasePipelineInput) {
    const saved = await pipelinesApi.savePipeline(input);
    await loadPipelines();
    selectedPipelineId.value = saved.id;
    pushToast("发布流水线已保存", "success", saved.name);
    return saved;
  }

  async function deletePipeline(pipelineId: string) {
    await pipelinesApi.deletePipeline(pipelineId);
    if (selectedPipelineId.value === pipelineId) {
      selectedPipelineId.value = null;
      preflightResult.value = null;
    }
    await loadPipelines();
    pushToast("已删除发布流水线", "info");
  }

  async function runPreflight(
    pipelineId: string,
    stageId: string,
    repositoryIds?: string[] | null
  ) {
    preflighting.value = true;
    preflightResult.value = null;
    try {
      const res = await pipelinesApi.preflightStage(pipelineId, stageId, repositoryIds);
      preflightResult.value = res;
      return res;
    } catch (err) {
      pushToast("发布预检失败", "error", String(err));
      throw err;
    } finally {
      preflighting.value = false;
    }
  }

  async function executeStage(
    pipelineId: string,
    stageId: string,
    repositoryIds?: string[] | null,
    confirmProtectedBranch?: string | null
  ) {
    await ensureListeners();
    executing.value = true;
    liveResults.value = [];
    liveProgress.value = null;
    try {
      const run = await pipelinesApi.executeStage(
        pipelineId,
        stageId,
        repositoryIds,
        confirmProtectedBranch
      );
      lastRun.value = run;
      liveResults.value = run.results;
      await loadRunHistory(pipelineId);
      const repoStore = useRepositoriesStore();
      const safetyStore = useSafetyStore();
      void Promise.all([repoStore.loadRepositories(), repoStore.loadDashboard()]);
      void safetyStore.loadOverview();

      pushToast(
        run.failedCount > 0 ? "流水线发布部分完成" : "流水线发布完成",
        run.failedCount > 0 ? "warning" : "success",
        `成功 ${run.succeededCount} · 跳过 ${run.skippedCount} · 失败/冲突 ${run.failedCount}`
      );
      return run;
    } catch (err) {
      pushToast("发布流水线执行失败", "error", String(err));
      throw err;
    } finally {
      executing.value = false;
    }
  }

  async function loadRunHistory(pipelineId?: string | null, limit = 20) {
    runHistory.value = await pipelinesApi.listRuns(pipelineId ?? null, limit);
  }

  return {
    pipelines,
    selectedPipelineId,
    loading,
    preflighting,
    preflightResult,
    executing,
    liveProgress,
    liveResults,
    lastRun,
    runHistory,
    ensureListeners,
    loadPipelines,
    savePipeline,
    deletePipeline,
    runPreflight,
    executeStage,
    loadRunHistory,
  };
});
