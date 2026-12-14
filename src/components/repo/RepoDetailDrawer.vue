<script setup lang="ts">
import { computed, onUnmounted, ref } from "vue";
import { useRouter } from "vue-router";
import {
  ArrowDown,
  ArrowUp,
  ArrowUpRight,
  Clock,
  FileCode2,
  GitBranch,
  GitCommitHorizontal,
  Layers,
  Lock,
  Maximize2,
  Minimize2,
  Pin,
  Plus,
  RefreshCw,
  Sparkles,
  Star,
  X,
} from "lucide-vue-next";
import StatusBadge from "@/components/common/StatusBadge.vue";
import QuickOpenMenu from "@/components/common/QuickOpenMenu.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useRepositoriesStore } from "@/stores/repositories";
import { useTimelineStore } from "@/stores/timeline";

const router = useRouter();
const repoStore = useRepositoriesStore();
const timelineStore = useTimelineStore();

const activeTab = ref<"overview" | "commits" | "branches" | "workspace" | "worktrees">(
  "overview"
);
const addingTag = ref(false);
const newTagName = ref("");
const resizing = ref(false);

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

onUnmounted(() => {
  resizing.value = false;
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

const detail = computed(() => repoStore.selectedDetail);
const summary = computed(() => detail.value?.summary ?? null);

const localBranches = computed(
  () => detail.value?.branches.filter((b) => !b.isRemote) ?? []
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
      class="relative flex h-full shrink-0 flex-col border-l border-[var(--border-subtle)] bg-[var(--surface-card)] shadow-[var(--shadow-drawer)]"
      :style="{
        width: repoStore.detailExpanded ? '680px' : `${repoStore.drawerWidth}px`,
        maxWidth: repoStore.detailExpanded ? '72vw' : '62vw',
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
      <div class="flex items-start justify-between gap-3 border-b border-[var(--border-subtle)] px-4 py-3.5">
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-2">
            <h2 class="truncate text-[15px] font-semibold tracking-[-0.015em] text-[var(--text-primary)]">
              {{ summary?.name || "加载中..." }}
            </h2>
            <StatusBadge v-if="summary" :repo="summary" />
          </div>
          <p class="mt-0.5 truncate font-mono text-[11px] text-[var(--text-muted)] selectable">
            {{ summary?.rootPath }}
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
        class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 px-4 py-2 text-[12px]"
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

          <span
            v-if="summary.groupLocked"
            class="inline-flex items-center gap-0.5 text-[10.5px] text-[var(--text-muted)]"
            title="手动分组已锁定，不会受自动分类规则覆盖"
          >
            <Lock class="h-3 w-3" />
          </span>
        </div>

        <button
          type="button"
          class="gp-pressable inline-flex items-center gap-1 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 py-1 text-[11px] font-medium text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)] disabled:opacity-50"
          :disabled="repoStore.fetchingRemote"
          title="显式执行非交互 git fetch 更新本地远程跟踪状态"
          @click="repoStore.manualFetchSelectedRepo()"
        >
          <RefreshCw class="h-3 w-3" :class="{ 'animate-spin': repoStore.fetchingRemote }" />
          {{ repoStore.fetchingRemote ? "检查中..." : "检查远端" }}
        </button>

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
      <div class="flex items-center gap-1 border-b border-[var(--border-subtle)] px-3 pt-2 text-[12px]">
        <button
          v-for="tab in [
            { id: 'overview', label: '概览' },
            { id: 'branches', label: `分支 (${localBranches.length})` },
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
      <div v-if="detail && summary" class="gp-scroll flex-1 p-4">
        <!-- Tab 1: Overview -->
        <div v-if="activeTab === 'overview'" class="space-y-4">
          <div class="grid grid-cols-2 gap-2.5 text-[12px]">
            <div class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 p-3">
              <div class="text-[11px] text-[var(--text-muted)]">当前分支</div>
              <div class="mt-1 flex items-center gap-1.5 font-mono font-medium text-[var(--text-primary)]">
                <GitBranch class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" />
                <span class="truncate">{{ summary.status.currentBranch || "HEAD" }}</span>
              </div>
              <div class="mt-1 text-[11px] text-[var(--text-secondary)]">
                上游：{{ summary.status.upstreamBranch || "未设置上游" }}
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
            <div class="mt-0.5 truncate font-mono text-[var(--text-secondary)] selectable">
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
                  <span class="shrink-0 rounded bg-[var(--surface-subtle)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]">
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
        <div v-else-if="activeTab === 'branches'" class="space-y-1.5">
          <div
            v-for="b in localBranches"
            :key="b.id"
            class="flex items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-2"
          >
            <div class="min-w-0">
              <div class="flex items-center gap-1.5">
                <GitBranch
                  class="h-3.5 w-3.5 shrink-0"
                  :class="b.isCurrent ? 'text-[var(--accent-pulse)]' : 'text-[var(--text-muted)]'"
                />
                <span class="truncate font-mono text-[12px] font-medium text-[var(--text-primary)]">
                  {{ b.name }}
                </span>
                <span
                  v-if="b.agentHint"
                  class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-pulse)]"
                >
                  <Sparkles class="h-2.5 w-2.5" />
                  {{ b.agentHint }}
                </span>
              </div>
              <div class="mt-0.5 truncate text-[11px] text-[var(--text-muted)]">
                {{ formatRelativeTime(b.lastCommitAt) }} · {{ b.lastCommitSubject || "暂无提交" }}
              </div>
            </div>

            <div class="shrink-0 tabular-nums text-[11px]">
              <span v-if="b.isCurrent" class="mr-1.5 text-[var(--accent-pulse)]">当前分支</span>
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
        </div>

        <!-- Tab 3: Commits -->
        <div v-else-if="activeTab === 'commits'" class="space-y-1.5">
          <button
            v-for="c in detail.recentCommits"
            :key="c.id"
            type="button"
            class="flex w-full items-start justify-between gap-2 rounded-[var(--radius-item)] border border-transparent px-3 py-2 text-left hover:border-[var(--border-subtle)] hover:bg-[var(--surface-hover)]"
            @click="timelineStore.selectCommit(c)"
          >
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-1.5 text-[12px] font-medium text-[var(--text-primary)]">
                <GitCommitHorizontal class="h-3.5 w-3.5 shrink-0 text-[var(--accent-cobalt)]" />
                <span class="truncate">{{ c.subject }}</span>
              </div>
              <div class="mt-1 flex items-center gap-2 font-mono text-[11px] text-[var(--text-muted)] tabular-nums">
                <span>{{ c.shortHash }}</span>
                <span v-if="c.branchHint">{{ c.branchHint }}</span>
                <span>{{ c.filesChanged }} 文件</span>
                <span class="text-[var(--accent-pulse)]">+{{ c.insertions }}</span>
                <span class="text-[var(--accent-crimson)]">−{{ c.deletions }}</span>
              </div>
            </div>
            <span class="shrink-0 tabular-nums text-[11px] text-[var(--text-muted)]">
              {{ formatRelativeTime(c.committedAt) }}
            </span>
          </button>
        </div>

        <!-- Tab 4: Workspace -->
        <div v-else-if="activeTab === 'workspace'" class="space-y-1.5">
          <div
            v-if="dirtyFiles.length === 0"
            class="rounded-[var(--radius-item)] border border-dashed border-[var(--border-subtle)] py-8 text-center text-[12px] text-[var(--text-muted)]"
          >
            工作区干净，暂无未提交改动
          </div>
          <div
            v-for="f in dirtyFiles"
            :key="`${f.state}-${f.path}`"
            class="flex items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-1.5 text-[12px]"
          >
            <div class="flex min-w-0 items-center gap-2">
              <FileCode2 class="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
              <span class="truncate font-mono text-[11px] text-[var(--text-primary)] selectable">
                {{ f.path }}
              </span>
            </div>
            <span
              class="shrink-0 rounded-[var(--radius-pill)] px-1.5 py-0.5 text-[10px] font-medium"
              :class="
                f.state === 'conflicted'
                  ? 'bg-[var(--accent-crimson-bg)] text-[var(--accent-crimson)]'
                  : f.state === 'staged'
                    ? 'bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]'
                    : 'bg-[var(--accent-amber-bg)] text-[var(--accent-amber)]'
              "
            >
              {{
                f.state === "conflicted"
                  ? "冲突"
                  : f.state === "staged"
                    ? "已暂存"
                    : f.state === "unstaged"
                      ? "未暂存"
                      : "未跟踪"
              }}
            </span>
          </div>
        </div>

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
            <div class="mt-1 truncate font-mono text-[11px] text-[var(--text-muted)] selectable">
              {{ wt.worktreePath }}
            </div>
          </div>
        </div>
      </div>
    </aside>
  </Transition>
</template>
