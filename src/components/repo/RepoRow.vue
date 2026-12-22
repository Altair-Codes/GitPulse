<script setup lang="ts">
import { computed } from "vue";
import {
  AlertTriangle,
  Download,
  Layers,
  Pin,
  RefreshCw,
  Star,
} from "lucide-vue-next";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import StatusBadge from "@/components/common/StatusBadge.vue";
import QuickOpenMenu from "@/components/common/QuickOpenMenu.vue";
import IdeaRefPillGroup from "@/components/graph/IdeaRefPillGroup.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useRepositoriesStore } from "@/stores/repositories";
import type { RepoSummary } from "@/types/ipc";

const repoStore = useRepositoriesStore();

const props = defineProps<{
  repo: RepoSummary;
  selected?: boolean;
  sortBy?: "last_commit_at" | "last_activity_at" | "last_modified_at" | "name";
}>();

const emit = defineEmits<{
  select: [repo: RepoSummary];
  toggleFavorite: [repo: RepoSummary];
  togglePinned: [repo: RepoSummary];
  contextmenu: [event: MouseEvent, repo: RepoSummary];
}>();

const displayTime = computed(() => {
  if (props.sortBy === "last_activity_at") {
    return formatRelativeTime(props.repo.lastActivityAt || props.repo.lastCommitAt);
  }
  if (props.sortBy === "last_modified_at") {
    return formatRelativeTime(
      props.repo.lastModifiedAt || props.repo.lastActivityAt || props.repo.lastCommitAt
    );
  }
  return formatRelativeTime(props.repo.lastCommitAt || props.repo.lastActivityAt);
});

const typeTag = computed(() => {
  switch (props.repo.repoType) {
    case "worktree":
      return "Worktree";
    case "submodule":
      return "Submodule";
    case "nested":
      return "嵌套仓库";
    case "bare":
      return "Bare";
    case "unborn":
      return "未提交";
    default:
      return null;
  }
});
</script>

<template>
  <div class="gp-repo-row-container">
    <div
      role="button"
      tabindex="0"
      class="gp-pressable group flex cursor-pointer flex-col gap-[var(--gp-list-row-gap)] rounded-[var(--radius-item)] border px-[var(--gp-list-row-px)] py-[var(--gp-list-row-py)] transition-colors"
      :class="
        selected
          ? 'border-[var(--accent-cobalt)]/50 bg-[var(--surface-active)]'
          : 'border-transparent hover:border-[var(--border-subtle)] hover:bg-[var(--surface-hover)]'
      "
      @click="emit('select', repo)"
      @contextmenu.prevent="emit('contextmenu', $event, repo)"
      @keydown.enter="emit('select', repo)"
    >
      <!-- Adaptive Top Grid: Wide (>=680px) puts Name + Dual Capsules + Status + Time + Actions on ONE line; Narrow (<680px) drops Dual Capsules & Actions cleanly onto Line 2 -->
      <div class="gp-repo-top">
        <!-- Area: Title -->
        <div class="gp-repo-title flex min-w-0 items-center gap-1.5">
          <Pin
            v-if="repo.isPinned"
            class="h-3 w-3 shrink-0 text-[var(--accent-pulse)]"
            aria-label="已置顶"
          />
          <Star
            v-if="repo.isFavorite"
            class="h-3 w-3 shrink-0 fill-[var(--accent-amber)] text-[var(--accent-amber)]"
            aria-label="已收藏"
          />
          <span
            class="min-w-0 truncate text-[13px] font-semibold tracking-[-0.01em] text-[var(--text-primary)]"
            :title="repo.customName ? `${repo.customName} (${repo.name})` : repo.name"
          >
            {{ repo.customName || repo.name }}
          </span>
          <span
            v-if="repo.customName"
            class="hidden shrink-0 font-mono text-[10.5px] text-[var(--text-muted)] xl:inline"
          >
            ({{ repo.name }})
          </span>
          <span
            v-if="typeTag"
            class="inline-flex shrink-0 items-center gap-1 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-1.5 py-0 text-[10px] font-medium text-[var(--text-secondary)]"
          >
            <Layers v-if="repo.repoType === 'worktree'" class="h-2.5 w-2.5" />
            {{ typeTag }}
          </span>
          <span
            v-if="repo.groupName"
            class="hidden shrink-0 rounded-[var(--radius-pill)] bg-[var(--surface-subtle)] px-1.5 py-0 text-[10px] text-[var(--text-muted)] sm:inline-block"
          >
            {{ repo.groupName }}
          </span>
          <AlertTriangle
            v-if="!repo.isAccessible"
            class="h-3.5 w-3.5 shrink-0 text-[var(--accent-crimson)]"
            :title="repo.accessError || '访问受限'"
          />
        </div>

        <!-- Area: Dual Branch Capsules -->
        <div class="gp-repo-branches flex min-w-0 items-center overflow-hidden">
          <IdeaRefPillGroup
            v-if="repo.branchBadges && repo.branchBadges.length > 0"
            :refs="repo.branchBadges"
            compact
            fit
            :max-pills="2"
          />
          <span
            v-else
            class="inline-flex shrink-0 items-center rounded-full border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]"
          >
            {{ repo.status.currentBranch || "HEAD" }}
          </span>
        </div>

        <!-- Area: Status Badge + Relative Time (ALWAYS visible, NEVER overlapped!) -->
        <div class="gp-repo-meta flex shrink-0 items-center justify-end gap-2">
          <StatusBadge :repo="repo" compact />
          <span class="min-w-[68px] whitespace-nowrap text-right tabular-nums text-[11px] text-[var(--text-muted)]">
            {{ displayTime }}
          </span>
        </div>

        <!-- Area: Inline Quick Actions (dedicated non-overlapping slot, fades in on hover) -->
        <div
          class="gp-repo-actions flex shrink-0 items-center justify-end gap-0.5 opacity-0 pointer-events-none transition-opacity group-hover:pointer-events-auto group-hover:opacity-100 focus-within:pointer-events-auto focus-within:opacity-100"
          @click.stop
        >
          <button
            type="button"
            class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-card)] hover:text-[var(--accent-pulse)] disabled:opacity-50"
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
            class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-card)] hover:text-[var(--accent-amber)]"
            :title="repo.isFavorite ? '取消收藏' : '收藏仓库'"
            :aria-label="repo.isFavorite ? '取消收藏' : '收藏仓库'"
            @click="emit('toggleFavorite', repo)"
          >
            <Star
              class="h-3.5 w-3.5"
              :class="repo.isFavorite ? 'fill-[var(--accent-amber)] text-[var(--accent-amber)]' : ''"
            />
          </button>
          <button
            type="button"
            class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-card)] hover:text-[var(--accent-pulse)]"
            :title="repo.isPinned ? '取消置顶' : '置顶仓库'"
            :aria-label="repo.isPinned ? '取消置顶' : '置顶仓库'"
            @click="emit('togglePinned', repo)"
          >
            <Pin
              class="h-3.5 w-3.5"
              :class="repo.isPinned ? 'text-[var(--accent-pulse)]' : ''"
            />
          </button>
          <QuickOpenMenu :repo-path="repo.rootPath" compact />
        </div>
      </div>

      <!-- Commit Log: ALWAYS on the bottom line -->
      <div class="flex min-w-0 items-center gap-2 text-[11.5px] text-[var(--text-secondary)]">
        <CommitMessageText
          v-if="repo.status.latestCommitMessage"
          :subject="repo.status.latestCommitMessage"
          class="min-w-0 flex-1"
        />
        <span v-else class="gp-path-text truncate font-mono text-[11px]">
          {{ repo.rootPath }}
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.gp-repo-row-container {
  container-type: inline-size;
  width: 100%;
}

/* Narrow container (< 680px): Line 1 = Title + Status/Time, Line 2 = Dual Branch Capsules + Inline Hover Actions */
.gp-repo-top {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  grid-template-areas:
    "title meta"
    "branches actions";
  align-items: center;
  gap: 5px 10px;
}

.gp-repo-title {
  grid-area: title;
}

.gp-repo-branches {
  grid-area: branches;
}

.gp-repo-meta {
  grid-area: meta;
}

.gp-repo-actions {
  grid-area: actions;
}

/* Wide container (>= 680px): Title + Dual Branch Capsules + Status/Time + Inline Hover Actions ALL on Line 1 */
@container (min-width: 680px) {
  .gp-repo-top {
    grid-template-columns: minmax(170px, 1fr) auto auto auto;
    grid-template-areas: "title branches meta actions";
    gap: 0 12px;
  }
}
</style>
