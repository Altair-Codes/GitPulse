<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import * as echarts from "echarts";
import { Copy } from "lucide-vue-next";
import { useTheme } from "@/composables/useTheme";
import { pushToast } from "@/composables/useToast";
import { useStatisticsStore } from "@/stores/statistics";
import { useRepositoriesStore } from "@/stores/repositories";
import type { HeatmapDayPoint } from "@/types/ipc";

const statsStore = useStatisticsStore();
const repoStore = useRepositoriesStore();
const { resolvedTheme } = useTheme();

const chartEl = ref<HTMLElement | null>(null);
let chartResizeObserver: ResizeObserver | null = null;
const useRawScope = ref(false);
let chartInstance: echarts.ECharts | null = null;

interface HoveredHeatmapState {
  cell: HeatmapDayPoint;
  x: number;
  y: number;
  placement: "top" | "bottom";
}

const hoveredHeatmap = ref<HoveredHeatmapState | null>(null);
const WEEKDAY_LABELS = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

function formatCount(n: number): string {
  return n.toLocaleString("en-US");
}

function heatmapCellMetrics(cell: HeatmapDayPoint) {
  const insertions = useRawScope.value ? cell.insertions : cell.effectiveInsertions;
  const deletions = useRawScope.value ? cell.deletions : cell.effectiveDeletions;
  const totalLines = insertions + deletions;
  const netLines = insertions - deletions;
  const rawTotalLines = cell.insertions + cell.deletions;
  const weekday = WEEKDAY_LABELS[new Date(`${cell.date}T00:00:00`).getDay()] ?? "";
  return { insertions, deletions, totalLines, netLines, rawTotalLines, weekday };
}

function heatmapAriaLabel(cell: HeatmapDayPoint): string {
  const { insertions, deletions, totalLines } = heatmapCellMetrics(cell);
  if (cell.commits <= 0) {
    return `${cell.date}：暂无提交`;
  }
  return `${cell.date}：${cell.commits} 次提交，共 ${formatCount(totalLines)} 行变动（+${formatCount(insertions)} / −${formatCount(deletions)}）`;
}

function showHeatmapTooltip(cell: HeatmapDayPoint, event: MouseEvent | FocusEvent) {
  const target = event.currentTarget as HTMLElement | null;
  if (!target) return;
  const rect = target.getBoundingClientRect();
  const halfWidth = 128;
  const clampedX = Math.min(
    Math.max(rect.left + rect.width / 2, halfWidth),
    Math.max(halfWidth, window.innerWidth - halfWidth)
  );
  const placeBottom = rect.top < 110;
  hoveredHeatmap.value = {
    cell,
    x: clampedX,
    y: placeBottom ? rect.bottom + 8 : rect.top - 8,
    placement: placeBottom ? "bottom" : "top",
  };
}

function hideHeatmapTooltip() {
  hoveredHeatmap.value = null;
}

const hoveredHeatmapMetrics = computed(() =>
  hoveredHeatmap.value ? heatmapCellMetrics(hoveredHeatmap.value.cell) : null
);

const maxProjectCommits = computed(() =>
  Math.max(1, ...statsStore.summary.topRepositories.map((r) => r.commits))
);

const displayFiles = computed(() =>
  useRawScope.value
    ? statsStore.summary.totalFilesChanged
    : statsStore.summary.effectiveFilesChanged
);

const displayInsertions = computed(() =>
  useRawScope.value
    ? statsStore.summary.rawInsertions
    : statsStore.summary.effectiveInsertions
);

const displayDeletions = computed(() =>
  useRawScope.value
    ? statsStore.summary.rawDeletions
    : statsStore.summary.effectiveDeletions
);

const displayNetLines = computed(
  () => displayInsertions.value - displayDeletions.value
);

const totalTypeCount = computed(() =>
  Math.max(
    1,
    statsStore.summary.commitTypeBreakdown.reduce((acc, item) => acc + item.count, 0)
  )
);

const totalOriginCount = computed(() =>
  Math.max(
    1,
    statsStore.summary.originBreakdown.reduce((acc, item) => acc + item.count, 0)
  )
);

const heatmapColumns = computed(() => {
  const series = statsStore.summary.heatmapSeries;
  if (!series.length) return [];
  const firstDay = new Date(`${series[0].date}T00:00:00`).getDay();
  const padded: (HeatmapDayPoint | null)[] = [
    ...Array.from({ length: firstDay }, () => null),
    ...series,
  ];
  const cols: (HeatmapDayPoint | null)[][] = [];
  for (let i = 0; i < padded.length; i += 7) {
    const slice = padded.slice(i, i + 7);
    while (slice.length < 7) slice.push(null);
    cols.push(slice);
  }
  return cols;
});

function heatColor(commits: number): string {
  if (commits <= 0) return "var(--surface-subtle)";
  if (commits <= 2) return "color-mix(in oklch, var(--accent-pulse) 32%, var(--surface-subtle))";
  if (commits <= 5) return "color-mix(in oklch, var(--accent-pulse) 58%, var(--surface-subtle))";
  if (commits <= 9) return "color-mix(in oklch, var(--accent-pulse) 80%, var(--surface-subtle))";
  return "var(--accent-pulse)";
}

function originLabel(name: string): string {
  switch (name) {
    case "local_unpushed":
      return "本地未推送";
    case "local_synced":
      return "本地提交（已同步）";
    case "remote_fetched":
      return "远程引入";
    default:
      return "历史扫描导入";
  }
}

async function copyMarkdownBrief() {
  const s = statsStore.summary;
  const lines = [
    `# GitPulse 开发活动简报（最近 ${s.days} 天）`,
    "",
    `- **活跃项目**：${s.activeProjects} 个`,
    `- **去重提交次数**：${s.totalCommits} 次`,
    `- **有效代码变动**：+${s.effectiveInsertions} / −${s.effectiveDeletions}（净变动 ${s.effectiveNetLines >= 0 ? `+${s.effectiveNetLines}` : s.effectiveNetLines}，已过滤 lock/生成文件与 ${s.outlierCommitCount} 个异常大提交）`,
    "",
    "## 活跃项目分布",
    ...s.topRepositories.map(
      (r) =>
        `- **${r.repositoryName}**：${r.commits} 次提交（有效 +${r.effectiveInsertions} / −${r.effectiveDeletions}）`
    ),
    "",
    "## 提交类型分布",
    ...s.commitTypeBreakdown.map((t) => `- ${t.name}: ${t.count}`),
  ];
  try {
    await navigator.clipboard.writeText(lines.join("\n"));
    pushToast("Markdown 开发简报已复制到剪贴板", "success");
  } catch (err) {
    pushToast("复制简报失败", "error", String(err));
  }
}

function renderChart() {
  if (!chartEl.value) return;
  if (!chartInstance) {
    chartInstance = echarts.init(chartEl.value);
  }
  const isDark = resolvedTheme.value === "dark";
  const axisLabelColor = isDark ? "#9ca3af" : "#64748b";
  const splitLineColor = isDark ? "rgba(255,255,255,0.06)" : "rgba(15,23,42,0.07)";
  const barColor = isDark ? "#4f8cff" : "#2f6fed";

  const labels = statsStore.summary.dailySeries.map((d) => d.date.slice(5).replace("-", "/"));
  const values = statsStore.summary.dailySeries.map((d) => d.commits);

  chartInstance.setOption({
    animationDuration: 360,
    grid: { top: 20, right: 16, bottom: 26, left: 36 },
    tooltip: {
      trigger: "axis",
      backgroundColor: isDark ? "#1e222b" : "#ffffff",
      borderColor: isDark ? "#333947" : "#e2e8f0",
      textStyle: { color: isDark ? "#f1f5f9" : "#0f172a", fontSize: 12 },
    },
    xAxis: {
      type: "category",
      data: labels,
      axisLine: { show: false },
      axisTick: { show: false },
      axisLabel: { color: axisLabelColor, fontSize: 11 },
    },
    yAxis: {
      type: "value",
      minInterval: 1,
      axisLabel: { color: axisLabelColor, fontSize: 11 },
      splitLine: { lineStyle: { color: splitLineColor, type: "dashed" } },
    },
    series: [
      {
        name: "提交次数",
        type: "bar",
        barMaxWidth: 34,
        data: values,
        itemStyle: {
          color: barColor,
          borderRadius: [5, 5, 2, 2],
        },
      },
    ],
  });
}

function handleResize() {
  chartInstance?.resize();
}

watch(
  () => [statsStore.summary.dailySeries, resolvedTheme.value],
  () => {
    renderChart();
  },
  { deep: true }
);

onMounted(async () => {
  await statsStore.load(7);
  renderChart();
  // 监听图表容器自身尺寸：侧边栏模式切换、详情抽屉拖拽不会触发 window resize
  if (chartEl.value && typeof ResizeObserver !== "undefined") {
    chartResizeObserver = new ResizeObserver(handleResize);
    chartResizeObserver.observe(chartEl.value);
  } else {
    window.addEventListener("resize", handleResize);
  }
});

onUnmounted(() => {
  chartResizeObserver?.disconnect();
  chartResizeObserver = null;
  window.removeEventListener("resize", handleResize);
  chartInstance?.dispose();
  chartInstance = null;
});
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full" @scroll.passive="hideHeatmapTooltip">
    <div class="mx-auto max-w-[1120px] space-y-[var(--gp-section-gap)] p-[var(--gp-page-p)]">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h2 class="text-[14px] font-semibold text-[var(--text-primary)]">开发活动分析中心</h2>
        <p class="text-[12px] text-[var(--text-secondary)]">
          按共享仓库 (`common_git_dir` + `commit_hash`) 自动去重；默认展示过滤 lock/生成文件与异常大提交后的有效代码变动
        </p>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <div class="flex items-center rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-0.5 text-[11.5px]">
          <button
            type="button"
            class="rounded-[var(--radius-pill)] px-2.5 py-1 font-medium"
            :class="!useRawScope ? 'bg-[var(--surface-active)] text-[var(--text-primary)]' : 'text-[var(--text-secondary)]'"
            @click="useRawScope = false"
          >
            有效代码口径
          </button>
          <button
            type="button"
            class="rounded-[var(--radius-pill)] px-2.5 py-1 font-medium"
            :class="useRawScope ? 'bg-[var(--surface-active)] text-[var(--text-primary)]' : 'text-[var(--text-secondary)]'"
            @click="useRawScope = true"
          >
            原始全量
          </button>
        </div>

        <div class="flex items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-0.5">
          <button
            v-for="d in [
              { val: 1, label: '今日' },
              { val: 7, label: '7 天' },
              { val: 30, label: '30 天' },
              { val: 90, label: '90 天' },
            ]"
            :key="d.val"
            type="button"
            class="gp-pressable rounded-[var(--radius-pill)] px-2.5 py-1 text-[12px] font-medium"
            :class="
              statsStore.days === d.val
                ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            "
            @click="statsStore.load(d.val)"
          >
            {{ d.label }}
          </button>
        </div>

        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          @click="copyMarkdownBrief"
        >
          <Copy class="h-3.5 w-3.5" />
          导出 Markdown 简报
        </button>
      </div>
    </div>

    <!-- Summary Strip -->
    <div class="grid grid-cols-2 gap-3 @min-[760px]:grid-cols-4">
      <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
        <div class="text-[12px] text-[var(--text-secondary)]">活跃项目</div>
        <div class="mt-1.5 font-mono text-[24px] font-semibold tabular-nums text-[var(--text-primary)]">
          {{ statsStore.summary.activeProjects }}
        </div>
      </div>
      <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
        <div class="text-[12px] text-[var(--text-secondary)]">去重提交次数</div>
        <div class="mt-1.5 font-mono text-[24px] font-semibold tabular-nums text-[var(--accent-cobalt)]">
          {{ statsStore.summary.totalCommits }}
        </div>
        <div class="mt-1 text-[11px] text-[var(--text-muted)]">
          含 Merge {{ statsStore.summary.mergeCommitCount }} · 异常大提交 {{ statsStore.summary.outlierCommitCount }}
        </div>
      </div>
      <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
        <div class="text-[12px] text-[var(--text-secondary)]">
          {{ useRawScope ? "变更文件（全量）" : "有效变更文件" }}
        </div>
        <div class="mt-1.5 font-mono text-[24px] font-semibold tabular-nums text-[var(--text-primary)]">
          {{ displayFiles }}
        </div>
      </div>
      <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
        <div class="text-[12px] text-[var(--text-secondary)]">
          {{ useRawScope ? "原始增删量" : "有效代码增删量" }}
        </div>
        <div class="mt-1.5 flex items-baseline gap-2 font-mono text-[18px] font-semibold tabular-nums">
          <span class="text-[var(--accent-pulse)]">+{{ displayInsertions }}</span>
          <span class="text-[var(--accent-crimson)]">−{{ displayDeletions }}</span>
        </div>
        <div class="mt-1 font-mono text-[11px] tabular-nums text-[var(--text-muted)]">
          净变动：{{ displayNetLines >= 0 ? `+${displayNetLines}` : displayNetLines }}
        </div>
      </div>
    </div>

    <!-- 365-Day Heatmap -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
      <div class="mb-3 flex items-center justify-between gap-2">
        <div class="flex items-baseline gap-2">
          <h3 class="text-[13px] font-semibold text-[var(--text-primary)]">最近一年提交热力图</h3>
          <span class="text-[11px] text-[var(--text-muted)]">悬停查看每日提交次数与代码行数</span>
        </div>
        <div class="flex items-center gap-1.5 text-[10.5px] text-[var(--text-muted)]">
          <span>少</span>
          <span class="h-2.5 w-2.5 rounded-[2px]" :style="{ backgroundColor: heatColor(0) }" />
          <span class="h-2.5 w-2.5 rounded-[2px]" :style="{ backgroundColor: heatColor(1) }" />
          <span class="h-2.5 w-2.5 rounded-[2px]" :style="{ backgroundColor: heatColor(4) }" />
          <span class="h-2.5 w-2.5 rounded-[2px]" :style="{ backgroundColor: heatColor(7) }" />
          <span class="h-2.5 w-2.5 rounded-[2px]" :style="{ backgroundColor: heatColor(12) }" />
          <span>多</span>
        </div>
      </div>
      <div class="gp-hide-scrollbar overflow-x-auto pb-1" @mouseleave="hideHeatmapTooltip" @scroll.passive="hideHeatmapTooltip">
        <div class="inline-flex gap-[3px]">
          <div v-for="(col, ci) in heatmapColumns" :key="ci" class="flex flex-col gap-[3px]">
            <template v-for="(cell, ri) in col" :key="ri">
              <div
                v-if="cell"
                tabindex="0"
                role="img"
                class="h-[11px] w-[11px] cursor-pointer rounded-[2px] outline-none transition-transform duration-100 hover:scale-125 hover:ring-1 hover:ring-[var(--text-primary)]/50 focus-visible:scale-125 focus-visible:ring-1 focus-visible:ring-[var(--accent-cobalt)]"
                :style="{ backgroundColor: heatColor(cell.commits) }"
                :aria-label="heatmapAriaLabel(cell)"
                @mouseenter="showHeatmapTooltip(cell, $event)"
                @focus="showHeatmapTooltip(cell, $event)"
                @blur="hideHeatmapTooltip"
              />
              <div v-else class="h-[11px] w-[11px] rounded-[2px] bg-transparent" />
            </template>
          </div>
        </div>
      </div>

      <Teleport to="body">
        <div
          v-if="hoveredHeatmap && hoveredHeatmapMetrics"
          class="pointer-events-none fixed z-50 min-w-[216px] max-w-[260px] rounded-[var(--radius-item)] border border-[var(--border-strong)] bg-[var(--surface-elevated)] px-3 py-2 text-[11.5px] text-[var(--text-primary)]"
          :style="{
            left: `${hoveredHeatmap.x}px`,
            top: `${hoveredHeatmap.y}px`,
            transform:
              hoveredHeatmap.placement === 'top'
                ? 'translate(-50%, -100%)'
                : 'translate(-50%, 0)',
            boxShadow: 'var(--shadow-popover)',
          }"
        >
          <div class="flex items-center justify-between gap-3">
            <span class="font-mono text-[11px] font-medium tabular-nums text-[var(--text-secondary)]">
              {{ hoveredHeatmap.cell.date }} · {{ hoveredHeatmapMetrics.weekday }}
            </span>
            <span
              v-if="hoveredHeatmap.cell.commits > 0"
              class="rounded-[4px] bg-[var(--surface-subtle)] px-1.5 py-0.5 text-[10px] text-[var(--text-muted)]"
            >
              {{ useRawScope ? "原始全量" : "有效口径" }}
            </span>
          </div>

          <div v-if="hoveredHeatmap.cell.commits === 0" class="mt-1 text-[11.5px] text-[var(--text-muted)]">
            暂无提交记录
          </div>

          <template v-else>
            <div class="mt-1 flex items-baseline justify-between gap-3 font-mono tabular-nums">
              <span class="font-semibold text-[var(--text-primary)]">
                {{ formatCount(hoveredHeatmap.cell.commits) }} 次提交
              </span>
              <span class="text-[11px] text-[var(--text-secondary)]">
                共 {{ formatCount(hoveredHeatmapMetrics.totalLines) }} 行
              </span>
            </div>

            <div class="mt-1 flex items-center gap-2 font-mono text-[11px] tabular-nums">
              <span class="font-medium text-[var(--accent-pulse)]">
                +{{ formatCount(hoveredHeatmapMetrics.insertions) }}
              </span>
              <span class="font-medium text-[var(--accent-crimson)]">
                −{{ formatCount(hoveredHeatmapMetrics.deletions) }}
              </span>
              <span class="ml-auto text-[10.5px] text-[var(--text-muted)]">
                净 {{ hoveredHeatmapMetrics.netLines >= 0 ? `+${formatCount(hoveredHeatmapMetrics.netLines)}` : `−${formatCount(Math.abs(hoveredHeatmapMetrics.netLines))}` }}
              </span>
            </div>

            <div
              v-if="!useRawScope && hoveredHeatmapMetrics.totalLines === 0 && hoveredHeatmapMetrics.rawTotalLines > 0"
              class="mt-1 border-t border-[var(--border-subtle)] pt-1 font-mono text-[10px] tabular-nums text-[var(--text-muted)]"
            >
              原始 +{{ formatCount(hoveredHeatmap.cell.insertions) }} / −{{ formatCount(hoveredHeatmap.cell.deletions) }}（已过滤 Merge/异常提交）
            </div>
          </template>
        </div>
      </Teleport>
    </section>

    <!-- Trend Bar Chart -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
      <h3 class="mb-2 text-[13px] font-semibold text-[var(--text-primary)]">
        提交频率趋势
      </h3>
      <div ref="chartEl" class="h-[240px] w-full" />
    </section>

    <!-- Type & Origin Breakdown -->
    <div class="grid grid-cols-1 gap-4 @min-[720px]:grid-cols-2">
      <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
        <h3 class="mb-3 text-[13px] font-semibold text-[var(--text-primary)]">Commit 类型分布</h3>
        <div v-if="statsStore.summary.commitTypeBreakdown.length === 0" class="py-4 text-center text-[12px] text-[var(--text-muted)]">
          暂无数据
        </div>
        <div v-else class="space-y-2.5">
          <div v-for="t in statsStore.summary.commitTypeBreakdown" :key="t.name" class="flex items-center gap-3 text-[12px]">
            <span class="w-16 shrink-0 font-mono text-[var(--text-primary)]">{{ t.name }}</span>
            <div class="h-2 flex-1 overflow-hidden rounded-full bg-[var(--surface-subtle)]">
              <div
                class="h-full rounded-full bg-[var(--accent-pulse)]"
                :style="{ width: `${Math.max(3, (t.count / totalTypeCount) * 100)}%` }"
              />
            </div>
            <span class="w-16 shrink-0 text-right font-mono tabular-nums text-[var(--text-secondary)]">
              {{ t.count }} ({{ Math.round((t.count / totalTypeCount) * 100) }}%)
            </span>
          </div>
        </div>
      </section>

      <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
        <h3 class="mb-3 text-[13px] font-semibold text-[var(--text-primary)]">提交来源分布</h3>
        <div v-if="statsStore.summary.originBreakdown.length === 0" class="py-4 text-center text-[12px] text-[var(--text-muted)]">
          暂无数据
        </div>
        <div v-else class="space-y-2.5">
          <div v-for="o in statsStore.summary.originBreakdown" :key="o.name" class="flex items-center gap-3 text-[12px]">
            <span class="w-32 shrink-0 text-[var(--text-primary)]">{{ originLabel(o.name) }}</span>
            <div class="h-2 flex-1 overflow-hidden rounded-full bg-[var(--surface-subtle)]">
              <div
                class="h-full rounded-full bg-[var(--accent-cobalt)]"
                :style="{ width: `${Math.max(3, (o.count / totalOriginCount) * 100)}%` }"
              />
            </div>
            <span class="w-16 shrink-0 text-right font-mono tabular-nums text-[var(--text-secondary)]">
              {{ o.count }} 次
            </span>
          </div>
        </div>
      </section>
    </div>

    <!-- Project Distribution -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
      <h3 class="mb-3 text-[13px] font-semibold text-[var(--text-primary)]">
        活动项目分布
      </h3>
      <div v-if="statsStore.summary.topRepositories.length === 0" class="py-6 text-center text-[12px] text-[var(--text-muted)]">
        该时间范围内暂无提交统计数据
      </div>
      <div v-else class="space-y-3">
        <button
          v-for="item in statsStore.summary.topRepositories"
          :key="item.repositoryId"
          type="button"
          class="flex w-full items-center gap-3 text-left hover:opacity-90"
          @click="repoStore.openRepoDetail(item.repositoryId)"
        >
          <span class="w-40 shrink-0 truncate text-[12.5px] font-medium text-[var(--text-primary)]">
            {{ item.repositoryName }}
          </span>
          <div class="h-2 flex-1 overflow-hidden rounded-full bg-[var(--surface-subtle)]">
            <div
              class="h-full rounded-full bg-[var(--accent-cobalt)] transition-[width] duration-300"
              :style="{ width: `${Math.max(4, (item.commits / maxProjectCommits) * 100)}%` }"
            />
          </div>
          <span class="w-36 shrink-0 text-right font-mono tabular-nums text-[11.5px] text-[var(--text-secondary)]">
            {{ item.commits }} 次 · +{{ useRawScope ? item.insertions : item.effectiveInsertions }}
          </span>
        </button>
      </div>
    </section>
    </div>
  </div>
</template>
