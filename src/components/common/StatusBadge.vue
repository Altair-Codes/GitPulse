<script setup lang="ts">
import { computed } from "vue";
import { AlertTriangle, ArrowDown, ArrowUp, Check, CircleDot, FolderX } from "lucide-vue-next";
import { formatRelativeTime } from "@/composables/useRelativeTime";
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

const fetchHint = computed(() =>
  props.repo.status.lastFetchAt
    ? `基于最近一次 Fetch：${formatRelativeTime(props.repo.status.lastFetchAt)}`
    : "尚未记录远端 Fetch 时间，基于本地缓存跟踪分支"
);
</script>

<template>
  <div class="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap tabular-nums text-[11px] font-medium">
    <span
      v-if="repo.isMissing"
      class="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-[var(--radius-pill)] bg-[var(--accent-crimson-bg)] px-1.5 py-0.5 text-[var(--accent-crimson)]"
      title="仓库路径不存在、已移动或外接磁盘未挂载"
    >
      <FolderX class="h-3 w-3 shrink-0" />
      <span v-if="!compact">已失效</span>
    </span>

    <span
      v-else-if="hasAnomaly"
      class="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-[var(--radius-pill)] bg-[var(--accent-crimson-bg)] px-1.5 py-0.5 text-[var(--accent-crimson)]"
      :title="`异常状态：冲突 ${repo.status.conflictedCount} · ${repo.status.isDetached ? 'Detached HEAD' : repo.status.isMerging ? '合并未完成' : repo.status.isRebasing ? '变基中' : '访问受限'}`"
    >
      <AlertTriangle class="h-3 w-3 shrink-0" />
      <span v-if="repo.status.conflictedCount > 0">冲突 {{ repo.status.conflictedCount }}</span>
      <span v-else-if="repo.status.isMerging">合并中</span>
      <span v-else-if="repo.status.isRebasing">变基中</span>
      <span v-else-if="repo.status.isDetached">游离提交</span>
      <span v-else>无权限</span>
    </span>

    <span
      v-if="dirtyTotal > 0"
      class="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-[var(--radius-pill)] bg-[var(--accent-amber-bg)] px-1.5 py-0.5 text-[var(--accent-amber)]"
      :title="`工作区未提交共 ${dirtyTotal} 项：已暂存 ${repo.status.stagedCount} · 未暂存 ${repo.status.unstagedCount} · 未跟踪 ${repo.status.untrackedCount}`"
    >
      <CircleDot class="h-3 w-3 shrink-0" />
      <span>{{ dirtyTotal }}</span>
    </span>

    <span
      v-if="repo.status.aheadCount > 0"
      class="inline-flex shrink-0 items-center gap-0.5 whitespace-nowrap rounded-[var(--radius-pill)] bg-[var(--accent-cobalt-bg)] px-1.5 py-0.5 text-[var(--accent-cobalt)]"
      :title="`本地分支领先 ${repo.status.upstreamBranch || '上游'} ${repo.status.aheadCount} 次提交待推送（${fetchHint}）`"
    >
      <ArrowUp class="h-3 w-3 shrink-0" />
      <span>{{ repo.status.aheadCount }}</span>
    </span>

    <span
      v-if="repo.status.behindCount > 0"
      class="inline-flex shrink-0 items-center gap-0.5 whitespace-nowrap rounded-[var(--radius-pill)] bg-[var(--accent-amber-bg)] px-1.5 py-0.5 text-[var(--accent-amber)]"
      :title="`本地分支落后 ${repo.status.upstreamBranch || '上游'} ${repo.status.behindCount} 次提交待拉取（${fetchHint}）`"
    >
      <ArrowDown class="h-3 w-3 shrink-0" />
      <span>{{ repo.status.behindCount }}</span>
    </span>

    <span
      v-if="!hasAnomaly && dirtyTotal === 0 && repo.status.aheadCount === 0 && repo.status.behindCount === 0"
      class="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-[var(--radius-pill)] bg-[var(--accent-pulse-bg)] px-1.5 py-0.5 text-[var(--accent-pulse)]"
      :title="`工作区干净，无未提交改动（${fetchHint}）`"
    >
      <Check class="h-3 w-3 shrink-0" />
      <span v-if="!compact">已同步</span>
    </span>
  </div>
</template>
