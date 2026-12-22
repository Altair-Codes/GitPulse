<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useVirtualizer } from "@tanstack/vue-virtual";
import { Download, Pin, RefreshCw, Star } from "lucide-vue-next";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import StatusBadge from "@/components/common/StatusBadge.vue";
import QuickOpenMenu from "@/components/common/QuickOpenMenu.vue";
import IdeaRefPillGroup from "@/components/graph/IdeaRefPillGroup.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useDensity } from "@/composables/useDensity";
import { useRepositoriesStore } from "@/stores/repositories";
import type { RepoSummary } from "@/types/ipc";

const repoStore = useRepositoriesStore();
const { layoutDensity, densityMetrics } = useDensity();

const props = defineProps<{
  repositories: RepoSummary[];
  selectedRepoId: string | null;
}>();

const emit = defineEmits<{
  select: [repo: RepoSummary];
  toggleFavorite: [repo: RepoSummary];
  togglePinned: [repo: RepoSummary];
  contextmenu: [event: MouseEvent, repo: RepoSummary];
}>();

function shortenPath(p: string): string {
  return p.replace(/^\/Users\/[^/]+/, "~");
}

// —— 按行虚拟化的自适应卡片网格 ——
// 列数由滚动容器实际宽度决定（等价于 repeat(auto-fill, minmax(280px, 1fr))），
// 只渲染可视区域附近的行，仓库数量上百时保持滚动流畅。
const CARD_MIN_WIDTH = 280;

const scrollContainerRef = ref<HTMLElement | null>(null);
const columnCount = ref(1);
let resizeObserver: ResizeObserver | null = null;

function updateColumnCount() {
  const el = scrollContainerRef.value;
  if (!el) return;
  const gap = densityMetrics.value.cardGap;
  const padX = densityMetrics.value.cardPaddingX;
  const innerWidth = Math.max(0, el.clientWidth - padX);
  columnCount.value = Math.max(1, Math.floor((innerWidth + gap) / (CARD_MIN_WIDTH + gap)));
}

watch(
  scrollContainerRef,
  (el) => {
    resizeObserver?.disconnect();
    resizeObserver = null;
    if (!el) return;
    updateColumnCount();
    if (typeof ResizeObserver !== "undefined") {
      resizeObserver = new ResizeObserver(updateColumnCount);
      resizeObserver.observe(el);
    }
  },
  { flush: "post" }
);

onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  resizeObserver = null;
});

const cardRows = computed<RepoSummary[][]>(() => {
  const cols = columnCount.value;
  const rows: RepoSummary[][] = [];
  for (let i = 0; i < props.repositories.length; i += cols) {
    rows.push(props.repositories.slice(i, i + cols));
  }
  return rows;
});

const rowVirtualizer = useVirtualizer(
  computed(() => ({
    count: cardRows.value.length,
    getScrollElement: () => scrollContainerRef.value,
    estimateSize: () => densityMetrics.value.cardEstimate,
    overscan: 4,
  }))
);

// 列数或密度变化后每行内容重排，清空旧的行高缓存重新测量
watch(columnCount, () => rowVirtualizer.value.measure());
watch(
  layoutDensity,
  () => {
    updateColumnCount();
    rowVirtualizer.value.measure();
  },
  { flush: "post" }
);

const virtualRows = computed(() => rowVirtualizer.value.getVirtualItems());
const totalSize = computed(() => rowVirtualizer.value.getTotalSize());
</script>

<template>
  <div ref="scrollContainerRef" class="gp-scroll h-full px-[var(--gp-card-grid-px)] pt-[var(--gp-card-grid-px)] pb-1">
    <div class="relative w-full" :style="{ height: `${totalSize}px` }">
      <div
        v-for="vRow in virtualRows"
        :key="vRow.index"
        :ref="(el) => rowVirtualizer.measureElement(el as Element | null)"
        :data-index="vRow.index"
        class="absolute left-0 top-0 grid w-full gap-[var(--gp-card-grid-gap)] pb-[var(--gp-card-grid-gap)]"
        :style="{
          transform: `translateY(${vRow.start}px)`,
          gridTemplateColumns: `repeat(${columnCount}, minmax(0, 1fr))`,
        }"
      >
        <div
          v-for="repo in cardRows[vRow.index]"
          :key="repo.id"
          role="button"
          tabindex="0"
          class="gp-pressable flex cursor-pointer flex-col justify-between rounded-[var(--radius-card)] border p-[var(--gp-card-p)] transition-colors"
          :class="
            selectedRepoId === repo.id
              ? 'border-[var(--accent-cobalt)]/60 bg-[var(--surface-active)]'
              : 'border-[var(--border-subtle)] bg-[var(--surface-card)] hover:border-[var(--border-strong)] hover:bg-[var(--surface-hover)]/40'
          "
          @click="emit('select', repo)"
          @contextmenu.prevent="emit('contextmenu', $event, repo)"
          @keydown.enter="emit('select', repo)"
        >
          <div>
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-1.5">
                  <Pin v-if="repo.isPinned" class="h-3 w-3 shrink-0 text-[var(--accent-pulse)]" />
                  <span class="truncate text-[13.5px] font-semibold text-[var(--text-primary)]">
                    {{ repo.customName || repo.name }}
                  </span>
                </div>
                <div class="gp-path-text mt-0.5 truncate font-mono text-[10.5px] opacity-90">
                  {{ repo.customName ? `${repo.name} · ` : "" }}{{ shortenPath(repo.rootPath) }}
                </div>
              </div>
              <StatusBadge :repo="repo" compact />
            </div>

            <div class="mt-2 min-h-[32px] text-[12px] text-[var(--text-secondary)]">
              <CommitMessageText
                v-if="repo.status.latestCommitMessage"
                :subject="repo.status.latestCommitMessage"
                :truncate="false"
              />
              <span v-else class="text-[var(--text-muted)]">暂无最近提交记录</span>
            </div>

            <div v-if="repo.groupName || repo.tags.length > 0" class="mt-2 flex flex-wrap gap-1">
              <span
                v-if="repo.groupName"
                class="rounded bg-[var(--surface-subtle)] px-1.5 py-0.5 text-[10px] text-[var(--text-secondary)]"
              >
                {{ repo.groupName }}
              </span>
              <span
                v-for="t in repo.tags.slice(0, 3)"
                :key="t.id"
                class="rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 px-1.5 py-0.5 text-[10px] text-[var(--text-muted)]"
              >
                {{ t.name }}
              </span>
            </div>
          </div>

          <div class="mt-3 flex items-center justify-between gap-2 border-t border-[var(--border-subtle)]/70 pt-2 text-[11px] text-[var(--text-muted)]">
            <div class="flex min-w-0 flex-1 items-center overflow-hidden">
              <IdeaRefPillGroup
                v-if="repo.branchBadges && repo.branchBadges.length > 0"
                :refs="repo.branchBadges"
                compact
                fit
                :max-pills="2"
              />
              <span v-else class="truncate font-mono text-[var(--text-secondary)]">
                {{ repo.status.currentBranch || "HEAD" }}
              </span>
            </div>

            <div class="flex items-center gap-1.5" @click.stop>
              <span class="tabular-nums">{{ formatRelativeTime(repo.lastCommitAt || repo.lastActivityAt) }}</span>
              <button
                type="button"
                class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-subtle)] hover:text-[var(--accent-pulse)] disabled:opacity-50"
                :disabled="repoStore.isRepoSyncing(repo.id)"
                title="一键同步：拉取远端提交到本地"
                aria-label="一键同步"
                @click="repoStore.syncSingleRepo(repo.id)"
              >
                <RefreshCw
                  v-if="repoStore.isRepoSyncing(repo.id)"
                  class="h-3.5 w-3.5 animate-spin text-[var(--accent-pulse)]"
                />
                <Download v-else class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-subtle)] hover:text-[var(--accent-amber)]"
                :title="repo.isFavorite ? '取消收藏' : '收藏仓库'"
                :aria-label="repo.isFavorite ? '取消收藏' : '收藏仓库'"
                @click="emit('toggleFavorite', repo)"
              >
                <Star
                  class="h-3.5 w-3.5"
                  :class="repo.isFavorite ? 'fill-[var(--accent-amber)] text-[var(--accent-amber)]' : ''"
                />
              </button>
              <QuickOpenMenu :repo-path="repo.rootPath" compact />
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
