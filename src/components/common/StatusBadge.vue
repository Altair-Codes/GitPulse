<script setup lang="ts">
import { computed } from "vue";
import { AlertTriangle, ArrowDown, ArrowUp, Check, CircleDot, FolderX } from "lucide-vue-next";
import type { RepoSummary } from "@/types/ipc";

const props = defineProps<{
  repo: RepoSummary;
  compact?: boolean;
}>();

const dirtyTotal = computed(
  () =>
    props.repo.status.stagedCount +
    props.repo.status.unstagedCount +
    props.repo.status.untrackedCount
);

const hasAnomaly = computed(
  () =>
    props.repo.isMissing ||
    !props.repo.isAccessible ||
    props.repo.status.conflictedCount > 0 ||
    props.repo.status.isDetached ||
    props.repo.status.isMerging ||
    props.repo.status.isRebasing ||
    props.repo.status.isCherryPicking
);
</script>

<template>
  <div class="inline-flex items-center gap-1.5 tabular-nums text-[11px] font-medium">
    <span
      v-if="repo.isMissing"
      class="inline-flex items-center gap-1 rounded-[var(--radius-pill)] bg-[var(--accent-crimson-bg)] px-1.5 py-0.5 text-[var(--accent-crimson)]"
      title="目录已移动或外接盘已断开"
    >
      <FolderX class="h-3 w-3" />
      <span v-if="!compact">已失效</span>
    </span>

    <span
      v-else-if="hasAnomaly"
      class="inline-flex items-center gap-1 rounded-[var(--radius-pill)] bg-[var(--accent-crimson-bg)] px-1.5 py-0.5 text-[var(--accent-crimson)]"
      title="冲突 / Detached HEAD / 未完成操作"
    >
      <AlertTriangle class="h-3 w-3" />
      <span v-if="repo.status.conflictedCount > 0">冲突 {{ repo.status.conflictedCount }}</span>
      <span v-else-if="repo.status.isMerging">合并中</span>
      <span v-else-if="repo.status.isRebasing">变基中</span>
      <span v-else-if="repo.status.isDetached">Detached</span>
      <span v-else>无权限</span>
    </span>

    <span
      v-if="dirtyTotal > 0"
      class="inline-flex items-center gap-1 rounded-[var(--radius-pill)] bg-[var(--accent-amber-bg)] px-1.5 py-0.5 text-[var(--accent-amber)]"
      :title="`已暂存 ${repo.status.stagedCount} / 未暂存 ${repo.status.unstagedCount} / 未跟踪 ${repo.status.untrackedCount}`"
    >
      <CircleDot class="h-3 w-3" />
      <span>{{ dirtyTotal }}</span>
    </span>

    <span
      v-if="repo.status.aheadCount > 0"
      class="inline-flex items-center gap-0.5 rounded-[var(--radius-pill)] bg-[var(--accent-cobalt-bg)] px-1.5 py-0.5 text-[var(--accent-cobalt)]"
      :title="`领先上游 ${repo.status.aheadCount} 次提交`"
    >
      <ArrowUp class="h-3 w-3" />
      <span>{{ repo.status.aheadCount }}</span>
    </span>

    <span
      v-if="repo.status.behindCount > 0"
      class="inline-flex items-center gap-0.5 rounded-[var(--radius-pill)] bg-[var(--accent-amber-bg)] px-1.5 py-0.5 text-[var(--accent-amber)]"
      :title="`落后上游 ${repo.status.behindCount} 次提交`"
    >
      <ArrowDown class="h-3 w-3" />
      <span>{{ repo.status.behindCount }}</span>
    </span>

    <span
      v-if="!hasAnomaly && dirtyTotal === 0 && repo.status.aheadCount === 0 && repo.status.behindCount === 0"
      class="inline-flex items-center gap-1 rounded-[var(--radius-pill)] bg-[var(--accent-pulse-bg)] px-1.5 py-0.5 text-[var(--accent-pulse)]"
      title="工作区干净且与本地跟踪分支同步"
    >
      <Check class="h-3 w-3" />
      <span v-if="!compact">同步</span>
    </span>
  </div>
</template>
