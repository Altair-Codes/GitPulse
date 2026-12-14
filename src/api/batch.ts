import { invokeCommand } from "@/api/client";
import type {
  BatchHealthCheckResult,
  BatchJobSummary,
  BatchOperationParams,
  BatchPreviewResult,
} from "@/types/ipc";

export const batchApi = {
  previewBatchOperation(params: BatchOperationParams): Promise<BatchPreviewResult> {
    return invokeCommand<BatchPreviewResult>("preview_batch_operation", { params }, () => ({
      operationType: params.operationType,
      totalCount: params.repositoryIds.length,
      readyCount: params.repositoryIds.length,
      warningCount: 0,
      skipCount: 0,
      hasProtectedBranchTarget: false,
      items: params.repositoryIds.map((id) => ({
        repositoryId: id,
        repositoryName: id,
        currentBranch: "main",
        commonGitDir: "",
        readiness: "ready",
        reason: "满足执行条件（预览模式）",
        isProtectedBranch: false,
        aheadCount: 0,
        behindCount: 0,
        dirtyCount: 0,
      })),
    }));
  },

  executeBatchOperation(params: BatchOperationParams): Promise<BatchJobSummary> {
    return invokeCommand<BatchJobSummary>("execute_batch_operation", { params }, () => ({
      id: `mock-job-${Date.now()}`,
      operationType: params.operationType,
      status: "completed",
      totalCount: params.repositoryIds.length,
      succeededCount: params.repositoryIds.length,
      skippedCount: 0,
      failedCount: 0,
      cancelledCount: 0,
      durationMs: 120,
      createdAt: new Date().toISOString(),
      finishedAt: new Date().toISOString(),
      items: [],
    }));
  },

  cancelBatchJob(jobId: string): Promise<boolean> {
    return invokeCommand<boolean>("cancel_batch_job", { jobId }, () => true);
  },

  listBatchJobs(limit = 20): Promise<BatchJobSummary[]> {
    return invokeCommand<BatchJobSummary[]>("list_batch_jobs", { limit }, () => []);
  },

  runBatchHealthCheck(repositoryIds?: string[] | null): Promise<BatchHealthCheckResult> {
    return invokeCommand<BatchHealthCheckResult>(
      "run_batch_health_check",
      { repositoryIds: repositoryIds ?? null },
      () => ({
        totalChecked: 0,
        healthyCount: 0,
        warningCount: 0,
        criticalCount: 0,
        reports: [],
      })
    );
  },

  syncAllRepositories(params?: {
    repositoryIds?: string[] | null;
    pullRebase?: boolean;
    maxConcurrency?: number;
  }): Promise<BatchJobSummary> {
    return invokeCommand<BatchJobSummary>(
      "sync_all_repositories",
      {
        repositoryIds: params?.repositoryIds ?? null,
        pullRebase: params?.pullRebase ?? false,
        maxConcurrency: params?.maxConcurrency ?? 4,
      },
      () => ({
        id: `mock-sync-job-${Date.now()}`,
        operationType: "sync",
        status: "completed",
        totalCount: params?.repositoryIds?.length ?? 0,
        succeededCount: params?.repositoryIds?.length ?? 0,
        skippedCount: 0,
        failedCount: 0,
        cancelledCount: 0,
        durationMs: 180,
        createdAt: new Date().toISOString(),
        finishedAt: new Date().toISOString(),
        items: [],
      })
    );
  },
};
