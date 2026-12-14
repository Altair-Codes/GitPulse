<script setup lang="ts">
import { computed } from "vue";
import { useRouter } from "vue-router";
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  Download,
  RefreshCw,
  RotateCcw,
  Square,
  X,
} from "lucide-vue-next";
import { useBatchStore } from "@/stores/batch";
import { useRepositoriesStore } from "@/stores/repositories";

const router = useRouter();
const batchStore = useBatchStore();
const repoStore = useRepositoriesStore();

const isSyncRunning = computed(
  () => batchStore.running && batchStore.activeProgress?.operationType === "sync"
);

const progressData = computed(() => {
  if (batchStore.activeProgress?.operationType === "sync") {
    return batchStore.activeProgress;
  }
  const last = batchStore.lastSyncJob;
  if (!last) return null;
  return {
    jobId: last.id,
    operationType: last.operationType,
    status: last.status,
    totalCount: last.totalCount,
    completedCount:
      last.succeededCount + last.skippedCount + last.failedCount + last.cancelledCount,
    succeededCount: last.succeededCount,
    skippedCount: last.skippedCount,
    failedCount: last.failedCount,
    cancelledCount: last.cancelledCount,
    latestItem: null,
  };
});

const displayItems = computed(() => {
  if (isSyncRunning.value) {
    return batchStore.liveItems;
  }
  if (batchStore.activeProgress?.operationType === "sync" && batchStore.liveItems.length > 0) {
    return batchStore.liveItems;
  }
  return batchStore.lastSyncJob?.items ?? [];
});

const progressPercent = computed(() => {
  const p = progressData.value;
  if (!p || p.totalCount === 0) return 0;
  return Math.round((p.completedCount / p.totalCount) * 100);
});

const statusBadge = computed(() => {
  if (isSyncRunning.value) {
    return {
      text: "同步中",
      cls: "bg-[var(--accent-cobalt-bg)] text-[var(--accent-cobalt)]",
    };
  }
  const p = progressData.value;
  if (!p) {
    return {
      text: "就绪",
      cls: "bg-[var(--surface-subtle)] text-[var(--text-muted)]",
    };
  }
  if (p.status === "cancelled") {
    return {
      text: "已取消",
      cls: "bg-[var(--surface-subtle)] text-[var(--text-muted)]",
    };
  }
  if (p.failedCount > 0) {
    return {
      text: "部分失败",
      cls: "bg-[var(--accent-amber-bg)] text-[var(--accent-amber)]",
    };
  }
  return {
    text: "同步完成",
    cls: "bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]",
  };
});

function openRepo(repoId: string) {
  repoStore.openRepoDetail(repoId);
}

function goBatchHistory() {
  batchStore.syncPanelOpen = false;
  router.push("/batch");
}
</script>

<template>
  <Teleport to="body">
    <Transition name="gp-view">
      <section
        v-if="batchStore.syncPanelOpen"
        class="fixed bottom-9 right-4 z-40 flex w-[440px] max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-elevated)] shadow-[var(--shadow-popover)] backdrop-blur-md"
        aria-label="一键同步进度面板"
      >
        <!-- Header -->
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/55 px-3.5 py-2.5">
          <div class="flex items-center gap-2">
            <RefreshCw
              v-if="isSyncRunning"
              class="h-3.5 w-3.5 animate-spin text-[var(--accent-cobalt)]"
            />
            <AlertTriangle
              v-else-if="(progressData?.failedCount ?? 0) > 0"
              class="h-3.5 w-3.5 text-[var(--accent-amber)]"
            />
            <CheckCircle2
              v-else
              class="h-3.5 w-3.5 text-[var(--accent-pulse)]"
            />
            <span class="text-[12.5px] font-semibold text-[var(--text-primary)]">
              一键同步 Git 仓库
            </span>
            <span
              class="rounded-[var(--radius-pill)] px-1.5 py-0 text-[10px] font-medium"
              :class="statusBadge.cls"
            >
              {{ statusBadge.text }}
            </span>
          </div>

          <button
            type="button"
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            title="收起同步面板"
            @click="batchStore.syncPanelOpen = false"
          >
            <X class="h-3.5 w-3.5" />
          </button>
        </div>

        <!-- Progress Summary -->
        <div v-if="progressData" class="border-b border-[var(--border-subtle)]/70 px-3.5 py-2.5">
          <div class="flex items-center justify-between gap-2 text-[11px]">
            <div class="flex flex-wrap items-center gap-1.5 font-mono tabular-nums">
              <span class="text-[var(--text-secondary)]">
                {{ progressData.completedCount }} / {{ progressData.totalCount }} ({{ progressPercent }}%)
              </span>
              <span class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-pulse)]">
                同步 {{ progressData.succeededCount }}
              </span>
              <span
                v-if="progressData.skippedCount > 0"
                class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[10px] text-[var(--text-muted)]"
              >
                跳过 {{ progressData.skippedCount }}
              </span>
              <span
                v-if="progressData.failedCount > 0"
                class="rounded bg-[var(--accent-crimson-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-crimson)]"
              >
                失败 {{ progressData.failedCount }}
              </span>
            </div>

            <button
              v-if="isSyncRunning"
              type="button"
              class="gp-pressable inline-flex h-6 items-center gap-1 rounded border border-[var(--accent-crimson)]/40 bg-[var(--accent-crimson-bg)]/50 px-2 text-[10.5px] font-medium text-[var(--accent-crimson)]"
              @click="batchStore.cancelActiveJob()"
            >
              <Square class="h-2.5 w-2.5" /> 取消待执行
            </button>
          </div>

          <div class="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[var(--surface-card)]">
            <div
              class="h-full rounded-full bg-[var(--accent-cobalt)] transition-all duration-200"
              :style="{ width: `${progressPercent}%` }"
            />
          </div>
        </div>

        <!-- Per-repo Results -->
        <div class="max-h-[240px] space-y-1 overflow-y-auto px-3 py-2 text-[11px]">
          <div
            v-if="displayItems.length === 0"
            class="py-6 text-center text-[11.5px] text-[var(--text-muted)]"
          >
            {{ isSyncRunning ? "正在并发连接远端并校验本地分支状态..." : "暂无同步记录，点击下方按钮立即开始同步" }}
          </div>
          <div
            v-for="it in displayItems"
            :key="it.id"
            class="flex items-start justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)]/60 bg-[var(--surface-card)]/75 px-2.5 py-1.5"
          >
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-1.5">
                <span
                  class="shrink-0 rounded px-1.5 py-0 font-mono text-[10px]"
                  :class="
                    it.status === 'succeeded'
                      ? 'bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]'
                      : it.status === 'skipped' || it.status === 'cancelled'
                        ? 'bg-[var(--surface-subtle)] text-[var(--text-muted)]'
                        : 'bg-[var(--accent-crimson-bg)] text-[var(--accent-crimson)]'
                  "
                >
                  {{
                    it.status === "succeeded"
                      ? "同步"
                      : it.status === "skipped"
                        ? "跳过"
                        : it.status === "cancelled"
                          ? "取消"
                          : "失败"
                  }}
                </span>
                <button
                  type="button"
                  class="truncate text-left font-semibold text-[var(--text-primary)] hover:text-[var(--accent-cobalt)] hover:underline"
                  @click="openRepo(it.repositoryId)"
                >
                  {{ it.repositoryName }}
                </button>
              </div>
              <div class="mt-0.5 line-clamp-2 text-[10.5px] text-[var(--text-secondary)]" :title="it.message">
                {{ it.message }}
              </div>
            </div>

            <span class="shrink-0 font-mono tabular-nums text-[10px] text-[var(--text-muted)]">
              {{ it.durationMs }}ms
            </span>
          </div>
        </div>

        <!-- Footer Controls -->
        <div class="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-3.5 py-2 text-[11px]">
          <label class="inline-flex cursor-pointer items-center gap-1.5 text-[var(--text-secondary)]">
            <input
              :checked="batchStore.syncRebase"
              type="checkbox"
              class="accent-[var(--accent-cobalt)]"
              @change="batchStore.setSyncRebase(($event.target as HTMLInputElement).checked)"
            />
            <span>分叉时使用 <code class="font-mono text-[10px]">--rebase</code></span>
          </label>

          <div class="flex items-center gap-1.5">
            <button
              v-if="!isSyncRunning && batchStore.lastSyncJob && batchStore.lastSyncJob.failedCount > 0"
              type="button"
              class="gp-pressable inline-flex h-6 items-center gap-1 rounded border border-[var(--accent-amber)]/40 bg-[var(--accent-amber-bg)]/50 px-2 text-[10.5px] font-medium text-[var(--accent-amber)]"
              @click="batchStore.retryFailedItems(batchStore.lastSyncJob, { pullRebase: batchStore.syncRebase })"
            >
              <RotateCcw class="h-3 w-3" />
              重试失败 ({{ batchStore.lastSyncJob.failedCount }})
            </button>
            <button
              v-if="!isSyncRunning"
              type="button"
              class="gp-pressable inline-flex h-6 items-center gap-1 rounded bg-[var(--accent-cobalt)] px-2.5 text-[10.5px] font-medium text-white hover:opacity-90"
              @click="batchStore.oneClickSyncAll()"
            >
              <Download class="h-3 w-3" />
              再次同步全部
            </button>
            <button
              type="button"
              class="inline-flex h-6 items-center gap-0.5 rounded px-1.5 text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              @click="goBatchHistory"
            >
              批量历史 <ArrowRight class="h-3 w-3" />
            </button>
          </div>
        </div>
      </section>
    </Transition>
  </Teleport>
</template>
