<script setup lang="ts">
import { onMounted } from "vue";
import { Layers, Lock, Sparkles } from "lucide-vue-next";
import EmptyState from "@/components/common/EmptyState.vue";
import QuickOpenMenu from "@/components/common/QuickOpenMenu.vue";
import { useBranchesStore } from "@/stores/branches";
import { useRepositoriesStore } from "@/stores/repositories";

const branchStore = useBranchesStore();
const repoStore = useRepositoriesStore();

onMounted(() => {
  branchStore.loadWorktrees();
});
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full">
    <div class="mx-auto max-w-[1160px] space-y-[var(--gp-section-gap)] p-[var(--gp-page-p)]">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h2 class="text-[14px] font-semibold text-[var(--text-primary)]">
          Git Worktree 多工作区总览
        </h2>
        <p class="text-[12px] text-[var(--text-secondary)]">
          自动关联同一共享 `.git` 仓库的独立工作区，识别 Codex / Claude Code / Antigravity 等工具创建的并行分支目录
        </p>
      </div>

      <label class="inline-flex cursor-pointer items-center gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-3 py-1.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]">
        <input
          v-model="branchStore.onlyExtraWorktrees"
          type="checkbox"
          @change="branchStore.loadWorktrees()"
        />
        <span>仅看含附加 Worktree 的项目</span>
      </label>
    </div>

    <EmptyState
      v-if="!branchStore.loadingWorktrees && branchStore.worktreeGroups.length === 0"
      :icon="Layers"
      :title="branchStore.onlyExtraWorktrees ? '当前没有检测到附加 Worktree' : '暂未发现 Worktree 数据'"
      :description="branchStore.onlyExtraWorktrees ? '所有已纳管仓库目前仅有一个主工作区。如有 AI 创建了并行工作区，重新扫描即可自动关联；或取消勾选上方开关查看主工作区。' : '扫描仓库后，主工作区和独立附加 Worktree 会在此按仓库聚合展示。'"
    />

    <div v-else class="space-y-[var(--gp-section-gap)]">
      <section
        v-for="group in branchStore.worktreeGroups"
        :key="group.commonGitDir"
        class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
      >
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-2.5">
          <button
            type="button"
            class="flex items-center gap-2 text-[13px] font-semibold text-[var(--text-primary)] hover:text-[var(--accent-cobalt)]"
            @click="repoStore.openRepoDetail(group.repositoryId)"
          >
            <Layers class="h-4 w-4 text-[var(--accent-cobalt)]" />
            <span>{{ group.repositoryName }}</span>
            <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 font-mono text-[11px] font-normal text-[var(--text-muted)]">
              {{ group.items.length }} 个工作区
            </span>
          </button>
          <span class="hidden max-w-[420px] truncate font-mono text-[11px] text-[var(--text-muted)] @min-[720px]:inline">
            {{ group.commonGitDir }}
          </span>
        </div>

        <div class="divide-y divide-[var(--border-subtle)]/50">
          <div
            v-for="wt in group.items"
            :key="wt.id"
            class="flex items-center justify-between gap-3 px-4 py-2.5"
          >
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <span class="font-mono text-[12.5px] font-medium text-[var(--text-primary)]">
                  {{ wt.branch || (wt.isDetached ? "Detached HEAD" : "Bare") }}
                </span>
                <span
                  v-if="wt.isMain"
                  class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[10px] text-[var(--text-secondary)]"
                >
                  主工作区
                </span>
                <span
                  v-if="wt.agentHint"
                  class="inline-flex items-center gap-1 rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] font-medium text-[var(--accent-pulse)]"
                >
                  <Sparkles class="h-2.5 w-2.5" />
                  {{ wt.agentHint }}
                </span>
                <span
                  v-if="wt.isLocked"
                  class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-amber-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-amber)]"
                >
                  <Lock class="h-2.5 w-2.5" />
                  已锁定
                </span>
                <span
                  v-if="wt.dirtyCount > 0"
                  class="rounded bg-[var(--accent-amber-bg)] px-1.5 py-0 font-mono tabular-nums text-[10px] text-[var(--accent-amber)]"
                >
                  {{ wt.dirtyCount }} 项未提交
                </span>
              </div>
              <div class="gp-path-text mt-0.5 truncate font-mono text-[11px] selectable">
                {{ wt.worktreePath }}
              </div>
            </div>

            <div class="flex shrink-0 items-center gap-2">
              <QuickOpenMenu :repo-path="wt.worktreePath" />
            </div>
          </div>
        </div>
      </section>
    </div>
    </div>
  </div>
</template>
