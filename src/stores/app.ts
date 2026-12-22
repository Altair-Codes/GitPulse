import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { systemApi } from "@/api/system";
import { watcherApi } from "@/api/watcher";
import { repositoriesApi } from "@/api/repositories";
import { diagnosticsApi } from "@/api/diagnostics";
import {
  applyDensityToDom,
  initDensity,
  normalizeLayoutDensity,
} from "@/composables/useDensity";
import {
  initThemeWatcher,
  setThemeImmediate,
  switchThemePresetWithRipple,
  switchThemeWithRipple,
} from "@/composables/useTheme";
import {
  DEFAULT_COMMIT_CONVENTIONS,
  DEFAULT_COMMIT_GUIDELINE_NOTES,
} from "@/composables/useCommitConventions";
import {
  applyColorSchemeToDom,
  DEFAULT_COLOR_SCHEME,
  mergeColorScheme,
} from "@/composables/useColorScheme";
import { applyCapabilitiesToDom, initVibrancyListener } from "@/composables/useVibrancy";
import { pushToast } from "@/composables/useToast";
import type {
  AppSettings,
  ColorSchemeSettings,
  CommitConventionRule,
  DiagnosticsSnapshot,
  ExternalTool,
  LayoutDensity,
  PlatformCapabilities,
  ScanExclusion,
  ScanPath,
  ScanProgressPayload,
  SuggestedScanPath,
  ThemeMode,
  VibrancyMode,
  WatcherStatus,
} from "@/types/ipc";

export type SidebarMode = "full" | "compact" | "icon";

function loadInitialSidebarMode(): SidebarMode {
  const saved = typeof localStorage !== "undefined" ? localStorage.getItem("gp-sidebar-mode") : null;
  if (saved === "full" || saved === "compact" || saved === "icon") {
    return saved;
  }
  return "full";
}

export const useAppStore = defineStore("app", () => {
  const initialized = ref(false);
  const sidebarMode = ref<SidebarMode>(loadInitialSidebarMode());
  const sidebarCollapsed = computed({
    get: () => sidebarMode.value === "icon",
    set: (val: boolean) => {
      sidebarMode.value = val ? "icon" : "full";
      if (typeof localStorage !== "undefined") {
        localStorage.setItem("gp-sidebar-mode", sidebarMode.value);
      }
    },
  });
  const diagnosticsOpen = ref(false);
  const diagnostics = ref<DiagnosticsSnapshot | null>(null);
  const loadingDiagnostics = ref(false);
  const settings = ref<AppSettings>({
    theme: "dark",
    themePreset: "gitpulse-dark",
    layoutDensity: "normal",
    vibrancyMode: "auto",
    pollIntervalSecs: 60,
    debounceMs: 700,
    activeWorkspaceLimit: 30,
    closeToTray: true,
    launchAtLogin: false,
    notificationsEnabled: true,
    doNotDisturb: false,
    notifyOnCommit: true,
    notifyOnBranchChange: true,
    notifyOnAnomaly: true,
    preferredTerminal: "auto",
    preferredIde: "auto",
    customCliCommand: "codex",
    onboardingCompleted: true,
    allowForcePush: false,
    snapshotRetentionDays: 30,
    snapshotMaxMb: 500,
    protectedBranches: ["main", "master", "master_sq", "release/*"],
    colorScheme: { ...DEFAULT_COLOR_SCHEME },
    commitConventions: DEFAULT_COMMIT_CONVENTIONS.map((c) => ({ ...c, scopes: [...c.scopes] })),
    commitGuidelineNotes: DEFAULT_COMMIT_GUIDELINE_NOTES,
  });
  const capabilities = ref<PlatformCapabilities>({
    os: "macos",
    supportsVibrancy: true,
    reduceTransparency: false,
    vibrancyActive: true,
    gitAvailable: true,
    gitVersion: null,
  });
  const watcherStatus = ref<WatcherStatus>({
    paused: false,
    totalWatchedGit: 0,
    activeWorkspaceWatches: 0,
    lastSyncAt: null,
    pollIntervalSecs: 60,
  });
  const externalTools = ref<ExternalTool[]>([]);
  const scanPaths = ref<ScanPath[]>([]);
  const suggestedPaths = ref<SuggestedScanPath[]>([]);
  const exclusions = ref<ScanExclusion[]>([]);
  const scanning = ref(false);
  const scanProgress = ref<ScanProgressPayload | null>(null);
  const showOnboarding = ref(false);

  async function bootstrap() {
    initThemeWatcher();
    initDensity();
    const [loadedSettings, caps, watcher, tools, paths, excs] = await Promise.all([
      systemApi.getAppSettings(),
      systemApi.getPlatformCapabilities(),
      watcherApi.getStatus(),
      systemApi.detectExternalTools(),
      systemApi.listScanPaths(),
      systemApi.listScanExclusions(),
    ]);

    settings.value = {
      ...loadedSettings,
      themePreset: loadedSettings.themePreset || "gitpulse-dark",
      layoutDensity: normalizeLayoutDensity(loadedSettings.layoutDensity),
      colorScheme: mergeColorScheme(loadedSettings.colorScheme),
      commitConventions:
        loadedSettings.commitConventions && loadedSettings.commitConventions.length > 0
          ? loadedSettings.commitConventions
          : DEFAULT_COMMIT_CONVENTIONS.map((c) => ({ ...c, scopes: [...c.scopes] })),
      commitGuidelineNotes:
        loadedSettings.commitGuidelineNotes ?? DEFAULT_COMMIT_GUIDELINE_NOTES,
    };
    setThemeImmediate(settings.value.theme, settings.value.themePreset);
    applyDensityToDom(settings.value.layoutDensity);
    applyColorSchemeToDom(settings.value.colorScheme);
    capabilities.value = caps;
    applyCapabilitiesToDom(caps);
    initVibrancyListener(() => settings.value.vibrancyMode);
    watcherStatus.value = watcher;
    externalTools.value = tools;
    scanPaths.value = paths;
    exclusions.value = excs;

    if (!loadedSettings.onboardingCompleted && paths.length === 0) {
      suggestedPaths.value = await systemApi.detectDefaultScanPaths();
      showOnboarding.value = true;
    }

    initialized.value = true;
  }

  async function updateSettings(patch: Partial<AppSettings>) {
    const updated = await systemApi.updateAppSettings(patch);
    settings.value = {
      ...updated,
      themePreset: updated.themePreset || settings.value.themePreset || "gitpulse-dark",
      layoutDensity: normalizeLayoutDensity(updated.layoutDensity ?? settings.value.layoutDensity),
      colorScheme: mergeColorScheme(updated.colorScheme),
      commitConventions:
        updated.commitConventions && updated.commitConventions.length > 0
          ? updated.commitConventions
          : settings.value.commitConventions,
      commitGuidelineNotes:
        updated.commitGuidelineNotes ?? settings.value.commitGuidelineNotes,
    };
    if (patch.theme || patch.themePreset) {
      setThemeImmediate(settings.value.theme, settings.value.themePreset);
    }
    if (patch.layoutDensity) {
      applyDensityToDom(settings.value.layoutDensity);
    }
    if (patch.colorScheme) {
      applyColorSchemeToDom(settings.value.colorScheme);
    }
    return settings.value;
  }

  function previewColorScheme(next: ColorSchemeSettings) {
    settings.value.colorScheme = { ...next };
    applyColorSchemeToDom(next);
  }

  async function saveColorScheme(next: ColorSchemeSettings) {
    previewColorScheme(next);
    return updateSettings({ colorScheme: next });
  }

  async function saveCommitConventions(
    rules: CommitConventionRule[],
    guidelineNotes?: string
  ) {
    const patch: Partial<AppSettings> = { commitConventions: rules };
    if (guidelineNotes !== undefined) {
      patch.commitGuidelineNotes = guidelineNotes;
    }
    return updateSettings(patch);
  }

  async function toggleDayNightTheme(event?: MouseEvent) {
    const current = document.documentElement.dataset.theme === "dark" ? "dark" : "light";
    const next: ThemeMode = current === "dark" ? "light" : "dark";
    const res = await switchThemeWithRipple(next, event);
    await updateSettings({ theme: res.mode, themePreset: res.presetId });
  }

  async function setThemeWithTransition(mode: ThemeMode, event?: MouseEvent) {
    const res = await switchThemeWithRipple(mode, event);
    await updateSettings({ theme: res.mode, themePreset: res.presetId });
  }

  async function setThemePresetWithTransition(presetId: string, event?: MouseEvent) {
    const res = await switchThemePresetWithRipple(presetId, event);
    await updateSettings({ theme: res.mode, themePreset: res.presetId });
  }

  async function setLayoutDensity(density: LayoutDensity) {
    const normalized = normalizeLayoutDensity(density);
    applyDensityToDom(normalized);
    settings.value.layoutDensity = normalized;
    await updateSettings({ layoutDensity: normalized });
  }

  async function setVibrancyMode(mode: VibrancyMode) {
    const caps = await systemApi.setVibrancyPreference(mode);
    settings.value.vibrancyMode = mode;
    capabilities.value = caps;
    applyCapabilitiesToDom(caps);
  }

  async function triggerScan(paths?: string[]) {
    if (scanning.value) return;
    scanning.value = true;
    try {
      const res = await repositoriesApi.scanRepositories(paths);
      watcherStatus.value = await watcherApi.getStatus();
      pushToast(
        "仓库扫描完成",
        "success",
        `已发现 ${res.discoveredRepos} 个仓库（耗时 ${(res.durationMs / 1000).toFixed(2)}s）`
      );
      return res;
    } catch (err) {
      pushToast("扫描失败", "error", String(err));
      throw err;
    } finally {
      scanning.value = false;
      scanProgress.value = null;
    }
  }

  async function toggleWatcherPaused() {
    const next = !watcherStatus.value.paused;
    watcherStatus.value = await watcherApi.setPaused(next);
    pushToast(next ? "已暂停实时监听" : "已恢复实时监听", "info");
  }

  function cycleSidebarMode() {
    const order: SidebarMode[] = ["full", "compact", "icon"];
    const next = order[(order.indexOf(sidebarMode.value) + 1) % order.length];
    sidebarMode.value = next;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("gp-sidebar-mode", next);
    }
  }

  function setSidebarMode(mode: SidebarMode) {
    sidebarMode.value = mode;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("gp-sidebar-mode", mode);
    }
  }

  async function loadDiagnostics() {
    loadingDiagnostics.value = true;
    try {
      diagnostics.value = await diagnosticsApi.getSnapshot();
    } finally {
      loadingDiagnostics.value = false;
    }
  }

  async function clearDiagnosticsLogs() {
    await diagnosticsApi.clearLogs();
    await loadDiagnostics();
    pushToast("诊断日志已清空", "info");
  }

  async function addScanPath(path: string) {
    const added = await systemApi.addScanPath(path);
    scanPaths.value = await systemApi.listScanPaths();
    return added;
  }

  async function removeScanPath(id: string) {
    await systemApi.removeScanPath(id);
    scanPaths.value = await systemApi.listScanPaths();
  }

  async function addExclusion(pattern: string) {
    const added = await systemApi.addScanExclusion(pattern);
    exclusions.value = await systemApi.listScanExclusions();
    return added;
  }

  async function loadExclusions() {
    exclusions.value = await systemApi.listScanExclusions();
  }

  async function toggleExclusion(id: string, enabled: boolean) {
    await systemApi.toggleScanExclusion(id, enabled);
    const target = exclusions.value.find((e) => e.id === id);
    if (target) target.enabled = enabled;
  }

  async function finishOnboarding(selectedPaths: string[]) {
    scanning.value = true;
    try {
      await systemApi.completeOnboarding(selectedPaths);
      settings.value.onboardingCompleted = true;
      scanPaths.value = await systemApi.listScanPaths();
      watcherStatus.value = await watcherApi.getStatus();
      showOnboarding.value = false;
      pushToast("初始化扫描完成", "success");
    } finally {
      scanning.value = false;
      scanProgress.value = null;
    }
  }

  async function skipOnboarding() {
    await updateSettings({ onboardingCompleted: true });
    showOnboarding.value = false;
  }

  return {
    initialized,
    sidebarMode,
    sidebarCollapsed,
    diagnosticsOpen,
    diagnostics,
    loadingDiagnostics,
    settings,
    capabilities,
    watcherStatus,
    externalTools,
    scanPaths,
    suggestedPaths,
    exclusions,
    scanning,
    scanProgress,
    showOnboarding,
    bootstrap,
    updateSettings,
    previewColorScheme,
    saveColorScheme,
    saveCommitConventions,
    toggleDayNightTheme,
    setThemeWithTransition,
    setThemePresetWithTransition,
    setLayoutDensity,
    setVibrancyMode,
    triggerScan,
    toggleWatcherPaused,
    cycleSidebarMode,
    setSidebarMode,
    loadDiagnostics,
    clearDiagnosticsLogs,
    addScanPath,
    removeScanPath,
    addExclusion,
    loadExclusions,
    toggleExclusion,
    finishOnboarding,
    skipOnboarding,
  };
});
