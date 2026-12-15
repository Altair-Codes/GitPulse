<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import {
  Activity,
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  Camera,
  CheckCircle2,
  Download,
  GitBranch,
  HeartPulse,
  History,
  Layers,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldAlert,
  Square,
  Upload,
  X,
  XCircle,
} from "lucide-vue-next";
import EmptyState from "@/components/common/EmptyState.vue";
import StatusBadge from "@/components/common/StatusBadge.vue";
import IdeaRefPillGroup from "@/components/graph/IdeaRefPillGroup.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useBatchStore } from "@/stores/batch";
import { useRepositoriesStore } from "@/stores/repositories";
import type { BatchOperationParams, BatchOperationType, RepoSummary } from "@/types/ipc";

const router = useRouter();
const repoStore = useRepositoriesStore();
const batchStore = useBatchStore();

type SubTab = "workspace" | "health" | "history";
const activeTab = ref<SubTab>("workspace");

// Filter state
const search = ref("");
const groupFilter = ref("");
const tagFilter = ref("");
const statusFilter = ref<"all" | "dirty" | "unpushed" | "behind" | "anomaly">("all");
const maxConcurrency = ref(4);

// Parameter modal for branch / snapshot / push / pull options
const paramDialog = ref<{
  open: boolean;
  op: BatchOperationType;
  title: string;
  branchName: string;
  startPoint: string;
  checkoutAfterCreate: boolean;
  pullRebase: boolean;
  setUpstream: boolean;
  snapshotLabel: string;
}>({
  open: false,
  op: "switch_branch",
  title: "",
  branchName: "",
  startPoint: "",
  checkoutAfterCreate: true,
  pullRebase: false,
  setUpstream: true,
  snapshotLabel: "",
});

const expandedJobId = ref<string | null>(null);
const healthFilter = ref<"all" | "critical" | "warning" | "healthy">("all");

function dirtyCount(r: RepoSummary): number {
  return (
    r.status.stagedCount +
    r.status.unstagedCount +
    r.status.untrackedCount +
    r.status.conflictedCount
  );
}

function hasAnomaly(r: RepoSummary): boolean {
  return (
    r.isMissing ||
    !r.isAccessible ||
    r.status.isDetached ||
    r.status.conflictedCount > 0 ||
    r.status.isMerging ||
    r.status.isRebasing ||
    r.status.isCherryPicking
  );
}

const filteredRepos = computed(() => {
  const q = search.value.trim().toLowerCase();
  return repoStore.repositories.filter((r) => {
    if (groupFilter.value && r.groupId !== groupFilter.value) return false;
    if (tagFilter.value && !r.tags.some((t) => t.id === tagFilter.value)) return false;
    if (statusFilter.value === "dirty" && dirtyCount(r) === 0) return false;
    if (statusFilter.value === "unpushed" && r.status.aheadCount === 0) return false;
    if (statusFilter.value === "behind" && r.status.behindCount === 0) return false;
    if (statusFilter.value === "anomaly" && !hasAnomaly(r)) return false;
    if (q) {
      const hay = `${r.name} ${r.customName || ""} ${r.rootPath} ${r.status.currentBranch || ""}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });
});

const selectedSet = computed(() => new Set(batchStore.selectedIds));
const allFilteredSelected = computed(
  () =>
    filteredRepos.value.length > 0 &&
    filteredRepos.value.every((r) => selectedSet.value.has(r.id))
);

// Extract common branch names across selected repos for quick-pick suggestions
const suggestedBranches = computed(() => {
  const counts = new Map<string, number>();
  for (const r of repoStore.repositories) {
    if (!selectedSet.value.has(r.id)) continue;
    for (const b of r.branchBadges ?? []) {
      if (b.kind === "head" || b.kind === "local") {
        counts.set(b.shortName, (counts.get(b.shortName) ?? 0) + 1);
      }
    }
  }
  return Array.from(counts.entries())
    .sort((a, b) => b[1] - a[1])
    .slice(0, 6)
    .map(([name]) => name);
});

const filteredHealthReports = computed(() => {
  const all = batchStore.healthResult?.reports ?? [];
  if (healthFilter.value === "all") return all;
  return all.filter((r) => r.healthStatus === healthFilter.value);
});

const progressPercent = computed(() => {
  const p = batchStore.activeProgress;
  if (!p || p.totalCount === 0) return 0;
  return Math.round((p.completedCount / p.totalCount) * 100);
});

function toggleSelectAllFiltered() {
  if (allFilteredSelected.value) {
    const filteredIds = new Set(filteredRepos.value.map((r) => r.id));
    batchStore.setSelection(batchStore.selectedIds.filter((id) => !filteredIds.has(id)));
  } else {
    batchStore.setSelection([
      ...batchStore.selectedIds,
      ...filteredRepos.value.map((r) => r.id),
    ]);
  }
}

function quickSelectByPredicate(predicate: (r: RepoSummary) => boolean) {
  batchStore.setSelection(filteredRepos.value.filter(predicate).map((r) => r.id));
}

function opLabel(op: string): string {
  switch (op) {
    case "fetch":
      return "批量同步远端 (Fetch)";
    case "pull":
      return "批量拉取更新 (Pull)";
    case "sync":
      return "一键同步 (Fetch + Pull)";
    case "push":
      return "批量推送代码 (Push)";
    case "switch_branch":
      return "批量切换分支";
    case "create_branch":
      return "批量新建分支";
    case "snapshot":
      return "批量创建安全快照";
    case "health_check":
      return "批量健康体检";
    default:
      return op;
  }
}

async function startSimplePreview(op: BatchOperationType) {
  if (batchStore.selectedIds.length === 0) return;
  if (op === "health_check") {
    activeTab.value = "health";
    await batchStore.runHealthCheck(batchStore.selectedIds);
    return;
  }
  const params: BatchOperationParams = {
    operationType: op,
    repositoryIds: [...batchStore.selectedIds],
    maxConcurrency: maxConcurrency.value,
  };
  await batchStore.previewOperation(params);
}

function openParamDialog(op: BatchOperationType) {
  if (batchStore.selectedIds.length === 0) return;
  paramDialog.value = {
    open: true,
    op,
    title: opLabel(op),
    branchName:
      op === "switch_branch" ? suggestedBranches.value[0] || "develop_sq" : "",
    startPoint: "",
    checkoutAfterCreate: true,
    pullRebase: false,
    setUpstream: true,
    snapshotLabel: `批量快照 (${new Date().toLocaleDateString()})`,
  };
}

async function submitParamDialog() {
  const d = paramDialog.value;
  if ((d.op === "switch_branch" || d.op === "create_branch") && !d.branchName.trim()) {
    return;
  }
  const params: BatchOperationParams = {
    operationType: d.op,
    repositoryIds: [...batchStore.selectedIds],
    branchName: d.branchName.trim() || null,
    startPoint: d.startPoint.trim() || null,
    checkoutAfterCreate: d.checkoutAfterCreate,
    pullRebase: d.pullRebase,
    setUpstream: d.setUpstream,
    snapshotLabel: d.snapshotLabel.trim() || null,
    maxConcurrency: maxConcurrency.value,
  };
  paramDialog.value.open = false;
  await batchStore.previewOperation(params);
}

async function confirmAndRunBatch() {
  if (!batchStore.pendingParams || !batchStore.previewResult) return;
  const runnableIds = batchStore.previewResult.items
    .filter((i) => i.readiness !== "skip")
    .map((i) => i.repositoryId);
  const params: BatchOperationParams = {
    ...batchStore.pendingParams,
    repositoryIds:
      runnableIds.length > 0 ? runnableIds : batchStore.pendingParams.repositoryIds,
  };
  batchStore.closePreview();
  await batchStore.executeOperation(params);
}

function shortenPath(p: string): string {
  return p.replace(/^\/Users\/[^/]+/, "~");
}

onMounted(async () => {
  await batchStore.ensureListeners();
  if (repoStore.repositories.length === 0) {
    await repoStore.loadRepositories();
  }
  await batchStore.loadJobHistory();
});
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col overflow-hidden">
    <!-- Top Sub-Tabs & Summary -->
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] px-5 py-2.5">
      <div class="flex items-center gap-1.5">
        <button
          v-for="tab in [
            { id: 'workspace', label: '批量操作台', icon: Layers },
            { id: 'health', label: '健康体检中心', icon: HeartPulse },
            { id: 'history', label: `任务历史 (${batchStore.jobHistory.length})`, icon: History },
          ] as const"
          :key="tab.id"
          type="button"
          class="gp-pressable inline-flex items-center gap-1.5 rounded-[var(--radius-pill)] px-3 py-1 text-[12px] font-medium transition-colors"
          :class="
            activeTab === tab.id
              ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'
          "
          @click="activeTab = tab.id"
        >
          <component :is="tab.icon" class="h-3.5 w-3.5" />
          <span>{{ tab.label }}</span>
        </button>
      </div>

      <div class="flex items-center gap-2 text-[11.5px] text-[var(--text-secondary)]">
        <label class="inline-flex items-center gap-1.5">
          <span class="text-[var(--text-muted)]">最大并发</span>
          <select v-model.number="maxConcurrency" class="gp-select h-6 text-[11px]">
            <option :value="2">2 线程</option>
            <option :value="4">4 线程（推荐）</option>
            <option :value="6">6 线程</option>
          </select>
        </label>
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--accent-pulse)]/35 bg-[var(--accent-pulse-bg)]/55 px-2.5 text-[11.5px] font-medium text-[var(--accent-pulse)] hover:bg-[var(--accent-pulse-bg)] disabled:opacity-45"
          :disabled="batchStore.running || batchStore.previewing"
          @click="batchStore.oneClickSyncAll({ maxConcurrency, openPanel: false })"
        >
          <Download class="h-3.5 w-3.5" /> 一键同步全部
        </button>
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[11.5px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
          @click="router.push('/pipelines')"
        >
          <GitBranch class="h-3.5 w-3.5 text-[#f97316]" /> 分支发布流水线 →
        </button>
      </div>
    </div>

    <!-- TAB 1: Batch Workspace -->
    <div v-if="activeTab === 'workspace'" class="flex min-h-0 flex-1 flex-col overflow-hidden">
      <!-- Live Progress Banner (when running or just finished) -->
      <div
        v-if="batchStore.running || batchStore.activeProgress"
        class="shrink-0 border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/55 px-5 py-3"
      >
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-2 text-[12px]">
            <RefreshCw
              v-if="batchStore.running"
              class="h-3.5 w-3.5 animate-spin text-[var(--accent-cobalt)]"
            />
            <CheckCircle2
              v-else-if="batchStore.activeProgress?.failedCount === 0"
              class="h-3.5 w-3.5 text-[var(--accent-pulse)]"
            />
            <AlertTriangle v-else class="h-3.5 w-3.5 text-[var(--accent-amber)]" />
            <span class="font-semibold text-[var(--text-primary)]">
              {{ opLabel(batchStore.activeProgress?.operationType || "") }}
            </span>
            <span class="font-mono tabular-nums text-[11px] text-[var(--text-secondary)]">
              {{ batchStore.activeProgress?.completedCount ?? 0 }} / {{ batchStore.activeProgress?.totalCount ?? 0 }} ({{ progressPercent }}%)
            </span>
            <span class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 font-mono text-[10.5px] text-[var(--accent-pulse)]">
              成功 {{ batchStore.activeProgress?.succeededCount ?? 0 }}
            </span>
            <span
              v-if="(batchStore.activeProgress?.skippedCount ?? 0) > 0"
              class="rounded bg-[var(--surface-card)] px-1.5 py-0 font-mono text-[10.5px] text-[var(--text-muted)]"
            >
              跳过 {{ batchStore.activeProgress?.skippedCount }}
            </span>
            <span
              v-if="(batchStore.activeProgress?.failedCount ?? 0) > 0"
              class="rounded bg-[var(--accent-crimson-bg)] px-1.5 py-0 font-mono text-[10.5px] text-[var(--accent-crimson)]"
            >
              失败 {{ batchStore.activeProgress?.failedCount }}
            </span>
          </div>

          <div class="flex items-center gap-2">
            <button
              v-if="batchStore.running"
              type="button"
              class="gp-pressable inline-flex h-6 items-center gap-1 rounded border border-[var(--accent-crimson)]/40 bg-[var(--accent-crimson-bg)]/50 px-2.5 text-[11px] font-medium text-[var(--accent-crimson)]"
              @click="batchStore.cancelActiveJob()"
            >
              <Square class="h-3 w-3" /> 取消待执行
            </button>
            <button
              v-else-if="batchStore.lastJob && batchStore.lastJob.failedCount > 0"
              type="button"
              class="gp-pressable inline-flex h-6 items-center gap-1 rounded border border-[var(--accent-amber)]/40 bg-[var(--accent-amber-bg)]/50 px-2.5 text-[11px] font-medium text-[var(--accent-amber)]"
              @click="batchStore.retryFailedItems(batchStore.lastJob)"
            >
              <RotateCcw class="h-3 w-3" /> 重试失败仓库 ({{ batchStore.lastJob.failedCount }})
            </button>
            <button
              v-if="!batchStore.running"
              type="button"
              class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)]"
              title="收起本次结果"
              @click="batchStore.activeProgress = null; batchStore.liveItems = []"
            >
              <X class="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <div class="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[var(--surface-card)]">
          <div
            class="h-full rounded-full bg-[var(--accent-cobalt)] transition-all duration-200"
            :style="{ width: `${progressPercent}%` }"
          />
        </div>

        <div
          v-if="batchStore.liveItems.length > 0"
          class="mt-2 max-h-[120px] space-y-1 overflow-y-auto pr-1 text-[11px]"
        >
          <div
            v-for="it in batchStore.liveItems"
            :key="it.id"
            class="flex items-center justify-between gap-2 rounded bg-[var(--surface-card)]/80 px-2.5 py-1"
          >
            <div class="flex min-w-0 items-center gap-2">
              <span
                class="shrink-0 rounded px-1.5 py-0 font-mono text-[10px]"
                :class="
                  it.status === 'succeeded'
                    ? 'bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]'
                    : it.status === 'skipped' || it.status === 'cancelled'
                      ? 'bg-[var(--surface-subtle)] text-[var(--text-muted)]'
                      : 'bg-[var(--accent-crimson-bg)] text-[var(--accent-crimson)]'
                "
              >
                {{ it.status === 'succeeded' ? '成功' : it.status === 'skipped' ? '已跳过' : it.status === 'cancelled' ? '已取消' : '失败' }}
              </span>
              <span class="shrink-0 font-semibold text-[var(--text-primary)]">{{ it.repositoryName }}</span>
              <span class="truncate text-[var(--text-secondary)]" :title="it.message">{{ it.message }}</span>
            </div>
            <span class="shrink-0 font-mono tabular-nums text-[10px] text-[var(--text-muted)]">
              {{ it.durationMs }}ms
            </span>
          </div>
        </div>
      </div>

      <!-- Filter & Quick Select Bar -->
      <div class="flex shrink-0 flex-wrap items-center justify-between gap-2.5 border-b border-[var(--border-subtle)] px-5 py-2.5">
        <div class="flex flex-wrap items-center gap-2">
          <div class="relative">
            <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              v-model="search"
              type="text"
              placeholder="过滤仓库、分支、路径..."
              class="h-7 w-48 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] pl-8 pr-2.5 text-[12px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
            />
          </div>

          <select v-model="groupFilter" class="gp-select h-7 text-[11.5px]">
            <option value="">全部分组</option>
            <option v-for="g in repoStore.groups" :key="g.id" :value="g.id">
              {{ g.name }} ({{ g.repoCount }})
            </option>
          </select>

          <select v-model="tagFilter" class="gp-select h-7 text-[11.5px]">
            <option value="">全部标签</option>
            <option v-for="t in repoStore.tags" :key="t.id" :value="t.id">{{ t.name }}</option>
          </select>

          <select v-model="statusFilter" class="gp-select h-7 text-[11.5px]">
            <option value="all">全部状态 ({{ repoStore.repositories.length }})</option>
            <option value="dirty">存在未提交</option>
            <option value="unpushed">领先待推送</option>
            <option value="behind">落后待拉取</option>
            <option value="anomaly">存在异常状态</option>
          </select>
        </div>

        <div class="flex flex-wrap items-center gap-1.5 text-[11.5px]">
          <button
            type="button"
            class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-1 text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            @click="toggleSelectAllFiltered"
          >
            {{ allFilteredSelected ? "取消全选当前" : `全选当前 (${filteredRepos.length})` }}
          </button>
          <button
            type="button"
            class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-1 text-[var(--accent-cobalt)] hover:bg-[var(--surface-hover)]"
            @click="quickSelectByPredicate((r) => r.status.aheadCount > 0)"
          >
            仅选待推送
          </button>
          <button
            type="button"
            class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-1 text-[var(--accent-amber)] hover:bg-[var(--surface-hover)]"
            @click="quickSelectByPredicate((r) => dirtyCount(r) > 0)"
          >
            仅选未提交
          </button>
          <button
            v-if="batchStore.selectedIds.length > 0"
            type="button"
            class="gp-pressable rounded border border-[var(--border-subtle)] px-2 py-1 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
            @click="batchStore.clearSelection()"
          >
            清空 ({{ batchStore.selectedIds.length }})
          </button>
        </div>
      </div>

      <!-- Selectable Repository List -->
      <div class="gp-scroll min-h-0 flex-1">
        <div v-if="filteredRepos.length === 0" class="p-6">
          <EmptyState title="没有匹配的仓库" description="调整上方筛选条件以勾选批量操作的仓库。" />
        </div>
        <div v-else class="divide-y divide-[var(--border-subtle)]/55">
          <label
            v-for="repo in filteredRepos"
            :key="repo.id"
            class="flex cursor-pointer items-center justify-between gap-3 px-5 py-2 transition-colors"
            :class="selectedSet.has(repo.id) ? 'bg-[var(--accent-cobalt-bg)]/22' : 'hover:bg-[var(--surface-hover)]/65'"
          >
            <div class="flex min-w-0 flex-1 items-center gap-3">
              <input
                type="checkbox"
                :checked="selectedSet.has(repo.id)"
                class="h-4 w-4 shrink-0 accent-[var(--accent-cobalt)]"
                @change="batchStore.toggleSelection(repo.id)"
              />
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2">
                  <span class="truncate text-[12.5px] font-semibold text-[var(--text-primary)]">
                    {{ repo.customName || repo.name }}
                  </span>
                  <span
                    v-if="repo.groupName"
                    class="shrink-0 rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[10px] text-[var(--text-secondary)]"
                  >
                    {{ repo.groupName }}
                  </span>
                </div>
                <div class="gp-path-text truncate font-mono text-[10.5px] opacity-85">
                  {{ shortenPath(repo.rootPath) }}
                </div>
              </div>
            </div>

            <div class="hidden shrink-0 items-center @min-[720px]:flex">
              <IdeaRefPillGroup
                v-if="repo.branchBadges?.length"
                :refs="repo.branchBadges"
                compact
                :max-pills="2"
              />
            </div>

            <div class="flex w-[140px] shrink-0 items-center justify-end gap-2 font-mono tabular-nums text-[11px]">
              <span
                v-if="repo.status.aheadCount > 0"
                class="inline-flex items-center text-[var(--accent-cobalt)]"
              >
                <ArrowUp class="h-3 w-3" />{{ repo.status.aheadCount }}
              </span>
              <span
                v-if="repo.status.behindCount > 0"
                class="inline-flex items-center text-[var(--accent-amber)]"
              >
                <ArrowDown class="h-3 w-3" />{{ repo.status.behindCount }}
              </span>
              <StatusBadge :repo="repo" compact />
            </div>
          </label>
        </div>
      </div>

      <!-- Sticky Bottom Batch Action Toolbar -->
      <div class="flex shrink-0 flex-wrap items-center justify-between gap-2.5 border-t border-[var(--border-strong)]/60 bg-[var(--surface-card)] px-5 py-3">
        <div class="text-[12px] text-[var(--text-secondary)]">
          已勾选 <span class="font-mono font-semibold text-[var(--accent-cobalt)]">{{ batchStore.selectedIds.length }}</span> 个仓库
          <span class="ml-1.5 text-[11px] text-[var(--text-muted)]">（执行前均自动预检，不满足条件的仓库默认跳过、绝不强行覆盖）</span>
        </div>

        <div class="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--accent-pulse)]/40 bg-[var(--accent-pulse-bg)]/55 px-3 text-[12px] font-medium text-[var(--accent-pulse)] hover:bg-[var(--accent-pulse-bg)] disabled:opacity-45"
            :disabled="batchStore.selectedIds.length === 0 || batchStore.running || batchStore.previewing"
            @click="startSimplePreview('sync')"
          >
            <Download class="h-3.5 w-3.5" /> 一键同步
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
            :disabled="batchStore.selectedIds.length === 0 || batchStore.running || batchStore.previewing"
            @click="startSimplePreview('fetch')"
          >
            <RefreshCw class="h-3.5 w-3.5 text-[#38bdf8]" /> Fetch
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
            :disabled="batchStore.selectedIds.length === 0 || batchStore.running || batchStore.previewing"
            @click="openParamDialog('pull')"
          >
            <Download class="h-3.5 w-3.5 text-[#34d399]" /> Pull
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
            :disabled="batchStore.selectedIds.length === 0 || batchStore.running || batchStore.previewing"
            @click="openParamDialog('push')"
          >
            <Upload class="h-3.5 w-3.5 text-[#818cf8]" /> Push
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
            :disabled="batchStore.selectedIds.length === 0 || batchStore.running || batchStore.previewing"
            @click="openParamDialog('switch_branch')"
          >
            <GitBranch class="h-3.5 w-3.5 text-[#f59e0b]" /> 切换分支
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
            :disabled="batchStore.selectedIds.length === 0 || batchStore.running || batchStore.previewing"
            @click="openParamDialog('create_branch')"
          >
            <Plus class="h-3.5 w-3.5 text-[#a855f7]" /> 新建分支
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
            :disabled="batchStore.selectedIds.length === 0 || batchStore.running || batchStore.previewing"
            @click="openParamDialog('snapshot')"
          >
            <Camera class="h-3.5 w-3.5 text-[#10b981]" /> 创建快照
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3 text-[12px] font-medium text-white hover:opacity-90 disabled:opacity-45"
            :disabled="batchStore.selectedIds.length === 0 || batchStore.checkingHealth"
            @click="startSimplePreview('health_check')"
          >
            <HeartPulse class="h-3.5 w-3.5" /> 健康体检
          </button>
        </div>
      </div>
    </div>

    <!-- TAB 2: Batch Health Check Center -->
    <div v-else-if="activeTab === 'health'" class="gp-scroll min-h-0 flex-1 p-5">
      <div class="w-full space-y-4">
        <div class="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
          <div>
            <h2 class="text-[14px] font-semibold text-[var(--text-primary)]">多仓库健康体检中心</h2>
            <p class="mt-0.5 text-[12px] text-[var(--text-secondary)]">
              只读扫描冲突、游离 HEAD、未完成合并/变基、未关联上游、落后远端、海量未提交文件及失效目录
            </p>
          </div>
          <div class="flex items-center gap-2">
            <button
              v-if="batchStore.selectedIds.length > 0"
              type="button"
              class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] text-[var(--text-primary)]"
              :disabled="batchStore.checkingHealth"
              @click="batchStore.runHealthCheck(batchStore.selectedIds)"
            >
              <HeartPulse class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" />
              体检已选 ({{ batchStore.selectedIds.length }})
            </button>
            <button
              type="button"
              class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3.5 text-[12px] font-medium text-white disabled:opacity-50"
              :disabled="batchStore.checkingHealth"
              @click="batchStore.runHealthCheck(null)"
            >
              <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': batchStore.checkingHealth }" />
              {{ batchStore.checkingHealth ? "正在体检..." : "体检全部仓库" }}
            </button>
          </div>
        </div>

        <template v-if="batchStore.healthResult">
          <div class="grid grid-cols-3 gap-3">
            <button
              type="button"
              class="rounded-[var(--radius-card)] border p-3.5 text-left transition-colors"
              :class="healthFilter === 'critical' ? 'border-[var(--accent-crimson)] bg-[var(--accent-crimson-bg)]/30' : 'border-[var(--border-subtle)] bg-[var(--surface-card)]'"
              @click="healthFilter = healthFilter === 'critical' ? 'all' : 'critical'"
            >
              <div class="text-[11.5px] text-[var(--text-secondary)]">严重异常（需立即处理）</div>
              <div class="mt-1 font-mono text-[24px] font-semibold text-[var(--accent-crimson)]">
                {{ batchStore.healthResult.criticalCount }}
              </div>
            </button>
            <button
              type="button"
              class="rounded-[var(--radius-card)] border p-3.5 text-left transition-colors"
              :class="healthFilter === 'warning' ? 'border-[var(--accent-amber)] bg-[var(--accent-amber-bg)]/30' : 'border-[var(--border-subtle)] bg-[var(--surface-card)]'"
              @click="healthFilter = healthFilter === 'warning' ? 'all' : 'warning'"
            >
              <div class="text-[11.5px] text-[var(--text-secondary)]">需要关注</div>
              <div class="mt-1 font-mono text-[24px] font-semibold text-[var(--accent-amber)]">
                {{ batchStore.healthResult.warningCount }}
              </div>
            </button>
            <button
              type="button"
              class="rounded-[var(--radius-card)] border p-3.5 text-left transition-colors"
              :class="healthFilter === 'healthy' ? 'border-[var(--accent-pulse)] bg-[var(--accent-pulse-bg)]/30' : 'border-[var(--border-subtle)] bg-[var(--surface-card)]'"
              @click="healthFilter = healthFilter === 'healthy' ? 'all' : 'healthy'"
            >
              <div class="text-[11.5px] text-[var(--text-secondary)]">状态健康</div>
              <div class="mt-1 font-mono text-[24px] font-semibold text-[var(--accent-pulse)]">
                {{ batchStore.healthResult.healthyCount }}
              </div>
            </button>
          </div>

          <div class="space-y-2">
            <div
              v-for="rep in filteredHealthReports"
              :key="rep.repositoryId"
              class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-3.5"
            >
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="min-w-0">
                  <div class="flex items-center gap-2">
                    <span
                      class="rounded-full px-2 py-0 text-[10.5px] font-medium"
                      :class="
                        rep.healthStatus === 'critical'
                          ? 'bg-[var(--accent-crimson-bg)] text-[var(--accent-crimson)]'
                          : rep.healthStatus === 'warning'
                            ? 'bg-[var(--accent-amber-bg)] text-[var(--accent-amber)]'
                            : 'bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]'
                      "
                    >
                      {{ rep.healthStatus === 'critical' ? '严重' : rep.healthStatus === 'warning' ? '关注' : '健康' }}
                    </span>
                    <span class="text-[13px] font-semibold text-[var(--text-primary)]">{{ rep.repositoryName }}</span>
                    <span v-if="rep.currentBranch" class="font-mono text-[11px] text-[var(--text-muted)]">
                      {{ rep.currentBranch }}
                    </span>
                  </div>
                  <div class="gp-path-text mt-0.5 truncate font-mono text-[11px]">{{ rep.rootPath }}</div>
                </div>
                <button
                  type="button"
                  class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 py-1 text-[11.5px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
                  @click="repoStore.openRepoDetail(rep.repositoryId)"
                >
                  打开详情处理
                </button>
              </div>

              <div v-if="rep.issues.length > 0" class="mt-2.5 space-y-1.5 border-t border-[var(--border-subtle)]/60 pt-2">
                <div
                  v-for="(iss, idx) in rep.issues"
                  :key="idx"
                  class="flex items-start gap-2 text-[11.5px]"
                >
                  <XCircle v-if="iss.severity === 'error'" class="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--accent-crimson)]" />
                  <AlertTriangle v-else-if="iss.severity === 'warning'" class="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--accent-amber)]" />
                  <Activity v-else class="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--accent-cobalt)]" />
                  <div>
                    <span class="font-medium text-[var(--text-primary)]">{{ iss.title }}</span>
                    <span class="ml-1.5 text-[var(--text-muted)]">{{ iss.detail }}</span>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </template>

        <EmptyState
          v-else
          :icon="HeartPulse"
          title="尚未执行批量健康体检"
          description="点击右上角「体检全部仓库」即可一键扫描所有本地仓库的健康风险。"
        />
      </div>
    </div>

    <!-- TAB 3: Batch Job History -->
    <div v-else class="gp-scroll min-h-0 flex-1 p-5">
      <div class="w-full space-y-3">
        <EmptyState
          v-if="batchStore.jobHistory.length === 0"
          :icon="History"
          title="暂无批量操作执行记录"
          description="执行过的批量 Fetch、Pull、Push、切换分支、新建分支和批量快照都将持久化记录在此。"
        />
        <div
          v-for="job in batchStore.jobHistory"
          :key="job.id"
          class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-3.5"
        >
          <div class="flex flex-wrap items-center justify-between gap-2">
            <button
              type="button"
              class="flex min-w-0 flex-1 items-center gap-2.5 text-left"
              @click="expandedJobId = expandedJobId === job.id ? null : job.id"
            >
              <span class="text-[13px] font-semibold text-[var(--text-primary)]">
                {{ opLabel(job.operationType) }}
              </span>
              <span class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 font-mono text-[10.5px] text-[var(--accent-pulse)]">
                成功 {{ job.succeededCount }}
              </span>
              <span v-if="job.skippedCount > 0" class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 font-mono text-[10.5px] text-[var(--text-muted)]">
                跳过 {{ job.skippedCount }}
              </span>
              <span v-if="job.failedCount > 0" class="rounded bg-[var(--accent-crimson-bg)] px-1.5 py-0 font-mono text-[10.5px] text-[var(--accent-crimson)]">
                失败 {{ job.failedCount }}
              </span>
              <span class="font-mono text-[11px] text-[var(--text-muted)]">
                {{ (job.durationMs / 1000).toFixed(1) }}s · {{ formatRelativeTime(job.createdAt) }}
              </span>
            </button>
            <button
              v-if="job.failedCount > 0"
              type="button"
              class="gp-pressable inline-flex items-center gap-1 rounded border border-[var(--accent-amber)]/40 bg-[var(--accent-amber-bg)]/40 px-2.5 py-1 text-[11px] text-[var(--accent-amber)]"
              @click="batchStore.retryFailedItems(job)"
            >
              <RotateCcw class="h-3 w-3" /> 重试失败项
            </button>
          </div>

          <div
            v-if="expandedJobId === job.id && job.items.length > 0"
            class="mt-2.5 space-y-1 border-t border-[var(--border-subtle)]/60 pt-2 text-[11.5px]"
          >
            <div
              v-for="it in job.items"
              :key="it.id"
              class="flex items-center justify-between gap-2 rounded bg-[var(--surface-subtle)]/40 px-2.5 py-1"
            >
              <div class="flex min-w-0 items-center gap-2">
                <span
                  class="shrink-0 rounded px-1.5 py-0 font-mono text-[10px]"
                  :class="
                    it.status === 'succeeded'
                      ? 'bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]'
                      : it.status === 'skipped' || it.status === 'cancelled'
                        ? 'bg-[var(--surface-card)] text-[var(--text-muted)]'
                        : 'bg-[var(--accent-crimson-bg)] text-[var(--accent-crimson)]'
                  "
                >
                  {{ it.status }}
                </span>
                <span class="shrink-0 font-semibold text-[var(--text-primary)]">{{ it.repositoryName }}</span>
                <span class="truncate text-[var(--text-secondary)]">{{ it.message }}</span>
              </div>
              <span class="shrink-0 font-mono text-[10.5px] text-[var(--text-muted)]">{{ it.durationMs }}ms</span>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Parameter Input Modal -->
    <Teleport to="body">
      <div
        v-if="paramDialog.open"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs"
        @click.self="paramDialog.open = false"
      >
        <div class="w-full max-w-[460px] rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] p-4 shadow-[var(--shadow-popover)]">
          <h3 class="text-[14px] font-semibold text-[var(--text-primary)]">{{ paramDialog.title }}</h3>
          <p class="mt-0.5 text-[11.5px] text-[var(--text-muted)]">
            已勾选 {{ batchStore.selectedIds.length }} 个仓库，点击下一步将先执行实时预检
          </p>

          <div class="mt-3.5 space-y-3 text-[12px]">
            <template v-if="paramDialog.op === 'switch_branch' || paramDialog.op === 'create_branch'">
              <div>
                <label class="mb-1 block text-[11px] text-[var(--text-secondary)]">
                  {{ paramDialog.op === 'switch_branch' ? '目标分支名称' : '新分支名称' }}
                </label>
                <input
                  v-model="paramDialog.branchName"
                  type="text"
                  :placeholder="paramDialog.op === 'switch_branch' ? '如 develop_sq / master_sq' : '如 feature/q4-points'"
                  class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
                  @keydown.enter="submitParamDialog"
                />
                <div v-if="paramDialog.op === 'switch_branch' && suggestedBranches.length > 0" class="mt-1.5 flex flex-wrap gap-1">
                  <button
                    v-for="br in suggestedBranches"
                    :key="br"
                    type="button"
                    class="rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-1.5 py-0 font-mono text-[10.5px] text-[var(--text-secondary)] hover:border-[var(--accent-cobalt)]"
                    @click="paramDialog.branchName = br"
                  >
                    {{ br }}
                  </button>
                </div>
              </div>

              <div v-if="paramDialog.op === 'create_branch'" class="space-y-2">
                <input
                  v-model="paramDialog.startPoint"
                  type="text"
                  placeholder="可选起点分支（留空则基于各仓库当前 HEAD）"
                  class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[var(--text-primary)] focus:outline-none"
                />
                <label class="inline-flex items-center gap-2 text-[11.5px] text-[var(--text-secondary)]">
                  <input v-model="paramDialog.checkoutAfterCreate" type="checkbox" class="accent-[var(--accent-cobalt)]" />
                  创建后自动切换至新分支
                </label>
              </div>
            </template>

            <label v-else-if="paramDialog.op === 'pull'" class="inline-flex items-center gap-2 text-[var(--text-secondary)]">
              <input v-model="paramDialog.pullRebase" type="checkbox" class="accent-[var(--accent-cobalt)]" />
              使用 --rebase 模式拉取更新（默认普通 merge pull）
            </label>

            <label v-else-if="paramDialog.op === 'push'" class="inline-flex items-center gap-2 text-[var(--text-secondary)]">
              <input v-model="paramDialog.setUpstream" type="checkbox" class="accent-[var(--accent-cobalt)]" />
              对尚未设置上游的分支自动关联远端上游（始终禁止强制推送）
            </label>

            <div v-else-if="paramDialog.op === 'snapshot'">
              <label class="mb-1 block text-[11px] text-[var(--text-secondary)]">快照备注说明</label>
              <input
                v-model="paramDialog.snapshotLabel"
                type="text"
                placeholder="例如：发版前统一快照备份"
                class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[var(--text-primary)] focus:outline-none"
                @keydown.enter="submitParamDialog"
              />
            </div>
          </div>

          <div class="mt-4 flex justify-end gap-2">
            <button
              type="button"
              class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-1.5 text-[12px] text-[var(--text-secondary)]"
              @click="paramDialog.open = false"
            >
              取消
            </button>
            <button
              type="button"
              class="gp-pressable inline-flex items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3.5 py-1.5 text-[12px] font-medium text-white"
              @click="submitParamDialog"
            >
              执行预检 →
            </button>
          </div>
        </div>
      </div>
    </Teleport>

    <!-- Batch Pre-Check Confirmation Modal -->
    <Teleport to="body">
      <div
        v-if="batchStore.previewResult"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs"
        @click.self="batchStore.closePreview()"
      >
        <div class="flex max-h-[82vh] w-full max-w-[760px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
          <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
            <div>
              <h3 class="text-[14px] font-semibold text-[var(--text-primary)]">
                批量操作预检报告 · {{ opLabel(batchStore.previewResult.operationType) }}
              </h3>
              <div class="mt-1 flex items-center gap-2 font-mono text-[11px]">
                <span class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[var(--accent-pulse)]">
                  就绪 {{ batchStore.previewResult.readyCount }}
                </span>
                <span class="rounded bg-[var(--accent-amber-bg)] px-1.5 py-0 text-[var(--accent-amber)]">
                  提示 {{ batchStore.previewResult.warningCount }}
                </span>
                <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[var(--text-muted)]">
                  自动跳过 {{ batchStore.previewResult.skipCount }}
                </span>
              </div>
            </div>
            <button
              type="button"
              class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)]"
              @click="batchStore.closePreview()"
            >
              <X class="h-4 w-4" />
            </button>
          </div>

          <div
            v-if="batchStore.previewResult.hasProtectedBranchTarget"
            class="flex items-center gap-2 border-b border-[var(--accent-amber)]/35 bg-[var(--accent-amber-bg)]/35 px-4 py-2 text-[11.5px] text-[var(--accent-amber)]"
          >
            <ShieldAlert class="h-4 w-4 shrink-0" />
            <span>部分仓库涉及受保护分支（如 main / master / master_sq），请核对清单后再确认执行。</span>
          </div>

          <div class="gp-scroll flex-1 divide-y divide-[var(--border-subtle)]/50 px-4 py-2 text-[11.5px]">
            <div
              v-for="item in batchStore.previewResult.items"
              :key="item.repositoryId"
              class="flex items-center justify-between gap-3 py-2"
            >
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2">
                  <span
                    class="shrink-0 rounded px-1.5 py-0 font-mono text-[10px]"
                    :class="
                      item.readiness === 'ready'
                        ? 'bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]'
                        : item.readiness === 'warning'
                          ? 'bg-[var(--accent-amber-bg)] text-[var(--accent-amber)]'
                          : 'bg-[var(--surface-subtle)] text-[var(--text-muted)]'
                    "
                  >
                    {{ item.readiness === 'ready' ? '就绪' : item.readiness === 'warning' ? '提示' : '跳过' }}
                  </span>
                  <span class="truncate font-semibold text-[var(--text-primary)]">{{ item.repositoryName }}</span>
                  <span v-if="item.currentBranch" class="font-mono text-[10.5px] text-[var(--text-muted)]">
                    {{ item.currentBranch }}
                  </span>
                </div>
                <div class="mt-0.5 text-[11px] text-[var(--text-secondary)]">{{ item.reason }}</div>
              </div>
              <div class="shrink-0 font-mono text-[10.5px] text-[var(--text-muted)]">
                <span v-if="item.dirtyCount > 0" class="text-[var(--accent-amber)]">脏 {{ item.dirtyCount }}</span>
                <span v-if="item.aheadCount > 0" class="ml-1.5 text-[var(--accent-cobalt)]">↑{{ item.aheadCount }}</span>
                <span v-if="item.behindCount > 0" class="ml-1.5 text-[var(--accent-amber)]">↓{{ item.behindCount }}</span>
              </div>
            </div>
          </div>

          <div class="flex items-center justify-end gap-2 border-t border-[var(--border-subtle)] px-4 py-3">
            <button
              type="button"
              class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-1.5 text-[12px] text-[var(--text-secondary)]"
              @click="batchStore.closePreview()"
            >
              取消
            </button>
            <button
              type="button"
              class="gp-pressable inline-flex items-center gap-1.5 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-4 py-1.5 text-[12px] font-medium text-white disabled:opacity-45"
              :disabled="batchStore.previewResult.readyCount + batchStore.previewResult.warningCount === 0"
              @click="confirmAndRunBatch"
            >
              <Play class="h-3.5 w-3.5" />
              开始执行 ({{ batchStore.previewResult.readyCount + batchStore.previewResult.warningCount }} 个仓库)
            </button>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>
