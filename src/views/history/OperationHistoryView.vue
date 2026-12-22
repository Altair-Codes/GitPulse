<script setup lang="ts">
import { onMounted, ref } from "vue";
import {
  AlertCircle,
  CheckCircle2,
  History,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
} from "lucide-vue-next";
import { safetyApi } from "@/api/safety";
import EmptyState from "@/components/common/EmptyState.vue";
import SnapshotRestoreModal from "@/components/safety/SnapshotRestoreModal.vue";
import { pushToast } from "@/composables/useToast";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import type { SafetySnapshot } from "@/types/ipc";

const safetyStore = useSafetyStore();
const repoStore = useRepositoriesStore();
const targetRestoreSnapshot = ref<SafetySnapshot | null>(null);

const opLabels: Record<string, string> = {
  stage: "暂存",
  unstage: "取消暂存",
  commit: "提交代码",
  commit_amend: "追加到上次提交",
  switch_branch: "切换分支",
  create_branch: "新建分支",
  delete_branch: "删除分支",
  reset_soft: "仅移动指针回退",
  reset_mixed: "回退(保留改动)",
  reset_hard: "彻底重置",
  revert: "撤销提交",
  merge: "合并分支",
  rebase: "变基分支",
  cherry_pick: "提取提交",
  stash_save: "存入暂存栈",
  stash_pop: "弹出恢复暂存",
  stash_apply: "应用保留暂存",
  stash_drop: "丢弃暂存记录",
  clean_untracked: "安全清理未跟踪",
  pull: "拉取更新",
  sync: "一键同步",
  push: "推送代码",
  push_force: "强制推送",
  abort_operation: "中止操作",
  stage_hunk: "暂存代码块",
  unstage_hunk: "取消暂存代码块",
  discard_hunk: "撤销代码块",
  discard_file: "还原文件修改",
  resolve_conflict: "解决文件冲突",
  create_tag: "创建版本标签",
  delete_tag: "删除版本标签",
  restore_workspace: "恢复工作区快照",
  restore_single_file: "恢复单文件快照",
  restore_recover_branch: "恢复被删分支",
};

async function openLinkedSnapshot(snapshotId: string) {
  try {
    const existing = safetyStore.snapshots.find((s) => s.id === snapshotId);
    if (existing) {
      targetRestoreSnapshot.value = existing;
      return;
    }
    const all = await safetyApi.listSnapshots({ limit: 200 });
    const found = all.find((s) => s.id === snapshotId);
    if (!found) {
      pushToast("关联快照已清理或删除", "warning", snapshotId);
      return;
    }
    targetRestoreSnapshot.value = found;
  } catch (err) {
    pushToast("无法读取关联快照", "error", String(err));
  }
}

onMounted(() => {
  safetyStore.loadHistory();
});
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full">
    <div class="mx-auto max-w-[1240px] space-y-[var(--gp-section-gap)] p-[var(--gp-page-p)]">
      <!-- Filter Toolbar -->
      <section class="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-3.5 py-2.5">
        <div class="flex flex-wrap items-center gap-2">
          <select
            v-model="safetyStore.historyFilterRepoId"
            class="gp-select h-7 text-[12px]"
            @change="safetyStore.loadHistory()"
          >
            <option value="">全部仓库</option>
            <option v-for="r in repoStore.repositories" :key="r.id" :value="r.id">
              {{ r.name }}
            </option>
          </select>

          <select
            v-model="safetyStore.historyFilterOp"
            class="gp-select h-7 text-[12px]"
            @change="safetyStore.loadHistory()"
          >
            <option value="all">全部操作类型</option>
            <option v-for="(label, key) in opLabels" :key="key" :value="key">
              {{ label }}
            </option>
          </select>

          <select
            v-model="safetyStore.historyFilterStatus"
            class="gp-select h-7 text-[12px]"
            @change="safetyStore.loadHistory()"
          >
            <option value="all">全部执行状态</option>
            <option value="success">执行成功</option>
            <option value="aborted">安全拦截中止</option>
            <option value="failed">执行失败</option>
          </select>
        </div>

        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
          :disabled="safetyStore.loadingHistory"
          @click="safetyStore.loadHistory()"
        >
          <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': safetyStore.loadingHistory }" />
          刷新记录
        </button>
      </section>

      <EmptyState
        v-if="!safetyStore.loadingHistory && safetyStore.history.length === 0"
        title="暂无 Git 写操作审计记录"
        description="通过 GitPulse 执行的暂存、提交、切换分支、合并、变基、Reset、推送和快照恢复都会留下完整前后状态审计记录"
        :icon="History"
      />

      <div
        v-else
        class="overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)]"
      >
        <div class="divide-y divide-[var(--border-subtle)]/70">
          <div
            v-for="item in safetyStore.history"
            :key="item.id"
            class="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 text-[12px] hover:bg-[var(--surface-hover)]/40"
          >
            <div class="min-w-0 flex-1 space-y-1">
              <div class="flex flex-wrap items-center gap-2">
                <CheckCircle2
                  v-if="item.status === 'success'"
                  class="h-3.5 w-3.5 shrink-0 text-[var(--accent-pulse)]"
                />
                <ShieldAlert
                  v-else-if="item.status === 'aborted'"
                  class="h-3.5 w-3.5 shrink-0 text-[var(--accent-amber)]"
                />
                <AlertCircle
                  v-else
                  class="h-3.5 w-3.5 shrink-0 text-[var(--accent-crimson)]"
                />

                <span class="font-semibold text-[var(--text-primary)]">{{ item.repositoryName }}</span>
                <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0.5 text-[10.5px] font-medium text-[var(--text-secondary)]">
                  {{ opLabels[item.operationType] || item.operationType }}
                </span>
                <span class="truncate font-mono text-[11.5px] text-[var(--text-secondary)]">
                  {{ item.argsSummary }}
                </span>
              </div>

              <div class="flex flex-wrap items-center gap-3 font-mono text-[11px] text-[var(--text-muted)] tabular-nums">
                <span>
                  {{ item.beforeBranch || "Detached" }} ({{ item.beforeHead?.slice(0, 7) || "none" }})
                  →
                  {{ item.afterBranch || item.beforeBranch || "Detached" }} ({{ item.afterHead?.slice(0, 7) || "none" }})
                </span>
                <span>{{ item.durationMs }} ms</span>
                <span>{{ formatRelativeTime(item.createdAt) }}</span>
              </div>

              <div v-if="item.errorMessage" class="text-[11.5px] text-[var(--accent-crimson)]">
                {{ item.errorMessage }}
              </div>
            </div>

            <div class="flex shrink-0 items-center gap-2">
              <button
                v-if="item.snapshotId"
                type="button"
                class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--accent-cobalt)]/40 bg-[var(--accent-cobalt-bg)]/40 px-2.5 text-[11px] font-medium text-[var(--accent-cobalt)] hover:opacity-90"
                @click="openLinkedSnapshot(item.snapshotId)"
              >
                <RotateCcw class="h-3 w-3" />
                从写前快照恢复
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <SnapshotRestoreModal
      :open="!!targetRestoreSnapshot"
      :snapshot="targetRestoreSnapshot"
      @close="targetRestoreSnapshot = null"
    />
  </div>
</template>
