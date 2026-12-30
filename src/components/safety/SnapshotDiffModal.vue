<script setup lang="ts">
import { ref, watch } from "vue";
import { FileCode2, GitCompare, X } from "lucide-vue-next";
import { safetyApi } from "@/api/safety";
import type { SafetySnapshot, SnapshotDiffPayload } from "@/types/ipc";

const props = defineProps<{
  open: boolean;
  snapshot: SafetySnapshot | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
}>();

const loading = ref(false);
const errorMsg = ref<string | null>(null);
const payload = ref<SnapshotDiffPayload | null>(null);

watch(
  () => [props.open, props.snapshot?.id] as const,
  async ([isOpen, snapId]) => {
    if (!isOpen || !snapId) return;
    loading.value = true;
    errorMsg.value = null;
    payload.value = null;
    try {
      payload.value = await safetyApi.getSnapshotDiff(snapId);
    } catch (err) {
      errorMsg.value = String(err);
    } finally {
      loading.value = false;
    }
  }
);

function diffLineClass(line: string): string {
  if (line.startsWith("+") && !line.startsWith("+++")) {
    return "bg-[var(--accent-pulse-bg)]/50 text-[var(--accent-pulse)]";
  }
  if (line.startsWith("-") && !line.startsWith("---")) {
    return "bg-[var(--accent-crimson-bg)]/50 text-[var(--accent-crimson)]";
  }
  if (line.startsWith("@@")) {
    return "text-[var(--accent-cobalt)]";
  }
  return "text-[var(--text-secondary)]";
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs"
      @click.self="emit('close')"
    >
      <div class="flex max-h-[84vh] w-full max-w-[880px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
          <div class="flex min-w-0 items-center gap-2">
            <GitCompare class="h-4 w-4 shrink-0 text-[var(--accent-cobalt)]" />
            <div class="min-w-0">
              <h3 class="truncate text-[13.5px] font-semibold text-[var(--text-primary)]">
                快照对比当前工作区 · {{ snapshot?.label }}
              </h3>
              <p class="truncate font-mono text-[11px] text-[var(--text-muted)]">
                {{ snapshot?.repositoryName }} · {{ snapshot?.gitRef }}
              </p>
            </div>
          </div>
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            @click="emit('close')"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <div class="gp-scroll flex-1 space-y-3 p-4">
          <div v-if="loading" class="py-10 text-center text-[12px] text-[var(--text-muted)]">
            正在对比快照与当前工作区差异...
          </div>
          <div
            v-else-if="errorMsg"
            class="rounded-[var(--radius-item)] border border-[var(--accent-crimson)]/40 bg-[var(--accent-crimson-bg)]/40 p-3 text-[12px] text-[var(--accent-crimson)]"
          >
            {{ errorMsg }}
          </div>
          <template v-else-if="payload">
            <div
              v-if="payload.untrackedFiles.length > 0"
              class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/60 p-3"
            >
              <div class="mb-1.5 flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--text-primary)]">
                <FileCode2 class="h-3.5 w-3.5 text-[var(--accent-amber)]" />
                快照中已备份的未跟踪文件 ({{ payload.untrackedFiles.length }})
              </div>
              <div class="flex flex-wrap gap-1.5">
                <span
                  v-for="f in payload.untrackedFiles"
                  :key="f"
                  class="rounded bg-[var(--surface-card)] px-2 py-0.5 font-mono text-[11px] text-[var(--text-secondary)]"
                >
                  {{ f }}
                </span>
              </div>
            </div>

            <div
              v-if="payload.truncated"
              class="rounded bg-[var(--accent-amber-bg)] px-3 py-1.5 text-[11.5px] text-[var(--accent-amber)]"
            >
              Diff 内容超过 200 KB，已截断显示
            </div>

            <div
              v-if="!payload.diffText.trim()"
              class="rounded-[var(--radius-item)] border border-dashed border-[var(--border-subtle)] py-10 text-center text-[12px] text-[var(--text-muted)]"
            >
              已跟踪文件相对该快照当前无差异
            </div>
            <pre
              v-else
              class="gp-hide-scrollbar overflow-x-auto rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 p-3 font-mono text-[11.5px] leading-relaxed selectable"
            ><div v-for="(line, i) in payload.diffText.split('\n')" :key="i" :class="diffLineClass(line)">{{ line || ' ' }}</div></pre>
          </template>
        </div>
      </div>
    </div>
  </Teleport>
</template>
