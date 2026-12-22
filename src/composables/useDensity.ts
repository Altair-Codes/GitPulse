import { computed, ref } from "vue";
import type { LayoutDensity } from "@/types/ipc";

const STORAGE_KEY = "gp-layout-density";

export interface DensityOptionMeta {
  id: LayoutDensity;
  label: string;
  badge?: string;
  description: string;
}

export const DENSITY_OPTIONS: DensityOptionMeta[] = [
  {
    id: "compact",
    label: "紧凑",
    description: "高信息密度，单屏容纳更多仓库与提交",
  },
  {
    id: "normal",
    label: "正常",
    badge: "推荐",
    description: "均衡留白与信息效率，默认舒适阅读",
  },
  {
    id: "relaxed",
    label: "宽松",
    description: "充裕行距与呼吸感，适合大屏从容浏览",
  },
];

export interface DensityMetrics {
  tableRowH: number;
  listRowEstimate: number;
  cardEstimate: number;
  cardGap: number;
  cardPaddingX: number;
  graphRowHSingle: number;
  graphNodeYSingle: number;
  graphRowHWithRefs: number;
  graphNodeYWithRefs: number;
  graphCanvasRowH: number;
}

const DENSITY_METRICS_MAP: Record<LayoutDensity, DensityMetrics> = {
  compact: {
    tableRowH: 48,
    listRowEstimate: 62,
    cardEstimate: 164,
    cardGap: 12,
    cardPaddingX: 32,
    graphRowHSingle: 34,
    graphNodeYSingle: 17,
    graphRowHWithRefs: 52,
    graphNodeYWithRefs: 16,
    graphCanvasRowH: 32,
  },
  normal: {
    tableRowH: 58,
    listRowEstimate: 76,
    cardEstimate: 186,
    cardGap: 16,
    cardPaddingX: 40,
    graphRowHSingle: 40,
    graphNodeYSingle: 20,
    graphRowHWithRefs: 60,
    graphNodeYWithRefs: 19,
    graphCanvasRowH: 38,
  },
  relaxed: {
    tableRowH: 68,
    listRowEstimate: 90,
    cardEstimate: 210,
    cardGap: 20,
    cardPaddingX: 48,
    graphRowHSingle: 46,
    graphNodeYSingle: 23,
    graphRowHWithRefs: 68,
    graphNodeYWithRefs: 22,
    graphCanvasRowH: 44,
  },
};

export function normalizeLayoutDensity(val?: string | null): LayoutDensity {
  if (val === "compact" || val === "normal" || val === "relaxed") {
    return val;
  }
  return "normal";
}

function loadInitialDensity(): LayoutDensity {
  if (typeof localStorage !== "undefined") {
    return normalizeLayoutDensity(localStorage.getItem(STORAGE_KEY));
  }
  return "normal";
}

export const layoutDensity = ref<LayoutDensity>(loadInitialDensity());

export const densityMetrics = computed<DensityMetrics>(
  () => DENSITY_METRICS_MAP[layoutDensity.value]
);

export function applyDensityToDom(density: LayoutDensity) {
  const normalized = normalizeLayoutDensity(density);
  layoutDensity.value = normalized;
  if (typeof document !== "undefined") {
    document.documentElement.dataset.density = normalized;
  }
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(STORAGE_KEY, normalized);
  }
}

export function initDensity() {
  applyDensityToDom(layoutDensity.value);
}

export function useDensity() {
  return {
    layoutDensity,
    densityMetrics,
    options: DENSITY_OPTIONS,
    applyDensityToDom,
  };
}
