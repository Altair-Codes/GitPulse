<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useVirtualizer } from "@tanstack/vue-virtual";
import { FolderPlus, Search } from "lucide-vue-next";
import RepoRow from "@/components/repo/RepoRow.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import { useRepositoriesStore } from "@/stores/repositories";
import { useAppStore } from "@/stores/app";

const appStore = useAppStore();
const repoStore = useRepositoriesStore();

const scrollContainerRef = ref<HTMLElement | null>(null);
const searchInput = ref(repoStore.activeQuery.search || "");
const newGroupName = ref("");
const addingGroup = ref(false);

let searchTimer: number | null = null;
watch(searchInput, (val) => {
  if (searchTimer) window.clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => {
    repoStore.loadRepositories({ search: val });
  }, 180);
});

const list = computed(() => repoStore.repositories);

const rowVirtualizer = useVirtualizer(
  computed(() => ({
    count: list.value.length,
    getScrollElement: () => scrollContainerRef.value,
    estimateSize: () => 58,
    overscan: 10,
  }))
);

const virtualRows = computed(() => rowVirtualizer.value.getVirtualItems());
const totalSize = computed(() => rowVirtualizer.value.getTotalSize());

async function submitGroup() {
  const name = newGroupName.value.trim();
  if (!name) return;
  await repoStore.createGroup(name);
  newGroupName.value = "";
  addingGroup.value = false;
}

onMounted(() => {
  if (repoStore.repositories.length === 0) {
    repoStore.loadRepositories();
  }
});
</script>

<template>
  <div class="flex h-full flex-col p-5">
    <!-- Filter Toolbar -->
    <div class="mb-3 flex flex-wrap items-center justify-between gap-2.5">
      <div class="flex flex-wrap items-center gap-1.5">
        <button
          v-for="tab in [
            { id: 'all', label: '全部' },
            { id: 'dirty', label: '未提交' },
            { id: 'unpushed', label: '待推送' },
            { id: 'anomaly', label: '异常' },
            { id: 'favorite', label: '收藏' },
          ]"
          :key="tab.id"
          type="button"
          class="gp-pressable rounded-[var(--radius-pill)] px-2.5 py-1 text-[12px] font-medium transition-colors"
          :class="
            repoStore.activeQuery.statusFilter === tab.id
              ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'
          "
          @click="repoStore.loadRepositories({ statusFilter: tab.id })"
        >
          {{ tab.label }}
        </button>

        <span class="mx-1 h-4 w-px bg-[var(--border-subtle)]" />

        <select
          :value="repoStore.activeQuery.groupId || ''"
          class="h-7 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-[12px] text-[var(--text-secondary)] focus:outline-none"
          @change="
            (e) =>
              repoStore.loadRepositories({
                groupId: (e.target as HTMLSelectElement).value || null,
              })
          "
        >
          <option value="">全部分组</option>
          <option v-for="g in repoStore.groups" :key="g.id" :value="g.id">
            {{ g.name }} ({{ g.repoCount }})
          </option>
        </select>

        <select
          :value="repoStore.activeQuery.repoType || 'all'"
          class="h-7 rounded-[var(--radius-pill)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-[12px] text-[var(--text-secondary)] focus:outline-none"
          @change="
            (e) =>
              repoStore.loadRepositories({
                repoType: (e.target as HTMLSelectElement).value,
              })
          "
        >
          <option value="all">全部类型</option>
          <option value="normal">普通仓库</option>
          <option value="worktree">Worktree</option>
          <option value="submodule">Submodule</option>
          <option value="nested">嵌套仓库</option>
          <option value="bare">Bare 仓库</option>
          <option value="unborn">未提交空库</option>
        </select>
      </div>

      <div class="flex items-center gap-2">
        <div class="relative">
          <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
          <input
            v-model="searchInput"
            type="text"
            placeholder="过滤仓库、分支、路径..."
            class="h-7 w-52 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] pl-8 pr-2.5 text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent-cobalt)] focus:outline-none"
          />
        </div>

        <select
          :value="repoStore.activeQuery.sortBy || 'last_commit_at'"
          class="h-7 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-[12px] text-[var(--text-secondary)] focus:outline-none"
          @change="
            (e) =>
              repoStore.loadRepositories({
                sortBy: (e.target as HTMLSelectElement).value as any,
              })
          "
        >
          <option value="last_commit_at">提交时间 ↓</option>
          <option value="last_activity_at">活动时间 ↓</option>
          <option value="last_modified_at">修改时间 ↓</option>
          <option value="name">名称 A-Z</option>
        </select>

        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
          @click="addingGroup = !addingGroup"
        >
          <FolderPlus class="h-3.5 w-3.5" />
          新建分组
        </button>
      </div>
    </div>

    <div
      v-if="addingGroup"
      class="mb-3 flex items-center gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-3 py-2"
    >
      <input
        v-model="newGroupName"
        type="text"
        placeholder="输入分组名称..."
        class="h-7 flex-1 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[12px] text-[var(--text-primary)] focus:outline-none"
        @keydown.enter="submitGroup"
      />
      <button
        type="button"
        class="gp-pressable rounded bg-[var(--accent-cobalt)] px-3 py-1 text-[12px] text-white"
        @click="submitGroup"
      >
        创建
      </button>
    </div>

    <!-- Virtualized Repository List (500+ ready) -->
    <div
      ref="scrollContainerRef"
      class="gp-scroll min-h-0 flex-1 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-2"
    >
      <EmptyState
        v-if="!repoStore.loadingList && list.length === 0"
        title="没有符合条件的仓库"
        description="尝试切换筛选条件，或重新扫描配置的项目目录。"
        action-label="重新扫描"
        @action="appStore.triggerScan()"
      />

      <div
        v-else
        class="relative w-full"
        :style="{ height: `${totalSize}px` }"
      >
        <div
          v-for="vRow in virtualRows"
          :key="list[vRow.index].id"
          class="absolute left-0 top-0 w-full"
          :style="{
            transform: `translateY(${vRow.start}px)`,
          }"
        >
          <RepoRow
            :repo="list[vRow.index]"
            :sort-by="repoStore.activeQuery.sortBy"
            :selected="repoStore.selectedRepoId === list[vRow.index].id"
            @select="(r) => repoStore.openRepoDetail(r.id)"
            @toggle-favorite="(r) => repoStore.toggleFavorite(r)"
            @toggle-pinned="(r) => repoStore.togglePinned(r)"
          />
        </div>
      </div>
    </div>
  </div>
</template>
