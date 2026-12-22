<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import {
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  Camera,
  Check,
  Clock,
  Copy,
  Download,
  GitBranch,
  GitMerge,
  Layers,
  Lock,
  Pin,
  Plus,
  RefreshCw,
  Sparkles,
  Star,
  Trash2,
  Upload,
} from "lucide-vue-next";
import { formatErrorMessage } from "@/api/client";
import { repositoriesApi } from "@/api/repositories";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import StatusBadge from "@/components/common/StatusBadge.vue";
import QuickOpenMenu from "@/components/common/QuickOpenMenu.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import IdeaRefPillGroup from "@/components/graph/IdeaRefPillGroup.vue";
import RepoCommitGraphTab from "@/components/repo/RepoCommitGraphTab.vue";
import RepoWorkspaceActions from "@/components/repo/RepoWorkspaceActions.vue";
import DangerousActionModal from "@/components/safety/DangerousActionModal.vue";
import { getReflogEventBadgeStyle } from "@/composables/useColorScheme";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useRepoWriteActions } from "@/composables/useRepoWriteActions";
import { pushToast } from "@/composables/useToast";
import { useRepositoriesStore } from "@/stores/repositories";
import {
  buildBranchRefBadges,
  buildCombinedLocalBranchBadges,
} from "@/utils/branchRefs";
import { copyTextToClipboard } from "@/utils/clipboard";
import type { RepoDetail } from "@/types/ipc";

const route = useRoute();
const router = useRouter();
const repoStore = useRepositoriesStore();

const detail = ref<RepoDetail | null>(null);
const loading = ref(false);
const errorMsg = ref<string | null>(null);
const addingTag = ref(false);
const newTagName = ref("");
const newBranchName = ref("");
const activeSection = ref<"branches" | "commits" | "workspace" | "worktrees" | "events">("branches");

const repoId = computed(() => String(route.params.id || ""));
const summary = computed(() => detail.value?.summary ?? null);
const copiedName = ref(false);
let copiedTimer: ReturnType<typeof setTimeout> | null = null;

function clearCopiedTimer() {
  if (copiedTimer !== null) {
    clearTimeout(copiedTimer);
    copiedTimer = null;
  }
}

async function handleCopyRepoName(targetName?: string | null) {
  const name = targetName ?? (summary.value?.customName || summary.value?.name);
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
} = useRepoWriteActions(() => summary.value, loadDetail);

async function submitNewBranch() {
  if (!newBranchName.value.trim()) return;
  await handleCreateBranch(newBranchName.value, true);
  newBranchName.value = "";
}
const localBranches = computed(() => detail.value?.branches.filter((b) => !b.isRemote) ?? []);
const remoteBranches = computed(() => detail.value?.branches.filter((b) => b.isRemote) ?? []);
const combinedBranchRefs = computed(() =>
  buildCombinedLocalBranchBadges(detail.value?.branches ?? [], 8)
);
const dirtyFiles = computed(() => summary.value?.status.workspaceItems ?? []);

async function loadDetail() {
  if (!repoId.value) return;
  loading.value = true;
  errorMsg.value = null;
  try {
    detail.value = await repositoriesApi.getRepositoryDetail(repoId.value);
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    loading.value = false;
  }
}

async function handleRefresh() {
  if (!repoId.value) return;
  loading.value = true;
  try {
    detail.value = await repoStore.refreshSingleRepo(repoId.value);
  } finally {
    loading.value = false;
  }
}

async function handleFetch() {
  if (!repoId.value) return;
  await repoStore.fetchSingleRepo(repoId.value);
  await loadDetail();
}

async function handleOneClickSync() {
  if (!summary.value) return;
  await repoStore.syncSingleRepo(summary.value.id);
  await loadDetail();
}

async function handleGroupChange(e: Event) {
  if (!summary.value) return;
  const val = (e.target as HTMLSelectElement).value;
  await repoStore.assignGroup(summary.value.id, val || null);
  await loadDetail();
}

async function submitTag() {
  if (!summary.value || !newTagName.value.trim()) return;
  await repoStore.addTagToRepo(summary.value.id, newTagName.value.trim());
  newTagName.value = "";
  addingTag.value = false;
  await loadDetail();
}

async function removeTag(tagId: string) {
  if (!summary.value) return;
  await repoStore.removeTagFromRepo(summary.value.id, tagId);
  await loadDetail();
}

watch(repoId, () => {
  copiedName.value = false;
  clearCopiedTimer();
  loadDetail();
});
onMounted(loadDetail);
onUnmounted(clearCopiedTimer);
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full">
    <div class="mx-auto max-w-[1200px] space-y-[var(--gp-section-gap)] p-[var(--gp-page-p)]">
      <!-- Top Back Bar -->
      <div class="flex flex-wrap items-center justify-between gap-3">
        <button
          type="button"
          class="gp-pressable inline-flex items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 py-1 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          @click="router.push('/repositories')"
        >
          <ArrowLeft class="h-3.5 w-3.5" />
          返回所有仓库
        </button>

        <div v-if="summary" class="flex flex-wrap items-center gap-2">
          <QuickOpenMenu :repo-path="summary.rootPath" />
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            :disabled="writeBusy"
            @click="handleQuickSnapshot"
          >
            <Camera class="h-3.5 w-3.5 text-[var(--accent-pulse)]" />
            创建快照
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--accent-pulse)]/40 bg-[var(--accent-pulse-bg)]/55 px-2.5 text-[12px] font-medium text-[var(--accent-pulse)] hover:bg-[var(--accent-pulse-bg)] disabled:opacity-50"
            :disabled="repoStore.isRepoSyncing(summary.id) || writeBusy"
            title="拉取远端最新提交并安全同步到本地当前分支"
            @click="handleOneClickSync"
          >
            <RefreshCw
              v-if="repoStore.isRepoSyncing(summary.id)"
              class="h-3.5 w-3.5 animate-spin"
            />
            <Download v-else class="h-3.5 w-3.5" />
            {{ repoStore.isRepoSyncing(summary.id) ? "同步中..." : "一键同步" }}
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            :disabled="writeBusy"
            @click="handlePull(false)"
          >
            <Download class="h-3.5 w-3.5" />
            拉取更新
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            :disabled="writeBusy"
            @click="handlePush(false)"
          >
            <Upload class="h-3.5 w-3.5" />
            推送代码
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            :disabled="loading"
            @click="handleRefresh"
          >
            <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': loading }" />
            刷新状态
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            :disabled="repoStore.fetchingRemote"
            @click="handleFetch"
          >
            <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': repoStore.fetchingRemote }" />
            {{ repoStore.fetchingRemote ? "同步中..." : "同步远端状态" }}
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--accent-crimson)]/35 bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--accent-crimson)] hover:bg-[var(--accent-crimson-bg)]/40"
            :disabled="writeBusy"
            title="删除仓库记录、.git 或本地文件夹（双重确认）"
            @click="repoStore.openDeleteModal(summary)"
          >
            <Trash2 class="h-3.5 w-3.5" />
            删除仓库
          </button>
        </div>
      </div>

      <EmptyState
        v-if="errorMsg"
        title="无法加载仓库详情"
        :description="errorMsg"
        action-label="返回列表"
        @action="router.push('/repositories')"
      />

      <template v-else-if="detail && summary">
        <!-- Header Card -->
        <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
          <div class="flex flex-wrap items-start justify-between gap-3">
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <h1 class="-ml-1.5 min-w-0 max-w-full">
                  <button
                    type="button"
                    class="group gp-pressable inline-flex max-w-full min-w-0 items-center gap-1.5 rounded-[var(--radius-item)] px-1.5 py-0.5 text-left text-[18px] font-semibold tracking-[-0.02em] text-[var(--text-primary)] transition-colors hover:bg-[var(--surface-hover)]"
                    :title="`点击复制项目名：${summary.customName || summary.name}`"
                    @click="handleCopyRepoName()"
                  >
                    <span class="min-w-0 truncate">
                      {{ summary.customName || summary.name }}
                    </span>
                    <Check
                      v-if="copiedName"
                      class="h-4 w-4 shrink-0 text-[var(--accent-pulse)]"
                    />
                    <Copy
                      v-else
                      class="h-4 w-4 shrink-0 text-[var(--text-muted)] opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100"
                    />
                  </button>
                </h1>
                <button
                  v-if="summary.customName"
                  type="button"
                  class="gp-pressable rounded px-1 py-0.5 font-mono text-[12px] text-[var(--text-muted)] transition-colors hover:bg-[var(--surface-hover)] hover:text-[var(--text-secondary)]"
                  :title="`点击复制原目录名：${summary.name}`"
                  @click="handleCopyRepoName(summary.name)"
                >
                  ({{ summary.name }})
                </button>
                <StatusBadge :repo="summary" />
                <span
                  v-if="summary.remotePlatform"
                  class="rounded bg-[var(--surface-subtle)] px-2 py-0.5 text-[11px] uppercase text-[var(--text-secondary)]"
                >
                  {{ summary.remotePlatform }}
                </span>
              </div>
              <div class="gp-path-text mt-1 font-mono text-[12px] selectable">
                {{ summary.rootPath }}
              </div>
              <div v-if="summary.remoteUrlSanitized" class="gp-path-text mt-0.5 font-mono text-[11px] opacity-85 selectable">
                {{ summary.remoteUrlSanitized }}
              </div>
            </div>

            <div class="flex flex-wrap items-center gap-2">
              <select :value="summary.groupId || ''" class="gp-select" @change="handleGroupChange">
                <option value="">未分组</option>
                <option v-for="g in repoStore.groups" :key="g.id" :value="g.id">{{ g.name }}</option>
              </select>
              <span
                v-if="summary.groupLocked"
                class="inline-flex items-center gap-1 text-[11px] text-[var(--text-muted)]"
                title="手动分组已锁定"
              >
                <Lock class="h-3 w-3" /> 已锁定
              </span>
              <button
                type="button"
                class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[12px]"
                :class="summary.isFavorite ? 'text-[var(--accent-amber)]' : 'text-[var(--text-secondary)]'"
                @click="repoStore.toggleFavorite(summary)"
              >
                <Star class="h-3.5 w-3.5" :class="{ 'fill-current': summary.isFavorite }" /> 收藏
              </button>
              <button
                type="button"
                class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[12px]"
                :class="summary.isPinned ? 'text-[var(--accent-pulse)]' : 'text-[var(--text-secondary)]'"
                @click="repoStore.togglePinned(summary)"
              >
                <Pin class="h-3.5 w-3.5" /> 置顶
              </button>
            </div>
          </div>

          <!-- Tags & Time Strip -->
          <div class="mt-3 flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-subtle)]/70 pt-3">
            <div class="flex flex-wrap items-center gap-1.5">
              <span
                v-for="t in summary.tags"
                :key="t.id"
                class="inline-flex items-center gap-1 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]"
              >
                {{ t.name }}
                <button
                  type="button"
                  class="text-[var(--text-muted)] hover:text-[var(--accent-crimson)]"
                  @click="removeTag(t.id)"
                >
                  ×
                </button>
              </span>
              <div v-if="addingTag" class="inline-flex items-center gap-1">
                <input
                  v-model="newTagName"
                  type="text"
                  placeholder="标签名..."
                  class="h-6 w-24 rounded border border-[var(--border-strong)] bg-[var(--surface-subtle)] px-2 text-[11px] text-[var(--text-primary)] focus:outline-none"
                  @keydown.enter="submitTag"
                  @keydown.esc="addingTag = false"
                />
                <button type="button" class="rounded bg-[var(--accent-cobalt)] px-2 py-0.5 text-[11px] text-white" @click="submitTag">
                  添加
                </button>
              </div>
              <button
                v-else
                type="button"
                class="inline-flex items-center gap-0.5 rounded-[var(--radius-pill)] border border-dashed border-[var(--border-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)]"
                @click="addingTag = true"
              >
                <Plus class="h-3 w-3" /> 添加标签
              </button>
            </div>

            <div class="flex flex-wrap items-center gap-4 text-[11.5px] tabular-nums text-[var(--text-muted)]">
              <span>提交：{{ formatRelativeTime(summary.lastCommitAt) }}</span>
              <span>活动：{{ formatRelativeTime(summary.lastActivityAt) }}</span>
              <span>工作区修改：{{ formatRelativeTime(summary.lastModifiedAt) }}</span>
              <span class="inline-flex items-center gap-1">
                <Clock class="h-3 w-3" /> Fetch：{{ formatRelativeTime(summary.status.lastFetchAt) }}
              </span>
            </div>
          </div>
        </section>

        <!-- Wide Detail Tabs -->
        <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]">
          <div class="flex flex-wrap items-center gap-2 border-b border-[var(--border-subtle)] px-4 pt-2.5 text-[12.5px]">
            <button
              v-for="tab in [
                { id: 'branches', label: `本地/远程分支 (${localBranches.length}/${remoteBranches.length})` },
                { id: 'commits', label: `提交记录 (${detail.recentCommits.length})` },
                { id: 'workspace', label: `工作区变动 (${dirtyFiles.length})` },
                { id: 'worktrees', label: `Worktree (${detail.worktrees.length})` },
                { id: 'events', label: `本地 Reflog 活动 (${detail.recentEvents.length})` },
              ] as const"
              :key="tab.id"
              type="button"
              class="relative px-3 pb-2.5 pt-1 font-medium transition-colors"
              :class="activeSection === tab.id ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)] hover:text-[var(--text-secondary)]'"
              @click="activeSection = tab.id"
            >
              {{ tab.label }}
              <span
                v-if="activeSection === tab.id"
                class="absolute inset-x-3 bottom-0 h-[2px] rounded-full bg-[var(--accent-cobalt)]"
              />
            </button>
          </div>

          <div class="p-4">
            <div v-if="activeSection === 'branches'" class="space-y-3">
              <div
                v-if="combinedBranchRefs.length > 0"
                class="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-3 py-2"
              >
                <div class="flex min-w-0 flex-wrap items-center gap-2">
                  <span class="text-[11px] text-[var(--text-muted)]">已同步分支脉络：</span>
                  <IdeaRefPillGroup :refs="combinedBranchRefs" wrap />
                </div>
                <button
                  type="button"
                  class="gp-pressable inline-flex items-center gap-1 rounded border border-[var(--accent-cobalt)]/40 bg-[var(--accent-cobalt-bg)]/35 px-2.5 py-1 text-[11.5px] font-medium text-[var(--accent-cobalt)] hover:opacity-90"
                  @click="router.push({ path: '/branches', query: { repoId: summary.id } })"
                >
                  <GitBranch class="h-3.5 w-3.5" /> 打开分支拓扑图
                </button>
              </div>
              <div class="flex items-center gap-2">
                <input
                  v-model="newBranchName"
                  type="text"
                  placeholder="新建本地分支并立即切换..."
                  class="h-8 flex-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 font-mono text-[12px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
                  @keydown.enter="submitNewBranch"
                />
                <button
                  type="button"
                  class="gp-pressable inline-flex h-8 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3 text-[12px] font-medium text-white disabled:opacity-45"
                  :disabled="writeBusy || !newBranchName.trim()"
                  @click="submitNewBranch"
                >
                  <Plus class="h-3.5 w-3.5" /> 新建分支
                </button>
              </div>
              <div class="grid grid-cols-1 gap-2 @min-[720px]:grid-cols-2">
              <div
                v-for="b in detail.branches"
                :key="b.id"
                class="space-y-2 rounded-[var(--radius-item)] border p-3"
                :class="b.isCurrent ? 'border-[var(--accent-cobalt)]/45 bg-[var(--accent-cobalt-bg)]/25' : 'border-[var(--border-subtle)]'"
              >
                <div class="flex items-center justify-between gap-2">
                  <div class="flex min-w-0 flex-wrap items-center gap-1.5">
                    <IdeaRefPillGroup :refs="buildBranchRefBadges(b)" compact />
                    <span v-if="b.isCurrent" class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-pulse)]">当前</span>
                    <span v-if="b.isRemote" class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[10px] text-[var(--text-muted)]">远程</span>
                    <span v-if="b.agentHint" class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-pulse)]">
                      <Sparkles class="h-2.5 w-2.5" /> {{ b.agentHint }}
                    </span>
                  </div>
                  <div class="flex items-center gap-2 font-mono tabular-nums text-[11px]">
                    <span v-if="b.ahead > 0" class="inline-flex items-center text-[var(--accent-cobalt)]"><ArrowUp class="h-3 w-3" />{{ b.ahead }}</span>
                    <span v-if="b.behind > 0" class="inline-flex items-center text-[var(--accent-amber)]"><ArrowDown class="h-3 w-3" />{{ b.behind }}</span>
                    <span class="text-[var(--text-muted)]">{{ formatRelativeTime(b.lastCommitAt) }}</span>
                  </div>
                </div>
                <div class="flex min-w-0 text-[11.5px] text-[var(--text-secondary)]">
                  <CommitMessageText
                    v-if="b.lastCommitSubject"
                    :subject="b.lastCommitSubject"
                    class="min-w-0 flex-1"
                  />
                  <span v-else class="text-[var(--text-muted)]">暂无提交说明</span>
                </div>
                <div v-if="!b.isRemote && !b.isCurrent" class="flex flex-wrap items-center gap-1.5 pt-0.5">
                  <button
                    type="button"
                    class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
                    :disabled="writeBusy"
                    @click="handleSwitchBranch(b.name)"
                  >
                    切换至此分支
                  </button>
                  <button
                    type="button"
                    class="gp-pressable inline-flex items-center gap-0.5 rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
                    :disabled="writeBusy"
                    @click="handleMergeBranch(b.name)"
                  >
                    <GitMerge class="h-3 w-3" /> 合并到当前
                  </button>
                  <button
                    type="button"
                    class="gp-pressable rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
                    :disabled="writeBusy"
                    @click="handleRebaseBranch(b.name)"
                  >
                    变基到此分支
                  </button>
                  <button
                    type="button"
                    class="gp-pressable inline-flex items-center gap-0.5 rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[11px] text-[var(--accent-crimson)] hover:bg-[var(--accent-crimson-bg)]/40"
                    :disabled="writeBusy"
                    @click="handleDeleteBranch(b.name, false)"
                  >
                    <Trash2 class="h-3 w-3" /> 删除分支
                  </button>
                </div>
              </div>
              </div>
            </div>

            <RepoCommitGraphTab
              v-else-if="activeSection === 'commits'"
              :repository-id="summary.id"
              :branches="detail.branches"
              :write-busy="writeBusy"
              :refresh-key="summary.status.updatedAt"
              @revert="handleRevertCommit"
              @cherry-pick="handleCherryPick"
              @reset="handleResetToCommit"
            />

            <RepoWorkspaceActions
              v-else-if="activeSection === 'workspace'"
              :repo="summary"
              @updated="loadDetail"
            />

            <div v-else-if="activeSection === 'worktrees'" class="space-y-2">
              <div
                v-for="wt in detail.worktrees"
                :key="wt.id"
                class="flex items-center justify-between rounded-[var(--radius-item)] border border-[var(--border-subtle)] p-3"
              >
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2 font-mono text-[12.5px]">
                    <Layers class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" />
                    <span class="font-medium text-[var(--text-primary)]">{{ wt.branch || (wt.isDetached ? "Detached HEAD" : "Bare") }}</span>
                    <span v-if="wt.isMain" class="rounded bg-[var(--surface-subtle)] px-1.5 text-[10px] text-[var(--text-secondary)]">主工作区</span>
                  </div>
                  <div class="gp-path-text mt-0.5 truncate font-mono text-[11px] selectable">{{ wt.worktreePath }}</div>
                </div>
                <QuickOpenMenu :repo-path="wt.worktreePath" />
              </div>
            </div>

            <div v-else class="space-y-1.5">
              <div
                v-for="ev in detail.recentEvents"
                :key="ev.id"
                class="flex items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-1.5 text-[12px]"
              >
                <div class="flex min-w-0 flex-1 items-center gap-2">
                  <span
                    class="shrink-0 rounded border px-1.5 py-0 font-mono text-[10px] font-medium"
                    :style="getReflogEventBadgeStyle(ev.eventType)"
                  >
                    {{ ev.eventType }}
                  </span>
                  <span class="min-w-0 flex-1 truncate text-[var(--text-primary)]">{{ ev.summary }}</span>
                </div>
                <span class="shrink-0 tabular-nums text-[11px] text-[var(--text-muted)]">{{ formatRelativeTime(ev.occurredAt) }}</span>
              </div>
            </div>
          </div>
        </section>
      </template>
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
  </div>
</template>
