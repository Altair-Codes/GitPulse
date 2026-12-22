<script setup lang="ts">
import { computed } from "vue";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import IdeaRefPillGroup from "@/components/graph/IdeaRefPillGroup.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useDensity } from "@/composables/useDensity";
import type { CommitGraphNode } from "@/types/ipc";

const props = defineProps<{
  nodes: CommitGraphNode[];
  selectedHash: string | null;
  headOid: string | null;
}>();

const emit = defineEmits<{
  (e: "select", node: CommitGraphNode): void;
  (e: "contextmenu", event: MouseEvent, node: CommitGraphNode): void;
}>();

const LANE_COLORS = [
  "#c6c94f", // IDEA olive-gold (like screenshot 3)
  "#4c9aff", // cobalt blue
  "#34d399", // pulse emerald
  "#a78bfa", // violet
  "#f59e0b", // amber
  "#f87171", // coral red
  "#38bdf8", // sky cyan
  "#ec4899", // pink
];

const { densityMetrics } = useDensity();
const rowH = computed(() => densityMetrics.value.graphCanvasRowH);

interface SegPath {
  d: string;
  color: string;
}

interface LayoutRow {
  node: CommitGraphNode;
  col: number;
  color: string;
  isHead: boolean;
  topSegs: SegPath[];
  botSegs: SegPath[];
}

interface Pass1Row {
  node: CommitGraphNode;
  col: number;
  color: string;
  isHead: boolean;
  passThroughCols: number[];
  topEdges: { fromCol: number; toCol: number; color: string }[];
  botEdges: { fromCol: number; toCol: number; color: string }[];
}

function laneColor(col: number): string {
  return LANE_COLORS[col % LANE_COLORS.length];
}

const graphLayout = computed(() => {
  const active: (string | null)[] = [];
  const pass1: Pass1Row[] = [];
  let globalMaxCols = 1;

  for (const node of props.nodes) {
    const incomingIndices: number[] = [];
    for (let i = 0; i < active.length; i++) {
      if (active[i] === node.hash) {
        incomingIndices.push(i);
      }
    }

    let col: number;
    if (incomingIndices.length > 0) {
      col = incomingIndices[0];
    } else {
      const freeIdx = active.indexOf(null);
      if (freeIdx !== -1) {
        col = freeIdx;
      } else {
        col = active.length;
        active.push(null);
      }
    }

    const passThroughCols: number[] = [];
    const topEdges: { fromCol: number; toCol: number; color: string }[] = [];

    for (let i = 0; i < active.length; i++) {
      const expected = active[i];
      if (!expected) continue;
      if (expected === node.hash) {
        topEdges.push({ fromCol: i, toCol: col, color: laneColor(i) });
      } else {
        passThroughCols.push(i);
      }
    }

    for (const idx of incomingIndices) {
      active[idx] = null;
    }

    const parentCols: number[] = [];
    node.parents.forEach((pHash, pIdx) => {
      const existingIdx = active.indexOf(pHash);
      if (existingIdx !== -1) {
        parentCols.push(existingIdx);
      } else if (pIdx === 0) {
        active[col] = pHash;
        parentCols.push(col);
      } else {
        let free = active.indexOf(null);
        if (free === -1) {
          free = active.length;
          active.push(pHash);
        } else {
          active[free] = pHash;
        }
        parentCols.push(free);
      }
    });

    const botEdges = parentCols.map((pCol) => ({
      fromCol: col,
      toCol: pCol,
      color: pCol === col ? laneColor(col) : laneColor(pCol),
    }));

    while (active.length > 0 && active[active.length - 1] === null) {
      active.pop();
    }

    const rowCols = Math.max(col + 1, active.length, ...parentCols.map((c) => c + 1));
    if (rowCols > globalMaxCols) globalMaxCols = rowCols;

    const isHead =
      (props.headOid !== null && node.hash === props.headOid) ||
      node.refs.some((r) => r.isCurrent);

    pass1.push({
      node,
      col,
      color: laneColor(col),
      isHead,
      passThroughCols,
      topEdges,
      botEdges,
    });
  }

  const cols = Math.max(1, globalMaxCols);
  const laneW = cols <= 8 ? 16 : cols <= 14 ? 12 : 9;
  const padX = cols <= 8 ? 12 : cols <= 14 ? 10 : 8;
  const svgWidth = Math.max(34, padX * 2 + Math.max(0, cols - 1) * laneW + 4);
  const strokeWidth = cols > 12 ? 1.5 : 1.75;
  const nodeRadius = cols > 12 ? 3.2 : 3.8;
  const mergeRadius = cols > 12 ? 3.8 : 4.5;
  const headRadius = cols > 12 ? 4.8 : 5.5;
  const lx = (c: number) => padX + c * laneW;
  const h = rowH.value;
  const midY = h / 2;

  const rows: LayoutRow[] = pass1.map((r) => {
    const topSegs: SegPath[] = [];
    const botSegs: SegPath[] = [];

    for (const c of r.passThroughCols) {
      const x = lx(c);
      topSegs.push({ d: `M ${x} 0 L ${x} ${midY}`, color: laneColor(c) });
      botSegs.push({ d: `M ${x} ${midY} L ${x} ${h}`, color: laneColor(c) });
    }

    for (const edge of r.topEdges) {
      const x1 = lx(edge.fromCol);
      const x2 = lx(edge.toCol);
      if (edge.fromCol === edge.toCol) {
        topSegs.push({ d: `M ${x1} 0 L ${x1} ${midY}`, color: edge.color });
      } else {
        topSegs.push({
          d: `M ${x1} 0 C ${x1} ${midY * 0.65}, ${x2} ${midY * 0.35}, ${x2} ${midY}`,
          color: edge.color,
        });
      }
    }

    for (const edge of r.botEdges) {
      const x1 = lx(edge.fromCol);
      const x2 = lx(edge.toCol);
      if (edge.fromCol === edge.toCol) {
        botSegs.push({ d: `M ${x1} ${midY} L ${x1} ${h}`, color: edge.color });
      } else {
        botSegs.push({
          d: `M ${x1} ${midY} C ${x1} ${midY + 10}, ${x2} ${midY + 6}, ${x2} ${h}`,
          color: edge.color,
        });
      }
    }

    return {
      node: r.node,
      col: r.col,
      color: r.color,
      isHead: r.isHead,
      topSegs,
      botSegs,
    };
  });

  return {
    rows,
    svgWidth,
    laneW,
    padX,
    strokeWidth,
    nodeRadius,
    mergeRadius,
    headRadius,
  };
});

function laneX(col: number): number {
  return graphLayout.value.padX + col * graphLayout.value.laneW;
}
</script>

<template>
  <div class="w-full select-none">
    <div
      v-for="row in graphLayout.rows"
      :key="row.node.hash"
      role="button"
      tabindex="0"
      class="group flex cursor-pointer items-center gap-2.5 border-b border-[var(--border-subtle)]/35 pr-3 transition-colors"
      :style="{ height: `${rowH}px` }"
      :class="
        selectedHash === row.node.hash
          ? 'bg-[var(--accent-cobalt-bg)]/55'
          : 'hover:bg-[var(--surface-hover)]/75'
      "
      @click="emit('select', row.node)"
      @contextmenu.prevent="emit('contextmenu', $event, row.node)"
      @keydown.enter="emit('select', row.node)"
    >
      <!-- Left SVG Swimlane Segment -->
      <svg
        class="shrink-0 overflow-hidden"
        :width="graphLayout.svgWidth"
        :height="rowH"
        :viewBox="`0 0 ${graphLayout.svgWidth} ${rowH}`"
      >
        <path
          v-for="(seg, idx) in row.topSegs"
          :key="`t-${idx}`"
          :d="seg.d"
          fill="none"
          :stroke="seg.color"
          :stroke-width="graphLayout.strokeWidth"
          stroke-linecap="round"
        />
        <path
          v-for="(seg, idx) in row.botSegs"
          :key="`b-${idx}`"
          :d="seg.d"
          fill="none"
          :stroke="seg.color"
          :stroke-width="graphLayout.strokeWidth"
          stroke-linecap="round"
        />
        <!-- HEAD Double-Ring Node (IDEA style) -->
        <g v-if="row.isHead">
          <circle
            :cx="laneX(row.col)"
            :cy="rowH / 2"
            :r="graphLayout.headRadius"
            fill="var(--surface-card)"
            :stroke="row.color"
            stroke-width="2"
          />
          <circle :cx="laneX(row.col)" :cy="rowH / 2" r="2.2" :fill="row.color" />
        </g>
        <!-- Merge Commit Node -->
        <g v-else-if="row.node.isMerge">
          <circle
            :cx="laneX(row.col)"
            :cy="rowH / 2"
            :r="graphLayout.mergeRadius"
            :fill="row.color"
            stroke="var(--surface-card)"
            stroke-width="1.4"
          />
          <circle :cx="laneX(row.col)" :cy="rowH / 2" r="1.5" fill="var(--surface-card)" />
        </g>
        <!-- Normal Commit Node -->
        <circle
          v-else
          :cx="laneX(row.col)"
          :cy="rowH / 2"
          :r="graphLayout.nodeRadius"
          :fill="row.color"
          stroke="var(--surface-card)"
          stroke-width="1.2"
        />
      </svg>

      <!-- Commit Subject -->
      <div
        class="flex min-w-0 flex-1 items-center text-[12.5px] text-[var(--text-primary)]"
        :class="row.isHead ? 'font-semibold' : 'font-normal'"
      >
        <CommitMessageText :subject="row.node.subject" class="min-w-0 flex-1" />
      </div>

      <!-- IDEA-style Stacked Branch & Tag Badges (origin & develop_sq | origin & master_sq) -->
      <IdeaRefPillGroup v-if="row.node.refs.length > 0" :refs="row.node.refs" />

      <!-- Author & Relative Time (Right Aligned, IDEA Log style) -->
      <div class="hidden w-[92px] shrink-0 truncate text-right text-[11.5px] text-[var(--text-secondary)] @min-[620px]:block">
        {{ row.node.authorName }}
      </div>
      <div class="w-[114px] shrink-0 whitespace-nowrap text-right font-mono tabular-nums text-[11px] text-[var(--text-muted)]">
        {{ formatRelativeTime(row.node.committedAt) }}
      </div>
    </div>
  </div>
</template>
