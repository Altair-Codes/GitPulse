<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { Activity, ChevronDown, ChevronRight, Search } from "lucide-vue-next";
import CommitItem from "@/components/commit/CommitItem.vue";
import CommitDiffPanel from "@/components/commit/CommitDiffPanel.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import { getReflogEventBadgeStyle } from "@/composables/useColorScheme";
import { formatRelativeTime, getTimelineDayGroup } from "@/composables/useRelativeTime";
import { useTimelineStore } from "@/stores/timeline";
import { useRepositoriesStore } from "@/stores/repositories";

const timelineStore = useTimelineStore();
const repoStore = useRepositoriesStore();

const searchInput = ref(timelineStore.query.search || "");
const authorInput = ref(timelineStore.query.author || "");
const groupByRepo = ref(false);
const collapsedRepos = ref<Record<string, boolean>>({});

let timer: number | null = null;
watch([searchInput, authorInput], ([searchVal, authorVal]) => {
  if (timer) window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    timelineStore.query.search = searchVal;
    timelineStore.query.author = authorVal;
    if (timelineStore.mode === "events") {
      timelineStore.loadEvents();
    } else {
      timelineStore.loadCommits(true);
    }
  }, 180);
});

const groupedCommits = computed(() => {
  const groups: { key: string; label: string; items: typeof timelineStore.commits }[] = [];
  const map = new Map<string, typeof timelineStore.commits>();
  for (const c of timelineStore.commits) {
    const key = groupByRepo.value ? c.repositoryId : getTimelineDayGroup(c.committedAt);
    const label = groupByRepo.value ? c.repositoryName : getTimelineDayGroup(c.committedAt);
    let bucket = map.get(key);
    if (!bucket) {
      bucket = [];
      map.set(key, bucket);
      groups.push({ key, label, items: bucket });
    }
    bucket.push(c);
  }
  return groups;
});

function toggleGroupCollapsed(key: string) {
  collapsedRepos.value[key] = !collapsedRepos.value[key];
}

function switchMode(next: "all" | "local" | "unpushed" | "remote" | "events") {
  timelineStore.mode = next;
  if (next === "events") {
    timelineStore.loadEvents();
  } else {
    timelineStore.loadCommits(true);
  }
}

onMounted(() => {
  timelineStore.loadCommits(true);
});
</script>

<template>
  <div class="flex min-h-0 flex-1 overflow-hidden">
    <div class="gp-scroll min-w-0 flex-1 p-[var(--gp-page-p)]">
      <!-- Top Controls -->
      <div class="mb-4 flex flex-wrap items-center justify-between gap-2.5">
        <div class="flex flex-wrap items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-0.5">
          <button
            v-for="m in [
              { id: 'all', label: '全部提交' },
              { id: 'local', label: '本地提交' },
              { id: 'unpushed', label: '本地未推' },
              { id: 'remote', label: '远程引入' },
              { id: 'events', label: '分支与 Reflog 活动' },
            ] as const"
            :key="m.id"
            type="button"
            class="gp-pressable rounded-[var(--radius-pill)] px-2.5 py-1 text-[12px] font-medium transition-colors"
            :class="
              timelineStore.mode === m.id
                ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            "
            @click="switchMode(m.id)"
          >
            {{ m.label }}
          </button>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <label
            v-if="timelineStore.mode !== 'events'"
            class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-[11.5px] text-[var(--text-secondary)]"
          >
            <input
              v-model="timelineStore.excludeMerges"
              type="checkbox"
              @change="timelineStore.loadCommits(true)"
            />
            <span>排除 Merge</span>
          </label>

          <label
            v-if="timelineStore.mode !== 'events'"
            class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-[11.5px] text-[var(--text-secondary)]"
          >
            <input v-model="groupByRepo" type="checkbox" />
            <span>按仓库折叠</span>
          </label>
          <select
            :value="timelineStore.query.repositoryId || ''"
            class="gp-select max-w-[160px]"
            @change="
              (e) => {
                timelineStore.query.repositoryId = (e.target as HTMLSelectElement).value || null;
                timelineStore.mode === 'events'
                  ? timelineStore.loadEvents()
                  : timelineStore.loadCommits(true);
              }
            "
          >
            <option value="">所有仓库</option>
            <option v-for="r in repoStore.repositories" :key="r.id" :value="r.id">
              {{ r.name }}
            </option>
          </select>

          <select
            :value="timelineStore.query.rangeDays ?? 30"
            class="gp-select"
            @change="
              (e) => {
                timelineStore.query.rangeDays = Number((e.target as HTMLSelectElement).value);
                timelineStore.loadCommits(true);
              }
            "
          >
            <option :value="1">今天</option>
            <option :value="7">最近 7 天</option>
            <option :value="30">最近 30 天</option>
            <option :value="365">最近 1 年</option>
          </select>

          <input
            v-model="authorInput"
            type="text"
            placeholder="过滤作者..."
            class="h-7 w-28 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent-cobalt)] focus:outline-none"
          />

          <div class="relative">
            <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              v-model="searchInput"
              type="text"
              placeholder="搜提交消息、Hash..."
              class="h-7 w-44 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] pl-8 pr-2.5 text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent-cobalt)] focus:outline-none"
            />
          </div>
        </div>
      </div>

      <!-- Mode: Reflog Events -->
      <div v-if="timelineStore.mode === 'events'" class="space-y-1.5">
        <EmptyState
          v-if="!timelineStore.loading && timelineStore.events.length === 0"
          :icon="Activity"
          title="暂无本地 Git 引用活动"
          description="本地发生 commit、checkout、merge、rebase 或 stash 后会在此实时记录。"
        />
        <div
          v-for="ev in timelineStore.events"
          :key="ev.id"
          class="flex items-center justify-between gap-3 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-3.5 py-2.5"
        >
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-2">
              <span class="font-semibold text-[var(--text-primary)]">{{ ev.repositoryName }}</span>
              <span
                class="rounded border px-1.5 py-0 font-mono text-[10px] font-medium"
                :style="getReflogEventBadgeStyle(ev.eventType)"
              >
                {{ ev.eventType }}
              </span>
              <span v-if="ev.refName" class="font-mono text-[11px] text-[var(--text-muted)]">
                {{ ev.refName }}
              </span>
            </div>
            <div class="mt-0.5 truncate text-[12px] text-[var(--text-secondary)]">
              {{ ev.summary }}
            </div>
          </div>
          <span class="shrink-0 tabular-nums text-[11px] text-[var(--text-muted)]">
            {{ formatRelativeTime(ev.occurredAt) }}
          </span>
        </div>
      </div>

      <!-- Mode: Commits Timeline -->
      <div v-else class="space-y-[var(--gp-section-gap)]">
        <EmptyState
          v-if="!timelineStore.loading && timelineStore.commits.length === 0"
          :icon="Activity"
          title="暂无提交记录"
          description="扫描本地仓库或放宽时间/仓库筛选条件即可查看跨项目提交时间线。"
        />

        <section
          v-for="group in groupedCommits"
          :key="group.key"
          class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-2"
        >
          <button
            v-if="groupByRepo"
            type="button"
            class="flex w-full items-center justify-between px-3 py-1.5 text-left text-[12px] font-semibold text-[var(--text-primary)] hover:text-[var(--accent-cobalt)]"
            @click="toggleGroupCollapsed(group.key)"
          >
            <span class="flex items-center gap-1.5">
              <ChevronRight v-if="collapsedRepos[group.key]" class="h-3.5 w-3.5" />
              <ChevronDown v-else class="h-3.5 w-3.5" />
              <span>{{ group.label }}</span>
            </span>
            <span class="font-mono tabular-nums text-[11px] font-normal text-[var(--text-muted)]">
              {{ group.items.length }} 条提交
            </span>
          </button>
          <div v-else class="px-3 py-1.5 text-[11.5px] font-semibold text-[var(--text-secondary)]">
            {{ group.label }}
          </div>
          <div v-if="!groupByRepo || !collapsedRepos[group.key]" class="divide-y divide-[var(--border-subtle)]/40">
            <CommitItem
              v-for="c in group.items"
              :key="c.id"
              :commit="c"
              :selected="timelineStore.selectedCommitDetail?.commit.id === c.id"
              @select="(item) => timelineStore.selectCommit(item)"
            />
          </div>
        </section>

        <div v-if="timelineStore.hasMore" class="flex justify-center pt-1">
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-4 py-1.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
            :disabled="timelineStore.loading"
            @click="timelineStore.loadMore()"
          >
            {{ timelineStore.loading ? "加载中..." : "加载更多历史提交" }}
          </button>
        </div>
      </div>
    </div>

    <CommitDiffPanel />
  </div>
</template>
