<script setup lang="ts">
import { CheckCircle2, Info, X, XCircle, AlertTriangle } from "lucide-vue-next";
import { useToast } from "@/composables/useToast";

const { toasts, dismissToast } = useToast();
</script>

<template>
  <div
    class="pointer-events-none fixed bottom-9 right-4 z-[80] flex w-96 max-w-[calc(100vw-2rem)] flex-col gap-2"
    aria-live="polite"
  >
    <TransitionGroup name="gp-modal">
      <div
        v-for="t in toasts"
        :key="t.id"
        class="pointer-events-auto flex items-start gap-2.5 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)] px-3 py-2.5 shadow-[var(--shadow-popover)]"
      >
        <CheckCircle2
          v-if="t.tone === 'success'"
          class="mt-0.5 h-4 w-4 shrink-0 text-[var(--accent-pulse)]"
        />
        <AlertTriangle
          v-else-if="t.tone === 'warning'"
          class="mt-0.5 h-4 w-4 shrink-0 text-[var(--accent-amber)]"
        />
        <XCircle
          v-else-if="t.tone === 'error'"
          class="mt-0.5 h-4 w-4 shrink-0 text-[var(--accent-crimson)]"
        />
        <Info
          v-else
          class="mt-0.5 h-4 w-4 shrink-0 text-[var(--accent-cobalt)]"
        />
        <div class="min-w-0 flex-1">
          <div class="text-[12px] font-medium text-[var(--text-primary)]">{{ t.title }}</div>
          <div
            v-if="t.description"
            class="mt-0.5 line-clamp-4 break-words whitespace-pre-line text-[11px] leading-relaxed text-[var(--text-secondary)]"
            :title="t.description"
          >
            {{ t.description }}
          </div>
        </div>
        <button
          type="button"
          class="rounded p-0.5 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          aria-label="关闭通知"
          @click="dismissToast(t.id)"
        >
          <X class="h-3.5 w-3.5" />
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>
