<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import {
  AlertTriangle,
  Archive,
  CheckCircle2,
  FolderX,
  GitBranch,
  ShieldAlert,
  Trash2,
  X,
} from "lucide-vue-next";
import { useRepositoriesStore } from "@/stores/repositories";
import type { DeleteRepositoryMode } from "@/types/ipc";

const route = useRoute();
const router = useRouter();
const repoStore = useRepositoriesStore();

const repo = computed(() => repoStore.deleteModalRepo);
const step = ref<1 | 2>(1);
const mode = ref<DeleteRepositoryMode>("record_only");
const addToExclusions = ref(true);
const acknowledgedRisk = ref(false);
const confirmName = ref("");
const submitting = ref(false);
const errorMsg = ref<string | null>(null);

watch(repo, (next) => {
  if (next) {
    step.value = 1;
    mode.value = "record_only";
    addToExclusions.value = true;
    acknowledgedRisk.value = false;
    confirmName.value = "";
    submitting.value = false;
    errorMsg.value = null;
  }
});

watch(mode, () => {
  acknowledgedRisk.value = false;
  confirmName.value = "";
  errorMsg.value = null;
});

const dirtyCount = computed(() => {
  const s = repo.value?.status;
  if (!s) return 0;
  return s.stagedCount + s.unstagedCount + s.untrackedCount + s.conflictedCount;
});

const aheadCount = computed(() => repo.value?.status.aheadCount ?? 0);

const gitOnlyDisabledReason = computed(() => {
  if (!repo.value) return null;
  if (repo.value.repoType === "worktree") {
    return "Worktree 仓库共享主仓库 .git，不支持仅删除 .git 记录";
  }
  if (repo.value.repoType === "bare") {
    return "Bare 仓库本身即 Git 目录，不支持仅删除 .git 记录";
  }
  return null;
});

const needsNameConfirm = computed(() => mode.value !== "record_only");

const targetDiskPath = computed(() => {
  if (!repo.value) return "";
  if (mode.value === "delete_git_only") {
    const base = repo.value.rootPath.replace(/[\\/]+$/, "");
    const sep = base.includes("\\") ? "\\" : "/";
    return `${base}${sep}.git`;
  }
  if (mode.value === "delete_folder") {
    return repo.value.rootPath;
  }
  return "";
});

const modeTitle = computed(() => {
  switch (mode.value) {
    case "record_only":
      return "仅移除 GitPulse 监控记录";
    case "delete_git_only":
      return "删除 Git 记录（移除 .git 目录）";
    case "delete_folder":
      return "彻底删除本地项目文件夹";
  }
});

const canConfirmStep2 = computed(() => {
  if (!repo.value || submitting.value || !acknowledgedRisk.value) return false;
  if (needsNameConfirm.value) {
    return confirmName.value.trim() === repo.value.name.trim();
  }
  return true;
});

function closeModal() {
  if (submitting.value) return;
  repoStore.closeDeleteModal();
}

function goStep2() {
  errorMsg.value = null;
  acknowledgedRisk.value = false;
  confirmName.value = "";
  step.value = 2;
}

async function submitDelete() {
  if (!repo.value || !canConfirmStep2.value) return;
  submitting.value = true;
  errorMsg.value = null;
  const targetRepo = repo.value;
  try {
    await repoStore.deleteRepository({
      repoId: targetRepo.id,
      mode: mode.value,
      confirmName: confirmName.value.trim(),
      confirmedTwice: true,
      addToExclusions: mode.value === "record_only" ? addToExclusions.value : false,
    });
    repoStore.closeDeleteModal();
    if (route.path === `/repositories/${targetRepo.id}`) {
      await router.push("/repositories");
    }
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    submitting.value = false;
  }
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="repo"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs"
      @click.self="closeModal"
    >
      <div class="w-full max-w-[540px] overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
        <!-- Header -->
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
          <div class="flex items-center gap-2">
            <ShieldAlert class="h-4 w-4 text-[var(--accent-crimson)]" />
            <h3 class="text-[13.5px] font-semibold text-[var(--text-primary)]">
              {{ step === 1 ? "删除仓库 / 清理记录（第 1 步 · 选择方式）" : "双重确认（第 2 步 · 最终确认）" }}
            </h3>
          </div>
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)]"
            :disabled="submitting"
            @click="closeModal"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <!-- Repo Context Strip -->
        <div class="border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/45 px-4 py-2.5">
          <div class="flex items-center justify-between gap-2">
            <span class="truncate text-[13px] font-semibold text-[var(--text-primary)]">
              {{ repo.customName || repo.name }}
            </span>
            <span class="rounded bg-[var(--surface-card)] px-1.5 py-0.5 font-mono text-[10.5px] text-[var(--text-muted)]">
              目录名：{{ repo.name }}
            </span>
          </div>
          <p class="gp-path-text mt-0.5 truncate font-mono text-[11px] selectable">
            {{ repo.rootPath }}
          </p>
        </div>

        <!-- Step 1: Mode Selection -->
        <div v-if="step === 1" class="space-y-3 p-4 text-[12px]">
          <div
            v-if="dirtyCount > 0 || aheadCount > 0"
            class="flex items-start gap-2 rounded-[var(--radius-item)] border border-[var(--accent-crimson)]/40 bg-[var(--accent-crimson-bg)]/45 px-3 py-2 text-[11.5px] text-[var(--accent-crimson)]"
          >
            <AlertTriangle class="mt-0.5 h-3.5 w-3.5 shrink-0" />
            <span>
              当前仓库存在
              <template v-if="dirtyCount > 0"> {{ dirtyCount }} 项未提交修改</template>
              <template v-if="dirtyCount > 0 && aheadCount > 0">、</template>
              <template v-if="aheadCount > 0"> {{ aheadCount }} 个未推送提交</template>
              ，执行磁盘删除前请务必确认已备份！
            </span>
          </div>

          <div class="space-y-2">
            <!-- Mode 1: Record Only -->
            <label
              class="flex cursor-pointer items-start gap-2.5 rounded-[var(--radius-item)] border p-3 transition-colors"
              :class="
                mode === 'record_only'
                  ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)]/25'
                  : 'border-[var(--border-subtle)] bg-[var(--surface-subtle)]/25 hover:border-[var(--border-strong)]'
              "
            >
              <input v-model="mode" type="radio" value="record_only" class="mt-0.5 accent-[var(--accent-cobalt)]" />
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-1.5 font-semibold text-[var(--text-primary)]">
                  <Archive class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" />
                  <span>仅移除 GitPulse 监控记录</span>
                  <span class="rounded bg-[var(--accent-cobalt-bg)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-cobalt)]">
                    安全 · 不删磁盘
                  </span>
                </div>
                <p class="mt-0.5 text-[11.5px] text-[var(--text-secondary)]">
                  仅从 GitPulse 数据库与列表移除该仓库记录，本地文件与 .git 目录完全保留。
                </p>
                <label
                  v-if="mode === 'record_only'"
                  class="mt-2 inline-flex cursor-pointer items-center gap-1.5 text-[11px] text-[var(--text-secondary)]"
                  @click.stop
                >
                  <input v-model="addToExclusions" type="checkbox" class="accent-[var(--accent-cobalt)]" />
                  <span>同时将该路径加入扫描排除规则（避免下次全量扫描重新发现）</span>
                </label>
              </div>
            </label>

            <!-- Mode 2: Delete .git only -->
            <label
              class="flex items-start gap-2.5 rounded-[var(--radius-item)] border p-3 transition-colors"
              :class="[
                gitOnlyDisabledReason ? 'cursor-not-allowed opacity-55' : 'cursor-pointer',
                mode === 'delete_git_only'
                  ? 'border-[var(--accent-amber)] bg-[var(--accent-amber-bg)]/25'
                  : 'border-[var(--border-subtle)] bg-[var(--surface-subtle)]/25 hover:border-[var(--border-strong)]',
              ]"
            >
              <input
                v-model="mode"
                type="radio"
                value="delete_git_only"
                :disabled="Boolean(gitOnlyDisabledReason)"
                class="mt-0.5 accent-[var(--accent-amber)]"
              />
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-1.5 font-semibold text-[var(--text-primary)]">
                  <GitBranch class="h-3.5 w-3.5 text-[var(--accent-amber)]" />
                  <span>删除 Git 记录（移除 .git 目录）</span>
                  <span class="rounded bg-[var(--accent-amber-bg)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-amber)]">
                    高危 · 不可撤销
                  </span>
                </div>
                <p class="mt-0.5 text-[11.5px] text-[var(--text-secondary)]">
                  {{ gitOnlyDisabledReason || "永久删除项目下的 .git 文件夹（清除本地所有提交历史、分支与暂存记录），保留业务代码文件。" }}
                </p>
              </div>
            </label>

            <!-- Mode 3: Delete whole folder -->
            <label
              class="flex cursor-pointer items-start gap-2.5 rounded-[var(--radius-item)] border p-3 transition-colors"
              :class="
                mode === 'delete_folder'
                  ? 'border-[var(--accent-crimson)] bg-[var(--accent-crimson-bg)]/25'
                  : 'border-[var(--border-subtle)] bg-[var(--surface-subtle)]/25 hover:border-[var(--border-strong)]'
              "
            >
              <input v-model="mode" type="radio" value="delete_folder" class="mt-0.5 accent-[var(--accent-crimson)]" />
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-1.5 font-semibold text-[var(--accent-crimson)]">
                  <FolderX class="h-3.5 w-3.5" />
                  <span>彻底删除本地项目文件夹</span>
                  <span class="rounded bg-[var(--accent-crimson-bg)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-crimson)]">
                    极高危 · 永久删除
                  </span>
                </div>
                <p class="mt-0.5 text-[11.5px] text-[var(--text-secondary)]">
                  永久删除整个项目目录及内部所有源码、资源与 .git 历史（直接从磁盘抹除，不进废纸篓/回收站），并清理监控记录。
                </p>
              </div>
            </label>
          </div>
        </div>

        <!-- Step 2: Double Confirmation -->
        <div v-else class="space-y-3 p-4 text-[12px]">
          <div
            class="rounded-[var(--radius-item)] border px-3 py-2.5"
            :class="
              mode === 'record_only'
                ? 'border-[var(--accent-cobalt)]/40 bg-[var(--accent-cobalt-bg)]/25'
                : 'border-[var(--accent-crimson)]/45 bg-[var(--accent-crimson-bg)]/35'
            "
          >
            <div class="font-semibold text-[var(--text-primary)]">
              即将执行：{{ modeTitle }}
            </div>
            <div v-if="targetDiskPath" class="mt-1 font-mono text-[11px] break-all text-[var(--accent-crimson)]">
              受影响磁盘路径：{{ targetDiskPath }}
            </div>
            <div v-else class="mt-1 text-[11px] text-[var(--text-secondary)]">
              本地磁盘文件与 .git 目录不会被修改{{ addToExclusions ? "；该路径将加入扫描排除规则" : "" }}。
            </div>
          </div>

          <label class="flex cursor-pointer items-start gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-3 py-2.5 text-[11.5px] text-[var(--text-primary)]">
            <input v-model="acknowledgedRisk" type="checkbox" class="mt-0.5 accent-[var(--accent-crimson)]" />
            <span>
              {{
                mode === "record_only"
                  ? "我已核对仓库路径，确认将其从 GitPulse 监控列表中移除。"
                  : "我已核对上方磁盘路径无误，知晓该删除操作不可撤销，确认继续执行。"
              }}
            </span>
          </label>

          <div v-if="needsNameConfirm" class="space-y-1.5">
            <label class="block text-[11.5px] font-medium text-[var(--accent-crimson)]">
              请输入仓库目录名 <code class="rounded bg-[var(--surface-subtle)] px-1.5 py-0.5 font-mono font-semibold">{{ repo.name }}</code> 以完成二次确认：
            </label>
            <input
              v-model="confirmName"
              type="text"
              :placeholder="repo.name"
              autocomplete="off"
              spellcheck="false"
              class="h-8 w-full rounded-[var(--radius-item)] border border-[var(--border-strong)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[12px] text-[var(--text-primary)] focus:border-[var(--accent-crimson)] focus:outline-none"
              @keydown.enter="submitDelete"
            />
          </div>

          <div
            v-if="errorMsg"
            class="rounded-[var(--radius-item)] border border-[var(--accent-crimson)]/45 bg-[var(--accent-crimson-bg)]/45 px-3 py-2 text-[11.5px] text-[var(--accent-crimson)]"
          >
            {{ errorMsg }}
          </div>
        </div>

        <!-- Footer -->
        <div class="flex items-center justify-between gap-2 border-t border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-4 py-2.5">
          <button
            v-if="step === 2"
            type="button"
            class="gp-pressable h-8 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
            :disabled="submitting"
            @click="step = 1"
          >
            ← 返回修改
          </button>
          <span v-else class="text-[11px] text-[var(--text-muted)]">第 1 / 2 步</span>

          <div class="flex items-center gap-2">
            <button
              type="button"
              class="gp-pressable h-8 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
              :disabled="submitting"
              @click="closeModal"
            >
              取消
            </button>
            <button
              v-if="step === 1"
              type="button"
              class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3.5 text-[12px] font-medium text-white hover:opacity-90"
              @click="goStep2"
            >
              下一步：进入二次确认 →
            </button>
            <button
              v-else
              type="button"
              class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] px-3.5 text-[12px] font-medium text-white disabled:opacity-45"
              :class="mode === 'record_only' ? 'bg-[var(--accent-cobalt)]' : 'bg-[var(--accent-crimson)]'"
              :disabled="!canConfirmStep2"
              @click="submitDelete"
            >
              <CheckCircle2 v-if="mode === 'record_only'" class="h-3.5 w-3.5" />
              <Trash2 v-else class="h-3.5 w-3.5" />
              {{ submitting ? "处理中..." : mode === "record_only" ? "确认移除记录" : "确认永久删除" }}
            </button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
