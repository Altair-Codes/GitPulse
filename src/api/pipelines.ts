import { invokeCommand } from "@/api/client";
import type {
  PipelinePreflightResult,
  PipelineRunRecord,
  ReleasePipeline,
  SaveReleasePipelineInput,
} from "@/types/ipc";

export const pipelinesApi = {
  listPipelines(): Promise<ReleasePipeline[]> {
    return invokeCommand<ReleasePipeline[]>("list_release_pipelines", undefined, () => []);
  },

  savePipeline(input: SaveReleasePipelineInput): Promise<ReleasePipeline> {
    return invokeCommand<ReleasePipeline>("save_release_pipeline", { input }, () => ({
      id: input.id || `mock-pipe-${Date.now()}`,
      name: input.name,
      description: input.description,
      repositoryIds: input.repositoryIds,
      stages: input.stages,
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
    }));
  },

  deletePipeline(pipelineId: string): Promise<void> {
    return invokeCommand<void>("delete_release_pipeline", { pipelineId }, () => undefined);
  },

  preflightStage(
    pipelineId: string,
    stageId: string,
    repositoryIds?: string[] | null
  ): Promise<PipelinePreflightResult> {
    return invokeCommand<PipelinePreflightResult>(
      "preflight_pipeline_stage",
      { pipelineId, stageId, repositoryIds: repositoryIds ?? null },
      () => ({
        pipelineId,
        pipelineName: "Mock Pipeline",
        stage: {
          id: stageId,
          name: "发布至生产",
          sourceBranch: "develop_sq",
          targetBranch: "master_sq",
          noFf: true,
          pushAfterMerge: false,
          requireCleanWorkspace: true,
          requireSourcePushed: true,
          createSnapshotBefore: true,
        },
        totalCount: 0,
        readyCount: 0,
        noopCount: 0,
        blockedCount: 0,
        requiresProtectedConfirm: false,
        protectedTargets: [],
        items: [],
      })
    );
  },

  executeStage(
    pipelineId: string,
    stageId: string,
    repositoryIds?: string[] | null,
    confirmProtectedBranch?: string | null
  ): Promise<PipelineRunRecord> {
    return invokeCommand<PipelineRunRecord>(
      "execute_pipeline_stage",
      {
        pipelineId,
        stageId,
        repositoryIds: repositoryIds ?? null,
        confirmProtectedBranch: confirmProtectedBranch ?? null,
      },
      () => ({
        id: `mock-run-${Date.now()}`,
        pipelineId,
        pipelineName: "Mock Pipeline",
        stageName: "发布至生产",
        sourceBranch: "develop_sq",
        targetBranch: "master_sq",
        status: "completed",
        totalCount: 0,
        succeededCount: 0,
        skippedCount: 0,
        failedCount: 0,
        results: [],
        durationMs: 0,
        createdAt: new Date().toISOString(),
        finishedAt: new Date().toISOString(),
      })
    );
  },

  listRuns(pipelineId?: string | null, limit = 20): Promise<PipelineRunRecord[]> {
    return invokeCommand<PipelineRunRecord[]>(
      "list_pipeline_runs",
      { pipelineId: pipelineId ?? null, limit },
      () => []
    );
  },
};
