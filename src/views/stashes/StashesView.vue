<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { Archive, RefreshCw, RotateCcw, Search, Trash2 } from "lucide-vue-next";
import { gitWriteApi } from "@/api/gitWrite";
import { visualGitApi } from "@/api/visualGit";
import EmptyState from "@/components/common/EmptyState.vue";
import DangerousActionModal from "@/components/safety/DangerousActionModal.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { pushToast } from "@/composables/useToast";
import { useRepositoriesStore } from "@/stores/repositories";
import type { GlobalStashItem } from "@/types/ipc";

const repoStore = useRepositoriesStore();
const loading = ref(false);
const busyKey = ref<string | null>(null);
const stashes = ref<GlobalStashItem[]>([]);
const search = ref("");

const dropModal = ref<{ open: boolean; item: GlobalStashItem | null }>({
  open: false,
  item: null,
});

async function loadStashes() {
  loading.value = true;
  try {
    stashes.value = await visualGitApi.listAllStashes();
  } catch (err) {
    pushToast("加载全局暂存栈失败", "error", String(err));
  } finally {
    loading.value = false;
  }
}

const filtered = computed(() => {
  const q = search.value.trim().toLowerCase();
  if (!q) return stashes.value;
  return stashes.value.filter(
    (s) =>
      s.repositoryName.toLowerCase().includes(q) ||
      s.message.toLowerCase().includes(q) ||
      (s.branch || "").toLowerCase().includes(q)
  );
});

async function handlePop(item: GlobalStashItem) {
  busyKey.value = `${item.repositoryId}-${item.reference}`;
  try {
    const res = await gitWriteApi.stashPop(item.repositoryId, item.index);
    pushToast("已弹出恢复暂存（写前已自动建快照）", "success", res.message);
    await Promise.all([loadStashes(), repoStore.refreshSingleRepo(item.repositoryId).catch(() => {})]);
  } catch (err) {
    pushToast("弹出恢复失败", "error", String(err));
  } finally {
    busyKey.value = null;
  }
}

async function handleApply(item: GlobalStashItem) {
  busyKey.value = `${item.repositoryId}-${item.reference}`;
  try {
    const res = await gitWriteApi.stashApply(item.repositoryId, item.index);
    pushToast("已应用暂存内容（记录已保留）", "success", res.message);
    await repoStore.refreshSingleRepo(item.repositoryId).catch(() => {});
  } catch (err) {
    pushToast("应用暂存失败", "error", String(err));
  } finally {
    busyKey.value = null;
  }
}

async function confirmDrop() {
  const item = dropModal.value.item;
  if (!item) return;
  dropModal.value.open = false;
  busyKey.value = `${item.repositoryId}-${item.reference}`;
  try {
    const res = await gitWriteApi.stashDrop(item.repositoryId, item.index);
    pushToast("已丢弃暂存记录", "info", res.message);
    await loadStashes();
  } catch (err) {
    pushToast("丢弃暂存失败", "error", String(err));
  } finally {
    busyKey.value = null;
  }
}

onMounted(loadStashes);
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full">
    <div class="mx-auto max-w-[1160px] space-y-[var(--gp-section-gap)] p-[var(--gp-page-p)]">
      <div class="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-4 py-3">
        <div>
          <div class="flex items-center gap-2">
            <Archive class="h-4 w-4 text-[var(--accent-cobalt)]" />
            <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">
              全局暂存栈管理中心 (Stash)
            </h2>
            <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0.5 font-mono text-[11px] tabular-nums text-[var(--text-secondary)]">
              {{ stashes.length }} 条记录
            </span>
          </div>
          <p class="mt-0.5 text-[11.5px] text-[var(--text-muted)]">
            跨全部本地仓库聚合 Git 暂存栈，按需快速弹出恢复、应用保留或清理，弹出前自动创建安全快照
          </p>
        </div>

        <div class="flex items-center gap-2">
          <div class="relative">
            <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              v-model="search"
              type="text"
              placeholder="搜索仓库、分支或暂存备注..."
              class="h-7 w-56 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] pl-8 pr-2.5 text-[12px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
            />
          </div>
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
            :disabled="loading"
            @click="loadStashes"
          >
            <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': loading }" />
            刷新
          </button>
        </div>
      </div>

      <EmptyState
        v-if="!loading && filtered.length === 0"
        :icon="Archive"
        title="当前没有暂存栈记录"
        description="当你在任意仓库的工作区执行「存入暂存栈」或使用 git stash 后，记录会自动汇总到这里。"
      />

      <div
        v-else
        class="overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
      >
        <div class="divide-y divide-[var(--border-subtle)]/60">
          <div
            v-for="item in filtered"
            :key="`${item.repositoryId}-${item.reference}`"
            class="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 text-[12px] hover:bg-[var(--surface-hover)]/45"
          >
            <div class="min-w-0 flex-1 space-y-0.5">
              <div class="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  class="font-semibold text-[var(--text-primary)] hover:text-[var(--accent-cobalt)] hover:underline"
                  @click="repoStore.openRepoDetail(item.repositoryId)"
                >
                  {{ item.repositoryName }}
                </button>
                <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0.5 font-mono text-[10.5px] text-[var(--accent-cobalt)]">
                  {{ item.reference }}
                </span>
                <span
                  v-if="item.branch"
                  class="rounded bg-[var(--surface-subtle)] px-1.5 py-0.5 font-mono text-[10.5px] text-[var(--text-secondary)]"
                >
                  {{ item.branch }}
                </span>
              </div>
              <div class="truncate text-[12px] text-[var(--text-secondary)]">
                {{ item.message }}
              </div>
            </div>

            <div class="flex shrink-0 items-center gap-2">
              <span class="font-mono tabular-nums text-[11px] text-[var(--text-muted)]">
                {{ formatRelativeTime(item.createdAt) }}
              </span>
              <button
                type="button"
                class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-2.5 text-[11px] font-medium text-white hover:opacity-90 disabled:opacity-45"
                :disabled="busyKey === `${item.repositoryId}-${item.reference}`"
                title="应用改动回工作区并删除此条暂存（执行前自动创建安全快照）"
                @click="handlePop(item)"
              >
                <RotateCcw class="h-3 w-3" /> 弹出恢复
              </button>
              <button
                type="button"
                class="gp-pressable h-7 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
                :disabled="busyKey === `${item.repositoryId}-${item.reference}`"
                @click="handleApply(item)"
              >
                应用保留
              </button>
              <button
                type="button"
                class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-2 text-[11px] text-[var(--accent-crimson)] hover:bg-[var(--accent-crimson-bg)]/40 disabled:opacity-45"
                :disabled="busyKey === `${item.repositoryId}-${item.reference}`"
                @click="dropModal = { open: true, item }"
              >
                <Trash2 class="h-3 w-3" /> 丢弃
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <DangerousActionModal
      :open="dropModal.open"
      :title="`丢弃暂存记录 ${dropModal.item?.reference || ''}`"
      :description="`确定从「${dropModal.item?.repositoryName || ''}」丢弃此暂存记录（${dropModal.item?.message || ''}）吗？`"
      confirm-label="快照后丢弃"
      auto-snapshot-notice="丢弃前将保存当前工作区安全快照"
      danger-level="warning"
      @cancel="dropModal.open = false"
      @confirm="confirmDrop"
    />
  </div>
</template>
