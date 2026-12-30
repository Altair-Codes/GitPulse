<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import {
  ArrowUpRight,
  ChevronDown,
  ChevronRight,
  Copy,
  FileCode2,
  GitBranch,
  GitCompare,
  GitMerge,
  RefreshCw,
  RotateCcw,
  X,
} from "lucide-vue-next";
import { commitsApi } from "@/api/commits";
import { visualGitApi } from "@/api/visualGit";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import UnifiedSplitDiffViewer from "@/components/diff/UnifiedSplitDiffViewer.vue";
import IdeaRefPillGroup from "@/components/graph/IdeaRefPillGroup.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useDensity } from "@/composables/useDensity";
import { pushToast } from "@/composables/useToast";
import type { BranchItem, CommitGraphNode, CommitRefBadge } from "@/types/ipc";

const props = defineProps<{
  repositoryId: string;
  branches?: BranchItem[];
  writeBusy?: boolean;
  compact?: boolean;
  refreshKey?: string | null;
}>();

const emit = defineEmits<{
  (e: "revert", commitHash: string, subject: string): void;
  (e: "cherryPick", commitHash: string, subject: string): void;
  (e: "reset", mode: "soft" | "mixed" | "hard", commitHash: string, shortHash: string): void;
  (e: "navigateTopology", commitHash?: string): void;
}>();

const router = useRouter();
const { densityMetrics } = useDensity();

const LANE_COLORS = ["#c6c94f", "#4c9aff", "#34d399", "#a78bfa", "#f59e0b", "#f87171", "#38bdf8", "#ec4899"];

const loading = ref(false);
const nodes = ref<CommitGraphNode[]>([]);
const headOid = ref<string | null>(null);
const hasMore = ref(false);
const expandedHash = ref<string | null>(null);
const branchFilter = ref<string>("all");

// Expanded commit detail diff/files
const loadingDiff = ref(false);
const expandedDiffText = ref("");
const expandedDiffTruncated = ref(false);
const expandedFiles = ref<{ path: string; adds: number; dels: number }[]>([]);
const diffModalOpen = ref(false);
const diffModalTitle = ref("");
const diffModalFile = ref<string | null>(null);
const diffModalText = ref("");
const diffModalTruncated = ref(false);

interface SegPath {
  d: string;
  color: string;
}

interface CompactRow {
  node: CommitGraphNode;
  col: number;
  color: string;
  isHead: boolean;
  rowH: number;
  nodeY: number;
  fullSegs: SegPath[];
  topSegs: SegPath[];
  botSegs: SegPath[];
}

interface Pass1Row {
  node: CommitGraphNode;
  col: number;
  color: string;
  isHead: boolean;
  rowH: number;
  nodeY: number;
  passThroughCols: number[];
  topEdges: { fromCol: number; toCol: number; color: string }[];
  botEdges: { fromCol: number; toCol: number; color: string }[];
}

function laneColor(col: number): string {
  return LANE_COLORS[col % LANE_COLORS.length];
}

const graphLayout = computed(() => {
  const {
    graphRowHSingle: rowHSingle,
    graphRowHWithRefs: rowHWithRefs,
    graphNodeYSingle: nodeYSingle,
    graphNodeYWithRefs: nodeYWithRefs,
  } = densityMetrics.value;
  const active: (string | null)[] = [];
  const pass1: Pass1Row[] = [];
  let maxCols = 1;

  for (const node of nodes.value) {
    const incoming: number[] = [];
    for (let i = 0; i < active.length; i++) {
      if (active[i] === node.hash) incoming.push(i);
    }

    let col: number;
    if (incoming.length > 0) {
      col = incoming[0];
    } else {
      const free = active.indexOf(null);
      if (free !== -1) col = free;
      else {
        col = active.length;
        active.push(null);
      }
    }

    const rowH = node.refs.length > 0 ? rowHWithRefs : rowHSingle;
    const nodeY = node.refs.length > 0 ? nodeYWithRefs : nodeYSingle;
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

    for (const idx of incoming) active[idx] = null;

    const parentCols: number[] = [];
    node.parents.forEach((pHash, pIdx) => {
      const existing = active.indexOf(pHash);
      if (pIdx === 0) {
        if (existing !== -1) parentCols.push(existing);
        else {
          active[col] = pHash;
          parentCols.push(col);
        }
      } else if (existing !== -1) {
        parentCols.push(existing);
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

    while (active.length > 0 && active[active.length - 1] === null) active.pop();
    maxCols = Math.max(maxCols, col + 1, active.length, ...parentCols.map((c) => c + 1));

    const isHead =
      (headOid.value !== null && node.hash === headOid.value) ||
      node.refs.some((r) => r.isCurrent);

    pass1.push({
      node,
      col,
      color: laneColor(col),
      isHead,
      rowH,
      nodeY,
      passThroughCols,
      topEdges,
      botEdges,
    });
  }

  const cols = Math.max(1, maxCols);
  const laneW = cols <= 5 ? 13 : cols <= 8 ? 10 : cols <= 12 ? 8 : 7;
  const padX = cols <= 5 ? 9 : cols <= 8 ? 8 : cols <= 12 ? 7 : 6;
  const svgWidth = Math.max(24, padX * 2 + Math.max(0, cols - 1) * laneW + 2);
  const strokeWidth = cols > 8 ? 1.5 : 1.75;
  const nodeRadius = cols > 8 ? 3 : 3.4;
  const mergeRadius = cols > 8 ? 3.5 : 4;
  const headRadius = cols > 8 ? 4.2 : 4.8;
  const lx = (c: number) => padX + c * laneW;

  const rows: CompactRow[] = pass1.map((r) => {
    const fullSegs: SegPath[] = r.passThroughCols.map((c) => {
      const x = lx(c);
      return { d: `M ${x} 0 L ${x} ${r.rowH}`, color: laneColor(c) };
    });

    const topSegs: SegPath[] = r.topEdges.map((edge) => {
      const x1 = lx(edge.fromCol);
      const x2 = lx(edge.toCol);
      if (edge.fromCol === edge.toCol) {
        return { d: `M ${x1} 0 L ${x1} ${r.nodeY}`, color: edge.color };
      }
      return {
        d: `M ${x1} 0 C ${x1} ${r.nodeY * 0.65}, ${x2} ${r.nodeY * 0.35}, ${x2} ${r.nodeY}`,
        color: edge.color,
      };
    });

    const botSegs: SegPath[] = r.botEdges.map((edge) => {
      const x1 = lx(edge.fromCol);
      const x2 = lx(edge.toCol);
      if (edge.fromCol === edge.toCol) {
        return { d: `M ${x1} ${r.nodeY} L ${x1} ${r.rowH}`, color: edge.color };
      }
      const span = r.rowH - r.nodeY;
      return {
        d: `M ${x1} ${r.nodeY} C ${x1} ${r.nodeY + span * 0.55}, ${x2} ${r.nodeY + span * 0.35}, ${x2} ${r.rowH}`,
        color: edge.color,
      };
    });

    return {
      node: r.node,
      col: r.col,
      color: r.color,
      isHead: r.isHead,
      rowH: r.rowH,
      nodeY: r.nodeY,
      fullSegs,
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

function parseDiffFilesStats(diffText: string): { path: string; adds: number; dels: number }[] {
  const files: { path: string; adds: number; dels: number }[] = [];
  let cur: { path: string; adds: number; dels: number } | null = null;
  for (const line of diffText.split("\n")) {
    const m = line.match(/^diff --git a\/(.+?) b\/(.+)$/);
    if (m) {
      cur = { path: m[2], adds: 0, dels: 0 };
      files.push(cur);
    } else if (cur) {
      if (line.startsWith("+") && !line.startsWith("+++")) cur.adds += 1;
      else if (line.startsWith("-") && !line.startsWith("---")) cur.dels += 1;
    }
  }
  return files;
}

async function loadGraph(reset = true) {
  if (!props.repositoryId) return;
  loading.value = true;
  try {
    const offset = reset ? 0 : nodes.value.length;
    const page = await visualGitApi.getCommitGraph({
      repositoryId: props.repositoryId,
      branchFilter: branchFilter.value === "all" ? null : branchFilter.value,
      limit: 60,
      offset,
    });
    headOid.value = page.headOid;
    hasMore.value = page.hasMore;
    nodes.value = reset ? page.nodes : [...nodes.value, ...page.nodes];
  } catch {
    if (reset) nodes.value = [];
  } finally {
    loading.value = false;
  }
}

async function toggleExpand(node: CommitGraphNode) {
  if (expandedHash.value === node.hash) {
    expandedHash.value = null;
    return;
  }
  expandedHash.value = node.hash;
  loadingDiff.value = true;
  expandedFiles.value = [];
  expandedDiffText.value = "";
  try {
    const res = await commitsApi.getCommitFileDiff(props.repositoryId, node.hash, null);
    expandedDiffText.value = res.diffText;
    expandedDiffTruncated.value = res.truncated;
    expandedFiles.value = parseDiffFilesStats(res.diffText);
  } catch (err) {
    pushToast("读取提交变更失败", "error", String(err));
  } finally {
    loadingDiff.value = false;
  }
}

async function openCommitDiffModal(node: CommitGraphNode, filePath: string | null) {
  diffModalTitle.value = `${node.shortHash} · ${node.subject}`;
  diffModalFile.value = filePath;
  diffModalOpen.value = true;
  if (filePath === null && expandedHash.value === node.hash && expandedDiffText.value) {
    diffModalText.value = expandedDiffText.value;
    diffModalTruncated.value = expandedDiffTruncated.value;
    return;
  }
  try {
    const res = await commitsApi.getCommitFileDiff(props.repositoryId, node.hash, filePath);
    diffModalText.value = res.diffText;
    diffModalTruncated.value = res.truncated;
  } catch (err) {
    pushToast("加载代码差异失败", "error", String(err));
  }
}

function goFullTopology(commitHash?: string) {
  emit("navigateTopology", commitHash);
  router.push({
    path: "/branches",
    query: commitHash
      ? { repoId: props.repositoryId, commitHash }
      : { repoId: props.repositoryId },
  });
}

async function copyHash(hash: string) {
  try {
    await navigator.clipboard.writeText(hash);
    pushToast("已复制提交 Hash", "info", hash.slice(0, 10));
  } catch {
    // ignore
  }
}

function getMergeContextRefs(node: CommitGraphNode): CommitRefBadge[] {
  if (!node.isMerge) return node.refs;
  const combined: CommitRefBadge[] = [...node.refs];
  const seen = new Set(combined.map((r) => `${r.kind}:${r.name}`));
  for (const parentHash of node.parents) {
    const parentNode = nodes.value.find((n) => n.hash === parentHash);
    if (!parentNode) continue;
    for (const r of parentNode.refs) {
      const k = `${r.kind}:${r.name}`;
      if (!seen.has(k)) {
        seen.add(k);
        combined.push(r);
      }
    }
  }
  return combined;
}

watch(
  () => props.repositoryId,
  () => {
    expandedHash.value = null;
    branchFilter.value = "all";
    loadGraph(true);
  }
);

watch(
  () => props.refreshKey,
  (next, prev) => {
    if (next && prev && next !== prev) {
      loadGraph(true);
    }
  }
);

onMounted(() => loadGraph(true));
</script>

<template>
  <div class="@container space-y-2">
    <!-- Top Mini Bar -->
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex min-w-0 items-center gap-1.5">
        <select
          v-if="branches && branches.length > 0"
          v-model="branchFilter"
          class="gp-select h-6 max-w-[165px] text-[11px]"
          title="按分支筛选提交记录（默认包含本地与远端跟踪分支）"
          @change="loadGraph(true)"
        >
          <option value="all">全部分支</option>
          <option v-for="b in branches" :key="b.id" :value="b.name">
            {{ b.isRemote ? `[远端] ${b.name}` : b.name }}
          </option>
        </select>
        <span v-else class="truncate text-[11px] text-[var(--text-muted)]">
          点击任意提交可展开分支脉络、变更文件与操作栏
        </span>
      </div>
      <div class="flex shrink-0 items-center gap-1.5">
        <button
          type="button"
          class="gp-pressable inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          :disabled="loading"
          @click="loadGraph(true)"
        >
          <RefreshCw class="h-3 w-3" :class="{ 'animate-spin': loading }" /> 刷新
        </button>
        <button
          type="button"
          class="gp-pressable inline-flex items-center gap-1 rounded border border-[var(--accent-cobalt)]/40 bg-[var(--accent-cobalt-bg)]/35 px-2 py-0.5 text-[11px] font-medium text-[var(--accent-cobalt)] hover:opacity-90"
          @click="goFullTopology()"
        >
          <GitBranch class="h-3 w-3" /> 完整分支拓扑
        </button>
      </div>
    </div>

    <!-- Compact DAG Commit Stream -->
    <div
      v-if="!loading && graphLayout.rows.length === 0"
      class="rounded-[var(--radius-item)] border border-dashed border-[var(--border-subtle)] py-8 text-center text-[12px] text-[var(--text-muted)]"
    >
      暂无提交记录
    </div>

    <div
      v-else
      class="overflow-hidden rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
    >
      <div
        v-for="row in graphLayout.rows"
        :key="row.node.hash"
        class="border-b border-[var(--border-subtle)]/45 last:border-b-0"
      >
        <!-- Compact Single Row (IDEA style) -->
        <div
          role="button"
          tabindex="0"
          class="flex cursor-pointer items-stretch gap-1.5 pr-2.5 transition-colors"
          :style="{ height: `${row.rowH}px` }"
          :class="
            expandedHash === row.node.hash
              ? 'bg-[var(--accent-cobalt-bg)]/45'
              : 'hover:bg-[var(--surface-hover)]/70'
          "
          @click="toggleExpand(row.node)"
          @keydown.enter="toggleExpand(row.node)"
        >
          <!-- Mini SVG DAG Track -->
          <svg
            class="block shrink-0 overflow-hidden"
            :width="graphLayout.svgWidth"
            :height="row.rowH"
            :viewBox="`0 0 ${graphLayout.svgWidth} ${row.rowH}`"
          >
            <path
              v-for="(seg, idx) in row.fullSegs"
              :key="`f-${idx}`"
              :d="seg.d"
              fill="none"
              :stroke="seg.color"
              :stroke-width="graphLayout.strokeWidth"
              stroke-linecap="round"
            />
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
            <g v-if="row.isHead">
              <circle
                :cx="laneX(row.col)"
                :cy="row.nodeY"
                :r="graphLayout.headRadius"
                fill="var(--surface-card)"
                :stroke="row.color"
                stroke-width="1.8"
              />
              <circle :cx="laneX(row.col)" :cy="row.nodeY" r="1.9" :fill="row.color" />
            </g>
            <g v-else-if="row.node.isMerge">
              <circle
                :cx="laneX(row.col)"
                :cy="row.nodeY"
                :r="graphLayout.mergeRadius"
                :fill="row.color"
                stroke="var(--surface-card)"
                stroke-width="1.2"
              />
              <circle :cx="laneX(row.col)" :cy="row.nodeY" r="1.4" fill="var(--surface-card)" />
            </g>
            <circle
              v-else
              :cx="laneX(row.col)"
              :cy="row.nodeY"
              :r="graphLayout.nodeRadius"
              :fill="row.color"
              stroke="var(--surface-card)"
              stroke-width="1.1"
            />
          </svg>

          <!-- Subject + Author + Compact Refs -->
          <div class="flex min-w-0 flex-1 flex-col justify-center overflow-hidden">
            <div class="flex h-[20px] min-w-0 items-center gap-1.5">
              <div
                class="flex min-w-0 flex-1 items-center text-[12px] text-[var(--text-primary)]"
                :class="row.isHead ? 'font-semibold' : 'font-normal'"
              >
                <CommitMessageText :subject="row.node.subject" class="min-w-0 flex-1" />
              </div>
              <span
                class="hidden max-w-[68px] shrink-0 truncate text-[10.5px] text-[var(--text-secondary)] @min-[300px]:inline"
                :title="row.node.authorName"
              >
                {{ row.node.authorName }}
              </span>
              <span class="shrink-0 font-mono tabular-nums text-[10.5px] text-[var(--text-muted)]">
                {{ formatRelativeTime(row.node.committedAt) }}
              </span>
              <ChevronDown
                v-if="expandedHash === row.node.hash"
                class="h-3.5 w-3.5 shrink-0 text-[var(--accent-cobalt)]"
              />
              <ChevronRight v-else class="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
            </div>
            <!-- Branch / Tag Badges row when refs exist (strict single line so SVG height stays 52px) -->
            <div v-if="row.node.refs.length > 0" class="mt-0.5 flex h-[20px] min-w-0 items-center overflow-hidden">
              <IdeaRefPillGroup :refs="row.node.refs" compact fit />
            </div>
          </div>
        </div>

        <!-- Expanded Inline Commit & Branch Detail Card -->
        <div
          v-if="expandedHash === row.node.hash"
          class="space-y-2.5 border-t border-[var(--border-subtle)]/70 bg-[var(--surface-subtle)]/40 px-3.5 py-3 text-[11.5px]"
        >
          <!-- Commit metadata + merge parent info -->
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex flex-wrap items-center gap-2 font-mono text-[11px] text-[var(--text-secondary)]">
              <button
                type="button"
                class="inline-flex items-center gap-1 rounded bg-[var(--surface-card)] px-1.5 py-0.5 text-[var(--accent-cobalt)] hover:underline"
                title="点击复制完整 Hash"
                @click.stop="copyHash(row.node.hash)"
              >
                {{ row.node.shortHash }}
                <Copy class="h-2.5 w-2.5" />
              </button>
              <span class="font-sans">{{ row.node.authorName }}</span>
              <span
                v-if="!loadingDiff && expandedFiles.length > 0"
                class="rounded bg-[var(--surface-card)] px-1.5 py-0.5 font-sans tabular-nums text-[10.5px] text-[var(--text-muted)]"
              >
                {{ expandedFiles.length }} 个变更文件
              </span>
              <span
                v-if="row.node.isMerge"
                class="inline-flex items-center gap-1 rounded bg-[var(--accent-cobalt-bg)]/50 px-1.5 py-0.5 font-sans text-[10.5px] text-[var(--accent-cobalt)]"
              >
                <GitMerge class="h-3 w-3" /> 合并提交 (父节点 {{ row.node.parents.map((p) => p.slice(0, 7)).join(' + ') }})
              </span>
            </div>

            <div class="flex items-center gap-1.5">
              <button
                type="button"
                class="gp-pressable inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-0.5 text-[11px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
                @click.stop="openCommitDiffModal(row.node, null)"
              >
                <GitCompare class="h-3 w-3 text-[var(--accent-cobalt)]" /> 分栏差异
              </button>
              <button
                type="button"
                class="gp-pressable inline-flex items-center gap-1 rounded border border-[var(--accent-cobalt)]/40 bg-[var(--accent-cobalt-bg)]/40 px-2 py-0.5 text-[11px] font-medium text-[var(--accent-cobalt)] hover:opacity-90"
                @click.stop="goFullTopology(row.node.hash)"
              >
                <ArrowUpRight class="h-3 w-3" /> 拓扑图定位
              </button>
            </div>
          </div>

          <!-- Merge Branch Context Pills (e.g. origin & develop_sq | origin & master_sq) -->
          <div
            v-if="row.node.isMerge && getMergeContextRefs(row.node).length > 0"
            class="flex flex-wrap items-center gap-1.5"
          >
            <span class="text-[10.5px] text-[var(--text-muted)]">涉及分支：</span>
            <IdeaRefPillGroup :refs="getMergeContextRefs(row.node)" compact wrap />
          </div>

          <!-- Changed files list (single isolated scroll surface, hidden scrollbar) -->
          <div
            v-if="loadingDiff"
            class="rounded-[var(--radius-item)] border border-[var(--border-subtle)]/80 bg-[var(--surface-card)] px-3 py-4 text-center text-[11.5px] text-[var(--text-muted)]"
          >
            正在读取变更文件列表...
          </div>
          <div
            v-else-if="expandedFiles.length === 0"
            class="rounded-[var(--radius-item)] border border-[var(--border-subtle)]/80 bg-[var(--surface-card)] px-3 py-3 text-center text-[11.5px] text-[var(--text-muted)]"
          >
            未检测到文本文件差异（空提交或仅元数据变更）
          </div>
          <div
            v-else
            class="gp-subscroll space-y-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)]/85 bg-[var(--surface-card)] p-2"
            :class="compact ? 'max-h-[360px]' : 'max-h-[460px]'"
          >
            <button
              v-for="f in expandedFiles"
              :key="f.path"
              type="button"
              class="flex w-full items-center justify-between gap-3 rounded-[var(--radius-pill)] px-2.5 py-1.5 text-left font-mono text-[11.5px] transition-colors duration-150 ease-out hover:bg-[var(--surface-hover)]"
              :title="f.path"
              @click.stop="openCommitDiffModal(row.node, f.path)"
            >
              <span class="gp-path-text flex min-w-0 flex-1 items-center gap-2 truncate">
                <FileCode2 class="h-3.5 w-3.5 shrink-0 opacity-75" />
                <span class="truncate">{{ f.path }}</span>
              </span>
              <span class="shrink-0 tabular-nums text-[11px]">
                <span class="text-[var(--accent-pulse)]">+{{ f.adds }}</span>
                <span class="ml-1.5 text-[var(--accent-crimson)]">-{{ f.dels }}</span>
              </span>
            </button>
          </div>

          <!-- Clean Chinese Action Strip (only visible when expanded!) -->
          <div class="flex flex-wrap items-center gap-1.5 pt-0.5 text-[11px]">
            <button
              type="button"
              class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-0.5 text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              :disabled="writeBusy"
              title="生成一条新的反转提交来抵消这次改动，不改写历史"
              @click.stop="emit('revert', row.node.hash, row.node.subject)"
            >
              撤销此提交
            </button>
            <button
              type="button"
              class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-0.5 text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              :disabled="writeBusy"
              title="仅将这一条提交的改动复制到当前分支（执行前自动建快照）"
              @click.stop="emit('cherryPick', row.node.hash, row.node.subject)"
            >
              提取此提交
            </button>
            <button
              type="button"
              class="gp-pressable inline-flex items-center gap-0.5 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-0.5 text-[var(--accent-amber)] hover:bg-[var(--accent-amber-bg)]/40"
              :disabled="writeBusy"
              title="将分支回退到此提交并保留工作区代码改动（执行前自动建快照）"
              @click.stop="emit('reset', 'mixed', row.node.hash, row.node.shortHash)"
            >
              <RotateCcw class="h-2.5 w-2.5" /> 回退(留改动)
            </button>
            <button
              type="button"
              class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-0.5 text-[var(--accent-crimson)] hover:bg-[var(--accent-crimson-bg)]/40"
              :disabled="writeBusy"
              title="重置分支与工作区至此提交并丢弃未提交改动（执行前强制建安全快照）"
              @click.stop="emit('reset', 'hard', row.node.hash, row.node.shortHash)"
            >
              彻底重置
            </button>
          </div>
        </div>
      </div>

      <div v-if="hasMore" class="border-t border-[var(--border-subtle)]/50 p-2 text-center">
        <button
          type="button"
          class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
          :disabled="loading"
          @click="loadGraph(false)"
        >
          {{ loading ? "加载中..." : "加载更多提交轨迹" }}
        </button>
      </div>
    </div>

    <!-- Split Diff Modal for Selected Commit -->
    <Teleport to="body">
      <div
        v-if="diffModalOpen"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs"
        @click.self="diffModalOpen = false"
      >
        <div class="flex h-[88vh] w-full max-w-[1320px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
          <div class="flex shrink-0 items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
            <h3 class="truncate text-[13.5px] font-semibold text-[var(--text-primary)]">
              {{ diffModalTitle }}
            </h3>
            <button
              type="button"
              class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)]"
              @click="diffModalOpen = false"
            >
              <X class="h-4 w-4" />
            </button>
          </div>
          <div class="flex min-h-0 flex-1 flex-col p-4">
            <UnifiedSplitDiffViewer
              class="min-h-0 flex-1"
              :diff-text="diffModalText"
              :truncated="diffModalTruncated"
              :file-path="diffModalFile"
            />
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>
