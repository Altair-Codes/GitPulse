import type { ColorSchemeSettings } from "@/types/ipc";

export const DEFAULT_COLOR_SCHEME: ColorSchemeSettings = {
  pathColor: "#4da3ff",
  branchCurrentColor: "#eab308",
  branchLocalColor: "#10b981",
  branchRemoteColor: "#a78bfa",
  commitConventionEnabled: true,
  commitFeatColor: "#10b981",
  commitFixColor: "#f43f5e",
  commitRefactorColor: "#a855f7",
  commitPerfColor: "#f59e0b",
  commitDocsColor: "#38bdf8",
  commitChoreColor: "#818cf8",
  commitStyleColor: "#ec4899",
  commitTestColor: "#84cc16",
  commitMergeColor: "#06b6d4",
};

export interface ColorSchemePreset {
  id: string;
  label: string;
  description: string;
  scheme: ColorSchemeSettings;
}

export const COLOR_SCHEME_PRESETS: ColorSchemePreset[] = [
  {
    id: "default",
    label: "默认语义 (IDEA)",
    description: "蓝路径、金/翠分支胶囊、规范前缀高区分度",
    scheme: { ...DEFAULT_COLOR_SCHEME },
  },
  {
    id: "vivid",
    label: "鲜明高对比",
    description: "更饱和的语义色彩，适合大屏快速扫视",
    scheme: {
      pathColor: "#38bdf8",
      branchCurrentColor: "#facc15",
      branchLocalColor: "#22c55e",
      branchRemoteColor: "#c084fc",
      commitConventionEnabled: true,
      commitFeatColor: "#22c55e",
      commitFixColor: "#fb7185",
      commitRefactorColor: "#c084fc",
      commitPerfColor: "#fb923c",
      commitDocsColor: "#38bdf8",
      commitChoreColor: "#6366f1",
      commitStyleColor: "#f472b6",
      commitTestColor: "#a3e635",
      commitMergeColor: "#2dd4bf",
    },
  },
  {
    id: "soft",
    label: "柔和护眼",
    description: "低饱和柔和色调，长时间驻留更舒适",
    scheme: {
      pathColor: "#6ca8e8",
      branchCurrentColor: "#d9b35b",
      branchLocalColor: "#52b788",
      branchRemoteColor: "#9f8ad6",
      commitConventionEnabled: true,
      commitFeatColor: "#52b788",
      commitFixColor: "#e06c75",
      commitRefactorColor: "#b48ead",
      commitPerfColor: "#d19a66",
      commitDocsColor: "#61afef",
      commitChoreColor: "#8899c8",
      commitStyleColor: "#d47da8",
      commitTestColor: "#98c379",
      commitMergeColor: "#56b6c2",
    },
  },
];

export function mergeColorScheme(
  partial?: Partial<ColorSchemeSettings> | null
): ColorSchemeSettings {
  return {
    ...DEFAULT_COLOR_SCHEME,
    ...(partial ?? {}),
  };
}

export function applyColorSchemeToDom(scheme?: Partial<ColorSchemeSettings> | null) {
  if (typeof document === "undefined") return;
  const s = mergeColorScheme(scheme);
  const root = document.documentElement.style;
  root.setProperty("--gp-color-path", s.pathColor);
  root.setProperty("--gp-color-branch-current", s.branchCurrentColor);
  root.setProperty("--gp-color-branch-local", s.branchLocalColor);
  root.setProperty("--gp-color-branch-remote", s.branchRemoteColor);
  root.setProperty("--gp-color-commit-feat", s.commitFeatColor);
  root.setProperty("--gp-color-commit-fix", s.commitFixColor);
  root.setProperty("--gp-color-commit-refactor", s.commitRefactorColor);
  root.setProperty("--gp-color-commit-perf", s.commitPerfColor);
  root.setProperty("--gp-color-commit-docs", s.commitDocsColor);
  root.setProperty("--gp-color-commit-chore", s.commitChoreColor);
  root.setProperty("--gp-color-commit-style", s.commitStyleColor);
  root.setProperty("--gp-color-commit-test", s.commitTestColor);
  root.setProperty("--gp-color-commit-merge", s.commitMergeColor);
}

export function getReflogEventBadgeStyle(eventType: string): Record<string, string> {
  const t = eventType.toLowerCase();
  let colorVar = "var(--text-secondary)";
  if (t === "commit" || t === "amend") colorVar = "var(--gp-color-commit-feat)";
  else if (t === "merge") colorVar = "var(--gp-color-commit-merge)";
  else if (t === "checkout" || t === "switch") colorVar = "var(--gp-color-branch-current)";
  else if (t === "reset" || t === "rebase") colorVar = "var(--gp-color-commit-fix)";
  else if (t === "pull" || t === "fetch") colorVar = "var(--gp-color-path)";
  else if (t === "stash") colorVar = "var(--gp-color-commit-refactor)";
  else colorVar = "var(--gp-color-commit-chore)";

  return {
    color: colorVar,
    backgroundColor: `color-mix(in srgb, ${colorVar} 14%, transparent)`,
    borderColor: `color-mix(in srgb, ${colorVar} 30%, transparent)`,
  };
}
