<script setup lang="ts">
import { computed } from "vue";
import { GitCommitHorizontal } from "lucide-vue-next";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import { formatClockTime } from "@/composables/useRelativeTime";
import type { CommitItem } from "@/types/ipc";

const props = defineProps<{
  commit: CommitItem;
  selected?: boolean;
}>();

const emit = defineEmits<{
  select: [commit: CommitItem];
}>();

const originBadge = computed(() => {
  switch (props.commit.originKind) {
    case "local_unpushed":
      return { label: "本地未推", cls: "bg-[var(--accent-cobalt-bg)] text-[var(--accent-cobalt)]" };
    case "local_synced":
      return { label: "本地提交", cls: "bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]" };
    case "remote_fetched":
      return { label: "远程引入", cls: "bg-[var(--accent-amber-bg)] text-[var(--accent-amber)]" };
    default:
      return null;
  }
});
</script>

<template>
  <button
    type="button"
    class="gp-pressable flex w-full items-start gap-3 rounded-[var(--radius-item)] border px-[var(--gp-list-row-px)] py-[var(--gp-list-row-py)] text-left transition-colors"
    :class="
      selected
        ? 'border-[var(--accent-cobalt)]/50 bg-[var(--surface-active)]'
        : 'border-transparent hover:border-[var(--border-subtle)] hover:bg-[var(--surface-hover)]'
    "
    @click="emit('select', commit)"
  >
    <div class="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[var(--accent-cobalt-bg)] text-[var(--accent-cobalt)]">
      <GitCommitHorizontal class="h-3.5 w-3.5" />
    </div>

    <div class="min-w-0 flex-1">
      <div class="flex items-center justify-between gap-2">
        <div class="flex min-w-0 items-center gap-1.5">
          <span class="truncate text-[13px] font-semibold text-[var(--text-primary)]">
            {{ commit.repositoryName }}
          </span>
          <span
            v-if="originBadge"
            class="shrink-0 rounded-[var(--radius-pill)] px-1.5 py-0 text-[10px] font-medium"
            :class="originBadge.cls"
          >
            {{ originBadge.label }}
          </span>
          <span
            v-if="commit.isMerge"
            class="shrink-0 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-1.5 py-0 text-[10px] text-[var(--text-secondary)]"
            title="合并提交（变更行数按第一父提交统计，全局代码统计不重复累计）"
          >
            Merge·第一父
          </span>
        </div>
        <span class="shrink-0 font-mono tabular-nums text-[11px] text-[var(--text-muted)]">
          {{ formatClockTime(commit.committedAt) }}
        </span>
      </div>

      <div class="mt-0.5 flex min-w-0 text-[12px] text-[var(--text-primary)]">
        <CommitMessageText :subject="commit.subject" class="min-w-0 flex-1" />
      </div>

      <div class="mt-1.5 flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--text-secondary)]">
        <div class="flex flex-wrap items-center gap-2 font-mono">
          <span v-if="commit.branchHint" class="rounded bg-[var(--surface-subtle)] px-1.5 py-0.5">
            {{ commit.branchHint }}
          </span>
          <span class="text-[var(--text-muted)]">{{ commit.shortHash }}</span>
          <span class="font-sans text-[var(--text-muted)]">{{ commit.authorName }}</span>
          <span class="font-sans tabular-nums text-[var(--text-muted)]">
            {{ commit.filesChanged }} 个文件
          </span>
        </div>

        <div
          class="flex items-center gap-1.5 font-mono tabular-nums"
          :title="`有效代码（剔除 lock/生成文件）+${commit.effectiveInsertions}/−${commit.effectiveDeletions} · 原始 +${commit.insertions}/−${commit.deletions}`"
        >
          <span class="text-[var(--accent-pulse)]">+{{ commit.effectiveInsertions }}</span>
          <span class="text-[var(--accent-crimson)]">−{{ commit.effectiveDeletions }}</span>
        </div>
      </div>
    </div>
  </button>
</template>
