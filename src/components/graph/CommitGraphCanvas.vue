<script setup lang="ts">
import { computed } from "vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import type { CommitGraphNode, CommitRefBadge } from "@/types/ipc";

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

const ROW_H = 32;
const LANE_W = 16;
const PAD_X = 12;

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
  maxCols: number;
  mergedRefs: DisplayRefPill[];
}

export interface DisplayRefPill {
  key: string;
  kind: "merged" | "head" | "local" | "remote" | "tag";
  label: string;
  remotePrefix?: string;
  branchName: string;
  isCurrent: boolean;
}

function laneX(col: number): number {
  return PAD_X + col * LANE_W;
}

function laneColor(col: number): string {
  return LANE_COLORS[col % LANE_COLORS.length];
}

/** Merge matching local + remote refs on the same commit into IDEA style "origin & develop_sq" */
function buildIdeaRefs(refs: CommitRefBadge[]): DisplayRefPill[] {
  const pills: DisplayRefPill[] = [];
  const locals = refs.filter((r) => r.kind === "head" || r.kind === "local");
  const remotes = refs.filter((r) => r.kind === "remote");
  const tags = refs.filter((r) => r.kind === "tag");
  const usedRemotes = new Set<string>();

  for (const loc of locals) {
    const matchedRemote = remotes.find(
      (rem) => !usedRemotes.has(rem.name) && rem.shortName === loc.shortName
    );
    if (matchedRemote) {
      usedRemotes.add(matchedRemote.name);
      const remotePrefix = matchedRemote.name.includes("/")
        ? matchedRemote.name.split("/")[0]
        : "origin";
      pills.push({
        key: `merged-${matchedRemote.name}-${loc.name}`,
        kind: "merged",
        label: `${remotePrefix} & ${loc.shortName}`,
        remotePrefix,
        branchName: loc.shortName,
        isCurrent: loc.isCurrent,
      });
    } else {
      pills.push({
        key: `${loc.kind}-${loc.name}`,
        kind: loc.kind === "head" ? "head" : "local",
        label: loc.shortName,
        branchName: loc.shortName,
        isCurrent: loc.isCurrent,
      });
    }
  }

  for (const rem of remotes) {
    if (usedRemotes.has(rem.name)) continue;
    pills.push({
      key: `remote-${rem.name}`,
      kind: "remote",
      label: rem.name,
      branchName: rem.name,
      isCurrent: false,
    });
  }

  for (const t of tags) {
    pills.push({
      key: `tag-${t.name}`,
      kind: "tag",
      label: t.name,
      branchName: t.name,
      isCurrent: false,
    });
  }

  return pills;
}

const layoutRows = computed<LayoutRow[]>(() => {
  const active: (string | null)[] = [];
  const rows: LayoutRow[] = [];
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

    const topSegs: SegPath[] = [];
    const midY = ROW_H / 2;

    // Draw top half segments (y: 0 -> midY) for all currently active lanes
    for (let i = 0; i < active.length; i++) {
      const expected = active[i];
      if (!expected) continue;
      const x = laneX(i);
      if (expected === node.hash) {
        if (i === col) {
          topSegs.push({ d: `M ${x} 0 L ${x} ${midY}`, color: laneColor(i) });
        } else {
          const tx = laneX(col);
          topSegs.push({
            d: `M ${x} 0 C ${x} ${midY * 0.65}, ${tx} ${midY * 0.35}, ${tx} ${midY}`,
            color: laneColor(i),
          });
        }
      } else {
        // Pass-through lane
        topSegs.push({ d: `M ${x} 0 L ${x} ${midY}`, color: laneColor(i) });
      }
    }

    // Clear all lanes that converged into this node
    for (const idx of incomingIndices) {
      active[idx] = null;
    }

    // Assign parents for bottom half (y: midY -> ROW_H)
    const botSegs: SegPath[] = [];
    const parentCols: number[] = [];

    // First draw pass-through bottom halves for lanes untouched by this commit
    for (let i = 0; i < active.length; i++) {
      if (active[i] !== null) {
        const x = laneX(i);
        botSegs.push({ d: `M ${x} ${midY} L ${x} ${ROW_H}`, color: laneColor(i) });
      }
    }

    node.parents.forEach((pHash, pIdx) => {
      if (pIdx === 0) {
        // Primary parent continues straight on the node's own lane unless already active elsewhere
        const existingIdx = active.indexOf(pHash);
        if (existingIdx !== -1) {
          parentCols.push(existingIdx);
        } else {
          active[col] = pHash;
          parentCols.push(col);
        }
      } else {
        // Merge parent
        const existingIdx = active.indexOf(pHash);
        if (existingIdx !== -1) {
          parentCols.push(existingIdx);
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
      }
    });

    // Draw outgoing curves/lines from (col, midY) to each parent lane at y=ROW_H
    const sx = laneX(col);
    for (const pCol of parentCols) {
      const tx = laneX(pCol);
      if (pCol === col) {
        botSegs.push({ d: `M ${sx} ${midY} L ${sx} ${ROW_H}`, color: laneColor(col) });
      } else {
        botSegs.push({
          d: `M ${sx} ${midY} C ${sx} ${midY + 10}, ${tx} ${midY + 6}, ${tx} ${ROW_H}`,
          color: laneColor(pCol),
        });
      }
    }

    // Trim trailing null lanes
    while (active.length > 0 && active[active.length - 1] === null) {
      active.pop();
    }

    const rowCols = Math.max(col + 1, active.length, ...parentCols.map((c) => c + 1));
    if (rowCols > globalMaxCols) globalMaxCols = rowCols;

    const isHead =
      (props.headOid !== null && node.hash === props.headOid) ||
      node.refs.some((r) => r.isCurrent);

    rows.push({
      node,
      col,
      color: laneColor(col),
      isHead,
      topSegs,
      botSegs,
      maxCols: rowCols,
      mergedRefs: buildIdeaRefs(node.refs),
    });
  }

  const finalWidthCols = Math.min(globalMaxCols, 10);
  for (const r of rows) {
    r.maxCols = finalWidthCols;
  }
  return rows;
});

const svgWidth = computed(() => {
  const cols = layoutRows.value[0]?.maxCols ?? 1;
  return Math.max(34, PAD_X * 2 + Math.max(0, cols - 1) * LANE_W + 8);
});
</script>

<template>
  <div class="w-full select-none">
    <div
      v-for="row in layoutRows"
      :key="row.node.hash"
      role="button"
      tabindex="0"
      class="group flex h-[32px] cursor-pointer items-center gap-2.5 border-b border-[var(--border-subtle)]/35 pr-3 transition-colors"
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
        class="shrink-0 overflow-visible"
        :width="svgWidth"
        :height="ROW_H"
        :viewBox="`0 0 ${svgWidth} ${ROW_H}`"
      >
        <path
          v-for="(seg, idx) in row.topSegs"
          :key="`t-${idx}`"
          :d="seg.d"
          fill="none"
          :stroke="seg.color"
          stroke-width="1.75"
          stroke-linecap="round"
        />
        <path
          v-for="(seg, idx) in row.botSegs"
          :key="`b-${idx}`"
          :d="seg.d"
          fill="none"
          :stroke="seg.color"
          stroke-width="1.75"
          stroke-linecap="round"
        />
        <!-- HEAD Double-Ring Node (IDEA style) -->
        <g v-if="row.isHead">
          <circle
            :cx="laneX(row.col)"
            :cy="ROW_H / 2"
            r="5.5"
            fill="var(--surface-card)"
            :stroke="row.color"
            stroke-width="2"
          />
          <circle :cx="laneX(row.col)" :cy="ROW_H / 2" r="2.2" :fill="row.color" />
        </g>
        <!-- Merge Commit Node -->
        <g v-else-if="row.node.isMerge">
          <circle
            :cx="laneX(row.col)"
            :cy="ROW_H / 2"
            r="4.5"
            :fill="row.color"
            stroke="var(--surface-card)"
            stroke-width="1.4"
          />
          <circle :cx="laneX(row.col)" :cy="ROW_H / 2" r="1.5" fill="var(--surface-card)" />
        </g>
        <!-- Normal Commit Node -->
        <circle
          v-else
          :cx="laneX(row.col)"
          :cy="ROW_H / 2"
          r="3.8"
          :fill="row.color"
          stroke="var(--surface-card)"
          stroke-width="1.2"
        />
      </svg>

      <!-- Commit Subject -->
      <div class="min-w-0 flex-1 truncate text-[12.5px] text-[var(--text-primary)]">
        <span :class="row.isHead ? 'font-semibold' : 'font-normal'">
          {{ row.node.subject }}
        </span>
      </div>

      <!-- IDEA-style Stacked Branch & Tag Badges (Screenshot 3 style) -->
      <div v-if="row.mergedRefs.length > 0" class="flex shrink-0 items-center gap-2">
        <span
          v-for="pill in row.mergedRefs"
          :key="pill.key"
          class="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded px-1.5 py-0.5 font-mono text-[11px]"
          :class="
            pill.isCurrent
              ? 'bg-[var(--surface-subtle)]/90 font-semibold text-[var(--text-primary)] ring-1 ring-[#c6c94f]/60'
              : pill.kind === 'tag'
                ? 'bg-[var(--accent-cobalt-bg)]/50 text-[var(--accent-cobalt)]'
                : 'bg-[var(--surface-subtle)]/65 text-[var(--text-secondary)]'
          "
        >
          <!-- Stacked dual IDEA tag icon for merged local & remote (origin & develop_sq) -->
          <svg
            v-if="pill.kind === 'merged'"
            class="h-3.5 w-4 shrink-0"
            viewBox="0 0 18 14"
            fill="none"
          >
            <!-- Back remote purple tag -->
            <path
              d="M2.5 7L6.5 2.5H12.5V11.5H6.5L2.5 7Z"
              stroke="#a78bfa"
              stroke-width="1.35"
              stroke-linejoin="round"
            />
            <!-- Front local green/gold tag -->
            <path
              d="M6.2 7L10.2 2.5H16.2V11.5H10.2L6.2 7Z"
              fill="var(--surface-card)"
              :stroke="pill.isCurrent ? '#eab308' : '#34d399'"
              stroke-width="1.35"
              stroke-linejoin="round"
            />
            <circle cx="13" cy="7" r="1.1" :fill="pill.isCurrent ? '#eab308' : '#34d399'" />
          </svg>
          <!-- Single tag icon for local / head / remote / tag -->
          <svg v-else class="h-3.5 w-3.5 shrink-0" viewBox="0 0 14 14" fill="none">
            <path
              d="M2 7L6 2.5H12.2V11.5H6L2 7Z"
              :stroke="
                pill.kind === 'head'
                  ? '#eab308'
                  : pill.kind === 'local'
                    ? '#34d399'
                    : pill.kind === 'remote'
                      ? '#a78bfa'
                      : '#38bdf8'
              "
              stroke-width="1.35"
              stroke-linejoin="round"
            />
            <circle
              cx="9.2"
              cy="7"
              r="1.1"
              :fill="
                pill.kind === 'head'
                  ? '#eab308'
                  : pill.kind === 'local'
                    ? '#34d399'
                    : pill.kind === 'remote'
                      ? '#a78bfa'
                      : '#38bdf8'
              "
            />
          </svg>
          <span>{{ pill.label }}</span>
        </span>
      </div>

      <!-- Author & Relative Time (Right Aligned, IDEA Log style) -->
      <div class="hidden w-[92px] shrink-0 truncate text-right text-[11.5px] text-[var(--text-secondary)] sm:block">
        {{ row.node.authorName }}
      </div>
      <div class="w-[82px] shrink-0 text-right font-mono tabular-nums text-[11px] text-[var(--text-muted)]">
        {{ formatRelativeTime(row.node.committedAt) }}
      </div>
    </div>
  </div>
</template>
