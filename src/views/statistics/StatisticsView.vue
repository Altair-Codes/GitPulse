<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import * as echarts from "echarts";
import { useTheme } from "@/composables/useTheme";
import { useStatisticsStore } from "@/stores/statistics";
import { useRepositoriesStore } from "@/stores/repositories";

const statsStore = useStatisticsStore();
const repoStore = useRepositoriesStore();
const { resolvedTheme } = useTheme();

const chartEl = ref<HTMLElement | null>(null);
let chartInstance: echarts.ECharts | null = null;

const maxProjectCommits = computed(() =>
  Math.max(1, ...statsStore.summary.topRepositories.map((r) => r.commits))
);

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
  window.addEventListener("resize", handleResize);
});

onUnmounted(() => {
  window.removeEventListener("resize", handleResize);
  chartInstance?.dispose();
  chartInstance = null;
});
</script>

<template>
  <div class="gp-scroll h-full w-full">
    <div class="mx-auto max-w-[1120px] space-y-5 p-5">
    <div class="flex items-center justify-between">
      <div>
        <h2 class="text-[14px] font-semibold text-[var(--text-primary)]">开发活动统计</h2>
        <p class="text-[12px] text-[var(--text-secondary)]">
          已按仓库 ID + Commit Hash 自动去重，不会因多分支共用提交重复计数
        </p>
      </div>

      <div class="flex items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-0.5">
        <button
          v-for="d in [
            { val: 1, label: '今日' },
            { val: 7, label: '最近 7 天' },
            { val: 30, label: '最近 30 天' },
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
    </div>

    <!-- Summary Strip -->
    <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
      <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
        <div class="text-[12px] text-[var(--text-secondary)]">活跃项目</div>
        <div class="mt-1.5 font-mono text-[24px] font-semibold tabular-nums text-[var(--text-primary)]">
          {{ statsStore.summary.activeProjects }}
        </div>
      </div>
      <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
        <div class="text-[12px] text-[var(--text-secondary)]">提交次数</div>
        <div class="mt-1.5 font-mono text-[24px] font-semibold tabular-nums text-[var(--accent-cobalt)]">
          {{ statsStore.summary.totalCommits }}
        </div>
      </div>
      <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
        <div class="text-[12px] text-[var(--text-secondary)]">变更文件</div>
        <div class="mt-1.5 font-mono text-[24px] font-semibold tabular-nums text-[var(--text-primary)]">
          {{ statsStore.summary.totalFilesChanged }}
        </div>
      </div>
      <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
        <div class="text-[12px] text-[var(--text-secondary)]">代码净变动</div>
        <div class="mt-1.5 flex items-baseline gap-2 font-mono text-[18px] font-semibold tabular-nums">
          <span class="text-[var(--accent-pulse)]">+{{ statsStore.summary.totalInsertions }}</span>
          <span class="text-[var(--accent-crimson)]">−{{ statsStore.summary.totalDeletions }}</span>
        </div>
      </div>
    </div>

    <!-- Trend Bar Chart -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
      <h3 class="mb-2 text-[13px] font-semibold text-[var(--text-primary)]">
        提交频率趋势
      </h3>
      <div ref="chartEl" class="h-[260px] w-full" />
    </section>

    <!-- Project Distribution -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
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
          <span class="w-36 shrink-0 truncate text-[12.5px] font-medium text-[var(--text-primary)]">
            {{ item.repositoryName }}
          </span>
          <div class="h-2 flex-1 overflow-hidden rounded-full bg-[var(--surface-subtle)]">
            <div
              class="h-full rounded-full bg-[var(--accent-cobalt)] transition-[width] duration-300"
              :style="{ width: `${Math.max(4, (item.commits / maxProjectCommits) * 100)}%` }"
            />
          </div>
          <span class="w-16 shrink-0 text-right font-mono tabular-nums text-[12px] text-[var(--text-secondary)]">
            {{ item.commits }} 次
          </span>
        </button>
      </div>
    </section>
    </div>
  </div>
</template>
