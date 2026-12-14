<script setup lang="ts">
import { ref, watch } from "vue";
import { FileCode2, GitCommitHorizontal, History, X } from "lucide-vue-next";
import { visualGitApi } from "@/api/visualGit";
import UnifiedSplitDiffViewer from "@/components/diff/UnifiedSplitDiffViewer.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { pushToast } from "@/composables/useToast";
import type { CommitGraphNode, RichDiffPayload } from "@/types/ipc";

const props = defineProps<{
  open: boolean;
  repositoryId: string;
  filePath: string | null;
  staged: boolean;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "changed"): void;
}>();

const loading = ref(false);
const busy = ref(false);
const errorMsg = ref<string | null>(null);
const diff = ref<RichDiffPayload | null>(null);
const showHistory = ref(false);
const historyNodes = ref<CommitGraphNode[]>([]);

async function loadDiff() {
  if (!props.open || !props.repositoryId || !props.filePath) return;
  loading.value = true;
  errorMsg.value = null;
  showHistory.value = false;
  try {
    diff.value = await visualGitApi.getWorkspaceDiff(
      props.repositoryId,
      props.filePath,
      props.staged
    );
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    loading.value = false;
  }
}

async function openHistory(fp: string) {
  showHistory.value = !showHistory.value;
  if (showHistory.value) {
    try {
      historyNodes.value = await visualGitApi.getFileHistory(props.repositoryId, fp, 40);
    } catch (err) {
      pushToast("读取文件历史失败", "error", String(err));
    }
  }
}

async function handleStageHunk(patch: string) {
  busy.value = true;
  try {
    const res = await visualGitApi.stageHunk(props.repositoryId, patch, false);
    pushToast("已暂存该代码块", "success", res.message);
    emit("changed");
    await loadDiff();
  } catch (err) {
    pushToast("暂存代码块失败", "error", String(err));
  } finally {
    busy.value = false;
  }
}

async function handleUnstageHunk(patch: string) {
  busy.value = true;
  try {
    const res = await visualGitApi.stageHunk(props.repositoryId, patch, true);
    pushToast("已取消暂存该代码块", "info", res.message);
    emit("changed");
    await loadDiff();
  } catch (err) {
    pushToast("取消暂存失败", "error", String(err));
  } finally {
    busy.value = false;
  }
}

async function handleDiscardHunk(patch: string) {
  busy.value = true;
  try {
    const res = await visualGitApi.discardHunk(props.repositoryId, patch);
    pushToast("已撤销该代码块修改", "success", res.message);
    emit("changed");
    await loadDiff();
  } catch (err) {
    pushToast("撤销代码块失败", "error", String(err));
  } finally {
    busy.value = false;
  }
}

watch(
  () => [props.open, props.repositoryId, props.filePath, props.staged] as const,
  () => {
    if (props.open) loadDiff();
  }
);
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs"
      @click.self="emit('close')"
    >
      <div class="flex h-[84vh] w-full max-w-[1060px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
        <div class="flex shrink-0 items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
          <div class="flex min-w-0 items-center gap-2">
            <FileCode2 class="h-4 w-4 shrink-0 text-[var(--accent-cobalt)]" />
            <h3 class="truncate font-mono text-[13px] font-semibold text-[var(--text-primary)]">
              {{ diff?.title || filePath }}
            </h3>
          </div>
          <button
            type="button"
            class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)]"
            @click="emit('close')"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <div class="flex min-h-0 flex-1 flex-col gap-3 p-4">
          <div v-if="loading" class="flex flex-1 items-center justify-center text-[12px] text-[var(--text-muted)]">
            正在加载文件差异...
          </div>
          <div v-else-if="errorMsg" class="text-[12px] text-[var(--accent-crimson)]">
            {{ errorMsg }}
          </div>
          <template v-else-if="diff">
            <div
              v-if="showHistory"
              class="max-h-[190px] overflow-y-auto rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 p-3"
            >
              <div class="mb-2 flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--text-primary)]">
                <History class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" />
                文件修改历史 ({{ historyNodes.length }})
              </div>
              <div v-if="historyNodes.length === 0" class="text-[11px] text-[var(--text-muted)]">
                该文件尚未有历史提交记录
              </div>
              <div v-else class="space-y-1">
                <div
                  v-for="n in historyNodes"
                  :key="n.hash"
                  class="flex items-center justify-between gap-2 rounded bg-[var(--surface-card)] px-2.5 py-1 text-[11.5px]"
                >
                  <div class="flex min-w-0 items-center gap-2">
                    <GitCommitHorizontal class="h-3 w-3 shrink-0 text-[var(--accent-cobalt)]" />
                    <span class="font-mono text-[var(--text-muted)]">{{ n.shortHash }}</span>
                    <span class="truncate text-[var(--text-primary)]">{{ n.subject }}</span>
                  </div>
                  <span class="shrink-0 text-[10.5px] text-[var(--text-muted)]">
                    {{ n.authorName }} · {{ formatRelativeTime(n.committedAt) }}
                  </span>
                </div>
              </div>
            </div>

            <UnifiedSplitDiffViewer
              class="min-h-0 flex-1"
              :diff-text="diff.diffText"
              :hunks="diff.hunks"
              :truncated="diff.truncated"
              :file-path="filePath"
              :can-stage-hunk="true"
              :is-staged-mode="staged"
              :can-discard-hunk="!staged"
              :busy="busy"
              @stage-hunk="handleStageHunk"
              @unstage-hunk="handleUnstageHunk"
              @discard-hunk="handleDiscardHunk"
              @open-file-history="openHistory"
            />
          </template>
        </div>
      </div>
    </div>
  </Teleport>
</template>
