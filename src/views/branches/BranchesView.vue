<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { ArrowDown, ArrowUp, GitBranch, Search, Sparkles } from "lucide-vue-next";
import EmptyState from "@/components/common/EmptyState.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useBranchesStore } from "@/stores/branches";
import { useRepositoriesStore } from "@/stores/repositories";

const branchStore = useBranchesStore();
const repoStore = useRepositoriesStore();

const search = ref(branchStore.query.search || "");

let timer: number | null = null;
watch(search, (val) => {
  if (timer) window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    branchStore.loadBranches({ search: val });
  }, 180);
});

onMounted(() => {
  branchStore.loadBranches();
});
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full">
    <div class="mx-auto max-w-[1160px] space-y-4 p-5">
    <div class="flex flex-wrap items-center justify-between gap-2.5">
      <div class="flex flex-wrap items-center gap-1.5">
        <button
          v-for="f in [
            { id: 'all', label: '全部分支' },
            { id: 'ahead', label: '领先待推' },
            { id: 'behind', label: '落后待拉' },
            { id: 'no_upstream', label: '未设上游' },
            { id: 'agent', label: 'AI 分支特征' },
          ] as const"
          :key="f.id"
          type="button"
          class="gp-pressable rounded-[var(--radius-pill)] px-2.5 py-1 text-[12px] font-medium transition-colors"
          :class="
            branchStore.query.filter === f.id
              ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'
          "
          @click="branchStore.loadBranches({ filter: f.id })"
        >
          {{ f.label }}
        </button>

        <label class="ml-2 inline-flex cursor-pointer items-center gap-1.5 text-[12px] text-[var(--text-secondary)]">
          <input
            type="checkbox"
            :checked="branchStore.query.includeRemote"
            class="accent-[var(--accent-cobalt)]"
            @change="
              (e) =>
                branchStore.loadBranches({
                  includeRemote: (e.target as HTMLInputElement).checked,
                })
            "
          />
          显示远程跟踪分支
        </label>
      </div>

      <div class="relative">
        <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
        <input
          v-model="search"
          type="text"
          placeholder="搜索分支名或仓库..."
          class="h-7 w-56 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] pl-8 pr-2.5 text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent-cobalt)] focus:outline-none"
        />
      </div>
    </div>

    <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]">
      <EmptyState
        v-if="!branchStore.loadingBranches && branchStore.branches.length === 0"
        :icon="GitBranch"
        title="没有匹配的分支记录"
        description="切换上方过滤条件或先扫描你的本地 Git 仓库。"
      />

      <div v-else class="divide-y divide-[var(--border-subtle)]/50">
        <button
          v-for="b in branchStore.branches"
          :key="b.id"
          type="button"
          class="flex w-full items-center justify-between gap-3 px-4 py-2.5 text-left transition-colors hover:bg-[var(--surface-hover)]"
          @click="repoStore.openRepoDetail(b.repositoryId)"
        >
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-2">
              <GitBranch
                class="h-3.5 w-3.5 shrink-0"
                :class="b.isCurrent ? 'text-[var(--accent-pulse)]' : 'text-[var(--text-muted)]'"
              />
              <span class="font-mono text-[12.5px] font-semibold text-[var(--text-primary)]">
                {{ b.name }}
              </span>
              <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[11px] text-[var(--text-secondary)]">
                {{ b.repositoryName }}
              </span>
              <span
                v-if="b.isCurrent"
                class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] font-medium text-[var(--accent-pulse)]"
              >
                当前
              </span>
              <span
                v-if="b.agentHint"
                class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-cobalt-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-cobalt)]"
              >
                <Sparkles class="h-2.5 w-2.5" />
                {{ b.agentHint }}
              </span>
            </div>
            <div class="mt-0.5 truncate text-[11.5px] text-[var(--text-muted)]">
              {{ b.lastCommitSubject || "暂无提交记录" }}
            </div>
          </div>

          <div class="flex shrink-0 items-center gap-3 tabular-nums text-[11.5px]">
            <span class="font-mono text-[var(--text-muted)]">
              {{ b.upstream || "未设置上游" }}
            </span>
            <span v-if="b.ahead > 0" class="inline-flex items-center text-[var(--accent-cobalt)]">
              <ArrowUp class="h-3 w-3" />{{ b.ahead }}
            </span>
            <span v-if="b.behind > 0" class="inline-flex items-center text-[var(--accent-amber)]">
              <ArrowDown class="h-3 w-3" />{{ b.behind }}
            </span>
            <span class="w-[74px] text-right text-[var(--text-muted)]">
              {{ formatRelativeTime(b.lastCommitAt) }}
            </span>
          </div>
        </button>
      </div>
    </div>
    </div>
  </div>
</template>
