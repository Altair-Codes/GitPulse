<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useVirtualizer } from "@tanstack/vue-virtual";
import { FolderPlus, LayoutGrid, List, RefreshCw, Search, SlidersHorizontal, Table2 } from "lucide-vue-next";
import RepoRow from "@/components/repo/RepoRow.vue";
import RepoTableView, { type TableColumnsConfig } from "@/components/repo/RepoTableView.vue";
import RepoCardView from "@/components/repo/RepoCardView.vue";
import RepoContextMenu from "@/components/repo/RepoContextMenu.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import { useRepositoriesStore } from "@/stores/repositories";
import { useAppStore } from "@/stores/app";
import { useDensity } from "@/composables/useDensity";
import type { RepoListQuery, RepoSummary } from "@/types/ipc";

type ViewMode = "table" | "list" | "card";

function loadViewMode(): ViewMode {
  const saved = typeof localStorage !== "undefined" ? localStorage.getItem("gp-repo-view-mode") : null;
  if (saved === "table" || saved === "list" || saved === "card") return saved;
  return "table";
}

function loadColumnsConfig(): TableColumnsConfig {
  try {
    const raw = typeof localStorage !== "undefined" ? localStorage.getItem("gp-table-cols") : null;
    if (raw) return { path: true, tags: true, branch: true, dirty: true, sync: true, fetch: true, time: true, ...JSON.parse(raw) };
  } catch {
    // ignore invalid json
  }
  return { path: true, tags: true, branch: true, dirty: true, sync: true, fetch: true, time: true };
}

const appStore = useAppStore();
const repoStore = useRepositoriesStore();
const { layoutDensity, densityMetrics } = useDensity();

const viewMode = ref<ViewMode>(loadViewMode());
const showColMenu = ref(false);
const columns = ref<TableColumnsConfig>(loadColumnsConfig());
const scrollContainerRef = ref<HTMLElement | null>(null);
const searchInput = ref(repoStore.activeQuery.search || "");
const newGroupName = ref("");
const addingGroup = ref(false);
const ctxMenu = ref<{ open: boolean; x: number; y: number; repo: RepoSummary | null }>({
  open: false,
  x: 0,
  y: 0,
  repo: null,
});

function openContextMenu(e: MouseEvent, repo: RepoSummary) {
  ctxMenu.value = { open: true, x: e.clientX, y: e.clientY, repo };
}

function setViewMode(mode: ViewMode) {
  viewMode.value = mode;
  if (typeof localStorage !== "undefined") {
    localStorage.setItem("gp-repo-view-mode", mode);
  }
}

function toggleColumn(key: keyof TableColumnsConfig) {
  columns.value[key] = !columns.value[key];
  if (typeof localStorage !== "undefined") {
    localStorage.setItem("gp-table-cols", JSON.stringify(columns.value));
  }
}

function handleSort(sortBy: NonNullable<RepoListQuery["sortBy"]>) {
  repoStore.loadRepositories({ sortBy });
}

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
    estimateSize: () => densityMetrics.value.listRowEstimate,
    overscan: 10,
  }))
);

watch(
  layoutDensity,
  () => {
    rowVirtualizer.value.measure();
  },
  { flush: "post" }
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
  <div class="flex min-h-0 flex-1 flex-col">
    <!-- Filter Toolbar -->
    <div class="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] px-[var(--gp-toolbar-px)] py-[var(--gp-toolbar-py)]">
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
          class="gp-select"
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
          :value="repoStore.activeQuery.tagId || ''"
          class="gp-select max-w-[130px]"
          @change="
            (e) =>
              repoStore.loadRepositories({
                tagId: (e.target as HTMLSelectElement).value || null,
              })
          "
        >
          <option value="">全部标签</option>
          <option v-for="t in repoStore.tags" :key="t.id" :value="t.id">
            {{ t.name }}
          </option>
        </select>

        <select
          :value="repoStore.activeQuery.repoType || 'all'"
          class="gp-select"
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
            class="h-[var(--gp-control-h)] w-52 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] pl-8 pr-2.5 text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent-cobalt)] focus:outline-none"
          />
        </div>

        <select
          :value="repoStore.activeQuery.sortBy || 'last_commit_at'"
          class="gp-select"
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
          class="gp-pressable inline-flex h-[var(--gp-control-h)] items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
          @click="addingGroup = !addingGroup"
        >
          <FolderPlus class="h-3.5 w-3.5" />
          新建分组
        </button>

        <!-- View Mode Switcher -->
        <div class="flex items-center rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-0.5">
          <button
            type="button"
            class="rounded-[5px] p-1 transition-colors"
            :class="viewMode === 'table' ? 'bg-[var(--surface-active)] text-[var(--text-primary)]' : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'"
            title="紧凑表格视图"
            @click="setViewMode('table')"
          >
            <Table2 class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            class="rounded-[5px] p-1 transition-colors"
            :class="viewMode === 'list' ? 'bg-[var(--surface-active)] text-[var(--text-primary)]' : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'"
            title="紧凑列表视图"
            @click="setViewMode('list')"
          >
            <List class="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            class="rounded-[5px] p-1 transition-colors"
            :class="viewMode === 'card' ? 'bg-[var(--surface-active)] text-[var(--text-primary)]' : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'"
            title="卡片网格视图"
            @click="setViewMode('card')"
          >
            <LayoutGrid class="h-3.5 w-3.5" />
          </button>
        </div>

        <!-- Column Config Popover (Table Mode) -->
        <div v-if="viewMode === 'table'" class="relative">
          <button
            type="button"
            class="gp-pressable inline-flex h-[var(--gp-control-h)] w-[var(--gp-control-h)] items-center justify-center rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
            title="配置显示列"
            @click="showColMenu = !showColMenu"
          >
            <SlidersHorizontal class="h-3.5 w-3.5" />
          </button>
          <div
            v-if="showColMenu"
            class="absolute right-0 top-[calc(var(--gp-control-h)+4px)] z-30 w-40 rounded-[var(--radius-item)] border border-[var(--border-strong)] bg-[var(--surface-elevated)] p-2 shadow-[var(--shadow-popover)]"
          >
            <div class="mb-1 text-[11px] font-medium text-[var(--text-muted)]">表格显示列</div>
            <label
              v-for="item in [
                { key: 'path', label: '仓库路径' },
                { key: 'tags', label: '分类标签' },
                { key: 'branch', label: '当前分支' },
                { key: 'dirty', label: '工作区修改' },
                { key: 'sync', label: '推送状态' },
                { key: 'fetch', label: '最近 Fetch' },
                { key: 'time', label: '更新时间' },
              ] as const"
              :key="item.key"
              class="flex cursor-pointer items-center gap-2 rounded px-1.5 py-1 text-[12px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
            >
              <input
                type="checkbox"
                :checked="columns[item.key]"
                @change="toggleColumn(item.key)"
              />
              <span>{{ item.label }}</span>
            </label>
          </div>
        </div>

        <button
          type="button"
          class="gp-pressable inline-flex h-[var(--gp-control-h)] w-[var(--gp-control-h)] items-center justify-center rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-60"
          :disabled="repoStore.refreshingAll"
          :title="repoStore.refreshingAll ? '正在刷新 Git 最新状态...' : '手动刷新当前 Git 最新状态'"
          :aria-label="repoStore.refreshingAll ? '正在刷新 Git 最新状态...' : '手动刷新当前 Git 最新状态'"
          @click="repoStore.refreshAllRepositories()"
        >
          <RefreshCw
            class="h-3.5 w-3.5"
            :class="{ 'animate-spin text-[var(--accent-cobalt)]': repoStore.refreshingAll }"
          />
        </button>
      </div>
    </div>

    <div
      v-if="addingGroup"
      class="mx-4 mt-2.5 flex items-center gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-3 py-2"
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

    <!-- Empty State -->
    <div v-if="!repoStore.loadingList && list.length === 0" class="flex-1 p-4">
      <EmptyState
        title="没有符合条件的仓库"
        description="尝试切换筛选条件，或重新扫描配置的项目目录。"
        action-label="重新扫描"
        @action="appStore.triggerScan()"
      />
    </div>

    <!-- Mode 1: Compact Virtualized Table (Default) -->
    <RepoTableView
      v-else-if="viewMode === 'table'"
      class="min-h-0 flex-1"
      :repositories="list"
      :selected-repo-id="repoStore.selectedRepoId"
      :sort-by="repoStore.activeQuery.sortBy"
      :columns="columns"
      @select="(r) => repoStore.openRepoDetail(r.id)"
      @toggle-favorite="(r) => repoStore.toggleFavorite(r)"
      @toggle-pinned="(r) => repoStore.togglePinned(r)"
      @sort-change="handleSort"
      @contextmenu="openContextMenu"
    />

    <!-- Mode 2: Card Grid -->
    <RepoCardView
      v-else-if="viewMode === 'card'"
      class="min-h-0 flex-1"
      :repositories="list"
      :selected-repo-id="repoStore.selectedRepoId"
      @select="(r) => repoStore.openRepoDetail(r.id)"
      @toggle-favorite="(r) => repoStore.toggleFavorite(r)"
      @toggle-pinned="(r) => repoStore.togglePinned(r)"
      @contextmenu="openContextMenu"
    />

    <!-- Mode 3: Compact Virtualized List -->
    <div
      v-else
      ref="scrollContainerRef"
      class="gp-scroll min-h-0 flex-1 px-2 py-1.5"
    >
      <div
        class="relative w-full"
        :style="{ height: `${totalSize}px` }"
      >
        <div
          v-for="vRow in virtualRows"
          :key="list[vRow.index].id"
          :ref="(el) => rowVirtualizer.measureElement(el as Element | null)"
          :data-index="vRow.index"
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
            @contextmenu="openContextMenu"
          />
        </div>
      </div>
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
