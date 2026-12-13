<script setup lang="ts">
import { GitCommitHorizontal } from "lucide-vue-next";
import { formatClockTime } from "@/composables/useRelativeTime";
import type { CommitItem } from "@/types/ipc";

defineProps<{
  commit: CommitItem;
  selected?: boolean;
}>();

const emit = defineEmits<{
  select: [commit: CommitItem];
}>();
</script>

<template>
  <button
    type="button"
    class="gp-pressable flex w-full items-start gap-3 rounded-[var(--radius-item)] border px-3 py-2.5 text-left transition-colors"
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
        <span class="truncate text-[13px] font-semibold text-[var(--text-primary)]">
          {{ commit.repositoryName }}
        </span>
        <span class="shrink-0 font-mono tabular-nums text-[11px] text-[var(--text-muted)]">
          {{ formatClockTime(commit.committedAt) }}
        </span>
      </div>

      <div class="mt-0.5 truncate text-[12px] text-[var(--text-primary)]">
        {{ commit.subject }}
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

        <div class="flex items-center gap-1.5 font-mono tabular-nums">
          <span class="text-[var(--accent-pulse)]">+{{ commit.insertions }}</span>
          <span class="text-[var(--accent-crimson)]">−{{ commit.deletions }}</span>
        </div>
      </div>
    </div>
  </button>
</template>
