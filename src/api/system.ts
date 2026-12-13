import { browserMock, invokeCommand } from "./client";
import type {
  AppSettings,
  ExternalTool,
  PlatformCapabilities,
  ScanExclusion,
  ScanPath,
  ScanResult,
  SuggestedScanPath,
  VibrancyMode,
} from "@/types/ipc";

export const systemApi = {
  getPlatformCapabilities: () =>
    invokeCommand<PlatformCapabilities>(
      "get_platform_capabilities",
      undefined,
      browserMock.platform
    ),

  setVibrancyPreference: (mode: VibrancyMode) =>
    invokeCommand<PlatformCapabilities>("set_vibrancy_preference", { mode }, () => ({
      ...browserMock.platform(),
      vibrancyActive: mode !== "disabled",
    })),

  detectExternalTools: () =>
    invokeCommand<ExternalTool[]>("detect_external_tools", undefined, browserMock.tools),

  openInExternalTool: (repoPath: string, toolId: string, customCommand?: string) =>
    invokeCommand<void>(
      "open_in_external_tool",
      { repoPath, toolId, customCommand: customCommand ?? null },
      () => undefined
    ),

  detectDefaultScanPaths: () =>
    invokeCommand<SuggestedScanPath[]>(
      "detect_default_scan_paths",
      undefined,
      browserMock.suggestedPaths
    ),

  getAppSettings: () =>
    invokeCommand<AppSettings>("get_app_settings", undefined, browserMock.settings),

  updateAppSettings: (patch: Partial<AppSettings>) =>
    invokeCommand<AppSettings>("update_app_settings", { patch }, () =>
      browserMock.updateSettings(patch)
    ),

  listScanPaths: () =>
    invokeCommand<ScanPath[]>("list_scan_paths", undefined, browserMock.scanPaths),

  addScanPath: (path: string, maxDepth = 6) =>
    invokeCommand<ScanPath>("add_scan_path", { path, maxDepth }, () => ({
      id: `sp-${Date.now()}`,
      path,
      enabled: true,
      maxDepth,
      createdAt: new Date().toISOString(),
    })),

  removeScanPath: (id: string) =>
    invokeCommand<void>("remove_scan_path", { id }, () => undefined),

  listScanExclusions: () =>
    invokeCommand<ScanExclusion[]>("list_scan_exclusions", undefined, browserMock.exclusions),

  addScanExclusion: (pattern: string) =>
    invokeCommand<ScanExclusion>("add_scan_exclusion", { pattern }, () => ({
      id: `ex-${Date.now()}`,
      pattern,
      isDefault: false,
      enabled: true,
    })),

  toggleScanExclusion: (id: string, enabled: boolean) =>
    invokeCommand<void>("toggle_scan_exclusion", { id, enabled }, () => undefined),

  completeOnboarding: (selectedPaths: string[]) =>
    invokeCommand<ScanResult>("complete_onboarding", { selectedPaths }, () => ({
      scannedDirs: 100,
      discoveredRepos: 4,
      skippedInaccessible: 0,
      markedMissing: 0,
      durationMs: 280,
    })),
};
