import { computed, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauriRuntime } from "@/api/client";
import type { ThemeMode } from "@/types/ipc";

const themeMode = ref<ThemeMode>("dark");
const systemPrefersDark = ref<boolean>(
  typeof window !== "undefined"
    ? window.matchMedia("(prefers-color-scheme: dark)").matches
    : true
);

let mediaInitialized = false;

export const resolvedTheme = computed<"light" | "dark">(() => {
  if (themeMode.value === "system") {
    return systemPrefersDark.value ? "dark" : "light";
  }
  return themeMode.value;
});

function applyThemeDom(resolved: "light" | "dark") {
  document.documentElement.dataset.theme = resolved;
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
      applyThemeDom(resolvedTheme.value);
    }
  });
}

export function setThemeImmediate(mode: ThemeMode) {
  themeMode.value = mode;
  applyThemeDom(resolvedTheme.value);
}

/**
 * Toggle or set theme with View Transitions API anchor circular ripple.
 */
export async function switchThemeWithRipple(
  nextMode: ThemeMode,
  event?: MouseEvent
): Promise<void> {
  const prevResolved = resolvedTheme.value;
  themeMode.value = nextMode;
  const nextResolved = resolvedTheme.value;

  if (prevResolved === nextResolved) {
    applyThemeDom(nextResolved);
    return;
  }

  const reducedMotion =
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const doc = document as Document & {
    startViewTransition?: (cb: () => void) => {
      ready: Promise<void>;
    };
  };

  if (reducedMotion || typeof doc.startViewTransition !== "function") {
    applyThemeDom(nextResolved);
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
    applyThemeDom(nextResolved);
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

export function useTheme() {
  return {
    themeMode,
    resolvedTheme,
    setThemeImmediate,
    switchThemeWithRipple,
  };
}
