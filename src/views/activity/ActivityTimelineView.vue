<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { Activity, Search } from "lucide-vue-next";
import CommitItem from "@/components/commit/CommitItem.vue";
import CommitDiffPanel from "@/components/commit/CommitDiffPanel.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import { formatRelativeTime, getTimelineDayGroup } from "@/composables/useRelativeTime";
import { useTimelineStore } from "@/stores/timeline";
import { useRepositoriesStore } from "@/stores/repositories";

const timelineStore = useTimelineStore();
const repoStore = useRepositoriesStore();

const searchInput = ref(timelineStore.query.search || "");

let timer: number | null = null;
watch(searchInput, (val) => {
  if (timer) window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    timelineStore.query.search = val;
    if (timelineStore.mode === "events") {
      timelineStore.loadEvents();
    } else {
      timelineStore.loadCommits(true);
    }
  }, 180);
});

const groupedCommits = computed(() => {
  const groups: { label: string; items: typeof timelineStore.commits }[] = [];
  const map = new Map<string, typeof timelineStore.commits>();
  for (const c of timelineStore.commits) {
    const label = getTimelineDayGroup(c.committedAt);
    let bucket = map.get(label);
    if (!bucket) {
      bucket = [];
      map.set(label, bucket);
      groups.push({ label, items: bucket });
    }
    bucket.push(c);
  }
  return groups;
});

function switchMode(next: "all" | "unpushed" | "events") {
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
  <div class="flex h-full overflow-hidden">
    <div class="gp-scroll min-w-0 flex-1 p-5">
      <!-- Top Controls -->
      <div class="mb-4 flex flex-wrap items-center justify-between gap-2.5">
        <div class="flex items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-0.5">
          <button
            v-for="m in [
              { id: 'all', label: '全部项目' },
              { id: 'unpushed', label: '仅本地未推' },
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
          <select
            :value="timelineStore.query.repositoryId || ''"
            class="h-7 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-[12px] text-[var(--text-secondary)] focus:outline-none"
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
            class="h-7 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-[12px] text-[var(--text-secondary)] focus:outline-none"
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

          <div class="relative">
            <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              v-model="searchInput"
              type="text"
              placeholder="搜提交消息、Hash、作者..."
              class="h-7 w-52 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] pl-8 pr-2.5 text-[12px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--accent-cobalt)] focus:outline-none"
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
              <span class="rounded bg-[var(--accent-cobalt-bg)] px-1.5 py-0 font-mono text-[10px] text-[var(--accent-cobalt)]">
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
      <div v-else class="space-y-5">
        <EmptyState
          v-if="!timelineStore.loading && timelineStore.commits.length === 0"
          :icon="Activity"
          title="暂无提交记录"
          description="扫描本地仓库或放宽时间/仓库筛选条件即可查看跨项目提交时间线。"
        />

        <section
          v-for="group in groupedCommits"
          :key="group.label"
          class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-2"
        >
          <div class="px-3 py-1.5 text-[11.5px] font-semibold text-[var(--text-secondary)]">
            {{ group.label }}
          </div>
          <div class="divide-y divide-[var(--border-subtle)]/40">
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
