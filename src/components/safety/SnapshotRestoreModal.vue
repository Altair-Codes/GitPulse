<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { AlertTriangle, History, RotateCcw, ShieldAlert, X } from "lucide-vue-next";
import { safetyApi } from "@/api/safety";
import { pushToast } from "@/composables/useToast";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import type { SafetySnapshot, SnapshotRestorePreview } from "@/types/ipc";

const props = defineProps<{
  open: boolean;
  snapshot: SafetySnapshot | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "restored"): void;
}>();

const repoStore = useRepositoriesStore();
const safetyStore = useSafetyStore();

const loadingPreview = ref(false);
const executing = ref(false);
const preview = ref<SnapshotRestorePreview | null>(null);
const previewError = ref<string | null>(null);

const mode = ref<"workspace" | "single_file" | "recover_branch">("workspace");
const selectedFilePath = ref("");
const targetBranchName = ref("");

watch(
  () => [props.open, props.snapshot?.id] as const,
  async ([isOpen, snapId]) => {
    if (!isOpen || !snapId) return;
    loadingPreview.value = true;
    previewError.value = null;
    preview.value = null;
    mode.value = props.snapshot?.triggerOp === "delete_branch" ? "recover_branch" : "workspace";
    selectedFilePath.value = props.snapshot?.untrackedFiles[0] || "";
    targetBranchName.value = props.snapshot?.branchName || "";

    try {
      preview.value = await safetyApi.previewRestore(snapId);
      if (!selectedFilePath.value && preview.value.untrackedFilesToRestore.length > 0) {
        selectedFilePath.value = preview.value.untrackedFilesToRestore[0];
      }
    } catch (err) {
      previewError.value = String(err);
    } finally {
      loadingPreview.value = false;
    }
  }
);

const canConfirm = computed(() => {
  if (!props.snapshot || executing.value || loadingPreview.value) return false;
  if (mode.value === "single_file" && !selectedFilePath.value.trim()) return false;
  if (mode.value === "recover_branch" && !targetBranchName.value.trim()) return false;
  return true;
});

async function handleRestore() {
  if (!props.snapshot || !canConfirm.value) return;
  executing.value = true;
  try {
    const res = await safetyApi.restoreSnapshot({
      snapshotId: props.snapshot.id,
      mode: mode.value,
      filePath: mode.value === "single_file" ? selectedFilePath.value.trim() : null,
      targetBranchName: mode.value === "recover_branch" ? targetBranchName.value.trim() : null,
    });
    pushToast("快照恢复完成", "success", res.message);
    await Promise.all([
      safetyStore.loadSnapshots(),
      safetyStore.loadHistory(),
      repoStore.refreshSingleRepo(props.snapshot.repositoryId).catch(() => {}),
    ]);
    emit("restored");
    emit("close");
  } catch (err) {
    pushToast("快照恢复失败", "error", String(err));
  } finally {
    executing.value = false;
  }
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs"
      @click.self="emit('close')"
    >
      <div class="flex max-h-[85vh] w-full max-w-[660px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
          <div class="flex items-center gap-2">
            <RotateCcw class="h-4 w-4 text-[var(--accent-cobalt)]" />
            <h3 class="text-[14px] font-semibold text-[var(--text-primary)]">
              恢复安全快照 · {{ snapshot?.repositoryName }}
            </h3>
          </div>
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            @click="emit('close')"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <div class="gp-scroll flex-1 space-y-4 p-4 text-[12.5px]">
          <div v-if="loadingPreview" class="py-8 text-center text-[var(--text-muted)]">
            正在预检仓库现状并计算恢复影响范围...
          </div>

          <div
            v-else-if="previewError"
            class="rounded-[var(--radius-item)] border border-[var(--accent-crimson)]/40 bg-[var(--accent-crimson-bg)]/40 p-3 text-[var(--accent-crimson)]"
          >
            {{ previewError }}
          </div>

          <template v-else-if="preview">
            <!-- Snapshot summary -->
            <div class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/60 p-3">
              <div class="font-medium text-[var(--text-primary)]">{{ preview.snapshot.label }}</div>
              <div class="mt-1 flex flex-wrap gap-3 font-mono text-[11px] text-[var(--text-muted)]">
                <span>分支: {{ preview.snapshot.branchName || "Detached" }}</span>
                <span>Commit: {{ preview.snapshot.headOid?.slice(0, 8) || "Unborn" }}</span>
                <span>未跟踪备份: {{ preview.snapshot.untrackedFileCount }} 个</span>
              </div>
              <div class="mt-2 border-t border-[var(--border-subtle)]/60 pt-2 font-mono text-[11px] text-[var(--text-secondary)]">
                当前仓库: {{ preview.currentBranch || "Detached" }} ({{ preview.currentHead?.slice(0, 8) || "无" }}) · 当前脏改动 {{ preview.currentDirtyCount }} 项
              </div>
            </div>

            <!-- Warnings & Reset vs Revert notice -->
            <div v-if="preview.warnings.length > 0" class="space-y-1.5">
              <div
                v-for="(w, idx) in preview.warnings"
                :key="idx"
                class="flex items-start gap-2 rounded-[var(--radius-item)] border border-[var(--accent-amber)]/35 bg-[var(--accent-amber-bg)]/45 px-3 py-2 text-[11.5px] text-[var(--accent-amber)]"
              >
                <AlertTriangle class="mt-0.5 h-3.5 w-3.5 shrink-0" />
                <span>{{ w }}</span>
              </div>
            </div>

            <!-- Mode Selector -->
            <div>
              <div class="mb-2 font-medium text-[var(--text-primary)]">选择恢复方式</div>
              <div class="grid grid-cols-3 gap-2">
                <button
                  type="button"
                  class="gp-pressable rounded-[var(--radius-item)] border px-3 py-2 text-left transition-colors"
                  :class="
                    mode === 'workspace'
                      ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)]/40 text-[var(--text-primary)]'
                      : 'border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'
                  "
                  @click="mode = 'workspace'"
                >
                  <div class="text-[12px] font-medium">恢复完整工作区</div>
                  <div class="mt-0.5 text-[10.5px] text-[var(--text-muted)]">
                    还原分支/文件与未跟踪备份
                  </div>
                </button>

                <button
                  type="button"
                  class="gp-pressable rounded-[var(--radius-item)] border px-3 py-2 text-left transition-colors"
                  :class="
                    mode === 'single_file'
                      ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)]/40 text-[var(--text-primary)]'
                      : 'border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'
                  "
                  @click="mode = 'single_file'"
                >
                  <div class="text-[12px] font-medium">仅恢复单个文件</div>
                  <div class="mt-0.5 text-[10.5px] text-[var(--text-muted)]">
                    不影响仓库其余文件与分支
                  </div>
                </button>

                <button
                  type="button"
                  class="gp-pressable rounded-[var(--radius-item)] border px-3 py-2 text-left transition-colors"
                  :class="
                    mode === 'recover_branch'
                      ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)]/40 text-[var(--text-primary)]'
                      : 'border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'
                  "
                  @click="mode = 'recover_branch'"
                >
                  <div class="text-[12px] font-medium">恢复被删分支</div>
                  <div class="mt-0.5 text-[10.5px] text-[var(--text-muted)]">
                    在原 Commit 重建分支指针
                  </div>
                </button>
              </div>
            </div>

            <!-- Mode-specific inputs -->
            <div v-if="mode === 'single_file'" class="space-y-2">
              <label class="block text-[11.5px] font-medium text-[var(--text-secondary)]">
                相对仓库根目录的文件路径
              </label>
              <input
                v-model="selectedFilePath"
                type="text"
                placeholder="例如：src/main.ts 或未跟踪文件路径"
                class="h-8 w-full rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[12px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
              />
              <div v-if="preview.untrackedFilesToRestore.length > 0" class="flex flex-wrap gap-1">
                <button
                  v-for="f in preview.untrackedFilesToRestore.slice(0, 12)"
                  :key="f"
                  type="button"
                  class="rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-1.5 py-0.5 font-mono text-[10.5px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                  @click="selectedFilePath = f"
                >
                  {{ f }}
                </button>
              </div>
            </div>

            <div v-else-if="mode === 'recover_branch'" class="space-y-2">
              <label class="block text-[11.5px] font-medium text-[var(--text-secondary)]">
                恢复后的分支名称（不覆盖已存在的同名分支）
              </label>
              <input
                v-model="targetBranchName"
                type="text"
                placeholder="例如：feature/recovered-branch"
                class="h-8 w-full rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[12px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
              />
            </div>

            <div
              v-else-if="preview.trackedDiffSummary.length > 0"
              class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] p-3"
            >
              <div class="mb-1.5 flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--text-primary)]">
                <History class="h-3.5 w-3.5 text-[var(--text-muted)]" />
                恢复将影响的受跟踪文件摘要
              </div>
              <pre class="max-h-36 overflow-y-auto font-mono text-[11px] text-[var(--text-secondary)]">{{ preview.trackedDiffSummary.join('\n') }}</pre>
            </div>

            <div class="flex items-start gap-2 rounded-[var(--radius-item)] border border-[var(--accent-pulse)]/30 bg-[var(--accent-pulse-bg)]/35 px-3 py-2 text-[11.5px] text-[var(--accent-pulse)]">
              <ShieldAlert class="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>
                恢复前保护保障：恢复工作区或单文件之前，GitPulse 会先自动创建一个 <code class="font-mono">pre_restore</code> 安全快照；若前序快照失败，本次恢复将自动中止。
              </span>
            </div>
          </template>
        </div>

        <div class="flex items-center justify-end gap-2 border-t border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-4 py-2.5">
          <button
            type="button"
            class="gp-pressable h-8 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
            @click="emit('close')"
          >
            取消
          </button>
          <button
            type="button"
            class="gp-pressable h-8 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3.5 text-[12px] font-medium text-white hover:opacity-90 disabled:opacity-45"
            :disabled="!canConfirm"
            @click="handleRestore"
          >
            {{ executing ? "正在恢复..." : "确认执行恢复" }}
          </button>
        </div>
      </div>
    </div>
  </Teleport>
</template>
