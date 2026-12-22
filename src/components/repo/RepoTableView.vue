<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useVirtualizer } from "@tanstack/vue-virtual";
import { ArrowDown, ArrowUp, Download, Pin, RefreshCw, Star } from "lucide-vue-next";
import StatusBadge from "@/components/common/StatusBadge.vue";
import QuickOpenMenu from "@/components/common/QuickOpenMenu.vue";
import IdeaRefPillGroup from "@/components/graph/IdeaRefPillGroup.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useDensity } from "@/composables/useDensity";
import { useRepositoriesStore } from "@/stores/repositories";
import type { RepoListQuery, RepoSummary } from "@/types/ipc";

const repoStore = useRepositoriesStore();
const { layoutDensity, densityMetrics } = useDensity();

export interface TableColumnsConfig {
  path: boolean;
  tags: boolean;
  branch: boolean;
  dirty: boolean;
  sync: boolean;
  fetch: boolean;
  time: boolean;
}

const props = defineProps<{
  repositories: RepoSummary[];
  selectedRepoId: string | null;
  sortBy?: RepoListQuery["sortBy"];
  columns: TableColumnsConfig;
}>();

const emit = defineEmits<{
  select: [repo: RepoSummary];
  toggleFavorite: [repo: RepoSummary];
  togglePinned: [repo: RepoSummary];
  sortChange: [sortBy: NonNullable<RepoListQuery["sortBy"]>];
  contextmenu: [event: MouseEvent, repo: RepoSummary];
}>();

const scrollContainerRef = ref<HTMLElement | null>(null);

const rowVirtualizer = useVirtualizer(
  computed(() => ({
    count: props.repositories.length,
    getScrollElement: () => scrollContainerRef.value,
    estimateSize: () => densityMetrics.value.tableRowH,
    overscan: 12,
  }))
);

watch(
  layoutDensity,
  () => {
    rowVirtualizer.value.measure();
  },
  { flush: "post" }
);

const virtualRows = computed(() => rowVirtualizer.value.getVirtualItems());
const totalSize = computed(() => rowVirtualizer.value.getTotalSize());

// 表头不在滚动容器内：测量行区域滚动条实际占位宽度，补偿到表头右内边距，保证各列严格对齐（Windows / 经典滚动条）
const scrollbarWidth = ref(0);
let scrollbarObserver: ResizeObserver | null = null;

function measureScrollbar() {
  const el = scrollContainerRef.value;
  scrollbarWidth.value = el ? Math.max(0, el.offsetWidth - el.clientWidth) : 0;
}

watch(
  [scrollContainerRef, totalSize],
  ([el]) => {
    if (el && !scrollbarObserver && typeof ResizeObserver !== "undefined") {
      scrollbarObserver = new ResizeObserver(measureScrollbar);
      scrollbarObserver.observe(el);
    }
    requestAnimationFrame(measureScrollbar);
  },
  { flush: "post" }
);

onBeforeUnmount(() => {
  scrollbarObserver?.disconnect();
  scrollbarObserver = null;
});

function dirtyCount(repo: RepoSummary): number {
  return (
    repo.status.stagedCount +
    repo.status.unstagedCount +
    repo.status.untrackedCount +
    repo.status.conflictedCount
  );
}

function displayTime(repo: RepoSummary): string {
  if (props.sortBy === "last_activity_at") {
    return formatRelativeTime(repo.lastActivityAt || repo.lastCommitAt);
  }
  if (props.sortBy === "last_modified_at") {
    return formatRelativeTime(repo.lastModifiedAt || repo.lastActivityAt);
  }
  return formatRelativeTime(repo.lastCommitAt || repo.lastActivityAt);
}

function platformLabel(platform: string | null): string | null {
  if (platform === "github") return "GitHub";
  if (platform === "gitlab") return "GitLab";
  if (platform === "gitee") return "Gitee";
  if (platform === "private") return "私有Git";
  return null;
}

function shortenPath(p: string): string {
  return p.replace(/^\/Users\/[^/]+/, "~");
}
</script>

<template>
  <div class="gp-table-root flex h-full min-h-0 flex-col">
    <!-- Sticky Header -->
    <div
      class="flex h-[var(--gp-table-header-h)] shrink-0 items-center gap-[var(--gp-table-col-gap)] border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 px-[var(--gp-table-px)] text-[11px] font-medium text-[var(--text-muted)]"
      :style="scrollbarWidth ? { paddingRight: `calc(var(--gp-table-px) + ${scrollbarWidth}px)` } : undefined"
    >
      <button
        type="button"
        class="gp-col-name flex items-center gap-1 text-left hover:text-[var(--text-primary)]"
        @click="emit('sortChange', 'name')"
      >
        <span>仓库名称</span>
        <span v-if="sortBy === 'name'" class="text-[var(--accent-cobalt)]">A-Z</span>
      </button>

      <div v-if="columns.branch" class="gp-col-branch items-center">分支状态</div>
      <div v-if="columns.dirty" class="gp-col-dirty items-center justify-end">工作区</div>
      <div v-if="columns.sync" class="gp-col-sync flex items-center justify-end">推送/状态</div>
      <div v-if="columns.fetch" class="gp-col-fetch items-center justify-end whitespace-nowrap">最近 Fetch</div>

      <button
        v-if="columns.time"
        type="button"
        class="gp-col-time flex items-center justify-end gap-1 whitespace-nowrap hover:text-[var(--text-primary)]"
        @click="emit('sortChange', 'last_commit_at')"
      >
        <span>{{ sortBy === 'last_modified_at' ? '修改' : sortBy === 'last_activity_at' ? '活动' : '最后提交' }}</span>
        <span v-if="sortBy !== 'name'" class="text-[var(--accent-cobalt)]">↓</span>
      </button>

      <div class="gp-col-actions flex items-center justify-end">操作</div>
    </div>

    <!-- Virtualized Rows -->
    <div ref="scrollContainerRef" class="gp-scroll min-h-0 flex-1">
      <div class="relative w-full" :style="{ height: `${totalSize}px` }">
        <div
          v-for="vRow in virtualRows"
          :key="repositories[vRow.index].id"
          class="absolute left-0 top-0 w-full"
          :style="{ transform: `translateY(${vRow.start}px)` }"
        >
          <div
            role="button"
            tabindex="0"
            class="group flex h-[var(--gp-table-row-h)] cursor-pointer items-center gap-[var(--gp-table-col-gap)] border-b border-[var(--border-subtle)]/60 px-[var(--gp-table-px)] transition-colors"
            :class="
              selectedRepoId === repositories[vRow.index].id
                ? 'bg-[var(--surface-active)]'
                : 'hover:bg-[var(--surface-hover)]'
            "
            @click="emit('select', repositories[vRow.index])"
            @contextmenu.prevent="emit('contextmenu', $event, repositories[vRow.index])"
            @keydown.enter="emit('select', repositories[vRow.index])"
          >
            <!-- Repo Name + Path + Tags -->
            <div class="gp-col-name overflow-hidden">
              <div class="flex items-center gap-1.5">
                <Pin
                  v-if="repositories[vRow.index].isPinned"
                  class="h-3 w-3 shrink-0 text-[var(--accent-pulse)]"
                />
                <Star
                  v-if="repositories[vRow.index].isFavorite"
                  class="h-3 w-3 shrink-0 fill-[var(--accent-amber)] text-[var(--accent-amber)]"
                />
                <span class="truncate text-[12.5px] font-semibold text-[var(--text-primary)]">
                  {{ repositories[vRow.index].customName || repositories[vRow.index].name }}
                </span>
                <span
                  v-if="repositories[vRow.index].customName"
                  class="hidden shrink-0 truncate font-mono text-[10px] text-[var(--text-muted)] @min-[1000px]:inline"
                >
                  ({{ repositories[vRow.index].name }})
                </span>
                <span
                  v-if="platformLabel(repositories[vRow.index].remotePlatform)"
                  class="hidden shrink-0 rounded bg-[var(--surface-subtle)] px-1 py-0 text-[9.5px] text-[var(--text-muted)] @min-[1000px]:inline"
                >
                  {{ platformLabel(repositories[vRow.index].remotePlatform) }}
                </span>
                <span
                  v-if="repositories[vRow.index].groupName"
                  class="hidden shrink-0 rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[10px] text-[var(--text-secondary)] @min-[560px]:inline"
                >
                  {{ repositories[vRow.index].groupName }}
                </span>
                <template v-if="columns.tags">
                  <span
                    v-for="tag in repositories[vRow.index].tags.slice(0, 2)"
                    :key="tag.id"
                    class="hidden shrink-0 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-1.5 py-0 text-[10px] text-[var(--text-secondary)] @min-[820px]:inline"
                  >
                    {{ tag.name }}
                  </span>
                </template>
              </div>
              <div
                v-if="columns.path"
                class="gp-path-text mt-[var(--gp-table-row-sub-mt)] truncate font-mono text-[10.5px] opacity-90"
                :title="repositories[vRow.index].rootPath"
              >
                {{ shortenPath(repositories[vRow.index].rootPath) }}
              </div>
            </div>

            <!-- Dual Branch Capsules -->
            <div v-if="columns.branch" class="gp-col-branch items-center gap-1 overflow-hidden">
              <IdeaRefPillGroup
                v-if="repositories[vRow.index].branchBadges && repositories[vRow.index].branchBadges.length > 0"
                :refs="repositories[vRow.index].branchBadges"
                compact
                fit
                :max-pills="2"
              />
              <span
                v-else
                class="box-border inline-flex h-[18px] min-w-0 items-center rounded-full border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 font-mono text-[10.5px] leading-none text-[var(--text-secondary)]"
              >
                <span class="max-w-[110px] truncate">
                  {{ repositories[vRow.index].status.currentBranch || "HEAD" }}
                </span>
              </span>
            </div>

            <!-- Workspace Dirty Count -->
            <div v-if="columns.dirty" class="gp-col-dirty items-center justify-end font-mono tabular-nums text-[11.5px]">
              <span
                v-if="dirtyCount(repositories[vRow.index]) > 0"
                class="rounded bg-[var(--accent-amber-bg)] px-1.5 py-0.5 text-[var(--accent-amber)]"
                :title="`已暂存 ${repositories[vRow.index].status.stagedCount} · 未暂存 ${repositories[vRow.index].status.unstagedCount} · 未跟踪 ${repositories[vRow.index].status.untrackedCount}`"
              >
                {{ dirtyCount(repositories[vRow.index]) }}
              </span>
              <span v-else class="text-[var(--text-muted)]">—</span>
            </div>

            <!-- Push/Sync Status -->
            <div v-if="columns.sync" class="gp-col-sync flex items-center justify-end gap-1">
              <span
                v-if="repositories[vRow.index].status.aheadCount > 0"
                class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-cobalt-bg)] px-1.5 py-0.5 font-mono tabular-nums text-[11px] text-[var(--accent-cobalt)]"
                :title="`领先上游 ${repositories[vRow.index].status.aheadCount} 次提交`"
              >
                <ArrowUp class="h-3 w-3" />{{ repositories[vRow.index].status.aheadCount }}
              </span>
              <span
                v-if="repositories[vRow.index].status.behindCount > 0"
                class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-amber-bg)] px-1.5 py-0.5 font-mono tabular-nums text-[11px] text-[var(--accent-amber)]"
                :title="`落后上游 ${repositories[vRow.index].status.behindCount} 次提交`"
              >
                <ArrowDown class="h-3 w-3" />{{ repositories[vRow.index].status.behindCount }}
              </span>
              <StatusBadge
                v-if="repositories[vRow.index].status.aheadCount === 0 && repositories[vRow.index].status.behindCount === 0"
                :repo="repositories[vRow.index]"
                compact
              />
            </div>

            <!-- Last Fetch -->
            <div v-if="columns.fetch" class="gp-col-fetch items-center justify-end whitespace-nowrap tabular-nums text-[11px] text-[var(--text-muted)]">
              {{ repositories[vRow.index].status.lastFetchAt ? formatRelativeTime(repositories[vRow.index].status.lastFetchAt) : "—" }}
            </div>

            <!-- Time -->
            <div v-if="columns.time" class="gp-col-time flex items-center justify-end whitespace-nowrap tabular-nums text-[11px] text-[var(--text-muted)]">
              {{ displayTime(repositories[vRow.index]) }}
            </div>

            <!-- Actions -->
            <div class="gp-col-actions flex items-center justify-end gap-1" @click.stop>
              <button
                type="button"
                class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-card)] hover:text-[var(--accent-pulse)] disabled:opacity-50"
                :disabled="repoStore.isRepoSyncing(repositories[vRow.index].id)"
                title="一键同步：拉取远端提交到本地"
                aria-label="一键同步"
                @click="repoStore.syncSingleRepo(repositories[vRow.index].id)"
              >
                <RefreshCw
                  v-if="repoStore.isRepoSyncing(repositories[vRow.index].id)"
                  class="h-3.5 w-3.5 animate-spin text-[var(--accent-pulse)]"
                />
                <Download v-else class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-card)] hover:text-[var(--accent-amber)]"
                :title="repositories[vRow.index].isFavorite ? '取消收藏' : '收藏仓库'"
                @click="emit('toggleFavorite', repositories[vRow.index])"
              >
                <Star
                  class="h-3.5 w-3.5"
                  :class="repositories[vRow.index].isFavorite ? 'fill-[var(--accent-amber)] text-[var(--accent-amber)]' : ''"
                />
              </button>
              <QuickOpenMenu :repo-path="repositories[vRow.index].rootPath" compact />
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
/*
 * 列宽与显隐基于表格自身容器宽度（而非窗口视口），
 * 侧边栏展开 / 右侧详情抽屉拖拽挤压时也能正确降级，不再出现右侧列被裁切。
 * 表头与行共用同一组列类，保证对齐。
 */
.gp-table-root {
  container-type: inline-size;
}

.gp-col-name {
  flex: 1.6 1 0%;
  min-width: 140px;
}

/* 分支列可伸缩：宽屏完整展示双胶囊，窄屏胶囊内部省略号截断 */
.gp-col-branch {
  display: none;
  flex: 1 1 0%;
  min-width: 180px;
  max-width: 420px;
}

.gp-col-dirty {
  display: none;
  flex-shrink: 0;
  width: 64px;
}

.gp-col-sync {
  flex-shrink: 0;
  width: 96px;
}

.gp-col-fetch {
  display: none;
  flex-shrink: 0;
  width: var(--gp-col-fetch-w);
  overflow: hidden;
}

.gp-col-time {
  flex-shrink: 0;
  width: var(--gp-col-time-w);
  overflow: hidden;
}

.gp-col-actions {
  flex-shrink: 0;
  width: 84px;
}

/* 渐进降级：优先保留 名称 / 推送状态 / 分支 / 时间 / 操作，其次工作区，最后 Fetch */
@container (min-width: 680px) {
  .gp-col-branch {
    display: flex;
  }
}

@container (min-width: 780px) {
  .gp-col-dirty {
    display: flex;
  }
}

@container (min-width: 1060px) {
  .gp-col-fetch {
    display: flex;
  }
}

@container (max-width: 519px) {
  .gp-col-time {
    display: none;
  }
}

/* 极窄（抽屉拉宽到极限）时隐藏操作列，右键菜单仍可完成同步/收藏/打开 */
@container (max-width: 399px) {
  .gp-col-actions {
    display: none;
  }
}
</style>
