<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { AlertTriangle, Check, CheckCircle2, GitMerge, ShieldCheck, X } from "lucide-vue-next";
import { visualGitApi } from "@/api/visualGit";
import { pushToast } from "@/composables/useToast";
import type { ConflictFileDetail } from "@/types/ipc";

const props = defineProps<{
  open: boolean;
  repositoryId: string;
  filePath: string | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "resolved"): void;
}>();

const loading = ref(false);
const saving = ref(false);
const errorMsg = ref<string | null>(null);
const detail = ref<ConflictFileDetail | null>(null);
const editedContent = ref("");

watch(
  () => [props.open, props.repositoryId, props.filePath] as const,
  async ([isOpen, repoId, fp]) => {
    if (!isOpen || !repoId || !fp) return;
    loading.value = true;
    errorMsg.value = null;
    detail.value = null;
    try {
      const data = await visualGitApi.getConflictDetail(repoId, fp);
      detail.value = data;
      editedContent.value = data.rawContent;
    } catch (err) {
      errorMsg.value = String(err);
    } finally {
      loading.value = false;
    }
  }
);

const hasRemainingMarkers = computed(() =>
  /^(<<<<<<<|=======|>>>>>>>)/m.test(editedContent.value)
);

function applyWholeSide(side: "ours" | "theirs" | "both") {
  if (!detail.value) return;
  if (side === "ours" && detail.value.oursContent !== null) {
    editedContent.value = detail.value.oursContent;
    return;
  }
  if (side === "theirs" && detail.value.theirsContent !== null) {
    editedContent.value = detail.value.theirsContent;
    return;
  }
  // Resolve every conflict block in editedContent
  const lines = editedContent.value.split("\n");
  const out: string[] = [];
  let i = 0;
  while (i < lines.length) {
    if (lines[i].startsWith("<<<<<<<")) {
      const ours: string[] = [];
      const theirs: string[] = [];
      let state = 0;
      i += 1;
      while (i < lines.length && !lines[i].startsWith(">>>>>>>")) {
        if (lines[i].startsWith("|||||||")) {
          state = 1;
        } else if (lines[i].startsWith("=======")) {
          state = 2;
        } else if (state === 0) {
          ours.push(lines[i]);
        } else if (state === 2) {
          theirs.push(lines[i]);
        }
        i += 1;
      }
      if (side === "ours") out.push(...ours);
      else if (side === "theirs") out.push(...theirs);
      else out.push(...ours, ...theirs);
      i += 1;
    } else {
      out.push(lines[i]);
      i += 1;
    }
  }
  editedContent.value = out.join("\n");
}

function resolveSingleBlock(blockIdx: number, choice: "ours" | "theirs" | "both") {
  const lines = editedContent.value.split("\n");
  const out: string[] = [];
  let i = 0;
  let seen = 0;
  while (i < lines.length) {
    if (lines[i].startsWith("<<<<<<<")) {
      const blockStart = i;
      const ours: string[] = [];
      const theirs: string[] = [];
      let state = 0;
      i += 1;
      while (i < lines.length && !lines[i].startsWith(">>>>>>>")) {
        if (lines[i].startsWith("|||||||")) state = 1;
        else if (lines[i].startsWith("=======")) state = 2;
        else if (state === 0) ours.push(lines[i]);
        else if (state === 2) theirs.push(lines[i]);
        i += 1;
      }
      if (seen === blockIdx) {
        if (choice === "ours") out.push(...ours);
        else if (choice === "theirs") out.push(...theirs);
        else out.push(...ours, ...theirs);
      } else {
        out.push(...lines.slice(blockStart, i + 1));
      }
      seen += 1;
      i += 1;
    } else {
      out.push(lines[i]);
      i += 1;
    }
  }
  editedContent.value = out.join("\n");
}

async function handleSave(markStaged: boolean) {
  if (!props.filePath) return;
  saving.value = true;
  try {
    const res = await visualGitApi.resolveConflict(
      props.repositoryId,
      props.filePath,
      editedContent.value,
      markStaged
    );
    pushToast("冲突文件已保存", "success", res.message);
    emit("resolved");
    emit("close");
  } catch (err) {
    pushToast("保存冲突解决结果失败", "error", String(err));
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs"
      @click.self="emit('close')"
    >
      <div class="flex h-[86vh] w-full max-w-[1140px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
        <!-- Header -->
        <div class="flex shrink-0 items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
          <div class="flex min-w-0 items-center gap-2">
            <GitMerge class="h-4 w-4 shrink-0 text-[var(--accent-crimson)]" />
            <div class="min-w-0">
              <h3 class="truncate text-[14px] font-semibold text-[var(--text-primary)]">
                三方冲突可视化解决 · {{ filePath }}
              </h3>
              <p class="text-[11px] text-[var(--text-muted)]">
                保存前将自动创建安全快照；支持逐块选择或直接编辑最终合并结果
              </p>
            </div>
          </div>

          <div class="flex items-center gap-1.5">
            <button
              type="button"
              class="gp-pressable h-7 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--accent-cobalt)] hover:bg-[var(--surface-hover)]"
              @click="applyWholeSide('ours')"
            >
              整文件采用我方
            </button>
            <button
              type="button"
              class="gp-pressable h-7 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--accent-pulse)] hover:bg-[var(--surface-hover)]"
              @click="applyWholeSide('theirs')"
            >
              整文件采用对方
            </button>
            <button
              type="button"
              class="gp-pressable h-7 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
              @click="applyWholeSide('both')"
            >
              全部保留双方
            </button>
            <button
              type="button"
              class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)]"
              @click="emit('close')"
            >
              <X class="h-4 w-4" />
            </button>
          </div>
        </div>

        <!-- Body -->
        <div v-if="loading" class="flex flex-1 items-center justify-center text-[12px] text-[var(--text-muted)]">
          正在读取三方冲突版本（Base / 我方 / 对方）...
        </div>

        <div v-else-if="errorMsg" class="p-4 text-[12px] text-[var(--accent-crimson)]">
          {{ errorMsg }}
        </div>

        <div v-else-if="detail" class="flex min-h-0 flex-1 flex-col gap-3 p-4">
          <!-- Conflict blocks quick resolver -->
          <div
            v-if="detail.blocks.length > 0"
            class="max-h-[180px] space-y-2 overflow-y-auto rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 p-2.5"
          >
            <div class="text-[11px] font-medium text-[var(--text-secondary)]">
              检测到 {{ detail.blocks.length }} 处冲突块（点击快速应用到下方结果）
            </div>
            <div
              v-for="blk in detail.blocks"
              :key="blk.index"
              class="flex flex-wrap items-center justify-between gap-2 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 py-1.5 text-[11.5px]"
            >
              <span class="font-mono text-[var(--text-primary)]">
                冲突块 #{{ blk.index + 1 }}（第 {{ blk.startLine + 1 }}–{{ blk.endLine + 1 }} 行 · {{ blk.oursLabel }} vs {{ blk.theirsLabel }}）
              </span>
              <div class="flex items-center gap-1">
                <button
                  type="button"
                  class="rounded bg-[var(--accent-cobalt-bg)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--accent-cobalt)] hover:opacity-90"
                  @click="resolveSingleBlock(blk.index, 'ours')"
                >
                  采用我方
                </button>
                <button
                  type="button"
                  class="rounded bg-[var(--accent-pulse-bg)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--accent-pulse)] hover:opacity-90"
                  @click="resolveSingleBlock(blk.index, 'theirs')"
                >
                  采用对方
                </button>
                <button
                  type="button"
                  class="rounded border border-[var(--border-subtle)] px-2 py-0.5 text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
                  @click="resolveSingleBlock(blk.index, 'both')"
                >
                  保留双方
                </button>
              </div>
            </div>
          </div>

          <!-- 3-Pane IDE Layout: Ours | Result Editor | Theirs -->
          <div class="grid min-h-0 flex-1 grid-cols-1 gap-2.5 lg:grid-cols-3">
            <!-- Left: Ours -->
            <div class="flex min-h-0 flex-col overflow-hidden rounded-[var(--radius-item)] border border-[var(--border-subtle)]">
              <div class="border-b border-[var(--border-subtle)] bg-[var(--accent-cobalt-bg)]/30 px-2.5 py-1.5 text-[11px] font-medium text-[var(--accent-cobalt)]">
                我方版本 (当前分支 Ours)
              </div>
              <pre class="gp-scroll min-h-0 flex-1 p-2.5 font-mono text-[11px] leading-relaxed text-[var(--text-secondary)] selectable">{{ detail.oursContent ?? "(无我方内容)" }}</pre>
            </div>

            <!-- Middle: Editable Result -->
            <div class="flex min-h-0 flex-col overflow-hidden rounded-[var(--radius-item)] border border-[var(--accent-cobalt)]/50">
              <div class="flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 py-1.5 text-[11px]">
                <span class="font-semibold text-[var(--text-primary)]">最终合并结果（可编辑）</span>
                <span
                  v-if="hasRemainingMarkers"
                  class="inline-flex items-center gap-1 text-[var(--accent-amber)]"
                >
                  <AlertTriangle class="h-3 w-3" /> 仍有冲突标记
                </span>
                <span
                  v-else
                  class="inline-flex items-center gap-1 text-[var(--accent-pulse)]"
                >
                  <CheckCircle2 class="h-3 w-3" /> 标记已清零
                </span>
              </div>
              <textarea
                v-model="editedContent"
                spellcheck="false"
                class="gp-scroll min-h-0 flex-1 resize-none bg-[var(--surface-card)] p-2.5 font-mono text-[11.5px] leading-relaxed text-[var(--text-primary)] focus:outline-none"
              />
            </div>

            <!-- Right: Theirs -->
            <div class="flex min-h-0 flex-col overflow-hidden rounded-[var(--radius-item)] border border-[var(--border-subtle)]">
              <div class="border-b border-[var(--border-subtle)] bg-[var(--accent-pulse-bg)]/30 px-2.5 py-1.5 text-[11px] font-medium text-[var(--accent-pulse)]">
                对方版本 (传入分支 Theirs)
              </div>
              <pre class="gp-scroll min-h-0 flex-1 p-2.5 font-mono text-[11px] leading-relaxed text-[var(--text-secondary)] selectable">{{ detail.theirsContent ?? "(无对方内容)" }}</pre>
            </div>
          </div>
        </div>

        <!-- Footer -->
        <div class="flex shrink-0 items-center justify-between border-t border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-4 py-2.5">
          <div class="flex items-center gap-1.5 text-[11px] text-[var(--accent-pulse)]">
            <ShieldCheck class="h-3.5 w-3.5" />
            <span>写入前将自动建立安全快照，可随时回滚</span>
          </div>
          <div class="flex items-center gap-2">
            <button
              type="button"
              class="gp-pressable h-8 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 text-[12px] text-[var(--text-secondary)]"
              @click="emit('close')"
            >
              取消
            </button>
            <button
              type="button"
              class="gp-pressable h-8 rounded-[var(--radius-item)] border border-[var(--border-strong)] bg-[var(--surface-card)] px-3 text-[12px] text-[var(--text-primary)] disabled:opacity-45"
              :disabled="saving || !detail"
              @click="handleSave(false)"
            >
              仅保存文件
            </button>
            <button
              type="button"
              class="gp-pressable inline-flex h-8 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-pulse)] px-3.5 text-[12px] font-medium text-white hover:opacity-90 disabled:opacity-45"
              :disabled="saving || !detail || hasRemainingMarkers"
              :title="hasRemainingMarkers ? '请先清除所有 <<<<<<< / ======= / >>>>>>> 冲突标记' : '保存并执行 git add 标记为已解决'"
              @click="handleSave(true)"
            >
              <Check class="h-3.5 w-3.5" />
              {{ saving ? "正在保存..." : "保存并标记已解决" }}
            </button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
