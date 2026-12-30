<script setup lang="ts">
import { computed } from "vue";
import { FileCode2, X } from "lucide-vue-next";
import { useTimelineStore } from "@/stores/timeline";

const timelineStore = useTimelineStore();

const detail = computed(() => timelineStore.selectedCommitDetail);
const diff = computed(() => timelineStore.selectedDiff);

const diffLines = computed(() => {
  const raw = diff.value?.diffText || "";
  if (!raw) return [];
  return raw.split("\n").map((line, index) => {
    let kind: "add" | "del" | "hunk" | "meta" | "ctx" = "ctx";
    if (line.startsWith("+++") || line.startsWith("---") || line.startsWith("diff --git") || line.startsWith("index ")) {
      kind = "meta";
    } else if (line.startsWith("@@")) {
      kind = "hunk";
    } else if (line.startsWith("+")) {
      kind = "add";
    } else if (line.startsWith("-")) {
      kind = "del";
    }
    return { index, line, kind };
  });
});

function selectFile(filePath: string | null) {
  if (!detail.value) return;
  timelineStore.loadFileDiff(
    detail.value.commit.repositoryId,
    detail.value.commit.commitHash,
    filePath
  );
}
</script>

<template>
  <Transition name="gp-drawer">
    <aside
      v-if="detail"
      class="flex h-full w-[520px] max-w-[50vw] shrink-0 flex-col border-l border-[var(--border-subtle)] bg-[var(--surface-card)] shadow-[var(--shadow-drawer)]"
    >
      <div class="flex items-start justify-between gap-2 border-b border-[var(--border-subtle)] px-4 py-3">
        <div class="min-w-0">
          <div class="flex items-center gap-2 text-[11px] text-[var(--text-muted)]">
            <span class="font-medium text-[var(--text-secondary)]">
              {{ detail.commit.repositoryName }}
            </span>
            <span class="font-mono">{{ detail.commit.shortHash }}</span>
            <span>·</span>
            <span>{{ detail.commit.authorName }}</span>
          </div>
          <h3 class="mt-0.5 text-[13px] font-semibold text-[var(--text-primary)]">
            {{ detail.commit.subject }}
          </h3>
        </div>
        <button
          type="button"
          class="gp-pressable rounded-[var(--radius-item)] p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          title="关闭代码 Diff"
          @click="timelineStore.clearSelectedCommit()"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <!-- Changed Files List -->
      <div class="gp-subscroll max-h-[260px] border-b border-[var(--border-subtle)] p-2">
        <div class="mb-1 flex items-center justify-between px-2 text-[11px] text-[var(--text-muted)]">
          <span>变更文件 ({{ detail.files.length }})</span>
          <button
            type="button"
            class="text-[var(--accent-cobalt)] hover:underline"
            @click="selectFile(null)"
          >
            查看全部 Diff
          </button>
        </div>
        <button
          v-for="f in detail.files"
          :key="f.id"
          type="button"
          class="flex w-full items-center justify-between gap-2 rounded-[var(--radius-item)] px-2 py-1 text-left text-[12px] hover:bg-[var(--surface-hover)]"
          :class="diff?.filePath === f.filePath ? 'bg-[var(--surface-active)]' : ''"
          @click="selectFile(f.filePath)"
        >
          <div class="flex min-w-0 items-center gap-1.5">
            <FileCode2 class="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
            <span class="truncate font-mono text-[11px] text-[var(--text-primary)]">
              {{ f.filePath }}
            </span>
          </div>
          <span class="shrink-0 font-mono tabular-nums text-[11px]">
            <span class="text-[var(--accent-pulse)]">+{{ f.insertions }}</span>
            <span class="ml-1.5 text-[var(--accent-crimson)]">−{{ f.deletions }}</span>
          </span>
        </button>
      </div>

      <!-- Unified Diff Viewer -->
      <div class="gp-scroll flex-1 bg-[var(--surface-base)]/60 p-3">
        <div v-if="timelineStore.loadingDiff" class="py-8 text-center text-[12px] text-[var(--text-muted)]">
          正在解析 Diff...
        </div>
        <div v-else-if="diffLines.length === 0" class="py-8 text-center text-[12px] text-[var(--text-muted)]">
          无可展示的文本 Diff（可能为二进制文件或空提交）
        </div>
        <pre v-else class="font-mono text-[11px] leading-[1.6] selectable">
          <div
            v-for="row in diffLines"
            :key="row.index"
            class="whitespace-pre-wrap break-all px-2"
            :class="{
              'bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]': row.kind === 'add',
              'bg-[var(--accent-crimson-bg)] text-[var(--accent-crimson)]': row.kind === 'del',
              'bg-[var(--accent-cobalt-bg)] text-[var(--accent-cobalt)]': row.kind === 'hunk',
              'text-[var(--text-muted)]': row.kind === 'meta',
              'text-[var(--text-secondary)]': row.kind === 'ctx',
            }"
          >{{ row.line || ' ' }}</div>
        </pre>
        <div
          v-if="diff?.truncated"
          class="mt-2 rounded bg-[var(--accent-amber-bg)] px-2.5 py-1.5 text-[11px] text-[var(--accent-amber)]"
        >
          Diff 内容超过 200KB，已截断保护内存；可点击上方单个文件查看细节。
        </div>
      </div>
    </aside>
  </Transition>
</template>
