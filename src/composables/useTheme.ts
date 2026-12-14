import { computed, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauriRuntime } from "@/api/client";
import type { ThemeMode } from "@/types/ipc";

export interface ThemePresetMeta {
  id: string;
  name: string;
  subtitle: string;
  appearance: "dark" | "light";
  pairedId: string;
  swatches: {
    sidebar: string;
    canvas: string;
    card: string;
    accent1: string;
    accent2: string;
    accent3: string;
  };
}

export const THEME_PRESETS: ThemePresetMeta[] = [
  // 6 Dark Themes
  {
    id: "gitpulse-dark",
    name: "GitPulse 暗夜",
    subtitle: "默认 Linear 风格深石板灰",
    appearance: "dark",
    pairedId: "gitpulse-light",
    swatches: {
      sidebar: "#1a1c22",
      canvas: "#202229",
      card: "#272a33",
      accent1: "#34d399",
      accent2: "#4c9aff",
      accent3: "#f59e0b",
    },
  },
  {
    id: "github-dark",
    name: "GitHub Dark",
    subtitle: "经典 GitHub 深邃蓝黑",
    appearance: "dark",
    pairedId: "github-light",
    swatches: {
      sidebar: "#0d1117",
      canvas: "#0d1117",
      card: "#161b22",
      accent1: "#3fb950",
      accent2: "#58a6ff",
      accent3: "#d29922",
    },
  },
  {
    id: "idea-darcula",
    name: "IDEA Darcula",
    subtitle: "JetBrains 经典暖炭灰",
    appearance: "dark",
    pairedId: "idea-light",
    swatches: {
      sidebar: "#2b2b2b",
      canvas: "#2b2b2b",
      card: "#3c3f41",
      accent1: "#6a8759",
      accent2: "#6897bb",
      accent3: "#cc7832",
    },
  },
  {
    id: "dracula",
    name: "Dracula 德古拉",
    subtitle: "经典深紫极客夜",
    appearance: "dark",
    pairedId: "gitpulse-light",
    swatches: {
      sidebar: "#21222c",
      canvas: "#282a36",
      card: "#313444",
      accent1: "#50fa7b",
      accent2: "#bd93f9",
      accent3: "#ff79c6",
    },
  },
  {
    id: "sublime-monokai",
    name: "Sublime Monokai",
    subtitle: "Sublime Text 标志性暖炭黑",
    appearance: "dark",
    pairedId: "solarized-light",
    swatches: {
      sidebar: "#1e1f1c",
      canvas: "#272822",
      card: "#32342c",
      accent1: "#a6e22e",
      accent2: "#66d9ef",
      accent3: "#f92672",
    },
  },
  {
    id: "tokyo-night",
    name: "Tokyo Night",
    subtitle: "现代蓝紫午夜霓虹",
    appearance: "dark",
    pairedId: "github-light",
    swatches: {
      sidebar: "#16161e",
      canvas: "#1a1b26",
      card: "#24283b",
      accent1: "#9ece6a",
      accent2: "#7aa2f7",
      accent3: "#bb9af7",
    },
  },

  // 4 Light Themes
  {
    id: "gitpulse-light",
    name: "GitPulse 晨曦",
    subtitle: "原生 macOS 极简冷白",
    appearance: "light",
    pairedId: "gitpulse-dark",
    swatches: {
      sidebar: "#f1f3f6",
      canvas: "#fcfcfd",
      card: "#ffffff",
      accent1: "#10b981",
      accent2: "#2563eb",
      accent3: "#d97706",
    },
  },
  {
    id: "github-light",
    name: "GitHub Light",
    subtitle: "经典 GitHub 清爽纯白",
    appearance: "light",
    pairedId: "github-dark",
    swatches: {
      sidebar: "#f6f8fa",
      canvas: "#ffffff",
      card: "#ffffff",
      accent1: "#1a7f37",
      accent2: "#0969da",
      accent3: "#9a6700",
    },
  },
  {
    id: "idea-light",
    name: "IDEA IntelliJ Light",
    subtitle: "JetBrains 经典浅灰工作台",
    appearance: "light",
    pairedId: "idea-darcula",
    swatches: {
      sidebar: "#ebecf0",
      canvas: "#f7f8fa",
      card: "#ffffff",
      accent1: "#208a3c",
      accent2: "#3574f0",
      accent3: "#c27d0e",
    },
  },
  {
    id: "solarized-light",
    name: "Solarized Light",
    subtitle: "经典羊皮纸护眼暖白",
    appearance: "light",
    pairedId: "sublime-monokai",
    swatches: {
      sidebar: "#eee8d5",
      canvas: "#fdf6e3",
      card: "#fffdf6",
      accent1: "#2aa198",
      accent2: "#268bd2",
      accent3: "#b58900",
    },
  },
];

export function findThemePreset(id?: string | null): ThemePresetMeta {
  return THEME_PRESETS.find((p) => p.id === id) ?? THEME_PRESETS[0];
}

const themeMode = ref<ThemeMode>("dark");
const activeThemePresetId = ref<string>("gitpulse-dark");
const systemPrefersDark = ref<boolean>(
  typeof window !== "undefined"
    ? window.matchMedia("(prefers-color-scheme: dark)").matches
    : true
);

let mediaInitialized = false;

function getStoredPreset(appearance: "dark" | "light"): string {
  if (typeof localStorage !== "undefined") {
    const saved = localStorage.getItem(`gp-last-preset-${appearance}`);
    if (saved && THEME_PRESETS.some((p) => p.id === saved && p.appearance === appearance)) {
      return saved;
    }
  }
  return appearance === "dark" ? "gitpulse-dark" : "gitpulse-light";
}

function rememberPreset(preset: ThemePresetMeta) {
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(`gp-last-preset-${preset.appearance}`, preset.id);
  }
}

export const resolvedTheme = computed<"light" | "dark">(() => {
  if (themeMode.value === "system") {
    return systemPrefersDark.value ? "dark" : "light";
  }
  return themeMode.value;
});

export const currentThemePreset = computed<ThemePresetMeta>(() => {
  const preset = findThemePreset(activeThemePresetId.value);
  if (preset.appearance === resolvedTheme.value) {
    return preset;
  }
  return findThemePreset(getStoredPreset(resolvedTheme.value));
});

function applyThemeDom(resolved: "light" | "dark", presetId: string) {
  document.documentElement.dataset.theme = resolved;
  document.documentElement.dataset.themePreset = presetId;
  if (isTauriRuntime()) {
    getCurrentWindow()
      .setTheme(resolved)
      .catch(() => {});
  }
}

export function initThemeWatcher() {
  if (mediaInitialized || typeof window === "undefined") return;
  mediaInitialized = true;
  const mq = window.matchMedia("(prefers-color-scheme: dark)");
  systemPrefersDark.value = mq.matches;
  mq.addEventListener("change", (e) => {
    systemPrefersDark.value = e.matches;
    if (themeMode.value === "system") {
      const targetPreset = currentThemePreset.value;
      activeThemePresetId.value = targetPreset.id;
      applyThemeDom(resolvedTheme.value, targetPreset.id);
    }
  });
}

export function setThemeImmediate(mode: ThemeMode, presetId?: string | null) {
  themeMode.value = mode;
  const resolved = resolvedTheme.value;
  let chosen: ThemePresetMeta;
  if (presetId) {
    const candidate = findThemePreset(presetId);
    if (mode === "system") {
      chosen =
        candidate.appearance === resolved
          ? candidate
          : findThemePreset(candidate.pairedId);
    } else {
      chosen =
        candidate.appearance === resolved
          ? candidate
          : findThemePreset(getStoredPreset(resolved));
    }
  } else {
    chosen = findThemePreset(getStoredPreset(resolved));
  }
  activeThemePresetId.value = chosen.id;
  rememberPreset(chosen);
  applyThemeDom(resolved, chosen.id);
}

async function runRippleTransition(
  applyFn: () => void,
  event?: MouseEvent
): Promise<void> {
  const reducedMotion =
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const doc = document as Document & {
    startViewTransition?: (cb: () => void) => {
      ready: Promise<void>;
    };
  };

  if (reducedMotion || typeof doc.startViewTransition !== "function") {
    applyFn();
    return;
  }

  let x = window.innerWidth - 48;
  let y = 32;
  if (event) {
    const target = event.currentTarget as HTMLElement | null;
    if (target) {
      const rect = target.getBoundingClientRect();
      x = rect.left + rect.width / 2;
      y = rect.top + rect.height / 2;
    } else {
      x = event.clientX;
      y = event.clientY;
    }
  }

  const endRadius = Math.hypot(
    Math.max(x, window.innerWidth - x),
    Math.max(y, window.innerHeight - y)
  );

  const transition = doc.startViewTransition(() => {
    applyFn();
  });

  try {
    await transition.ready;
    document.documentElement.animate(
      {
        clipPath: [
          `circle(0px at ${x}px ${y}px)`,
          `circle(${endRadius}px at ${x}px ${y}px)`,
        ],
      },
      {
        duration: 420,
        easing: "cubic-bezier(0.22, 1, 0.36, 1)",
        pseudoElement: "::view-transition-new(root)",
      }
    );
  } catch {
    // Graceful fallback if transition aborted
  }
}

/**
 * Switch day / night / system mode with circular ripple, remembering the user's preferred preset for that polarity.
 */
export async function switchThemeWithRipple(
  nextMode: ThemeMode,
  event?: MouseEvent
): Promise<{ mode: ThemeMode; presetId: string }> {
  const prevPreset = activeThemePresetId.value;
  const prevResolved = resolvedTheme.value;
  themeMode.value = nextMode;
  const nextResolved = resolvedTheme.value;

  const currentMeta = findThemePreset(prevPreset);
  const nextPresetMeta =
    currentMeta.appearance === nextResolved
      ? currentMeta
      : findThemePreset(
          nextMode === "system" ? currentMeta.pairedId : getStoredPreset(nextResolved)
        );

  activeThemePresetId.value = nextPresetMeta.id;
  rememberPreset(nextPresetMeta);

  if (prevResolved === nextResolved && prevPreset === nextPresetMeta.id) {
    applyThemeDom(nextResolved, nextPresetMeta.id);
    return { mode: nextMode, presetId: nextPresetMeta.id };
  }

  await runRippleTransition(() => {
    applyThemeDom(nextResolved, nextPresetMeta.id);
  }, event);

  return { mode: nextMode, presetId: nextPresetMeta.id };
}

/**
 * Switch directly to any of the 10 curated theme presets with smooth circular ripple.
 */
export async function switchThemePresetWithRipple(
  presetId: string,
  event?: MouseEvent
): Promise<{ mode: ThemeMode; presetId: string }> {
  const meta = findThemePreset(presetId);
  const prevPreset = activeThemePresetId.value;
  const prevResolved = resolvedTheme.value;

  themeMode.value = meta.appearance;
  activeThemePresetId.value = meta.id;
  rememberPreset(meta);

  if (prevPreset === meta.id && prevResolved === meta.appearance) {
    applyThemeDom(meta.appearance, meta.id);
    return { mode: meta.appearance, presetId: meta.id };
  }

  await runRippleTransition(() => {
    applyThemeDom(meta.appearance, meta.id);
  }, event);

  return { mode: meta.appearance, presetId: meta.id };
}

export function useTheme() {
  return {
    themeMode,
    resolvedTheme,
    currentThemePreset,
    presets: THEME_PRESETS,
    setThemeImmediate,
    switchThemeWithRipple,
    switchThemePresetWithRipple,
  };
}
