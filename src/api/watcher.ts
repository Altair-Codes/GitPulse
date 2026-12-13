import { browserMock, invokeCommand } from "./client";
import type { WatcherStatus } from "@/types/ipc";

export const watcherApi = {
  getStatus: () =>
    invokeCommand<WatcherStatus>("get_watcher_status", undefined, browserMock.watcher),

  setPaused: (paused: boolean) =>
    invokeCommand<WatcherStatus>("set_watcher_paused", { paused }, () => ({
      ...browserMock.watcher(),
      paused,
    })),

  setActiveRepository: (repoId: string | null) =>
    invokeCommand<void>("set_active_repository_watch", { repoId }, () => undefined),
};
