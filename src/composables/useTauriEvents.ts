import type { Router } from "vue-router";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { listenEvent } from "@/api/client";
import { applyCapabilitiesToDom } from "@/composables/useVibrancy";
import { useAppStore } from "@/stores/app";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import { useTimelineStore } from "@/stores/timeline";
import type { PlatformCapabilities, ScanProgressPayload, WatcherStatus } from "@/types/ipc";

export async function subscribeTauriEvents(router: Router): Promise<() => void> {
  const appStore = useAppStore();
  const repoStore = useRepositoriesStore();
  const safetyStore = useSafetyStore();
  const timelineStore = useTimelineStore();

  let refreshTimer: number | null = null;
  const scheduleIncrementalRefresh = () => {
    if (refreshTimer) {
      window.clearTimeout(refreshTimer);
    }
    refreshTimer = window.setTimeout(async () => {
      await Promise.all([
        repoStore.loadDashboard(),
        repoStore.loadRepositories(),
        repoStore.loadGroups(),
        repoStore.loadTags(),
        repoStore.loadPending(),
      ]);
      if (repoStore.selectedRepoId) {
        try {
          await repoStore.openRepoDetail(repoStore.selectedRepoId);
        } catch {
          await repoStore.closeRepoDetail().catch(() => {});
        }
      }
    }, 250);
  };

  const unlisteners: UnlistenFn[] = await Promise.all([
    listenEvent<ScanProgressPayload>("gitpulse://scan-progress", (payload) => {
      appStore.scanProgress = payload;
    }),
    listenEvent<{ repositoryIds: string[]; reason: string }>(
      "gitpulse://repositories-changed",
      () => {
        scheduleIncrementalRefresh();
      }
    ),
    listenEvent<{ repositoryId: string; newCommitCount: number }>(
      "gitpulse://timeline-updated",
      () => {
        timelineStore.loadCommits(true).catch(() => {});
      }
    ),
    listenEvent<WatcherStatus>("gitpulse://watcher-state", (status) => {
      appStore.watcherStatus = status;
    }),
    listenEvent<PlatformCapabilities>("gitpulse://platform-capabilities", (caps) => {
      appStore.capabilities = caps;
      applyCapabilitiesToDom(caps);
    }),
    listenEvent<{ route: string }>("gitpulse://navigate", ({ route }) => {
      router.push(route).catch(() => {});
    }),
    listenEvent<string>("gitpulse://safety-changed", () => {
      safetyStore.loadOverview().catch(() => {});
    }),
  ]);

  return () => {
    if (refreshTimer) window.clearTimeout(refreshTimer);
    for (const u of unlisteners) {
      u();
    }
  };
}
