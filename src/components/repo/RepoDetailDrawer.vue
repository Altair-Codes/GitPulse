<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import {
  ArrowDown,
  ArrowUp,
  ArrowUpRight,
  Camera,
  Check,
  Clock,
  Copy,
  Download,
  GitBranch,
  GitMerge,
  Layers,
  Lock,
  Maximize2,
  Minimize2,
  Pin,
  Plus,
  RefreshCw,
  Sparkles,
  Star,
  Trash2,
  Upload,
  X,
} from "lucide-vue-next";
import { formatErrorMessage } from "@/api/client";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import StatusBadge from "@/components/common/StatusBadge.vue";
import QuickOpenMenu from "@/components/common/QuickOpenMenu.vue";
import IdeaRefPillGroup from "@/components/graph/IdeaRefPillGroup.vue";
import RepoCommitGraphTab from "@/components/repo/RepoCommitGraphTab.vue";
import RepoWorkspaceActions from "@/components/repo/RepoWorkspaceActions.vue";
import DangerousActionModal from "@/components/safety/DangerousActionModal.vue";
import { getReflogEventBadgeStyle } from "@/composables/useColorScheme";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useRepoWriteActions } from "@/composables/useRepoWriteActions";
import { pushToast } from "@/composables/useToast";
import { useAppStore } from "@/stores/app";
import { useRepositoriesStore } from "@/stores/repositories";
import {
  buildBranchRefBadges,
  buildCombinedLocalBranchBadges,
} from "@/utils/branchRefs";
import { copyTextToClipboard } from "@/utils/clipboard";
import type { BranchItem } from "@/types/ipc";

const router = useRouter();
const appStore = useAppStore();
const repoStore = useRepositoriesStore();

const activeTab = ref<"overview" | "commits" | "branches" | "workspace" | "worktrees">(
  "overview"
);
const addingTag = ref(false);
const newTagName = ref("");
const newBranchName = ref("");
const resizing = ref(false);
const viewportWidth = ref(typeof window !== "undefined" ? window.innerWidth : 1280);

function handleWindowResize() {
  viewportWidth.value = window.innerWidth;
}

const effectiveDrawerWidth = computed(() => {
  const desired = repoStore.detailExpanded ? 680 : repoStore.drawerWidth;
  const maxAllowed = Math.max(
    320,
    Math.floor(viewportWidth.value * (repoStore.detailExpanded ? 0.62 : 0.48))
  );
  return Math.min(desired, maxAllowed);
});

const detail = computed(() => repoStore.selectedDetail);
const summary = computed(() => detail.value?.summary ?? null);
const copiedName = ref(false);
let copiedTimer: ReturnType<typeof setTimeout> | null = null;

function clearCopiedTimer() {
  if (copiedTimer !== null) {
    clearTimeout(copiedTimer);
    copiedTimer = null;
  }
}

watch(
  () => summary.value?.id,
  () => {
    copiedName.value = false;
    clearCopiedTimer();
  }
);

async function handleCopyRepoName() {
  const name = summary.value?.customName || summary.value?.name;
  if (!name) return;
  try {
    await copyTextToClipboard(name);
    copiedName.value = true;
    clearCopiedTimer();
    copiedTimer = setTimeout(() => {
      copiedName.value = false;
      copiedTimer = null;
    }, 1500);
    pushToast("已复制项目名", "success", name);
  } catch (err) {
    pushToast("复制项目名失败", "error", formatErrorMessage(err));
  }
}

const {
  writeBusy,
  dangerModal,
  handleQuickSnapshot,
  handlePull,
  handlePush,
  handleCreateBranch,
  handleSwitchBranch,
  handleMergeBranch,
  handleRebaseBranch,
  handleDeleteBranch,
  handleRevertCommit,
  handleCherryPick,
  handleResetToCommit,
} = useRepoWriteActions(() => summary.value);

async function submitNewBranch() {
  if (!newBranchName.value.trim()) return;
  await handleCreateBranch(newBranchName.value, true);
  newBranchName.value = "";
}

function startResize(startEvent: MouseEvent) {
  startEvent.preventDefault();
  resizing.value = true;
  const startX = startEvent.clientX;
  const startWidth = repoStore.drawerWidth;
  repoStore.detailExpanded = false;

  const onMove = (e: MouseEvent) => {
    const delta = startX - e.clientX;
    repoStore.setDrawerWidth(startWidth + delta);
  };
  const onUp = () => {
    resizing.value = false;
    window.removeEventListener("mousemove", onMove);
    window.removeEventListener("mouseup", onUp);
  };
  window.addEventListener("mousemove", onMove);
  window.addEventListener("mouseup", onUp);
}

onMounted(() => {
  window.addEventListener("resize", handleWindowResize);
});

onUnmounted(() => {
  resizing.value = false;
  clearCopiedTimer();
  window.removeEventListener("resize", handleWindowResize);
});

async function submitNewTag() {
  if (!summary.value) return;
  const name = newTagName.value.trim();
  if (!name) return;
  await repoStore.addTagToRepo(summary.value.id, name);
  newTagName.value = "";
  addingTag.value = false;
}

function openFullPage() {
  if (!summary.value) return;
  const id = summary.value.id;
  repoStore.closeRepoDetail();
  router.push(`/repositories/${id}`);
}

const localBranches = computed(
  () => detail.value?.branches.filter((b) => !b.isRemote) ?? []
);

const remoteBranches = computed(
  () => detail.value?.branches.filter((b) => b.isRemote) ?? []
);

const remoteBranchMap = computed(() => {
  const map = new Map<string, BranchItem>();
  for (const rb of remoteBranches.value) {
    map.set(rb.name, rb);
  }
  return map;
});

function getUpstreamRemoteBranch(branch: BranchItem): BranchItem | null {
  if (!branch.upstream) return null;
  return remoteBranchMap.value.get(branch.upstream) ?? null;
}

const combinedBranchRefs = computed(() =>
  buildCombinedLocalBranchBadges(detail.value?.branches ?? [], 6)
);

const dirtyFiles = computed(() => summary.value?.status.workspaceItems ?? []);

async function handleGroupChange(e: Event) {
  if (!summary.value) return;
  const val = (e.target as HTMLSelectElement).value;
  await repoStore.assignGroup(summary.value.id, val || null);
}
</script>

<template>
  <Transition name="gp-drawer">
    <aside
      v-if="repoStore.selectedRepoId"
      class="relative flex h-full min-w-0 shrink-0 flex-col overflow-hidden border-l border-[var(--border-subtle)] bg-[var(--surface-card)] shadow-[var(--shadow-drawer)]"
      :style="{
        width: `${effectiveDrawerWidth}px`,
      }"
    >
      <!-- Drag Resize Handle -->
      <div
        class="absolute inset-y-0 left-0 z-20 w-1.5 cursor-col-resize transition-colors hover:bg-[var(--accent-cobalt)]/50"
        :class="resizing ? 'bg-[var(--accent-cobalt)]/70' : ''"
        title="拖拽调整详情面板宽度"
        @mousedown="startResize"
      />
      <!-- Top Header -->
      <div class="flex items-start justify-between gap-2.5 border-b border-[var(--border-subtle)] px-[var(--gp-drawer-px)] py-[var(--gp-drawer-header-py)]">
        <div class="min-w-0 flex-1">
          <div class="flex min-w-0 items-center gap-2">
            <h2 class="-ml-1 min-w-0 max-w-full">
              <button
                type="button"
                class="group gp-pressable inline-flex max-w-full min-w-0 items-center gap-1.5 rounded-[var(--radius-item)] px-1 py-0.5 text-left text-[15px] font-semibold tracking-[-0.015em] text-[var(--text-primary)] transition-colors hover:bg-[var(--surface-hover)] disabled:cursor-default disabled:hover:bg-transparent"
                :disabled="!summary"
                :title="
                  summary
                    ? `点击复制项目名：${summary.customName || summary.name}${summary.customName ? ` (${summary.name})` : ''}`
                    : undefined
                "
                @click="handleCopyRepoName"
              >
                <span class="min-w-0 truncate">
                  {{ summary?.customName || summary?.name || "加载中..." }}
                </span>
                <Check
                  v-if="summary && copiedName"
                  class="h-3.5 w-3.5 shrink-0 text-[var(--accent-pulse)]"
                />
                <Copy
                  v-else-if="summary"
                  class="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100"
                />
              </button>
            </h2>
            <StatusBadge v-if="summary" :repo="summary" class="shrink-0" />
          </div>
          <p class="gp-path-text mt-0.5 truncate font-mono text-[11px] selectable">
            {{ summary?.customName ? `${summary.name} · ` : "" }}{{ summary?.rootPath }}
          </p>
        </div>

        <div class="flex shrink-0 items-center gap-1">
          <QuickOpenMenu v-if="summary" :repo-path="summary.rootPath" compact />
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-1.5 text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            title="刷新仓库状态"
            :disabled="repoStore.loadingDetail"
            @click="repoStore.refreshSelectedRepo()"
          >
            <RefreshCw
              class="h-3.5 w-3.5"
              :class="{ 'animate-spin': repoStore.loadingDetail }"
            />
          </button>
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-1.5 text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            title="在独立详情页打开"
            @click="openFullPage"
          >
            <ArrowUpRight class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-1.5 text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            :title="repoStore.detailExpanded ? '恢复默认宽度' : '加宽详情面板'"
            @click="repoStore.detailExpanded = !repoStore.detailExpanded"
          >
            <Minimize2 v-if="repoStore.detailExpanded" class="h-3.5 w-3.5" />
            <Maximize2 v-else class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] p-1.5 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            title="关闭详情"
            @click="repoStore.closeRepoDetail()"
          >
            <X class="h-4 w-4" />
          </button>
        </div>
      </div>

      <!-- Action Strip: Group, Favorite, Pin, Manual Fetch -->
      <div
        v-if="summary"
        class="flex flex-wrap items-center justify-between gap-x-2 gap-y-2.5 border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 px-[var(--gp-drawer-px)] py-[var(--gp-drawer-strip-py)] text-[12px]"
      >
        <div class="flex items-center gap-2">
          <select
            :value="summary.groupId || ''"
            class="gp-select h-6 text-[11px]"
            @change="handleGroupChange"
          >
            <option value="">未分组</option>
            <option v-for="g in repoStore.groups" :key="g.id" :value="g.id">
              {{ g.name }}
            </option>
          </select>

          <button
            type="button"
            class="gp-pressable inline-flex items-center gap-1 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-1 text-[11px]"
            :class="summary.isFavorite ? 'text-[var(--accent-amber)]' : 'text-[var(--text-secondary)]'"
            @click="repoStore.toggleFavorite(summary)"
          >
            <Star class="h-3 w-3" :class="{ 'fill-current': summary.isFavorite }" />
            收藏
          </button>

          <button
            type="button"
            class="gp-pressable inline-flex items-center gap-1 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-1 text-[11px]"
            :class="summary.isPinned ? 'text-[var(--accent-pulse)]' : 'text-[var(--text-secondary)]'"
            @click="repoStore.togglePinned(summary)"
          >
            <Pin class="h-3 w-3" />
            置顶
          </button>

          <button
            type="button"
            class="gp-pressable inline-flex items-center gap-1 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:border-[var(--accent-crimson)]/45 hover:bg-[var(--accent-crimson-bg)]/35 hover:text-[var(--accent-crimson)]"
            title="删除仓库或清理监控记录"
            @click="repoStore.openDeleteModal(summary)"
          >
            <Trash2 class="h-3 w-3" />
            删除
          </button>

          <span
            v-if="summary.groupLocked"
            class="inline-flex items-center gap-0.5 text-[10.5px] text-[var(--text-muted)]"
            title="手动分组已锁定，不会受自动分类规则覆盖"
          >
            <Lock class="h-3 w-3" />
          </span>
        </div>

        <div class="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            class="gp-pressable inline-flex items-center gap-1 whitespace-nowrap rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)] disabled:opacity-50"
            :disabled="writeBusy"
            title="创建当前工作区安全快照"
            @click="handleQuickSnapshot"
          >
            <Camera class="h-3 w-3 text-[var(--accent-pulse)]" />
            存快照
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex items-center gap-1 whitespace-nowrap rounded-[var(--radius-pill)] border border-[var(--accent-pulse)]/40 bg-[var(--accent-pulse-bg)]/55 px-2 py-1 text-[11px] font-medium text-[var(--accent-pulse)] hover:bg-[var(--accent-pulse-bg)] disabled:opacity-50"
            :disabled="repoStore.isRepoSyncing(summary.id) || writeBusy"
            title="拉取远端最新提交并安全同步到本地当前分支"
            @click="repoStore.syncSingleRepo(summary.id)"
          >
            <RefreshCw
              v-if="repoStore.isRepoSyncing(summary.id)"
              class="h-3 w-3 animate-spin"
            />
            <Download v-else class="h-3 w-3" />
            {{ repoStore.isRepoSyncing(summary.id) ? "同步中..." : "一键同步" }}
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex items-center gap-1 whitespace-nowrap rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)] disabled:opacity-50"
            :disabled="writeBusy"
            title="拉取远端最新提交并合并到当前分支"
            @click="handlePull(false)"
          >
            <Download class="h-3 w-3" />
            拉取更新
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex items-center gap-1 whitespace-nowrap rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)] disabled:opacity-50"
            :disabled="writeBusy"
            :title="appStore.settings.allowForcePush ? '推送当前分支提交到远程仓库' : '推送当前分支提交到远端（强制推送默认已禁用）'"
            @click="handlePush(false)"
          >
            <Upload class="h-3 w-3" />
            推送代码
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex items-center gap-1 whitespace-nowrap rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 py-1 text-[11px] font-medium text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)] disabled:opacity-50"
            :disabled="repoStore.fetchingRemote"
            title="仅拉取远端分支指针信息，不修改本地代码"
            @click="repoStore.manualFetchSelectedRepo()"
          >
            <RefreshCw class="h-3 w-3" :class="{ 'animate-spin': repoStore.fetchingRemote }" />
            {{ repoStore.fetchingRemote ? "同步中..." : "同步远端" }}
          </button>
        </div>

        <!-- Tags Strip -->
        <div class="flex w-full flex-wrap items-center gap-1.5 pt-1">
          <span
            v-for="t in summary.tags"
            :key="t.id"
            class="inline-flex items-center gap-1 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-1.5 py-0.5 text-[10.5px] text-[var(--text-secondary)]"
          >
            {{ t.name }}
            <button
              type="button"
              class="text-[var(--text-muted)] hover:text-[var(--accent-crimson)]"
              title="移除标签"
              @click="repoStore.removeTagFromRepo(summary.id, t.id)"
            >
              ×
            </button>
          </span>
          <div v-if="addingTag" class="inline-flex items-center gap-1">
            <input
              v-model="newTagName"
              type="text"
              placeholder="标签名..."
              class="h-5 w-20 rounded border border-[var(--border-strong)] bg-[var(--surface-card)] px-1.5 text-[11px] text-[var(--text-primary)] focus:outline-none"
              @keydown.enter="submitNewTag"
              @keydown.esc="addingTag = false"
            />
            <button
              type="button"
              class="rounded bg-[var(--accent-cobalt)] px-1.5 py-0.5 text-[10px] text-white"
              @click="submitNewTag"
            >
              添加
            </button>
          </div>
          <button
            v-else
            type="button"
            class="inline-flex items-center gap-0.5 rounded-[var(--radius-pill)] border border-dashed border-[var(--border-subtle)] px-1.5 py-0.5 text-[10.5px] text-[var(--text-muted)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)]"
            @click="addingTag = true"
          >
            <Plus class="h-2.5 w-2.5" /> 标签
          </button>
        </div>
      </div>

      <!-- 5 Tabs -->
      <div class="flex items-center gap-1 border-b border-[var(--border-subtle)] px-[var(--gp-drawer-px)] pt-2 text-[12px]">
        <button
          v-for="tab in [
            { id: 'overview', label: '概览' },
            {
              id: 'branches',
              label:
                remoteBranches.length > 0
                  ? `分支 (${localBranches.length}/${remoteBranches.length})`
                  : `分支 (${localBranches.length})`,
            },
            { id: 'commits', label: `提交 (${detail?.recentCommits.length ?? 0})` },
            { id: 'workspace', label: `工作区 (${dirtyFiles.length})` },
            { id: 'worktrees', label: `Worktree (${detail?.worktrees.length ?? 0})` },
          ] as const"
          :key="tab.id"
          type="button"
          class="relative px-2.5 pb-2 pt-1 font-medium transition-colors"
          :class="
            activeTab === tab.id
              ? 'text-[var(--text-primary)]'
              : 'text-[var(--text-muted)] hover:text-[var(--text-secondary)]'
          "
          @click="activeTab = tab.id"
        >
          {{ tab.label }}
          <span
            v-if="activeTab === tab.id"
            class="absolute inset-x-2 bottom-0 h-[2px] rounded-full bg-[var(--accent-cobalt)]"
          />
        </button>
      </div>

      <!-- Tab Body -->
      <div v-if="detail && summary" class="gp-scroll flex-1 p-[var(--gp-drawer-body-p)]">
        <!-- Tab 1: Overview -->
        <div v-if="activeTab === 'overview'" class="space-y-4">
          <div class="grid grid-cols-2 gap-2.5 text-[12px]">
            <div class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 p-3">
              <div class="text-[11px] text-[var(--text-muted)]">当前分支</div>
              <div
                class="mt-1 flex items-center gap-1.5 font-mono font-semibold"
                style="color: var(--gp-color-branch-current)"
              >
                <GitBranch class="h-3.5 w-3.5 shrink-0" />
                <span class="truncate">{{ summary.status.currentBranch || "HEAD" }}</span>
              </div>
              <div class="mt-1 truncate text-[11px] text-[var(--text-secondary)]">
                上游：
                <span
                  v-if="summary.status.upstreamBranch"
                  class="font-mono"
                  style="color: var(--gp-color-branch-remote)"
                >
                  {{ summary.status.upstreamBranch }}
                </span>
                <span v-else>未设置上游</span>
              </div>
            </div>

            <div class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 p-3">
              <div class="text-[11px] text-[var(--text-muted)]">最后 Fetch 同步</div>
              <div class="mt-1 flex items-center gap-1.5 tabular-nums font-medium text-[var(--text-primary)]">
                <Clock class="h-3.5 w-3.5 text-[var(--text-muted)]" />
                <span>{{ formatRelativeTime(summary.status.lastFetchAt) }}</span>
              </div>
              <div class="mt-1 text-[11px] text-[var(--text-muted)]">
                领先/落后仅基于本地跟踪引用
              </div>
            </div>
          </div>

          <!-- IDEA Synced Branch Strip -->
          <div
            v-if="combinedBranchRefs.length > 0"
            class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/35 px-3 py-2"
          >
            <div class="mb-1.5 flex items-center justify-between gap-2 text-[11px] text-[var(--text-muted)]">
              <span>本地与远端分支脉络</span>
              <button
                type="button"
                class="text-[var(--accent-cobalt)] hover:underline"
                @click="activeTab = 'commits'"
              >
                查看提交拓扑 →
              </button>
            </div>
            <IdeaRefPillGroup :refs="combinedBranchRefs" compact wrap />
          </div>

          <!-- Three timestamps -->
          <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] p-3 text-[12px]">
            <div class="mb-2 text-[11px] font-medium text-[var(--text-muted)]">时间维度追踪</div>
            <div class="space-y-1.5 tabular-nums">
              <div class="flex justify-between">
                <span class="text-[var(--text-secondary)]">最后提交时间 (Committer Date)</span>
                <span class="font-medium text-[var(--text-primary)]">
                  {{ formatRelativeTime(summary.lastCommitAt) }}
                </span>
              </div>
              <div class="flex justify-between">
                <span class="text-[var(--text-secondary)]">最后活动时间 (Reflog / Checkout)</span>
                <span class="font-medium text-[var(--text-primary)]">
                  {{ formatRelativeTime(summary.lastActivityAt) }}
                </span>
              </div>
              <div class="flex justify-between">
                <span class="text-[var(--text-secondary)]">最后修改时间 (工作区文件)</span>
                <span class="font-medium text-[var(--text-primary)]">
                  {{ formatRelativeTime(summary.lastModifiedAt) }}
                </span>
              </div>
            </div>
          </div>

          <div
            v-if="summary.remoteUrlSanitized"
            class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-2 text-[11px]"
          >
            <div class="text-[var(--text-muted)]">远程仓库地址（已脱敏）</div>
            <div class="gp-path-text mt-0.5 truncate font-mono selectable">
              {{ summary.remoteUrlSanitized }}
            </div>
          </div>

          <!-- Recent local reflog events -->
          <div>
            <h3 class="mb-2 text-[12px] font-medium text-[var(--text-secondary)]">最近本地 Git 活动</h3>
            <div class="space-y-1">
              <div
                v-for="ev in detail.recentEvents.slice(0, 8)"
                :key="ev.id"
                class="flex items-center justify-between gap-2 rounded-[var(--radius-item)] px-2.5 py-1.5 text-[12px] hover:bg-[var(--surface-hover)]"
              >
                <div class="flex min-w-0 flex-1 items-center gap-1.5">
                  <span
                    class="shrink-0 rounded border px-1.5 py-0 font-mono text-[10px] font-medium"
                    :style="getReflogEventBadgeStyle(ev.eventType)"
                  >
                    {{ ev.eventType }}
                  </span>
                  <span class="min-w-0 flex-1 truncate text-[var(--text-primary)]">{{ ev.summary }}</span>
                </div>
                <span class="shrink-0 tabular-nums text-[11px] text-[var(--text-muted)]">
                  {{ formatRelativeTime(ev.occurredAt) }}
                </span>
              </div>
            </div>
          </div>
        </div>

        <!-- Tab 2: Branches -->
        <div v-else-if="activeTab === 'branches'" class="space-y-2">
          <div class="flex items-center justify-between gap-2 pb-0.5">
            <span class="text-[11px] text-[var(--text-muted)]">本地分支管理与快捷合并</span>
            <button
              type="button"
              class="gp-pressable inline-flex items-center gap-1 rounded border border-[var(--accent-cobalt)]/40 bg-[var(--accent-cobalt-bg)]/35 px-2 py-0.5 text-[11px] font-medium text-[var(--accent-cobalt)] hover:opacity-90"
              @click="router.push({ path: '/branches', query: { repoId: summary.id } }); repoStore.closeRepoDetail()"
            >
              <GitBranch class="h-3 w-3" /> 打开分支拓扑图
            </button>
          </div>

          <!-- IDEA Multi-Ref Synced Branch Overview (e.g. origin & develop_sq | origin & master_sq) -->
          <div
            v-if="combinedBranchRefs.length > 0"
            class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-2.5 py-2"
          >
            <div class="mb-1 flex items-center justify-between gap-2 text-[10.5px] text-[var(--text-muted)]">
              <span>已关联本地与远端分支指针</span>
              <span class="font-mono tabular-nums">{{ localBranches.length }} 本地</span>
            </div>
            <IdeaRefPillGroup :refs="combinedBranchRefs" compact wrap />
          </div>

          <div class="flex items-center gap-1.5 pb-1">
            <input
              v-model="newBranchName"
              type="text"
              placeholder="新建分支名并切换..."
              class="h-7 flex-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[11.5px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
              @keydown.enter="submitNewBranch"
            />
            <button
              type="button"
              class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-2.5 text-[11px] font-medium text-white disabled:opacity-45"
              :disabled="writeBusy || !newBranchName.trim()"
              @click="submitNewBranch"
            >
              <Plus class="h-3 w-3" /> 新建分支
            </button>
          </div>

          <div
            v-for="b in localBranches"
            :key="b.id"
            class="space-y-1.5 rounded-[var(--radius-item)] border px-3 py-2"
            :class="
              b.isCurrent
                ? 'border-[var(--accent-cobalt)]/45 bg-[var(--accent-cobalt-bg)]/18'
                : 'border-[var(--border-subtle)]'
            "
          >
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0 flex-1">
                <div class="flex flex-wrap items-center gap-1.5">
                  <IdeaRefPillGroup :refs="buildBranchRefBadges(b)" compact />
                  <span
                    v-if="b.agentHint"
                    class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-pulse)]"
                  >
                    <Sparkles class="h-2.5 w-2.5" />
                    {{ b.agentHint }}
                  </span>
                </div>
                <div class="mt-1 flex min-w-0 items-center gap-1.5 text-[11px] text-[var(--text-muted)]">
                  <span class="shrink-0 tabular-nums">{{ formatRelativeTime(b.lastCommitAt) }} ·</span>
                  <CommitMessageText
                    v-if="b.lastCommitSubject"
                    :subject="b.lastCommitSubject"
                    class="min-w-0 flex-1 text-[var(--text-secondary)]"
                  />
                  <span v-else>暂无提交</span>
                </div>
                <div
                  v-if="b.behind > 0 && getUpstreamRemoteBranch(b)"
                  class="mt-1 flex min-w-0 items-center gap-1.5 rounded bg-[var(--accent-amber-bg)]/35 px-1.5 py-0.5 text-[10.5px] text-[var(--accent-amber)]"
                >
                  <span class="shrink-0 font-mono">远端最新 ({{ getUpstreamRemoteBranch(b)!.name }})：</span>
                  <span class="shrink-0 tabular-nums">{{ formatRelativeTime(getUpstreamRemoteBranch(b)!.lastCommitAt) }} ·</span>
                  <CommitMessageText
                    v-if="getUpstreamRemoteBranch(b)!.lastCommitSubject"
                    :subject="getUpstreamRemoteBranch(b)!.lastCommitSubject!"
                    class="min-w-0 flex-1"
                  />
                </div>
              </div>

              <div class="shrink-0 whitespace-nowrap tabular-nums text-[11px]">
                <span v-if="b.isCurrent" class="mr-1.5 font-medium text-[var(--accent-pulse)]">当前分支</span>
                <span v-if="b.ahead > 0" class="inline-flex items-center text-[var(--accent-cobalt)]">
                  <ArrowUp class="h-3 w-3" />{{ b.ahead }}
                </span>
                <span v-if="b.behind > 0" class="ml-1 inline-flex items-center text-[var(--accent-amber)]">
                  <ArrowDown class="h-3 w-3" />{{ b.behind }}
                </span>
                <span v-if="!b.upstream" class="text-[var(--text-muted)]">未设置上游</span>
                <span v-else-if="b.ahead === 0 && b.behind === 0" class="text-[var(--text-muted)]">
                  已同步
                </span>
              </div>
            </div>

            <div v-if="!b.isCurrent" class="flex flex-wrap items-center gap-1 pt-0.5">
              <button
                type="button"
                class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-0.5 text-[10.5px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
                :disabled="writeBusy"
                @click="handleSwitchBranch(b.name)"
              >
                切换至此分支
              </button>
              <button
                type="button"
                class="gp-pressable inline-flex items-center gap-0.5 rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
                :disabled="writeBusy"
                title="将该分支合并到当前所在分支（执行前自动建快照）"
                @click="handleMergeBranch(b.name)"
              >
                <GitMerge class="h-2.5 w-2.5" /> 合并到当前
              </button>
              <button
                type="button"
                class="gp-pressable rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
                :disabled="writeBusy"
                title="将当前分支的提交重新应用到此分支之上（执行前自动建快照）"
                @click="handleRebaseBranch(b.name)"
              >
                变基到此分支
              </button>
              <button
                type="button"
                class="gp-pressable inline-flex items-center gap-0.5 rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[10.5px] text-[var(--accent-crimson)] hover:bg-[var(--accent-crimson-bg)]/40"
                :disabled="writeBusy"
                title="删除前锁定最后提交快照，可随时恢复被删分支"
                @click="handleDeleteBranch(b.name, false)"
              >
                <Trash2 class="h-2.5 w-2.5" /> 删除分支
              </button>
            </div>
          </div>

          <div v-if="remoteBranches.length > 0" class="space-y-1.5 pt-2">
            <div class="flex items-center justify-between text-[11px] text-[var(--text-muted)]">
              <span>远程跟踪分支（含他人推送分支）</span>
              <span class="font-mono tabular-nums">{{ remoteBranches.length }} 远端</span>
            </div>
            <div
              v-for="rb in remoteBranches"
              :key="rb.id"
              class="rounded-[var(--radius-item)] border border-[var(--border-subtle)]/80 bg-[var(--surface-subtle)]/25 px-3 py-2"
            >
              <div class="flex items-center justify-between gap-2">
                <IdeaRefPillGroup :refs="buildBranchRefBadges(rb)" compact />
                <span class="shrink-0 tabular-nums text-[10.5px] text-[var(--text-muted)]">
                  {{ formatRelativeTime(rb.lastCommitAt) }}
                </span>
              </div>
              <div class="mt-1 flex min-w-0 text-[11px] text-[var(--text-secondary)]">
                <CommitMessageText
                  v-if="rb.lastCommitSubject"
                  :subject="rb.lastCommitSubject"
                  class="min-w-0 flex-1"
                />
                <span v-else class="text-[var(--text-muted)]">暂无提交</span>
              </div>
            </div>
          </div>
        </div>

        <!-- Tab 3: Commits (Inline IDEA SVG DAG + Expandable Branch & Diff Detail) -->
        <RepoCommitGraphTab
          v-else-if="activeTab === 'commits'"
          :repository-id="summary.id"
          :branches="detail.branches"
          :write-busy="writeBusy"
          :refresh-key="summary.status.updatedAt"
          compact
          @revert="handleRevertCommit"
          @cherry-pick="handleCherryPick"
          @reset="handleResetToCommit"
          @navigate-topology="repoStore.closeRepoDetail()"
        />

        <!-- Tab 4: Workspace -->
        <RepoWorkspaceActions
          v-else-if="activeTab === 'workspace'"
          :repo="summary"
          @updated="repoStore.refreshSelectedRepo()"
        />

        <!-- Tab 5: Worktrees -->
        <div v-else-if="activeTab === 'worktrees'" class="space-y-2">
          <div
            v-for="wt in detail.worktrees"
            :key="wt.id"
            class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] p-3"
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-1.5">
                <Layers class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" />
                <span class="font-mono text-[12px] font-medium text-[var(--text-primary)]">
                  {{ wt.branch || (wt.isDetached ? "Detached HEAD" : "Bare") }}
                </span>
                <span
                  v-if="wt.isMain"
                  class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[10px] text-[var(--text-secondary)]"
                >
                  主工作区
                </span>
                <span
                  v-if="wt.agentHint"
                  class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-pulse)]"
                >
                  {{ wt.agentHint }}
                </span>
              </div>
              <QuickOpenMenu :repo-path="wt.worktreePath" compact />
            </div>
            <div class="gp-path-text mt-1 truncate font-mono text-[11px] selectable">
              {{ wt.worktreePath }}
            </div>
          </div>
        </div>
      </div>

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
    </aside>
  </Transition>
</template>
