<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import {
  AlertTriangle,
  ArrowUpRight,
  CheckCircle2,
  CircleDot,
  RefreshCw,
  Trash2,
} from "lucide-vue-next";
import RepoRow from "@/components/repo/RepoRow.vue";
import RepoContextMenu from "@/components/repo/RepoContextMenu.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import { useRepositoriesStore } from "@/stores/repositories";
import type { RepoSummary } from "@/types/ipc";

const router = useRouter();
const repoStore = useRepositoriesStore();
const refreshingId = ref<string | null>(null);
const ctxMenu = ref<{ open: boolean; x: number; y: number; repo: RepoSummary | null }>({
  open: false,
  x: 0,
  y: 0,
  repo: null,
});

function openContextMenu(e: MouseEvent, repo: RepoSummary) {
  ctxMenu.value = { open: true, x: e.clientX, y: e.clientY, repo };
}

async function quickRefresh(repoId: string) {
  refreshingId.value = repoId;
  try {
    await repoStore.refreshSingleRepo(repoId);
  } finally {
    refreshingId.value = null;
  }
}

onMounted(() => {
  repoStore.loadPending();
});
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full">
    <div class="mx-auto max-w-[1120px] space-y-[var(--gp-section-gap)] p-[var(--gp-page-p)]">
    <EmptyState
      v-if="
        repoStore.pending.dirty.length === 0 &&
        repoStore.pending.unpushed.length === 0 &&
        repoStore.pending.anomalies.length === 0
      "
      :icon="CheckCircle2"
      title="所有项目均已清理完毕"
      description="当前没有未提交变更、未推送本地分支或合并冲突异常。"
    />

    <!-- Section 1: Anomalies -->
    <section
      v-if="repoStore.pending.anomalies.length > 0"
      class="rounded-[var(--radius-card)] border border-[var(--accent-crimson)]/40 bg-[var(--surface-card)]"
    >
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] px-4 py-2.5">
        <div>
          <div class="flex items-center gap-2 text-[13px] font-semibold text-[var(--accent-crimson)]">
            <AlertTriangle class="h-4 w-4" />
            <span>异常状态（冲突 / Detached / 合并变基 / 失效路径）</span>
          </div>
          <p class="mt-0.5 text-[11px] text-[var(--text-muted)]">
            风险提示：Detached HEAD 下提交易成游离引用；未解决冲突或未完成合并/变基会阻塞后续切换与同步。
          </p>
        </div>
        <span class="font-mono tabular-nums text-[12px] text-[var(--text-muted)]">
          {{ repoStore.pending.anomalies.length }} 项
        </span>
      </div>
      <div class="divide-y divide-[var(--border-subtle)]/40 p-2">
        <div
          v-for="r in repoStore.pending.anomalies"
          :key="r.id"
          class="flex items-center gap-2"
        >
          <div class="min-w-0 flex-1">
            <RepoRow
              :repo="r"
              sort-by="last_activity_at"
              :selected="repoStore.selectedRepoId === r.id"
              @select="(item) => repoStore.openRepoDetail(item.id)"
              @toggle-favorite="(item) => repoStore.toggleFavorite(item)"
              @toggle-pinned="(item) => repoStore.togglePinned(item)"
              @contextmenu="openContextMenu"
            />
          </div>
          <div class="flex shrink-0 items-center gap-1 pr-2">
            <button
              type="button"
              class="gp-pressable rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              @click="quickRefresh(r.id)"
            >
              <RefreshCw class="inline h-3 w-3" :class="{ 'animate-spin': refreshingId === r.id }" />
              重检
            </button>
            <button
              type="button"
              class="gp-pressable rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              @click="router.push(`/repositories/${r.id}`)"
            >
              处理详情
            </button>
            <button
              type="button"
              class="gp-pressable rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-1 text-[11px] text-[var(--accent-crimson)] hover:bg-[var(--accent-crimson-bg)]/40"
              title="清理记录或删除仓库"
              @click="repoStore.openDeleteModal(r)"
            >
              <Trash2 class="inline h-3 w-3" />
              清理/删除
            </button>
          </div>
        </div>
      </div>
    </section>

    <!-- Section 2: Dirty Workspaces -->
    <section
      v-if="repoStore.pending.dirty.length > 0"
      class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
    >
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] px-4 py-2.5">
        <div>
          <div class="flex items-center gap-2 text-[13px] font-semibold text-[var(--accent-amber)]">
            <CircleDot class="h-4 w-4" />
            <span>存在未提交修改的仓库</span>
          </div>
          <p class="mt-0.5 text-[11px] text-[var(--text-muted)]">
            提醒：包含已暂存、未暂存或未跟踪文件，建议在外部 IDE 或终端核对并尽快提交，防止 AI 工具后续覆盖改动。
          </p>
        </div>
        <span class="font-mono tabular-nums text-[12px] text-[var(--text-muted)]">
          {{ repoStore.pending.dirty.length }} 项
        </span>
      </div>
      <div class="divide-y divide-[var(--border-subtle)]/40 p-2">
        <div
          v-for="r in repoStore.pending.dirty"
          :key="r.id"
          class="flex items-center gap-2"
        >
          <div class="min-w-0 flex-1">
            <RepoRow
              :repo="r"
              sort-by="last_modified_at"
              :selected="repoStore.selectedRepoId === r.id"
              @select="(item) => repoStore.openRepoDetail(item.id)"
              @toggle-favorite="(item) => repoStore.toggleFavorite(item)"
              @toggle-pinned="(item) => repoStore.togglePinned(item)"
            />
          </div>
          <div class="flex shrink-0 items-center gap-1 pr-2">
            <button
              type="button"
              class="gp-pressable rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              @click="quickRefresh(r.id)"
            >
              刷新
            </button>
            <button
              type="button"
              class="gp-pressable rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              @click="router.push(`/repositories/${r.id}`)"
            >
              详情
            </button>
          </div>
        </div>
      </div>
    </section>

    <!-- Section 3: Unpushed Commits -->
    <section
      v-if="repoStore.pending.unpushed.length > 0"
      class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
    >
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] px-4 py-2.5">
        <div>
          <div class="flex items-center gap-2 text-[13px] font-semibold text-[var(--accent-cobalt)]">
            <ArrowUpRight class="h-4 w-4" />
            <span>本地领先上游、待推送的仓库</span>
          </div>
          <p class="mt-0.5 text-[11px] text-[var(--text-muted)]">
            说明：本地存在尚未推送至上游跟踪分支的提交（先执行 Fetch 可核对远端是否有新冲突提交）。
          </p>
        </div>
        <span class="font-mono tabular-nums text-[12px] text-[var(--text-muted)]">
          {{ repoStore.pending.unpushed.length }} 项
        </span>
      </div>
      <div class="divide-y divide-[var(--border-subtle)]/40 p-2">
        <div
          v-for="r in repoStore.pending.unpushed"
          :key="r.id"
          class="flex items-center gap-2"
        >
          <div class="min-w-0 flex-1">
            <RepoRow
              :repo="r"
              sort-by="last_commit_at"
              :selected="repoStore.selectedRepoId === r.id"
              @select="(item) => repoStore.openRepoDetail(item.id)"
              @toggle-favorite="(item) => repoStore.toggleFavorite(item)"
              @toggle-pinned="(item) => repoStore.togglePinned(item)"
            />
          </div>
          <div class="flex shrink-0 items-center gap-1 pr-2">
            <button
              type="button"
              class="gp-pressable rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              :disabled="repoStore.fetchingRemote"
              @click="repoStore.fetchSingleRepo(r.id)"
            >
              Fetch 检查
            </button>
            <button
              type="button"
              class="gp-pressable rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              @click="router.push(`/repositories/${r.id}`)"
            >
              详情
            </button>
          </div>
        </div>
      </div>
    </section>
    </div>

    <RepoContextMenu
      :open="ctxMenu.open"
      :x="ctxMenu.x"
      :y="ctxMenu.y"
      :repo="ctxMenu.repo"
      @close="ctxMenu.open = false"
    />
  </div>
</template>
