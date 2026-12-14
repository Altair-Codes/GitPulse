import { computed, ref } from "vue";
import { defineStore } from "pinia";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { isTauriRuntime } from "@/api/client";
import { pushToast } from "@/composables/useToast";

export type UpdaterStatus =
  | "idle"
  | "checking"
  | "up_to_date"
  | "available"
  | "downloading"
  | "installing"
  | "ready"
  | "error";

const RELEASES_URL = "https://github.com/Altair-Codes/GitPulse/releases";

// Hold the native Tauri Resource handle outside Vue reactive proxies
let pendingUpdate: Update | null = null;

function setPendingUpdate(next: Update | null) {
  if (pendingUpdate && pendingUpdate !== next) {
    void pendingUpdate.close().catch(() => {});
  }
  pendingUpdate = next;
}

export const useUpdaterStore = defineStore("updater", () => {
  const currentVersion = ref<string>(__APP_VERSION__);
  const status = ref<UpdaterStatus>("idle");
  const availableVersion = ref<string | null>(null);
  const releaseNotes = ref<string>("");
  const releaseDate = ref<string | null>(null);
  const downloadedBytes = ref(0);
  const totalBytes = ref(0);
  const errorMessage = ref<string | null>(null);
  const lastCheckedAt = ref<string | null>(null);
  const updateDialogOpen = ref(false);

  const hasUpdate = computed(
    () =>
      Boolean(availableVersion.value) &&
      (status.value === "available" ||
        status.value === "downloading" ||
        status.value === "installing" ||
        status.value === "ready" ||
        status.value === "error")
  );

  const isBusy = computed(
    () =>
      status.value === "checking" ||
      status.value === "downloading" ||
      status.value === "installing"
  );

  const progressPercent = computed(() => {
    if (status.value === "installing" || status.value === "ready") return 100;
    if (totalBytes.value <= 0) return 0;
    return Math.min(100, Math.round((downloadedBytes.value / totalBytes.value) * 100));
  });

  async function initVersion() {
    if (!isTauriRuntime()) {
      currentVersion.value = __APP_VERSION__;
      return;
    }
    try {
      currentVersion.value = await getVersion();
    } catch {
      currentVersion.value = __APP_VERSION__;
    }
  }

  async function checkForUpdates(options?: {
    silent?: boolean;
    openDialogIfAvailable?: boolean;
  }): Promise<boolean> {
    const silent = options?.silent ?? false;
    const openDialogIfAvailable = options?.openDialogIfAvailable ?? !silent;

    if (!isTauriRuntime()) {
      if (!silent) {
        pushToast("仅桌面端支持应用内热更", "info", "当前处于浏览器预览模式，请使用桌面客户端检查更新");
      }
      return false;
    }

    if (isBusy.value) {
      if (hasUpdate.value && openDialogIfAvailable) {
        updateDialogOpen.value = true;
      }
      return hasUpdate.value;
    }

    status.value = "checking";
    errorMessage.value = null;

    try {
      const update = await check({ timeout: 20_000 });
      lastCheckedAt.value = new Date().toISOString();

      if (update) {
        setPendingUpdate(update);
        if (update.currentVersion) {
          currentVersion.value = update.currentVersion;
        }
        availableVersion.value = update.version;
        releaseNotes.value = update.body?.trim() || "";
        releaseDate.value = update.date || null;
        downloadedBytes.value = 0;
        totalBytes.value = 0;
        status.value = "available";

        if (openDialogIfAvailable) {
          updateDialogOpen.value = true;
        }
        if (!silent) {
          pushToast(
            `发现新版本 v${update.version}`,
            "info",
            "点击更新弹窗即可一键下载并重启升级"
          );
        }
        return true;
      }

      setPendingUpdate(null);
      availableVersion.value = null;
      releaseNotes.value = "";
      releaseDate.value = null;
      status.value = "up_to_date";

      if (!silent) {
        pushToast(
          "当前已是最新版本",
          "success",
          `GitPulse v${currentVersion.value}`
        );
      }
      return false;
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      errorMessage.value = msg;
      status.value = availableVersion.value ? "available" : "error";
      if (!silent) {
        pushToast("检查更新失败", "warning", msg);
      }
      return false;
    }
  }

  async function downloadAndInstallUpdate() {
    if (!isTauriRuntime()) {
      pushToast("仅桌面端支持热更安装", "warning");
      return;
    }

    if (status.value === "downloading" || status.value === "installing") {
      return;
    }

    if (!pendingUpdate) {
      const found = await checkForUpdates({ silent: false, openDialogIfAvailable: true });
      if (!found || !pendingUpdate) return;
    }

    const target = pendingUpdate;
    if (!target) return;

    status.value = "downloading";
    errorMessage.value = null;
    downloadedBytes.value = 0;
    totalBytes.value = 0;

    try {
      await target.downloadAndInstall((event) => {
        switch (event.event) {
          case "Started":
            totalBytes.value = event.data.contentLength ?? 0;
            downloadedBytes.value = 0;
            break;
          case "Progress":
            downloadedBytes.value += event.data.chunkLength;
            break;
          case "Finished":
            status.value = "installing";
            break;
        }
      });

      status.value = "ready";
      setPendingUpdate(null);
      pushToast("更新安装完成", "success", "正在重启 GitPulse 以应用新版本...");
      await relaunch();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      errorMessage.value = msg;
      status.value = "error";
      pushToast("热更下载或安装失败", "error", msg);
    }
  }

  async function openReleasesPage() {
    if (isTauriRuntime()) {
      await openUrl(RELEASES_URL).catch(() => {});
    } else if (typeof window !== "undefined") {
      window.open(RELEASES_URL, "_blank", "noopener,noreferrer");
    }
  }

  return {
    currentVersion,
    status,
    availableVersion,
    releaseNotes,
    releaseDate,
    downloadedBytes,
    totalBytes,
    progressPercent,
    errorMessage,
    lastCheckedAt,
    updateDialogOpen,
    hasUpdate,
    isBusy,
    initVersion,
    checkForUpdates,
    downloadAndInstallUpdate,
    openReleasesPage,
  };
});
