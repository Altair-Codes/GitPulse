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
import { pushToast } from "@/composables/useToast";
import type { CommitGraphNode, CommitRefBadge } from "@/types/ipc";

const props = defineProps<{
  repositoryId: string;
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

const LANE_COLORS = ["#c6c94f", "#4c9aff", "#34d399", "#a78bfa", "#f59e0b", "#f87171"];
const ROW_H = 34;
const LANE_W = 14;
const PAD_X = 10;

const loading = ref(false);
const nodes = ref<CommitGraphNode[]>([]);
const headOid = ref<string | null>(null);
const hasMore = ref(false);
const expandedHash = ref<string | null>(null);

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
  topSegs: SegPath[];
  botSegs: SegPath[];
  maxCols: number;
}

function laneX(col: number): number {
  return PAD_X + col * LANE_W;
}

function laneColor(col: number): string {
  return LANE_COLORS[col % LANE_COLORS.length];
}

const layoutRows = computed<CompactRow[]>(() => {
  const active: (string | null)[] = [];
  const rows: CompactRow[] = [];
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

    const topSegs: SegPath[] = [];
    const midY = ROW_H / 2;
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
        topSegs.push({ d: `M ${x} 0 L ${x} ${midY}`, color: laneColor(i) });
      }
    }

    for (const idx of incoming) active[idx] = null;

    const botSegs: SegPath[] = [];
    const parentCols: number[] = [];
    for (let i = 0; i < active.length; i++) {
      if (active[i] !== null) {
        const x = laneX(i);
        botSegs.push({ d: `M ${x} ${midY} L ${x} ${ROW_H}`, color: laneColor(i) });
      }
    }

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

    while (active.length > 0 && active[active.length - 1] === null) active.pop();
    maxCols = Math.max(maxCols, col + 1, active.length, ...parentCols.map((c) => c + 1));

    const isHead =
      (headOid.value !== null && node.hash === headOid.value) ||
      node.refs.some((r) => r.isCurrent);

    rows.push({
      node,
      col,
      color: laneColor(col),
      isHead,
      topSegs,
      botSegs,
      maxCols,
    });
  }

  const finalCols = Math.min(maxCols, 6);
  for (const r of rows) r.maxCols = finalCols;
  return rows;
});

const svgWidth = computed(() => {
  const cols = layoutRows.value[0]?.maxCols ?? 1;
  return Math.max(26, PAD_X * 2 + Math.max(0, cols - 1) * LANE_W + 6);
});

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
      limit: 35,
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
  <div class="space-y-2">
    <!-- Top Mini Bar -->
    <div class="flex items-center justify-between gap-2">
      <span class="text-[11px] text-[var(--text-muted)]">
        点击任意提交可展开分支脉络、变更文件与操作栏
      </span>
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
      v-if="!loading && layoutRows.length === 0"
      class="rounded-[var(--radius-item)] border border-dashed border-[var(--border-subtle)] py-8 text-center text-[12px] text-[var(--text-muted)]"
    >
      暂无提交记录
    </div>

    <div
      v-else
      class="overflow-hidden rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
    >
      <div
        v-for="row in layoutRows"
        :key="row.node.hash"
        class="border-b border-[var(--border-subtle)]/45 last:border-b-0"
      >
        <!-- Compact Single Row (IDEA style) -->
        <div
          role="button"
          tabindex="0"
          class="flex min-h-[34px] cursor-pointer items-center gap-1.5 pr-2.5 transition-colors"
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
              stroke-width="1.65"
              stroke-linecap="round"
            />
            <path
              v-for="(seg, idx) in row.botSegs"
              :key="`b-${idx}`"
              :d="seg.d"
              fill="none"
              :stroke="seg.color"
              stroke-width="1.65"
              stroke-linecap="round"
            />
            <g v-if="row.isHead">
              <circle
                :cx="laneX(row.col)"
                :cy="ROW_H / 2"
                r="4.8"
                fill="var(--surface-card)"
                :stroke="row.color"
                stroke-width="1.8"
              />
              <circle :cx="laneX(row.col)" :cy="ROW_H / 2" r="2" :fill="row.color" />
            </g>
            <g v-else-if="row.node.isMerge">
              <circle
                :cx="laneX(row.col)"
                :cy="ROW_H / 2"
                r="4"
                :fill="row.color"
                stroke="var(--surface-card)"
                stroke-width="1.2"
              />
              <circle :cx="laneX(row.col)" :cy="ROW_H / 2" r="1.4" fill="var(--surface-card)" />
            </g>
            <circle
              v-else
              :cx="laneX(row.col)"
              :cy="ROW_H / 2"
              r="3.4"
              :fill="row.color"
              stroke="var(--surface-card)"
              stroke-width="1.1"
            />
          </svg>

          <!-- Subject + Compact Refs -->
          <div class="min-w-0 flex-1 py-1">
            <div class="flex min-w-0 items-center gap-1.5">
              <div
                class="flex min-w-0 flex-1 items-center text-[12px] text-[var(--text-primary)]"
                :class="row.isHead ? 'font-semibold' : 'font-normal'"
              >
                <CommitMessageText :subject="row.node.subject" class="min-w-0 flex-1" />
              </div>
              <span class="shrink-0 font-mono tabular-nums text-[10.5px] text-[var(--text-muted)]">
                {{ formatRelativeTime(row.node.committedAt) }}
              </span>
              <ChevronDown
                v-if="expandedHash === row.node.hash"
                class="h-3.5 w-3.5 shrink-0 text-[var(--accent-cobalt)]"
              />
              <ChevronRight v-else class="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
            </div>
            <!-- Branch / Tag Badges row when refs exist (e.g. origin & develop_sq | origin & master_sq) -->
            <div v-if="row.node.refs.length > 0" class="mt-1 flex flex-wrap items-center gap-1">
              <IdeaRefPillGroup :refs="row.node.refs" compact />
            </div>
          </div>
        </div>

        <!-- Expanded Inline Commit & Branch Detail Card -->
        <div
          v-if="expandedHash === row.node.hash"
          class="space-y-2.5 border-t border-[var(--border-subtle)]/70 bg-[var(--surface-subtle)]/40 px-3 py-2.5 text-[11.5px]"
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

          <!-- Changed files list -->
          <div class="rounded border border-[var(--border-subtle)]/80 bg-[var(--surface-card)] p-2">
            <div v-if="loadingDiff" class="py-2 text-center text-[11px] text-[var(--text-muted)]">
              正在读取变更文件列表...
            </div>
            <div
              v-else-if="expandedFiles.length === 0"
              class="py-1.5 text-center text-[11px] text-[var(--text-muted)]"
            >
              未检测到文本文件差异（空提交或仅元数据变更）
            </div>
            <div v-else class="max-h-[140px] space-y-0.5 overflow-y-auto">
              <button
                v-for="f in expandedFiles"
                :key="f.path"
                type="button"
                class="flex w-full items-center justify-between gap-2 rounded px-1.5 py-1 text-left font-mono text-[11px] hover:bg-[var(--surface-hover)]"
                @click.stop="openCommitDiffModal(row.node, f.path)"
              >
                <span class="gp-path-text flex min-w-0 items-center gap-1.5 truncate">
                  <FileCode2 class="h-3 w-3 shrink-0 opacity-75" />
                  <span class="truncate">{{ f.path }}</span>
                </span>
                <span class="shrink-0 tabular-nums text-[10.5px]">
                  <span class="text-[var(--accent-pulse)]">+{{ f.adds }}</span>
                  <span class="ml-1 text-[var(--accent-crimson)]">-{{ f.dels }}</span>
                </span>
              </button>
            </div>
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
        <div class="flex h-[84vh] w-full max-w-[1060px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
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
