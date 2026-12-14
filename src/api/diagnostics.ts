import { invokeCommand } from "./client";
import type { DiagnosticsSnapshot } from "@/types/ipc";

export const diagnosticsApi = {
  getSnapshot: () =>
    invokeCommand<DiagnosticsSnapshot>("get_diagnostics_snapshot", undefined, () => ({
      paused: false,
      totalWatchedGit: 4,
      activeWorkspaceWatches: 4,
      activeGitProcesses: 0,
      lastSyncAt: new Date().toISOString(),
      lastScanDurationMs: 420,
      dbSizeBytes: 245760,
      totalRepositories: 4,
      failedRepositories: [],
      recentLogs: [],
    })),

  clearLogs: () => invokeCommand<void>("clear_diagnostic_logs", undefined, () => {}),
};
