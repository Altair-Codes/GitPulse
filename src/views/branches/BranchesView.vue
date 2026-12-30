<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useRoute } from "vue-router";
import {
  AlertTriangle,
  ArrowDown,
  ArrowLeftRight,
  ArrowUp,
  Copy,
  Download,
  FileCode2,
  GitBranch,
  GitCompare,
  GitMerge,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Sparkles,
  Tag,
  Trash2,
  X,
} from "lucide-vue-next";
import { commitsApi } from "@/api/commits";
import { gitWriteApi } from "@/api/gitWrite";
import { repositoriesApi } from "@/api/repositories";
import { visualGitApi } from "@/api/visualGit";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import ConflictMergeModal from "@/components/diff/ConflictMergeModal.vue";
import UnifiedSplitDiffViewer from "@/components/diff/UnifiedSplitDiffViewer.vue";
import CommitGraphCanvas from "@/components/graph/CommitGraphCanvas.vue";
import IdeaRefPillGroup from "@/components/graph/IdeaRefPillGroup.vue";
import DangerousActionModal from "@/components/safety/DangerousActionModal.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useRepoWriteActions } from "@/composables/useRepoWriteActions";
import { pushToast } from "@/composables/useToast";
import { useBranchesStore } from "@/stores/branches";
import { useRepositoriesStore } from "@/stores/repositories";
import { buildBranchRefBadges } from "@/utils/branchRefs";
import type {
  BranchCompareResult,
  BranchItem,
  CommitGraphNode,
  GitTagItem,
  RepoSummary,
} from "@/types/ipc";

const route = useRoute();
const branchStore = useBranchesStore();
const repoStore = useRepositoriesStore();

type SubView = "topology" | "compare" | "tags" | "conflicts" | "global";
const activeSubView = ref<SubView>("topology");

const selectedRepoId = ref<string>("");
const repoBranches = ref<BranchItem[]>([]);

// Topology state
const loadingGraph = ref(false);
const graphNodes = ref<CommitGraphNode[]>([]);
const graphHasMore = ref(false);
const graphHeadOid = ref<string | null>(null);
const graphCurrentBranch = ref<string | null>(null);
const branchFilter = ref<string>("all");
const onlyLocalRefs = ref(false);
const graphSearch = ref("");

// Selected commit & inline diff inspector (IDEA bottom pane)
const selectedNode = ref<CommitGraphNode | null>(null);
const pendingCommitHash = ref<string | null>(
  typeof route.query.commitHash === "string" && route.query.commitHash
    ? route.query.commitHash
    : null
);
const commitDiffText = ref("");
const commitDiffTruncated = ref(false);
const commitDiffLoading = ref(false);
const commitChangedFiles = ref<string[]>([]);
const selectedCommitFile = ref<string | null>(null);

// IDEA Right-click context menu on a commit node
const nodeCtx = ref<{ open: boolean; x: number; y: number; node: CommitGraphNode | null }>({
  open: false,
  x: 0,
  y: 0,
  node: null,
});

// Prompt modal for creating branch / tag at specific commit
const promptDialog = ref<{
  open: boolean;
  kind: "branch" | "tag";
  targetHash: string | null;
  shortHash: string;
  name: string;
  message: string;
}>({
  open: false,
  kind: "branch",
  targetHash: null,
  shortHash: "",
  name: "",
  message: "",
});

// Branch Compare state
const baseRef = ref("");
const targetRef = ref("");
const comparing = ref(false);
const compareResult = ref<BranchCompareResult | null>(null);
const compareDiffText = ref("");
const compareDiffFile = ref<string | null>(null);
const compareDiffTruncated = ref(false);
const loadingCompareDiff = ref(false);

// Tags state
const tags = ref<GitTagItem[]>([]);
const loadingTags = ref(false);
const newTagName = ref("");
const newTagTarget = ref("HEAD");
const newTagMessage = ref("");

// Conflicts state
const conflictFiles = ref<string[]>([]);
const conflictModalFile = ref<string | null>(null);

// Global branches list search
const globalSearch = ref(branchStore.query.search || "");

const activeRepo = computed<RepoSummary | null>(
  () => repoStore.repositories.find((r) => r.id === selectedRepoId.value) ?? null
);

const localBranches = computed(() => repoBranches.value.filter((b) => !b.isRemote));

const {
  writeBusy,
  dangerModal,
  handleSwitchBranch,
  handleMergeBranch,
  handleRebaseBranch,
  handleDeleteBranch,
  handleRevertCommit,
  handleCherryPick,
  handleResetToCommit,
} = useRepoWriteActions(
  () => activeRepo.value,
  async () => {
    await refreshActiveRepoData();
  }
);

function pickInitialRepo() {
  const qRepo = typeof route.query.repoId === "string" ? route.query.repoId : "";
  if (qRepo && repoStore.repositories.some((r) => r.id === qRepo)) {
    selectedRepoId.value = qRepo;
    return;
  }
  if (selectedRepoId.value && repoStore.repositories.some((r) => r.id === selectedRepoId.value)) {
    return;
  }
  if (repoStore.selectedRepoId && repoStore.repositories.some((r) => r.id === repoStore.selectedRepoId)) {
    selectedRepoId.value = repoStore.selectedRepoId;
    return;
  }
  if (repoStore.repositories.length > 0) {
    selectedRepoId.value = repoStore.repositories[0].id;
  }
}

async function loadRepoMetadata() {
  if (!selectedRepoId.value) return;
  try {
    const [detail, conflicts, tagList] = await Promise.all([
      repositoriesApi.getRepositoryDetail(selectedRepoId.value),
      visualGitApi.listConflictFiles(selectedRepoId.value).catch(() => []),
      visualGitApi.listTags(selectedRepoId.value).catch(() => []),
    ]);
    repoBranches.value = detail.branches;
    conflictFiles.value = conflicts;
    tags.value = tagList;

    // Seed branch compare defaults sensibly
    const locals = detail.branches.filter((b) => !b.isRemote);
    if (locals.length >= 2) {
      const mainLike =
        locals.find((b) => ["main", "master", "master_sq"].includes(b.name)) ?? locals[0];
      const other = locals.find((b) => b.name !== mainLike.name) ?? locals[1];
      if (!baseRef.value || !detail.branches.some((b) => b.name === baseRef.value)) {
        baseRef.value = mainLike.name;
      }
      if (!targetRef.value || !detail.branches.some((b) => b.name === targetRef.value)) {
        targetRef.value = other.name;
      }
    } else if (locals.length === 1) {
      baseRef.value = locals[0].name;
      targetRef.value = locals[0].name;
    }
  } catch {
    repoBranches.value = [];
    conflictFiles.value = [];
  }
}

async function loadGraph(reset = true) {
  if (!selectedRepoId.value) return;
  loadingGraph.value = true;
  try {
    const offset = reset ? 0 : graphNodes.value.length;
    const page = await visualGitApi.getCommitGraph({
      repositoryId: selectedRepoId.value,
      branchFilter: branchFilter.value === "all" ? null : branchFilter.value,
      onlyLocal: onlyLocalRefs.value,
      search: graphSearch.value.trim() || null,
      limit: 100,
      offset,
    });
    graphHeadOid.value = page.headOid;
    graphCurrentBranch.value = page.currentBranch;
    graphHasMore.value = page.hasMore;
    graphNodes.value = reset ? page.nodes : [...graphNodes.value, ...page.nodes];

    if (pendingCommitHash.value) {
      const target = graphNodes.value.find(
        (n) =>
          n.hash === pendingCommitHash.value ||
          n.shortHash === pendingCommitHash.value
      );
      if (target) {
        pendingCommitHash.value = null;
        void selectCommitNode(target);
      }
    }
  } catch (err) {
    pushToast("加载分支拓扑图失败", "error", String(err));
  } finally {
    loadingGraph.value = false;
  }
}

async function refreshActiveRepoData(forceRescan = false) {
  if (forceRescan && selectedRepoId.value) {
    await repositoriesApi.refreshRepository(selectedRepoId.value).catch(() => {});
  }
  await Promise.all([loadRepoMetadata(), loadGraph(true)]);
  if (activeSubView.value === "compare" && baseRef.value && targetRef.value) {
    await runBranchCompare();
  }
}

async function fetchActiveRepo() {
  if (!selectedRepoId.value) return;
  await repoStore.fetchSingleRepo(selectedRepoId.value);
  await refreshActiveRepoData(false);
}

function extractFilesFromDiff(diffText: string): string[] {
  const files: string[] = [];
  for (const line of diffText.split("\n")) {
    const m = line.match(/^diff --git a\/(.+?) b\/(.+)$/);
    if (m) {
      files.push(m[2]);
    }
  }
  return Array.from(new Set(files));
}

async function selectCommitNode(node: CommitGraphNode) {
  selectedNode.value = node;
  selectedCommitFile.value = null;
  commitDiffLoading.value = true;
  commitDiffText.value = "";
  commitChangedFiles.value = [];
  try {
    const res = await commitsApi.getCommitFileDiff(selectedRepoId.value, node.hash, null);
    commitDiffText.value = res.diffText;
    commitDiffTruncated.value = res.truncated;
    commitChangedFiles.value = extractFilesFromDiff(res.diffText);
  } catch (err) {
    pushToast("读取提交 Diff 失败", "error", String(err));
  } finally {
    commitDiffLoading.value = false;
  }
}

async function selectCommitSingleFile(filePath: string | null) {
  if (!selectedNode.value) return;
  selectedCommitFile.value = filePath;
  commitDiffLoading.value = true;
  try {
    const res = await commitsApi.getCommitFileDiff(
      selectedRepoId.value,
      selectedNode.value.hash,
      filePath
    );
    commitDiffText.value = res.diffText;
    commitDiffTruncated.value = res.truncated;
  } catch (err) {
    pushToast("读取文件差异失败", "error", String(err));
  } finally {
    commitDiffLoading.value = false;
  }
}

function openNodeContextMenu(e: MouseEvent, node: CommitGraphNode) {
  const vw = typeof window !== "undefined" ? window.innerWidth : 1280;
  const vh = typeof window !== "undefined" ? window.innerHeight : 800;
  const x = Math.max(8, Math.min(e.clientX, vw - 260));
  const y = Math.max(8, Math.min(e.clientY, vh - 380));
  nodeCtx.value = { open: true, x, y, node };
}

const ctxNodeLocalBranches = computed(() => {
  const node = nodeCtx.value.node;
  if (!node) return [];
  return node.refs.filter((r) => (r.kind === "local" || r.kind === "head") && !r.isCurrent);
});

function openCreatePrompt(kind: "branch" | "tag", targetHash: string | null, shortHash: string) {
  nodeCtx.value.open = false;
  promptDialog.value = {
    open: true,
    kind,
    targetHash,
    shortHash,
    name: "",
    message: "",
  };
}

async function submitPromptDialog() {
  const name = promptDialog.value.name.trim();
  if (!name || !selectedRepoId.value) return;
  try {
    if (promptDialog.value.kind === "branch") {
      const res = await gitWriteApi.createBranch(
        selectedRepoId.value,
        name,
        promptDialog.value.targetHash,
        true
      );
      pushToast("分支创建成功", "success", res.message);
    } else {
      const res = await visualGitApi.createTag(
        selectedRepoId.value,
        name,
        promptDialog.value.targetHash,
        promptDialog.value.message.trim() || null
      );
      pushToast("版本标签已创建", "success", res.message);
    }
    promptDialog.value.open = false;
    await refreshActiveRepoData();
  } catch (err) {
    pushToast("执行失败", "error", String(err));
  }
}

async function copyHash(hash: string) {
  nodeCtx.value.open = false;
  try {
    await navigator.clipboard.writeText(hash);
    pushToast("已复制完整 Commit Hash", "info", hash.slice(0, 12));
  } catch {
    pushToast("已选中 Hash", "info", hash);
  }
}

async function runBranchCompare() {
  if (!selectedRepoId.value || !baseRef.value || !targetRef.value) return;
  comparing.value = true;
  compareDiffFile.value = null;
  compareDiffText.value = "";
  try {
    compareResult.value = await visualGitApi.compareBranches(
      selectedRepoId.value,
      baseRef.value,
      targetRef.value
    );
    await loadCompareFileDiff(null);
  } catch (err) {
    pushToast("分支对比失败", "error", String(err));
  } finally {
    comparing.value = false;
  }
}

async function loadCompareFileDiff(filePath: string | null) {
  if (!selectedRepoId.value || !baseRef.value || !targetRef.value) return;
  compareDiffFile.value = filePath;
  loadingCompareDiff.value = true;
  try {
    const res = await visualGitApi.getRangeDiff(
      selectedRepoId.value,
      baseRef.value,
      targetRef.value,
      filePath
    );
    compareDiffText.value = res.diffText;
    compareDiffTruncated.value = res.truncated;
  } catch (err) {
    pushToast("加载对比 Diff 失败", "error", String(err));
  } finally {
    loadingCompareDiff.value = false;
  }
}

function swapCompareRefs() {
  const tmp = baseRef.value;
  baseRef.value = targetRef.value;
  targetRef.value = tmp;
  runBranchCompare();
}

async function handleCreateTagQuick() {
  const name = newTagName.value.trim();
  if (!name || !selectedRepoId.value) return;
  loadingTags.value = true;
  try {
    const res = await visualGitApi.createTag(
      selectedRepoId.value,
      name,
      newTagTarget.value.trim() || "HEAD",
      newTagMessage.value.trim() || null
    );
    newTagName.value = "";
    newTagMessage.value = "";
    pushToast("标签创建成功", "success", res.message);
    await refreshActiveRepoData();
  } catch (err) {
    pushToast("创建标签失败", "error", String(err));
  } finally {
    loadingTags.value = false;
  }
}

async function handleDeleteTag(tagName: string) {
  if (!selectedRepoId.value) return;
  try {
    const res = await visualGitApi.deleteTag(selectedRepoId.value, tagName);
    pushToast("已删除标签", "info", res.message);
    await refreshActiveRepoData();
  } catch (err) {
    pushToast("删除标签失败", "error", String(err));
  }
}

async function handleAbortConflictOp() {
  if (!selectedRepoId.value) return;
  try {
    const res = await gitWriteApi.abortOperation(selectedRepoId.value);
    pushToast("已中止合并/变基", "info", res.message);
    await refreshActiveRepoData();
  } catch (err) {
    pushToast("中止操作失败", "error", String(err));
  }
}

function jumpToRepoTopology(repoId: string) {
  selectedRepoId.value = repoId;
  activeSubView.value = "topology";
}

let graphSearchTimer: number | null = null;
watch(graphSearch, () => {
  if (graphSearchTimer) window.clearTimeout(graphSearchTimer);
  graphSearchTimer = window.setTimeout(() => {
    loadGraph(true);
  }, 220);
});

let globalSearchTimer: number | null = null;
watch(globalSearch, (val) => {
  if (globalSearchTimer) window.clearTimeout(globalSearchTimer);
  globalSearchTimer = window.setTimeout(() => {
    branchStore.loadBranches({ search: val });
  }, 180);
});

watch(selectedRepoId, async (id) => {
  if (!id) return;
  branchFilter.value = "all";
  selectedNode.value = null;
  compareResult.value = null;
  baseRef.value = "";
  targetRef.value = "";
  await refreshActiveRepoData();
});

watch(
  () => [route.query.repoId, route.query.commitHash] as const,
  ([id, commitHash]) => {
    if (typeof commitHash === "string" && commitHash) {
      pendingCommitHash.value = commitHash;
      activeSubView.value = "topology";
    }
    if (typeof id === "string" && id && id !== selectedRepoId.value) {
      selectedRepoId.value = id;
      activeSubView.value = "topology";
      return;
    }
    if (pendingCommitHash.value && graphNodes.value.length > 0) {
      const target = graphNodes.value.find(
        (n) =>
          n.hash === pendingCommitHash.value ||
          n.shortHash === pendingCommitHash.value
      );
      if (target) {
        pendingCommitHash.value = null;
        void selectCommitNode(target);
      }
    }
  }
);

function onGlobalKeyDown(e: KeyboardEvent) {
  if (e.key === "Escape") {
    nodeCtx.value.open = false;
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onGlobalKeyDown);
  if (repoStore.repositories.length === 0) {
    await repoStore.loadRepositories();
  }
  pickInitialRepo();
  if (repoStore.selectedRepoId) {
    void repoStore.closeRepoDetail();
  }
  branchStore.loadBranches();
});

onUnmounted(() => {
  window.removeEventListener("keydown", onGlobalKeyDown);
});
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col overflow-hidden">
    <!-- Top Workspace Selector + SubView Tabs -->
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-2.5 border-b border-[var(--border-subtle)] px-4 py-2.5">
      <div class="flex flex-wrap items-center gap-2">
        <select
          v-model="selectedRepoId"
          class="gp-select h-7 max-w-[260px] font-medium"
          title="选择要查看分支拓扑的本地仓库"
        >
          <option v-for="r in repoStore.repositories" :key="r.id" :value="r.id">
            {{ r.customName || r.name }} ({{ r.status.currentBranch || "HEAD" }})
          </option>
        </select>

        <span class="h-4 w-px bg-[var(--border-subtle)]" />

        <div class="flex flex-wrap items-center gap-1">
          <button
            v-for="tab in [
              { id: 'topology', label: '分支拓扑 (IDEA)' },
              { id: 'compare', label: '分支对比' },
              { id: 'tags', label: `版本标签 (${tags.length})` },
              { id: 'conflicts', label: '冲突解决', count: conflictFiles.length },
              { id: 'global', label: '全局分支清单' },
            ] as const"
            :key="tab.id"
            type="button"
            class="gp-pressable inline-flex items-center gap-1.5 rounded-[var(--radius-pill)] px-2.5 py-1 text-[12px] font-medium transition-colors"
            :class="
              activeSubView === tab.id
                ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
                : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'
            "
            @click="
              activeSubView = tab.id;
              if (tab.id === 'compare' && !compareResult && baseRef && targetRef) runBranchCompare();
              if (tab.id === 'global') branchStore.loadBranches();
            "
          >
            <span>{{ tab.label }}</span>
            <span
              v-if="'count' in tab && tab.count > 0"
              class="rounded-full bg-[var(--accent-crimson)] px-1.5 py-0 font-mono text-[10px] text-white"
            >
              {{ tab.count }}
            </span>
          </button>
        </div>
      </div>

      <div class="flex items-center gap-2">
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)] disabled:opacity-50"
          :disabled="repoStore.fetchingRemote || !selectedRepoId"
          title="执行 git fetch 拉取远端分支与团队最新提交"
          @click="fetchActiveRepo()"
        >
          <RefreshCw v-if="repoStore.fetchingRemote" class="h-3.5 w-3.5 animate-spin" />
          <Download v-else class="h-3.5 w-3.5" />
          {{ repoStore.fetchingRemote ? "同步中..." : "同步远端" }}
        </button>
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
          :disabled="loadingGraph"
          @click="refreshActiveRepoData(true)"
        >
          <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': loadingGraph }" />
          刷新
        </button>
      </div>
    </div>

    <!-- SUBVIEW 1: IDEA-Style Branch Topology & Linked Commit Diff -->
    <template v-if="activeSubView === 'topology'">
      <!-- Filter bar -->
      <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)]/70 bg-[var(--surface-subtle)]/35 px-4 py-2 text-[12px]">
        <div class="flex flex-wrap items-center gap-2">
          <select
            v-model="branchFilter"
            class="gp-select h-7 max-w-[200px]"
            @change="loadGraph(true)"
          >
            <option value="all">全部分支轨迹</option>
            <option v-for="b in repoBranches" :key="b.id" :value="b.name">
              {{ b.isRemote ? `[远端] ${b.name}` : b.name }}
            </option>
          </select>

          <label class="inline-flex cursor-pointer items-center gap-1.5 text-[11.5px] text-[var(--text-secondary)]">
            <input
              v-model="onlyLocalRefs"
              type="checkbox"
              class="accent-[var(--accent-cobalt)]"
              @change="loadGraph(true)"
            />
            仅显示本地分支
          </label>

          <span
            v-if="graphCurrentBranch"
            class="inline-flex items-center gap-1 rounded bg-[var(--accent-pulse-bg)]/55 px-2 py-0.5 font-mono text-[11px] text-[var(--accent-pulse)]"
          >
            <GitBranch class="h-3 w-3" /> 当前：{{ graphCurrentBranch }}
          </span>
        </div>

        <div class="flex items-center gap-2">
          <div class="relative">
            <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              v-model="graphSearch"
              type="text"
              placeholder="搜索提交信息..."
              class="h-7 w-48 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] pl-8 pr-2 text-[11.5px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
            />
          </div>
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-2.5 text-[11.5px] font-medium text-white hover:opacity-90"
            @click="openCreatePrompt('branch', null, 'HEAD')"
          >
            <Plus class="h-3.5 w-3.5" /> 新建分支
          </button>
        </div>
      </div>

      <!-- Main Split: Top SVG DAG Log + Bottom Selected Commit Diff Inspector -->
      <div class="flex min-h-0 flex-1 flex-col overflow-hidden">
        <!-- Graph Log List -->
        <div
          class="gp-scroll min-h-0 bg-[var(--surface-card)]"
          :class="selectedNode ? 'flex-[1.15] border-b border-[var(--border-strong)]' : 'flex-1'"
        >
          <EmptyState
            v-if="!loadingGraph && graphNodes.length === 0"
            :icon="GitBranch"
            title="暂无可展示的提交拓扑"
            description="该仓库可能尚未创建首次提交，或当前筛选条件下无匹配提交。右键任意提交节点可进行分支合并、变基、提取、撤销和重置。"
          />
          <template v-else>
            <CommitGraphCanvas
              :nodes="graphNodes"
              :selected-hash="selectedNode?.hash ?? null"
              :head-oid="graphHeadOid"
              @select="selectCommitNode"
              @contextmenu="openNodeContextMenu"
            />
            <div v-if="graphHasMore" class="flex justify-center py-2.5">
              <button
                type="button"
                class="gp-pressable rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-4 py-1 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
                :disabled="loadingGraph"
                @click="loadGraph(false)"
              >
                {{ loadingGraph ? "加载中..." : "加载更多历史提交" }}
              </button>
            </div>
          </template>
        </div>

        <!-- Bottom Linked Commit Files + Split Diff Inspector -->
        <div
          v-if="selectedNode"
          class="flex min-h-[240px] flex-1 flex-col overflow-hidden bg-[var(--surface-canvas)]"
        >
          <div class="flex shrink-0 items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 px-3 py-1.5 text-[11.5px]">
            <div class="flex min-w-0 items-center gap-2">
              <span class="rounded bg-[var(--surface-card)] px-1.5 py-0.5 font-mono text-[11px] text-[var(--accent-cobalt)]">
                {{ selectedNode.shortHash }}
              </span>
              <span class="truncate font-semibold text-[var(--text-primary)]">
                {{ selectedNode.subject }}
              </span>
              <span class="shrink-0 text-[var(--text-muted)]">
                {{ selectedNode.authorName }} · {{ formatRelativeTime(selectedNode.committedAt) }}
              </span>
            </div>
            <button
              type="button"
              class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              title="关闭提交详情面板"
              @click="selectedNode = null"
            >
              <X class="h-3.5 w-3.5" />
            </button>
          </div>

          <div class="flex min-h-0 flex-1 overflow-hidden">
            <!-- Left Files List -->
            <div class="gp-subscroll w-[clamp(180px,32%,250px)] shrink-0 border-r border-[var(--border-subtle)] bg-[var(--surface-card)] p-2 text-[11.5px]">
              <button
                type="button"
                class="mb-1 flex w-full items-center justify-between rounded px-2 py-1 text-left"
                :class="selectedCommitFile === null ? 'bg-[var(--surface-active)] font-medium text-[var(--text-primary)]' : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'"
                @click="selectCommitSingleFile(null)"
              >
                <span>全部变更文件</span>
                <span class="font-mono text-[10.5px] text-[var(--text-muted)]">{{ commitChangedFiles.length }}</span>
              </button>
              <button
                v-for="fp in commitChangedFiles"
                :key="fp"
                type="button"
                class="flex w-full items-center gap-1.5 truncate rounded px-2 py-1 text-left font-mono text-[11px]"
                :class="selectedCommitFile === fp ? 'bg-[var(--surface-active)] text-[var(--accent-cobalt)]' : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'"
                :title="fp"
                @click="selectCommitSingleFile(fp)"
              >
                <FileCode2 class="h-3 w-3 shrink-0 text-[var(--text-muted)]" />
                <span class="truncate">{{ fp }}</span>
              </button>
            </div>

            <!-- Right Diff Viewer -->
            <div class="flex min-h-0 min-w-0 flex-1 flex-col p-2">
              <div v-if="commitDiffLoading" class="flex flex-1 items-center justify-center text-[12px] text-[var(--text-muted)]">
                正在解析代码差异...
              </div>
              <UnifiedSplitDiffViewer
                v-else
                class="min-h-0 flex-1"
                :diff-text="commitDiffText"
                :truncated="commitDiffTruncated"
                :file-path="selectedCommitFile"
              />
            </div>
          </div>
        </div>
      </div>
    </template>

    <!-- SUBVIEW 2: Branch Compare -->
    <div v-else-if="activeSubView === 'compare'" class="flex min-h-0 flex-1 flex-col overflow-hidden">
      <div class="flex shrink-0 flex-wrap items-center gap-2 border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/35 px-4 py-2.5 text-[12px]">
        <span class="text-[var(--text-muted)]">基准分支</span>
        <select v-model="baseRef" class="gp-select h-7 max-w-[200px]">
          <option v-for="b in repoBranches" :key="`base-${b.id}`" :value="b.name">
            {{ b.name }}
          </option>
        </select>

        <button
          type="button"
          class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] p-1 text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
          title="交换对比方向"
          @click="swapCompareRefs"
        >
          <ArrowLeftRight class="h-3.5 w-3.5" />
        </button>

        <span class="text-[var(--text-muted)]">目标分支</span>
        <select v-model="targetRef" class="gp-select h-7 max-w-[200px]">
          <option v-for="b in repoBranches" :key="`target-${b.id}`" :value="b.name">
            {{ b.name }}
          </option>
        </select>

        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3 text-[12px] font-medium text-white hover:opacity-90 disabled:opacity-45"
          :disabled="comparing || !baseRef || !targetRef"
          @click="runBranchCompare"
        >
          <GitCompare class="h-3.5 w-3.5" />
          {{ comparing ? "对比中..." : "开始对比" }}
        </button>

        <div v-if="compareResult" class="ml-auto flex flex-wrap items-center gap-3 font-mono text-[11.5px] tabular-nums">
          <span class="text-[var(--accent-pulse)]">领先 {{ compareResult.aheadCount }} 次提交</span>
          <span class="text-[var(--accent-amber)]">落后 {{ compareResult.behindCount }} 次提交</span>
          <span v-if="compareResult.mergeBase" class="text-[var(--text-muted)]">
            共同祖先：{{ compareResult.mergeBase.slice(0, 7) }}
          </span>
        </div>
      </div>

      <div v-if="!compareResult" class="flex flex-1 items-center justify-center p-6">
        <EmptyState
          :icon="GitCompare"
          title="选择两个分支进行对比"
          description="查看两个分支相差的提交数、最近公共祖先、尚未合并到生产分支的代码提交及完整文件 Diff。"
          action-label="立即对比"
          @action="runBranchCompare"
        />
      </div>

      <div v-else class="flex min-h-0 flex-1 overflow-hidden">
        <div class="gp-scroll w-[clamp(220px,36%,320px)] shrink-0 space-y-3 border-r border-[var(--border-subtle)] bg-[var(--surface-card)] p-3 text-[11.5px]">
          <div>
            <div class="mb-1.5 font-medium text-[var(--text-primary)]">
              尚未合并的提交 ({{ compareResult.commits.length }})
            </div>
            <div v-if="compareResult.commits.length === 0" class="text-[11px] text-[var(--text-muted)]">
              目标分支所有提交已合入基准分支
            </div>
            <div v-else class="space-y-1">
              <div
                v-for="c in compareResult.commits.slice(0, 30)"
                :key="c.hash"
                class="rounded border border-[var(--border-subtle)]/70 px-2 py-1"
              >
                <div class="truncate text-[var(--text-primary)]">{{ c.subject }}</div>
                <div class="font-mono text-[10px] text-[var(--text-muted)]">
                  {{ c.shortHash }} · {{ c.authorName }} · {{ formatRelativeTime(c.committedAt) }}
                </div>
              </div>
            </div>
          </div>

          <div>
            <div class="mb-1.5 flex items-center justify-between font-medium text-[var(--text-primary)]">
              <span>差异文件 ({{ compareResult.files.length }})</span>
              <button
                type="button"
                class="text-[10.5px] text-[var(--accent-cobalt)] hover:underline"
                @click="loadCompareFileDiff(null)"
              >
                查看全部
              </button>
            </div>
            <div class="space-y-0.5">
              <button
                v-for="f in compareResult.files"
                :key="f.path"
                type="button"
                class="flex w-full items-center justify-between gap-2 rounded px-2 py-1 text-left font-mono text-[11px]"
                :class="compareDiffFile === f.path ? 'bg-[var(--surface-active)] text-[var(--accent-cobalt)]' : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'"
                @click="loadCompareFileDiff(f.path)"
              >
                <span class="truncate">{{ f.path }}</span>
                <span class="shrink-0 tabular-nums text-[10px]">
                  <span class="text-[var(--accent-pulse)]">+{{ f.insertions }}</span>
                  <span class="ml-1 text-[var(--accent-crimson)]">-{{ f.deletions }}</span>
                </span>
              </button>
            </div>
          </div>
        </div>

        <div class="flex min-h-0 min-w-0 flex-1 flex-col p-3">
          <div v-if="loadingCompareDiff" class="flex flex-1 items-center justify-center text-[12px] text-[var(--text-muted)]">
            正在加载分支差异...
          </div>
          <UnifiedSplitDiffViewer
            v-else
            class="min-h-0 flex-1"
            :diff-text="compareDiffText"
            :truncated="compareDiffTruncated"
            :file-path="compareDiffFile"
          />
        </div>
      </div>
    </div>

    <!-- SUBVIEW 3: Tags Manager -->
    <div v-else-if="activeSubView === 'tags'" class="gp-scroll min-h-0 flex-1 w-full">
      <div class="mx-auto max-w-[960px] space-y-4 p-5">
        <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
          <div class="mb-2.5 flex items-center gap-2 text-[13px] font-semibold text-[var(--text-primary)]">
            <Tag class="h-4 w-4 text-[var(--accent-cobalt)]" />
            新建版本标签
          </div>
          <div class="grid grid-cols-1 gap-2 @min-[640px]:grid-cols-4">
            <input
              v-model="newTagName"
              type="text"
              placeholder="标签名（如 v1.2.0）"
              class="h-8 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[12px] text-[var(--text-primary)] focus:outline-none"
            />
            <input
              v-model="newTagTarget"
              type="text"
              placeholder="目标引用（默认 HEAD）"
              class="h-8 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[12px] text-[var(--text-primary)] focus:outline-none"
            />
            <input
              v-model="newTagMessage"
              type="text"
              placeholder="附注说明（留空建轻量标签）"
              class="h-8 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[12px] text-[var(--text-primary)] focus:outline-none"
              @keydown.enter="handleCreateTagQuick"
            />
            <button
              type="button"
              class="gp-pressable h-8 rounded bg-[var(--accent-cobalt)] px-3 text-[12px] font-medium text-white hover:opacity-90 disabled:opacity-45"
              :disabled="loadingTags || !newTagName.trim()"
              @click="handleCreateTagQuick"
            >
              创建标签
            </button>
          </div>
        </div>

        <EmptyState
          v-if="tags.length === 0"
          :icon="Tag"
          title="当前仓库暂无版本标签"
          description="可在上方表单创建版本标签，或在分支拓扑图中右键任意历史提交直接打 Tag。"
        />

        <div
          v-else
          class="divide-y divide-[var(--border-subtle)]/60 overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
        >
          <div
            v-for="t in tags"
            :key="t.name"
            class="flex items-center justify-between gap-3 px-4 py-2.5 text-[12px]"
          >
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-2">
                <Tag class="h-3.5 w-3.5 shrink-0 text-[var(--accent-cobalt)]" />
                <span class="font-mono font-semibold text-[var(--text-primary)]">{{ t.name }}</span>
                <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 font-mono text-[10.5px] text-[var(--text-muted)]">
                  {{ t.shortHash }}
                </span>
                <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[10px] text-[var(--text-secondary)]">
                  {{ t.isAnnotated ? "附注标签" : "轻量标签" }}
                </span>
              </div>
              <div v-if="t.message" class="mt-0.5 truncate text-[11.5px] text-[var(--text-secondary)]">
                {{ t.message }}
              </div>
            </div>
            <div class="flex shrink-0 items-center gap-3">
              <span class="text-[11px] text-[var(--text-muted)]">
                {{ t.taggerName || "" }} {{ formatRelativeTime(t.createdAt) }}
              </span>
              <button
                type="button"
                class="gp-pressable rounded border border-[var(--border-subtle)] p-1 text-[var(--text-muted)] hover:bg-[var(--accent-crimson-bg)]/40 hover:text-[var(--accent-crimson)]"
                title="删除本地标签"
                @click="handleDeleteTag(t.name)"
              >
                <Trash2 class="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- SUBVIEW 4: Conflict Resolver -->
    <div v-else-if="activeSubView === 'conflicts'" class="gp-scroll min-h-0 flex-1 w-full">
      <div class="mx-auto max-w-[960px] space-y-4 p-5">
        <div
          v-if="conflictFiles.length > 0"
          class="flex items-center justify-between gap-3 rounded-[var(--radius-card)] border border-[var(--accent-crimson)]/40 bg-[var(--accent-crimson-bg)]/35 px-4 py-3 text-[12.5px]"
        >
          <div class="flex items-center gap-2 text-[var(--accent-crimson)]">
            <AlertTriangle class="h-4 w-4 shrink-0" />
            <span>检测到 {{ conflictFiles.length }} 个合并冲突文件，请逐个打开三方编辑器解决并标记已解决</span>
          </div>
          <button
            type="button"
            class="gp-pressable rounded bg-[var(--accent-crimson)] px-3 py-1 text-[11.5px] font-medium text-white"
            @click="handleAbortConflictOp"
          >
            中止合并/变基
          </button>
        </div>

        <EmptyState
          v-if="conflictFiles.length === 0"
          :icon="GitMerge"
          title="当前仓库没有冲突文件"
          description="当合并或变基发生冲突时，这里会自动列出冲突文件并提供三方可视化合并编辑器。"
        />

        <div
          v-else
          class="divide-y divide-[var(--border-subtle)]/60 overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
        >
          <div
            v-for="fp in conflictFiles"
            :key="fp"
            class="flex items-center justify-between gap-3 px-4 py-2.5 text-[12px]"
          >
            <div class="flex min-w-0 items-center gap-2 font-mono">
              <FileCode2 class="h-4 w-4 shrink-0 text-[var(--accent-crimson)]" />
              <span class="truncate text-[var(--text-primary)] selectable">{{ fp }}</span>
            </div>
            <button
              type="button"
              class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3 text-[11.5px] font-medium text-white"
              @click="conflictModalFile = fp"
            >
              <GitMerge class="h-3.5 w-3.5" /> 打开三方冲突编辑器
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- SUBVIEW 5: Global All-Repos Branch List (Preserved from Phase 1) -->
    <div v-else class="gp-scroll min-h-0 flex-1 w-full">
      <div class="mx-auto max-w-[1160px] space-y-4 p-5">
        <div class="flex flex-wrap items-center justify-between gap-2.5">
          <div class="flex flex-wrap items-center gap-1.5">
            <button
              v-for="f in [
                { id: 'all', label: '全部分支' },
                { id: 'ahead', label: '领先待推' },
                { id: 'behind', label: '落后待拉' },
                { id: 'no_upstream', label: '未设上游' },
                { id: 'agent', label: 'AI 分支特征' },
              ] as const"
              :key="f.id"
              type="button"
              class="gp-pressable rounded-[var(--radius-pill)] px-2.5 py-1 text-[12px] font-medium transition-colors"
              :class="
                branchStore.query.filter === f.id
                  ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'
              "
              @click="branchStore.loadBranches({ filter: f.id })"
            >
              {{ f.label }}
            </button>

            <label class="ml-2 inline-flex cursor-pointer items-center gap-1.5 text-[12px] text-[var(--text-secondary)]">
              <input
                type="checkbox"
                :checked="branchStore.query.includeRemote"
                class="accent-[var(--accent-cobalt)]"
                @change="
                  (e) =>
                    branchStore.loadBranches({
                      includeRemote: (e.target as HTMLInputElement).checked,
                    })
                "
              />
              显示远程跟踪分支
            </label>
          </div>

          <div class="relative">
            <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              v-model="globalSearch"
              type="text"
              placeholder="搜索分支名或仓库..."
              class="h-7 w-56 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] pl-8 pr-2.5 text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent-cobalt)] focus:outline-none"
            />
          </div>
        </div>

        <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]">
          <EmptyState
            v-if="!branchStore.loadingBranches && branchStore.branches.length === 0"
            :icon="GitBranch"
            title="没有匹配的分支记录"
            description="切换上方过滤条件或在偏好设置中扫描本地目录。"
          />

          <div v-else class="divide-y divide-[var(--border-subtle)]/50">
            <button
              v-for="b in branchStore.branches"
              :key="b.id"
              type="button"
              class="flex w-full items-center justify-between gap-3 px-4 py-2.5 text-left transition-colors hover:bg-[var(--surface-hover)]"
              @click="jumpToRepoTopology(b.repositoryId)"
            >
              <div class="min-w-0 flex-1">
                <div class="flex flex-wrap items-center gap-2">
                  <IdeaRefPillGroup :refs="buildBranchRefBadges(b)" compact />
                  <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[11px] text-[var(--text-secondary)]">
                    {{ b.repositoryName }}
                  </span>
                  <span
                    v-if="b.isCurrent"
                    class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] font-medium text-[var(--accent-pulse)]"
                  >
                    当前
                  </span>
                  <span
                    v-if="b.agentHint"
                    class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-cobalt-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-cobalt)]"
                  >
                    <Sparkles class="h-2.5 w-2.5" />
                    {{ b.agentHint }}
                  </span>
                </div>
                <div class="mt-0.5 flex min-w-0 text-[11.5px] text-[var(--text-muted)]">
                  <CommitMessageText
                    v-if="b.lastCommitSubject"
                    :subject="b.lastCommitSubject"
                    class="min-w-0 flex-1 text-[var(--text-secondary)]"
                  />
                  <span v-else>暂无提交说明</span>
                </div>
              </div>

              <div class="flex shrink-0 items-center gap-3 tabular-nums text-[11.5px]">
                <span v-if="b.ahead > 0" class="inline-flex items-center text-[var(--accent-cobalt)]">
                  <ArrowUp class="h-3 w-3" />{{ b.ahead }}
                </span>
                <span v-if="b.behind > 0" class="inline-flex items-center text-[var(--accent-amber)]">
                  <ArrowDown class="h-3 w-3" />{{ b.behind }}
                </span>
                <span class="text-[var(--text-muted)]">
                  {{ formatRelativeTime(b.lastCommitAt) }}
                </span>
              </div>
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- IDEA Commit Node Context Menu -->
    <Teleport to="body">
      <div
        v-if="nodeCtx.open && nodeCtx.node"
        class="fixed inset-0 z-50"
        @click="nodeCtx.open = false"
        @contextmenu.prevent="nodeCtx.open = false"
      >
        <div
          class="fixed z-50 w-[248px] overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-elevated)] p-1.5 text-[12px] shadow-[var(--shadow-popover)] backdrop-blur-md"
          :style="{ left: `${nodeCtx.x}px`, top: `${nodeCtx.y}px` }"
          @click.stop
        >
          <div class="mb-1 border-b border-[var(--border-subtle)] px-2 py-1.5">
            <div class="font-mono text-[10.5px] text-[var(--accent-cobalt)]">
              {{ nodeCtx.node.shortHash }}
            </div>
            <div class="truncate text-[11.5px] font-medium text-[var(--text-primary)]">
              {{ nodeCtx.node.subject }}
            </div>
          </div>

          <!-- Branch actions if this commit holds local branch tips -->
          <template v-if="ctxNodeLocalBranches.length > 0">
            <div
              v-for="br in ctxNodeLocalBranches"
              :key="br.name"
              class="mb-1 space-y-0.5 border-b border-[var(--border-subtle)]/70 pb-1"
            >
              <div class="px-2 py-0.5 font-mono text-[10px] text-[var(--text-muted)]">
                分支：{{ br.shortName }}
              </div>
              <button
                type="button"
                class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
                :disabled="writeBusy"
                @click="nodeCtx.open = false; handleSwitchBranch(br.shortName)"
              >
                <GitBranch class="h-3.5 w-3.5 text-[var(--accent-pulse)]" /> 切换至此分支
              </button>
              <button
                type="button"
                class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
                :disabled="writeBusy"
                @click="nodeCtx.open = false; handleMergeBranch(br.shortName)"
              >
                <GitMerge class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" /> 合并到当前分支
              </button>
              <button
                type="button"
                class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
                :disabled="writeBusy"
                @click="nodeCtx.open = false; handleRebaseBranch(br.shortName)"
              >
                <GitBranch class="h-3.5 w-3.5 text-[var(--accent-amber)]" /> 变基到此分支
              </button>
              <button
                type="button"
                class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--accent-crimson)] hover:bg-[var(--accent-crimson-bg)]/40"
                :disabled="writeBusy"
                @click="nodeCtx.open = false; handleDeleteBranch(br.shortName, false)"
              >
                <Trash2 class="h-3.5 w-3.5" /> 删除此分支
              </button>
            </div>
          </template>

          <!-- General commit actions (Full Chinese IDEA style) -->
          <div class="space-y-0.5">
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
              :disabled="writeBusy"
              @click="nodeCtx.open = false; handleCherryPick(nodeCtx.node!.hash, nodeCtx.node!.subject)"
            >
              <Plus class="h-3.5 w-3.5 text-[var(--accent-pulse)]" /> 提取此提交（复制到当前分支）
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
              :disabled="writeBusy"
              @click="nodeCtx.open = false; handleRevertCommit(nodeCtx.node!.hash, nodeCtx.node!.subject)"
            >
              <RotateCcw class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" /> 撤销此提交（新建反转提交）
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
              @click="openCreatePrompt('branch', nodeCtx.node!.hash, nodeCtx.node!.shortHash)"
            >
              <GitBranch class="h-3.5 w-3.5" /> 基于此提交新建分支
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
              @click="openCreatePrompt('tag', nodeCtx.node!.hash, nodeCtx.node!.shortHash)"
            >
              <Tag class="h-3.5 w-3.5" /> 基于此提交创建版本标签
            </button>

            <div class="my-1 border-t border-[var(--border-subtle)]/70" />

            <button
              type="button"
              class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              :disabled="writeBusy"
              @click="nodeCtx.open = false; handleResetToCommit('soft', nodeCtx.node!.hash, nodeCtx.node!.shortHash)"
            >
              <RotateCcw class="h-3.5 w-3.5" /> 仅移动指针到此提交
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--accent-amber)] hover:bg-[var(--accent-amber-bg)]/40"
              :disabled="writeBusy"
              @click="nodeCtx.open = false; handleResetToCommit('mixed', nodeCtx.node!.hash, nodeCtx.node!.shortHash)"
            >
              <RotateCcw class="h-3.5 w-3.5" /> 回退到此（保留代码改动）
            </button>
            <button
              type="button"
              class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--accent-crimson)] hover:bg-[var(--accent-crimson-bg)]/40"
              :disabled="writeBusy"
              @click="nodeCtx.open = false; handleResetToCommit('hard', nodeCtx.node!.hash, nodeCtx.node!.shortHash)"
            >
              <RotateCcw class="h-3.5 w-3.5" /> 彻底重置到此（丢弃未提交）
            </button>

            <div class="my-1 border-t border-[var(--border-subtle)]/70" />

            <button
              type="button"
              class="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
              @click="copyHash(nodeCtx.node!.hash)"
            >
              <Copy class="h-3.5 w-3.5" /> 复制完整提交 Hash
            </button>
          </div>
        </div>
      </div>
    </Teleport>

    <!-- Create Branch / Tag Dialog -->
    <Teleport to="body">
      <div
        v-if="promptDialog.open"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs"
        @click.self="promptDialog.open = false"
      >
        <div class="w-full max-w-[420px] rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] p-4 shadow-[var(--shadow-popover)]">
          <h3 class="text-[14px] font-semibold text-[var(--text-primary)]">
            {{ promptDialog.kind === 'branch' ? '基于提交新建分支' : '基于提交创建版本标签' }}
          </h3>
          <p class="mt-0.5 font-mono text-[11px] text-[var(--text-muted)]">
            目标起点：{{ promptDialog.shortHash }}
          </p>
          <div class="mt-3 space-y-2.5 text-[12px]">
            <input
              v-model="promptDialog.name"
              type="text"
              :placeholder="promptDialog.kind === 'branch' ? '例如：feature/new-task' : '例如：v0.4.0'"
              class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
              @keydown.enter="submitPromptDialog"
            />
            <input
              v-if="promptDialog.kind === 'tag'"
              v-model="promptDialog.message"
              type="text"
              placeholder="可选附注说明..."
              class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
              @keydown.enter="submitPromptDialog"
            />
          </div>
          <div class="mt-4 flex justify-end gap-2">
            <button
              type="button"
              class="gp-pressable h-8 rounded border border-[var(--border-subtle)] px-3 text-[12px] text-[var(--text-secondary)]"
              @click="promptDialog.open = false"
            >
              取消
            </button>
            <button
              type="button"
              class="gp-pressable h-8 rounded bg-[var(--accent-cobalt)] px-3.5 text-[12px] font-medium text-white disabled:opacity-45"
              :disabled="!promptDialog.name.trim()"
              @click="submitPromptDialog"
            >
              确认创建
            </button>
          </div>
        </div>
      </div>
    </Teleport>

    <ConflictMergeModal
      :open="!!conflictModalFile"
      :repository-id="selectedRepoId"
      :file-path="conflictModalFile"
      @close="conflictModalFile = null"
      @resolved="refreshActiveRepoData()"
    />

    <DangerousActionModal
      :open="dangerModal.open"
      :title="dangerModal.title"
      :description="dangerModal.description"
      :confirm-label="dangerModal.confirmLabel"
      :auto-snapshot-notice="dangerModal.autoSnapshotNotice"
      :required-branch-name="dangerModal.requiredBranchName"
      :danger-level="dangerModal.dangerLevel"
      @cancel="dangerModal.open = false"
      @confirm="(t) => dangerModal.onConfirm(t)"
    />
  </div>
</template>
