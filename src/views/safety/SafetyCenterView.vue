<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import {
  AlertTriangle,
  Camera,
  GitCompare,
  Pin,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Trash2,
} from "lucide-vue-next";
import EmptyState from "@/components/common/EmptyState.vue";
import SnapshotDiffModal from "@/components/safety/SnapshotDiffModal.vue";
import SnapshotRestoreModal from "@/components/safety/SnapshotRestoreModal.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import type { SafetySnapshot } from "@/types/ipc";

const safetyStore = useSafetyStore();
const repoStore = useRepositoriesStore();

const createOpen = ref(false);
const createRepoId = ref("");
const createLabel = ref("");
const createTrigger = ref<"manual" | "ai_task">("manual");
const creating = ref(false);

const diffSnapshot = ref<SafetySnapshot | null>(null);
const restoreSnapshot = ref<SafetySnapshot | null>(null);

const triggerLabels: Record<string, string> = {
  manual: "手动快照",
  ai_task: "AI 任务前",
  merge: "合并前",
  rebase: "变基前",
  reset: "Reset 前",
  delete_branch: "删分支前",
  clean_untracked: "清理文件前",
  stash_pop: "Stash Pop 前",
  cherry_pick: "Cherry-pick 前",
  switch_branch: "切换分支前",
  pre_restore: "恢复前保护",
};

const sizeUsedMb = computed(() =>
  (safetyStore.overview.totalSizeBytes / (1024 * 1024)).toFixed(2)
);

const quotaPercent = computed(() => {
  const maxBytes = Math.max(1, safetyStore.overview.maxMb * 1024 * 1024);
  return Math.min(100, Math.round((safetyStore.overview.totalSizeBytes / maxBytes) * 100));
});

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function openCreateDialog() {
  if (!createRepoId.value && repoStore.repositories.length > 0) {
    createRepoId.value = repoStore.repositories[0].id;
  }
  createLabel.value = "";
  createOpen.value = true;
}

async function submitCreate() {
  if (!createRepoId.value) return;
  creating.value = true;
  try {
    await safetyStore.createManualSnapshot(
      createRepoId.value,
      createLabel.value.trim() || (createTrigger.value === "ai_task" ? "AI 编码任务前快照" : "手动安全快照"),
      createTrigger.value
    );
    createOpen.value = false;
  } finally {
    creating.value = false;
  }
}

onMounted(() => {
  safetyStore.loadSnapshots();
});
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full">
    <div class="mx-auto max-w-[1240px] space-y-[var(--gp-section-gap)] p-[var(--gp-page-p)]">
      <!-- KPI Header Strip -->
      <section class="grid grid-cols-1 gap-3 @min-[560px]:grid-cols-3">
        <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-4 py-3">
          <div class="text-[11.5px] text-[var(--text-muted)]">本地恢复点总数</div>
          <div class="mt-1 flex items-baseline gap-2 font-mono tabular-nums">
            <span class="text-[22px] font-semibold text-[var(--text-primary)]">
              {{ safetyStore.overview.totalSnapshots }}
            </span>
            <span class="text-[11.5px] text-[var(--accent-pulse)]">
              {{ safetyStore.overview.pinnedSnapshots }} 已置顶永久保护
            </span>
          </div>
        </div>

        <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-4 py-3">
          <div class="text-[11.5px] text-[var(--text-muted)]">受保护仓库数</div>
          <div class="mt-1 flex items-baseline gap-2 font-mono tabular-nums">
            <span class="text-[22px] font-semibold text-[var(--text-primary)]">
              {{ safetyStore.overview.protectedRepositories }}
            </span>
            <span class="text-[11.5px] text-[var(--text-muted)]">
              默认保留 {{ safetyStore.overview.retentionDays }} 天
            </span>
          </div>
        </div>

        <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-4 py-3">
          <div class="flex items-center justify-between text-[11.5px] text-[var(--text-muted)]">
            <span>本地快照磁盘占用</span>
            <span class="font-mono tabular-nums">{{ sizeUsedMb }} / {{ safetyStore.overview.maxMb }} MB</span>
          </div>
          <div class="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[var(--surface-subtle)]">
            <div
              class="h-full rounded-full transition-all"
              :class="quotaPercent > 85 ? 'bg-[var(--accent-crimson)]' : 'bg-[var(--accent-pulse)]'"
              :style="{ width: `${quotaPercent}%` }"
            />
          </div>
          <div class="mt-1.5 flex items-center justify-between text-[11px] text-[var(--text-muted)]">
            <span>单未跟踪文件上限 10 MB</span>
            <span>{{ safetyStore.overview.allowForcePush ? "强推已开启" : "强推默认禁用" }}</span>
          </div>
        </div>
      </section>

      <!-- Toolbar & Filters -->
      <section class="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-3.5 py-2.5">
        <div class="flex flex-wrap items-center gap-2">
          <select
            v-model="safetyStore.snapshotFilterRepoId"
            class="gp-select h-7 text-[12px]"
            @change="safetyStore.loadSnapshots()"
          >
            <option value="">全部仓库</option>
            <option v-for="r in repoStore.repositories" :key="r.id" :value="r.id">
              {{ r.name }}
            </option>
          </select>

          <select
            v-model="safetyStore.snapshotFilterTrigger"
            class="gp-select h-7 text-[12px]"
            @change="safetyStore.loadSnapshots()"
          >
            <option value="all">全部触发来源</option>
            <option value="manual">手动快照</option>
            <option value="ai_task">AI 任务前</option>
            <option value="rebase">变基前 (Rebase)</option>
            <option value="merge">合并前 (Merge)</option>
            <option value="reset">Reset 前</option>
            <option value="delete_branch">删分支前</option>
            <option value="clean_untracked">清理文件前</option>
            <option value="stash_pop">Stash Pop 前</option>
            <option value="pre_restore">恢复前保护</option>
          </select>
        </div>

        <div class="flex items-center gap-2">
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            @click="safetyStore.cleanupExpired()"
          >
            <Trash2 class="h-3.5 w-3.5" />
            清理过期快照
          </button>

          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
            :disabled="safetyStore.loadingSnapshots"
            @click="safetyStore.loadSnapshots()"
          >
            <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': safetyStore.loadingSnapshots }" />
            刷新
          </button>

          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3 text-[11.5px] font-medium text-white hover:opacity-90"
            @click="openCreateDialog"
          >
            <Camera class="h-3.5 w-3.5" />
            创建安全快照
          </button>
        </div>
      </section>

      <!-- Snapshot List -->
      <EmptyState
        v-if="!safetyStore.loadingSnapshots && safetyStore.snapshots.length === 0"
        title="暂无安全快照记录"
        description="执行 Merge、Rebase、Reset、删除分支等操作前，GitPulse 会自动创建恢复点；您也可手动为任意仓库创建快照"
        action-label="立即创建快照"
        @action="openCreateDialog"
      />

      <div v-else class="space-y-2">
        <div
          v-for="snap in safetyStore.snapshots"
          :key="snap.id"
          class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-4 py-3 transition-colors hover:border-[var(--border-strong)]"
        >
          <div class="flex flex-wrap items-start justify-between gap-3">
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <ShieldCheck
                  class="h-4 w-4 shrink-0"
                  :class="snap.isPinned ? 'text-[var(--accent-pulse)]' : 'text-[var(--accent-cobalt)]'"
                />
                <span class="text-[13px] font-semibold text-[var(--text-primary)]">
                  {{ snap.repositoryName }}
                </span>
                <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0.5 text-[10.5px] font-medium text-[var(--text-secondary)]">
                  {{ triggerLabels[snap.triggerOp] || snap.triggerOp }}
                </span>
                <span
                  v-if="snap.isPinned"
                  class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0.5 text-[10.5px] font-medium text-[var(--accent-pulse)]"
                >
                  永久置顶
                </span>
                <span class="truncate text-[12.5px] text-[var(--text-primary)]">
                  {{ snap.label }}
                </span>
              </div>

              <div class="mt-1.5 flex flex-wrap items-center gap-3 font-mono text-[11px] text-[var(--text-muted)] tabular-nums">
                <span>分支: {{ snap.branchName || "Detached" }}</span>
                <span>Commit: {{ snap.headOid ? snap.headOid.slice(0, 8) : "Unborn" }}</span>
                <span>暂存 {{ snap.stagedCount }} / 未暂存 {{ snap.unstagedCount }} / 未跟踪 {{ snap.untrackedFileCount }}</span>
                <span>占用 {{ formatBytes(snap.sizeBytes) }}</span>
                <span>{{ formatRelativeTime(snap.createdAt) }}</span>
              </div>

              <!-- Skipped large untracked files warning -->
              <div
                v-if="snap.skippedLargeFiles.length > 0"
                class="mt-2 flex items-start gap-2 rounded-[var(--radius-item)] border border-[var(--accent-amber)]/35 bg-[var(--accent-amber-bg)]/45 px-2.5 py-1.5 text-[11px] text-[var(--accent-amber)]"
              >
                <AlertTriangle class="mt-0.5 h-3.5 w-3.5 shrink-0" />
                <span>
                  已跳过 {{ snap.skippedLargeFiles.length }} 个超大未跟踪文件：
                  {{ snap.skippedLargeFiles.map((f) => `${f.path} (${formatBytes(f.sizeBytes)})`).join("、") }}
                </span>
              </div>
            </div>

            <div class="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-2 text-[11px]"
                :class="snap.isPinned ? 'border-[var(--accent-pulse)]/40 bg-[var(--accent-pulse-bg)]/40 text-[var(--accent-pulse)]' : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'"
                :title="snap.isPinned ? '取消永久保留' : '置顶永久保留（不参与自动清理）'"
                @click="safetyStore.togglePinned(snap)"
              >
                <Pin class="h-3 w-3" />
                {{ snap.isPinned ? "已置顶" : "置顶" }}
              </button>

              <button
                type="button"
                class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
                @click="diffSnapshot = snap"
              >
                <GitCompare class="h-3 w-3" />
                对比 Diff
              </button>

              <button
                type="button"
                class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-2.5 text-[11px] font-medium text-white hover:opacity-90"
                @click="restoreSnapshot = snap"
              >
                <RotateCcw class="h-3 w-3" />
                恢复
              </button>

              <button
                type="button"
                class="gp-pressable rounded-[var(--radius-item)] p-1.5 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--accent-crimson)]"
                title="删除此快照"
                @click="safetyStore.deleteSnapshot(snap.id)"
              >
                <Trash2 class="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Manual Create Snapshot Modal -->
    <Teleport to="body">
      <div
        v-if="createOpen"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs"
        @click.self="createOpen = false"
      >
        <div class="w-full max-w-[460px] rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] p-4 shadow-[var(--shadow-popover)]">
          <h3 class="text-[14px] font-semibold text-[var(--text-primary)]">创建安全恢复快照</h3>
          <p class="mt-0.5 text-[11.5px] text-[var(--text-muted)]">
            通过独立临时 Git 索引创建非侵入式快照并备份未跟踪文件（不触碰当前暂存区）
          </p>

          <div class="mt-4 space-y-3 text-[12px]">
            <div>
              <label class="mb-1 block font-medium text-[var(--text-secondary)]">目标仓库</label>
              <select v-model="createRepoId" class="gp-select h-8 w-full">
                <option v-for="r in repoStore.repositories" :key="r.id" :value="r.id">
                  {{ r.name }} ({{ r.status.currentBranch || "HEAD" }})
                </option>
              </select>
            </div>

            <div>
              <label class="mb-1 block font-medium text-[var(--text-secondary)]">触发场景标签</label>
              <div class="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  class="rounded-[var(--radius-item)] border py-1.5 text-[12px]"
                  :class="createTrigger === 'manual' ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)]/40 text-[var(--text-primary)]' : 'border-[var(--border-subtle)] text-[var(--text-secondary)]'"
                  @click="createTrigger = 'manual'"
                >
                  手动保护快照
                </button>
                <button
                  type="button"
                  class="rounded-[var(--radius-item)] border py-1.5 text-[12px]"
                  :class="createTrigger === 'ai_task' ? 'border-[var(--accent-pulse)] bg-[var(--accent-pulse-bg)]/40 text-[var(--text-primary)]' : 'border-[var(--border-subtle)] text-[var(--text-secondary)]'"
                  @click="createTrigger = 'ai_task'"
                >
                  AI 编码任务前快照
                </button>
              </div>
            </div>

            <div>
              <label class="mb-1 block font-medium text-[var(--text-secondary)]">快照备注</label>
              <input
                v-model="createLabel"
                type="text"
                placeholder="例如：重构登录模块前备份"
                class="h-8 w-full rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
                @keydown.enter="submitCreate"
              />
            </div>
          </div>

          <div class="mt-4 flex justify-end gap-2">
            <button
              type="button"
              class="gp-pressable h-8 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 text-[12px] text-[var(--text-secondary)]"
              @click="createOpen = false"
            >
              取消
            </button>
            <button
              type="button"
              class="gp-pressable h-8 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3.5 text-[12px] font-medium text-white disabled:opacity-45"
              :disabled="creating || !createRepoId"
              @click="submitCreate"
            >
              {{ creating ? "正在创建..." : "立即创建快照" }}
            </button>
          </div>
        </div>
      </div>
    </Teleport>

    <SnapshotDiffModal
      :open="!!diffSnapshot"
      :snapshot="diffSnapshot"
      @close="diffSnapshot = null"
    />

    <SnapshotRestoreModal
      :open="!!restoreSnapshot"
      :snapshot="restoreSnapshot"
      @close="restoreSnapshot = null"
    />
  </div>
</template>
