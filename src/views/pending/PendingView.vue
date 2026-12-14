<script setup lang="ts">
import { onMounted } from "vue";
import { AlertTriangle, ArrowUpRight, CheckCircle2, CircleDot } from "lucide-vue-next";
import RepoRow from "@/components/repo/RepoRow.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import { useRepositoriesStore } from "@/stores/repositories";

const repoStore = useRepositoriesStore();

onMounted(() => {
  repoStore.loadPending();
});
</script>

<template>
  <div class="gp-scroll h-full w-full">
    <div class="mx-auto max-w-[1120px] space-y-5 p-5">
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
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-2.5">
        <div class="flex items-center gap-2 text-[13px] font-semibold text-[var(--accent-crimson)]">
          <AlertTriangle class="h-4 w-4" />
          <span>异常状态（冲突 / Detached / 合并变基 / 失效路径）</span>
        </div>
        <span class="font-mono tabular-nums text-[12px] text-[var(--text-muted)]">
          {{ repoStore.pending.anomalies.length }}
        </span>
      </div>
      <div class="p-2">
        <RepoRow
          v-for="r in repoStore.pending.anomalies"
          :key="r.id"
          :repo="r"
          sort-by="last_activity_at"
          :selected="repoStore.selectedRepoId === r.id"
          @select="(item) => repoStore.openRepoDetail(item.id)"
          @toggle-favorite="(item) => repoStore.toggleFavorite(item)"
          @toggle-pinned="(item) => repoStore.togglePinned(item)"
        />
      </div>
    </section>

    <!-- Section 2: Dirty Workspaces -->
    <section
      v-if="repoStore.pending.dirty.length > 0"
      class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
    >
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-2.5">
        <div class="flex items-center gap-2 text-[13px] font-semibold text-[var(--accent-amber)]">
          <CircleDot class="h-4 w-4" />
          <span>存在未提交修改的仓库</span>
        </div>
        <span class="font-mono tabular-nums text-[12px] text-[var(--text-muted)]">
          {{ repoStore.pending.dirty.length }}
        </span>
      </div>
      <div class="p-2">
        <RepoRow
          v-for="r in repoStore.pending.dirty"
          :key="r.id"
          :repo="r"
          sort-by="last_modified_at"
          :selected="repoStore.selectedRepoId === r.id"
          @select="(item) => repoStore.openRepoDetail(item.id)"
          @toggle-favorite="(item) => repoStore.toggleFavorite(item)"
          @toggle-pinned="(item) => repoStore.togglePinned(item)"
        />
      </div>
    </section>

    <!-- Section 3: Unpushed Commits -->
    <section
      v-if="repoStore.pending.unpushed.length > 0"
      class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
    >
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-2.5">
        <div class="flex items-center gap-2 text-[13px] font-semibold text-[var(--accent-cobalt)]">
          <ArrowUpRight class="h-4 w-4" />
          <span>本地领先上游、待推送的仓库</span>
        </div>
        <span class="font-mono tabular-nums text-[12px] text-[var(--text-muted)]">
          {{ repoStore.pending.unpushed.length }}
        </span>
      </div>
      <div class="p-2">
        <RepoRow
          v-for="r in repoStore.pending.unpushed"
          :key="r.id"
          :repo="r"
          sort-by="last_commit_at"
          :selected="repoStore.selectedRepoId === r.id"
          @select="(item) => repoStore.openRepoDetail(item.id)"
          @toggle-favorite="(item) => repoStore.toggleFavorite(item)"
          @toggle-pinned="(item) => repoStore.togglePinned(item)"
        />
      </div>
    </section>
    </div>
  </div>
</template>
