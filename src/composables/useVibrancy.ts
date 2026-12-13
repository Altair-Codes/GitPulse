import { ref } from "vue";
import type { PlatformCapabilities, VibrancyMode } from "@/types/ipc";
import { systemApi } from "@/api/system";

const capabilities = ref<PlatformCapabilities>({
  os: "macos",
  supportsVibrancy: false,
  reduceTransparency: false,
  vibrancyActive: false,
  gitAvailable: true,
  gitVersion: null,
});

let listenerAttached = false;

export function applyCapabilitiesToDom(caps: PlatformCapabilities) {
  capabilities.value = caps;
  document.documentElement.dataset.os = caps.os;
  const mediaReduced =
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-reduced-transparency: reduce)").matches;
  const active = caps.vibrancyActive && !caps.reduceTransparency && !mediaReduced;
  document.documentElement.dataset.vibrancy = active ? "active" : "solid";
}

export function initVibrancyListener(getCurrentMode: () => VibrancyMode) {
  if (listenerAttached || typeof window === "undefined") return;
  listenerAttached = true;
  const mq = window.matchMedia("(prefers-reduced-transparency: reduce)");
  mq.addEventListener("change", async () => {
    const caps = await systemApi.setVibrancyPreference(getCurrentMode()).catch(() => null);
    if (caps) applyCapabilitiesToDom(caps);
  });
}

export function useVibrancy() {
  return {
    capabilities,
    applyCapabilitiesToDom,
  };
}
