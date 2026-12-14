import { invokeCommand } from "@/api/client";
import type {
  OperationHistoryItem,
  OperationResult,
  SafetyOverview,
  SafetySnapshot,
  SnapshotCleanupResult,
  SnapshotDiffPayload,
  SnapshotRestorePreview,
} from "@/types/ipc";

const mockNow = new Date().toISOString();

const MOCK_SNAPSHOTS: SafetySnapshot[] = [
  {
    id: "snap-demo-1",
    repositoryId: "repo-ivory",
    repositoryName: "ivory-central",
    rootPath: "~/Projects/ivory-central",
    commonGitDir: "~/Projects/ivory-central/.git",
    triggerOp: "rebase",
    label: "变基至 main 前自动保护",
    branchName: "feature/task-center",
    headOid: "8a92c1f",
    gitRef: "refs/gitpulse/snapshots/snap-demo-1",
    treeOid: "4b825dc",
    untrackedBackupDir: null,
    untrackedFileCount: 1,
    untrackedFiles: ["notes/ai-plan.md"],
    skippedLargeFiles: [],
    stagedCount: 1,
    unstagedCount: 2,
    sizeBytes: 24576,
    isPinned: true,
    expiresAt: null,
    createdAt: mockNow,
  },
];

const MOCK_HISTORY: OperationHistoryItem[] = [
  {
    id: "hist-1",
    repositoryId: "repo-ivory",
    repositoryName: "ivory-central",
    operationType: "rebase",
    argsSummary: "git rebase main",
    beforeBranch: "feature/task-center",
    beforeHead: "8a92c1f",
    afterBranch: "feature/task-center",
    afterHead: "9d104a2",
    snapshotId: "snap-demo-1",
    status: "success",
    errorMessage: null,
    durationMs: 142,
    createdAt: mockNow,
  },
];

export const safetyApi = {
  getOverview: () =>
    invokeCommand<SafetyOverview>("get_safety_overview", undefined, () => ({
      totalSnapshots: MOCK_SNAPSHOTS.length,
      pinnedSnapshots: 1,
      protectedRepositories: 1,
      totalSizeBytes: 24576,
      retentionDays: 30,
      maxMb: 500,
      allowForcePush: false,
    })),

  listSnapshots: (params?: { repositoryId?: string | null; triggerOp?: string | null; limit?: number }) =>
    invokeCommand<SafetySnapshot[]>(
      "list_snapshots",
      {
        repositoryId: params?.repositoryId ?? null,
        triggerOp: params?.triggerOp ?? null,
        limit: params?.limit ?? 100,
      },
      () => [...MOCK_SNAPSHOTS]
    ),

  createManualSnapshot: (repositoryId: string, label: string, triggerOp = "manual") =>
    invokeCommand<SafetySnapshot>("create_manual_snapshot", {
      repositoryId,
      triggerOp,
      label,
    }),

  previewRestore: (snapshotId: string) =>
    invokeCommand<SnapshotRestorePreview>("preview_snapshot_restore", { snapshotId }),

  getSnapshotDiff: (snapshotId: string, filePath?: string | null) =>
    invokeCommand<SnapshotDiffPayload>("get_snapshot_diff", {
      snapshotId,
      filePath: filePath ?? null,
    }),

  restoreSnapshot: (params: {
    snapshotId: string;
    mode: "workspace" | "single_file" | "recover_branch";
    filePath?: string | null;
    targetBranchName?: string | null;
  }) =>
    invokeCommand<OperationResult>("restore_snapshot", {
      snapshotId: params.snapshotId,
      mode: params.mode,
      filePath: params.filePath ?? null,
      targetBranchName: params.targetBranchName ?? null,
    }),

  togglePinned: (snapshotId: string, isPinned: boolean) =>
    invokeCommand<void>("toggle_snapshot_pinned", { snapshotId, isPinned }),

  deleteSnapshot: (snapshotId: string) =>
    invokeCommand<void>("delete_snapshot", { snapshotId }),

  cleanupExpired: () =>
    invokeCommand<SnapshotCleanupResult>("cleanup_expired_snapshots"),

  listOperationHistory: (params?: {
    repositoryId?: string | null;
    operationType?: string | null;
    status?: string | null;
    limit?: number;
  }) =>
    invokeCommand<OperationHistoryItem[]>(
      "list_operation_history",
      {
        repositoryId: params?.repositoryId ?? null,
        operationType: params?.operationType ?? null,
        status: params?.status ?? null,
        limit: params?.limit ?? 150,
      },
      () => [...MOCK_HISTORY]
    ),
};
