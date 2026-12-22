<script setup lang="ts">
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import {
  AlertTriangle,
  ArrowUpRight,
  FolderGit2,
  GitCommitHorizontal,
  Search,
} from "lucide-vue-next";
import RepoRow from "@/components/repo/RepoRow.vue";
import RepoContextMenu from "@/components/repo/RepoContextMenu.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import { useAppStore } from "@/stores/app";
import { useRepositoriesStore } from "@/stores/repositories";
import type { RepoSummary } from "@/types/ipc";

const router = useRouter();
const appStore = useAppStore();
const repoStore = useRepositoriesStore();

const search = ref("");
const sortBy = ref<"last_commit_at" | "last_activity_at" | "last_modified_at">(
  "last_commit_at"
);
const ctxMenu = ref<{ open: boolean; x: number; y: number; repo: RepoSummary | null }>({
  open: false,
  x: 0,
  y: 0,
  repo: null,
});

function openContextMenu(e: MouseEvent, repo: RepoSummary) {
  ctxMenu.value = { open: true, x: e.clientX, y: e.clientY, repo };
}

const filteredRecent = computed(() => {
  const list = [...repoStore.dashboard.recentRepositories];
  const q = search.value.trim().toLowerCase();
  const filtered = q
    ? list.filter(
        (r) =>
          r.name.toLowerCase().includes(q) ||
          (r.customName || "").toLowerCase().includes(q) ||
          r.rootPath.toLowerCase().includes(q) ||
          (r.status.currentBranch || "").toLowerCase().includes(q) ||
          (r.status.latestCommitMessage || "").toLowerCase().includes(q)
      )
    : list;

  return filtered.sort((a, b) => {
    if (a.isPinned !== b.isPinned) return a.isPinned ? -1 : 1;
    const ka =
      sortBy.value === "last_activity_at"
        ? a.lastActivityAt || a.lastCommitAt || ""
        : sortBy.value === "last_modified_at"
          ? a.lastModifiedAt || a.lastActivityAt || ""
          : a.lastCommitAt || a.lastActivityAt || "";
    const kb =
      sortBy.value === "last_activity_at"
        ? b.lastActivityAt || b.lastCommitAt || ""
        : sortBy.value === "last_modified_at"
          ? b.lastModifiedAt || b.lastActivityAt || ""
          : b.lastCommitAt || b.lastActivityAt || "";
    return kb.localeCompare(ka);
  });
});

function goWithFilter(statusFilter: string) {
  repoStore.loadRepositories({ statusFilter, groupId: null });
  router.push("/repositories");
}
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full">
    <div class="w-full space-y-[var(--gp-section-gap)] p-[var(--gp-page-p)]">
    <!-- KPI Strip -->
    <section class="grid grid-cols-2 gap-3 @min-[760px]:grid-cols-4">
      <button
        type="button"
        class="gp-pressable rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)] text-left hover:border-[var(--border-strong)]"
        @click="goWithFilter('all')"
      >
        <div class="flex items-center justify-between text-[12px] text-[var(--text-secondary)]">
          <span>本地仓库</span>
          <FolderGit2 class="h-4 w-4 text-[var(--text-muted)]" />
        </div>
        <div class="mt-2 font-mono text-[26px] font-semibold leading-tight tracking-[-0.02em] tabular-nums text-[var(--text-primary)]">
          {{ repoStore.dashboard.totalRepositories }}
        </div>
      </button>

      <button
        type="button"
        class="gp-pressable rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)] text-left hover:border-[var(--border-strong)]"
        @click="router.push('/activity')"
      >
        <div class="flex items-center justify-between text-[12px] text-[var(--text-secondary)]">
          <span>今日提交</span>
          <GitCommitHorizontal class="h-4 w-4 text-[var(--accent-cobalt)]" />
        </div>
        <div class="mt-2 font-mono text-[26px] font-semibold leading-tight tracking-[-0.02em] tabular-nums text-[var(--accent-cobalt)]">
          {{ repoStore.dashboard.todayCommits }}
        </div>
      </button>

      <button
        type="button"
        class="gp-pressable rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)] text-left hover:border-[var(--border-strong)]"
        @click="router.push('/pending')"
      >
        <div class="flex items-center justify-between text-[12px] text-[var(--text-secondary)]">
          <span>未提交</span>
          <AlertTriangle class="h-4 w-4 text-[var(--accent-amber)]" />
        </div>
        <div class="mt-2 font-mono text-[26px] font-semibold leading-tight tracking-[-0.02em] tabular-nums text-[var(--accent-amber)]">
          {{ repoStore.dashboard.dirtyRepositories }}
        </div>
      </button>

      <button
        type="button"
        class="gp-pressable rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)] text-left hover:border-[var(--border-strong)]"
        @click="goWithFilter('unpushed')"
      >
        <div class="flex items-center justify-between text-[12px] text-[var(--text-secondary)]">
          <span>待推送</span>
          <ArrowUpRight class="h-4 w-4 text-[var(--accent-pulse)]" />
        </div>
        <div class="mt-2 font-mono text-[26px] font-semibold leading-tight tracking-[-0.02em] tabular-nums text-[var(--accent-pulse)]">
          {{ repoStore.dashboard.unpushedRepositories }}
        </div>
      </button>
    </section>

    <!-- Recent Activity Header -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]">
      <div class="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] px-4 py-3">
        <div>
          <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">最近活动仓库</h2>
          <p class="text-[11.5px] text-[var(--text-muted)]">
            快速感知 AI 与 IDE 最近修改、提交或切换分支的本地项目
          </p>
        </div>

        <div class="flex items-center gap-2">
          <div class="relative">
            <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              v-model="search"
              type="text"
              placeholder="搜索项目、分支、提交记录..."
              class="h-7 w-56 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/60 pl-8 pr-2.5 text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent-cobalt)] focus:outline-none"
            />
          </div>

          <select
            v-model="sortBy"
            class="gp-select"
          >
            <option value="last_commit_at">按最后提交时间</option>
            <option value="last_activity_at">按最后活动时间</option>
            <option value="last_modified_at">按最后修改时间</option>
          </select>
        </div>
      </div>

      <div class="p-2">
        <EmptyState
          v-if="filteredRecent.length === 0"
          title="暂未发现纳管仓库"
          description="请前往「偏好设置 → 扫描根目录」添加代码目录并执行扫描。"
          action-label="前往偏好设置"
          @action="router.push('/settings')"
        />
        <div v-else class="divide-y divide-[var(--border-subtle)]/40">
          <RepoRow
            v-for="repo in filteredRecent"
            :key="repo.id"
            :repo="repo"
            :sort-by="sortBy"
            :selected="repoStore.selectedRepoId === repo.id"
            @select="(r) => repoStore.openRepoDetail(r.id)"
            @toggle-favorite="(r) => repoStore.toggleFavorite(r)"
            @toggle-pinned="(r) => repoStore.togglePinned(r)"
            @contextmenu="openContextMenu"
          />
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
