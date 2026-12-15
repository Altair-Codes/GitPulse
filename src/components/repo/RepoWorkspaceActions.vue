<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import {
  AlertTriangle,
  Archive,
  BookMarked,
  FileCode2,
  GitCommitHorizontal,
  GitCompare,
  GitMerge,
  Minus,
  Plus,
  Trash2,
  Undo2,
} from "lucide-vue-next";
import { formatErrorMessage } from "@/api/client";
import { gitWriteApi } from "@/api/gitWrite";
import { visualGitApi } from "@/api/visualGit";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import ConflictMergeModal from "@/components/diff/ConflictMergeModal.vue";
import FileDiffModal from "@/components/diff/FileDiffModal.vue";
import DangerousActionModal from "@/components/safety/DangerousActionModal.vue";
import {
  applyConventionToMessage,
  resolveRuleColorVar,
} from "@/composables/useCommitConventions";
import { pushToast } from "@/composables/useToast";
import { useAppStore } from "@/stores/app";
import type { CommitConventionRule, RepoSummary, StashItem } from "@/types/ipc";

const props = defineProps<{
  repo: RepoSummary;
}>();

const emit = defineEmits<{
  (e: "updated"): void;
}>();

const router = useRouter();
const appStore = useAppStore();
const busy = ref(false);
const commitMessage = ref("");
const commitInputRef = ref<HTMLTextAreaElement | null>(null);
const selectedConventionId = ref<string | null>(null);
const commitScope = ref("");
const amendCommit = ref(false);

const enabledConventions = computed<CommitConventionRule[]>(() =>
  (appStore.settings.commitConventions ?? []).filter((r) => r.enabled)
);

const activeConventionRule = computed<CommitConventionRule | null>(
  () => enabledConventions.value.find((r) => r.id === selectedConventionId.value) ?? null
);

const commitFirstLine = computed(() => commitMessage.value.split("\n")[0]?.trim() ?? "");

const matchedConventionRule = computed<CommitConventionRule | null>(() => {
  const line = commitFirstLine.value;
  if (!line) return null;
  const m = line.match(/^([a-zA-Z][a-zA-Z0-9_-]{0,20})(?:\([^)]+\))?!?:\s*/);
  if (!m) return null;
  return (
    enabledConventions.value.find(
      (r) => r.prefix.toLowerCase() === m[1].toLowerCase()
    ) ?? null
  );
});

function conventionPillStyle(rule: CommitConventionRule): Record<string, string> {
  const c = resolveRuleColorVar(rule);
  return {
    color: c,
    backgroundColor: `color-mix(in srgb, ${c} 13%, transparent)`,
    borderColor: `color-mix(in srgb, ${c} 32%, transparent)`,
  };
}

function applyConventionRule(rule: CommitConventionRule, overrideScope?: string) {
  selectedConventionId.value = rule.id;
  if (overrideScope !== undefined) {
    commitScope.value = overrideScope;
  }
  commitMessage.value = applyConventionToMessage(
    commitMessage.value,
    rule.prefix,
    commitScope.value
  );
  nextTick(() => {
    const el = commitInputRef.value;
    if (el) {
      el.focus();
      const len = el.value.length;
      el.setSelectionRange(len, len);
    }
  });
}

function applyScopeQuick(scope: string) {
  const nextScope = commitScope.value === scope ? "" : scope;
  commitScope.value = nextScope;
  const target = activeConventionRule.value ?? matchedConventionRule.value;
  if (target) {
    applyConventionRule(target, nextScope);
  }
}
const stashMessage = ref("");
const stashes = ref<StashItem[]>([]);
const showStashPanel = ref(false);
const diffTarget = ref<{ open: boolean; filePath: string | null; staged: boolean }>({
  open: false,
  filePath: null,
  staged: false,
});
const conflictTarget = ref<{ open: boolean; filePath: string | null }>({
  open: false,
  filePath: null,
});

function openFileDiff(filePath: string, state: string) {
  diffTarget.value = { open: true, filePath, staged: state === "staged" };
}

function openConflictResolver(filePath: string) {
  conflictTarget.value = { open: true, filePath };
}

function requestDiscardFile(filePath: string) {
  confirmModal.value = {
    open: true,
    title: `还原文件改动 · ${filePath}`,
    description: `确定放弃「${filePath}」在工作区中的所有未暂存修改并还原到最近提交状态吗？`,
    confirmLabel: "创建快照并还原",
    autoSnapshotNotice: "还原前将自动创建安全快照，可随时通过代码时光机找回",
    requiredBranchName: null,
    dangerLevel: "warning",
    onConfirm: async () => {
      confirmModal.value.open = false;
      await runAction(async () => {
        const res = await visualGitApi.discardFile(props.repo.id, filePath);
        pushToast("已还原文件", "success", res.message);
      });
    },
  };
}

const confirmModal = ref<{
  open: boolean;
  title: string;
  description: string;
  confirmLabel: string;
  autoSnapshotNotice: string | null;
  requiredBranchName: string | null;
  dangerLevel: "warning" | "danger";
  onConfirm: (typed: string | null) => Promise<void>;
}>({
  open: false,
  title: "",
  description: "",
  confirmLabel: "确认",
  autoSnapshotNotice: null,
  requiredBranchName: null,
  dangerLevel: "warning",
  onConfirm: async () => {},
});

const items = computed(() => props.repo.status.workspaceItems ?? []);
const stagedItems = computed(() => items.value.filter((i) => i.state === "staged"));
const unstagedOrUntracked = computed(() =>
  items.value.filter((i) => i.state !== "staged")
);
const untrackedPaths = computed(() =>
  items.value.filter((i) => i.state === "untracked").map((i) => i.path)
);

const inProgressOp = computed(() => {
  if (props.repo.status.isRebasing) return "变基 (Rebase)";
  if (props.repo.status.isMerging) return "合并 (Merge)";
  if (props.repo.status.isCherryPicking) return "拣选 (Cherry-pick)";
  return null;
});

function isCurrentBranchProtected(): string | null {
  const br = props.repo.status.currentBranch;
  if (!br) return null;
  const hit = appStore.settings.protectedBranches.some((pat) => {
    const p = pat.trim();
    if (!p) return false;
    return p.endsWith("*") ? br.startsWith(p.slice(0, -1)) : br === p;
  });
  return hit ? br : null;
}

async function loadStashes() {
  try {
    stashes.value = await gitWriteApi.listStashes(props.repo.id);
  } catch {
    stashes.value = [];
  }
}

watch(
  () => props.repo.id,
  () => {
    loadStashes();
  }
);
onMounted(loadStashes);

async function runAction(fn: () => Promise<void>) {
  busy.value = true;
  try {
    await fn();
    await loadStashes();
    emit("updated");
  } catch (err) {
    pushToast("Git 操作失败", "error", formatErrorMessage(err));
  } finally {
    busy.value = false;
  }
}

async function handleStageAll() {
  await runAction(async () => {
    const res = await gitWriteApi.stageFiles(props.repo.id, [], true);
    pushToast("已全部暂存", "success", res.message);
  });
}

async function handleUnstageAll() {
  await runAction(async () => {
    const res = await gitWriteApi.unstageFiles(props.repo.id, [], true);
    pushToast("已取消全部暂存", "info", res.message);
  });
}

async function handleToggleFile(path: string, state: string) {
  await runAction(async () => {
    if (state === "staged") {
      await gitWriteApi.unstageFiles(props.repo.id, [path], false);
    } else {
      await gitWriteApi.stageFiles(props.repo.id, [path], false);
    }
  });
}

function requestCommit() {
  const msg = commitMessage.value.trim();
  if (!msg) return;
  const protectedBr = amendCommit.value ? isCurrentBranchProtected() : null;
  if (amendCommit.value && protectedBr) {
    confirmModal.value = {
      open: true,
      title: "受保护分支 Amend 确认",
      description: `您正在受保护分支「${protectedBr}」上修改最近一次提交（Amend）。若该提交已推送至远端，将导致历史分叉。`,
      confirmLabel: "创建快照并 Amend",
      autoSnapshotNotice: "执行前将自动创建安全快照；快照失败则中止操作",
      requiredBranchName: protectedBr,
      dangerLevel: "danger",
      onConfirm: async (typed) => {
        confirmModal.value.open = false;
        await doCommit(msg, true, typed);
      },
    };
    return;
  }
  doCommit(msg, amendCommit.value, null);
}

async function doCommit(msg: string, amend: boolean, confirmBr: string | null) {
  await runAction(async () => {
    const res = await gitWriteApi.commit(props.repo.id, msg, amend, confirmBr);
    commitMessage.value = "";
    selectedConventionId.value = null;
    commitScope.value = "";
    amendCommit.value = false;
    pushToast("提交成功", "success", res.message);
  });
}

function requestCleanUntracked() {
  if (untrackedPaths.value.length === 0) return;
  confirmModal.value = {
    open: true,
    title: `清理 ${untrackedPaths.value.length} 个未跟踪文件`,
    description: `将删除 ${untrackedPaths.value.slice(0, 5).join("、")}${untrackedPaths.value.length > 5 ? " 等" : ""} 共 ${untrackedPaths.value.length} 个未跟踪文件。`,
    confirmLabel: "备份快照并清理",
    autoSnapshotNotice: "清理前将强制把待删除的未跟踪文件备份到本地快照目录，可通过代码时光机找回",
    requiredBranchName: null,
    dangerLevel: "warning",
    onConfirm: async () => {
      confirmModal.value.open = false;
      await runAction(async () => {
        const res = await gitWriteApi.cleanUntracked(props.repo.id, untrackedPaths.value, true);
        pushToast("未跟踪文件已清理", "success", res.message);
      });
    },
  };
}

async function handleStashSave() {
  await runAction(async () => {
    const res = await gitWriteApi.stashSave(props.repo.id, stashMessage.value.trim() || null, true);
    stashMessage.value = "";
    pushToast("已创建 Stash", "success", res.message);
  });
}

async function handleStashPop(idx: number) {
  await runAction(async () => {
    const res = await gitWriteApi.stashPop(props.repo.id, idx);
    pushToast("已弹出 Stash（已创建写前快照）", "success", res.message);
  });
}

async function handleStashApply(idx: number) {
  await runAction(async () => {
    const res = await gitWriteApi.stashApply(props.repo.id, idx);
    pushToast("已应用 Stash", "success", res.message);
  });
}

async function handleStashDrop(idx: number) {
  confirmModal.value = {
    open: true,
    title: `丢弃 stash@{${idx}}`,
    description: `确定要丢弃 stash@{${idx}} 吗？`,
    confirmLabel: "快照后丢弃",
    autoSnapshotNotice: "丢弃前将保存当前工作区安全快照",
    requiredBranchName: null,
    dangerLevel: "warning",
    onConfirm: async () => {
      confirmModal.value.open = false;
      await runAction(async () => {
        const res = await gitWriteApi.stashDrop(props.repo.id, idx);
        pushToast("已丢弃 Stash", "info", res.message);
      });
    },
  };
}

async function handleAbortInProgress() {
  await runAction(async () => {
    const res = await gitWriteApi.abortOperation(props.repo.id);
    pushToast("已中止操作", "info", res.message);
  });
}
</script>

<template>
  <div class="space-y-3">
    <!-- In-progress operation abort banner -->
    <div
      v-if="inProgressOp"
      class="flex items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--accent-crimson)]/40 bg-[var(--accent-crimson-bg)]/50 px-3 py-2 text-[12px]"
    >
      <div class="flex items-center gap-2 text-[var(--accent-crimson)]">
        <AlertTriangle class="h-4 w-4 shrink-0" />
        <span>当前存在未完成的 {{ inProgressOp }} 操作</span>
      </div>
      <button
        type="button"
        class="gp-pressable rounded bg-[var(--accent-crimson)] px-2.5 py-1 text-[11px] font-medium text-white"
        :disabled="busy"
        @click="handleAbortInProgress"
      >
        中止进行中的操作
      </button>
    </div>

    <!-- Workspace Action Bar -->
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-1.5">
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
          :disabled="busy || unstagedOrUntracked.length === 0"
          @click="handleStageAll"
        >
          <Plus class="h-3 w-3 text-[var(--accent-pulse)]" /> 全部暂存
        </button>
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
          :disabled="busy || stagedItems.length === 0"
          @click="handleUnstageAll"
        >
          <Minus class="h-3 w-3" /> 取消全部暂存
        </button>
        <button
          v-if="untrackedPaths.length > 0"
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--accent-amber)]/35 bg-[var(--accent-amber-bg)]/45 px-2.5 text-[11.5px] text-[var(--accent-amber)] disabled:opacity-45"
          :disabled="busy"
          @click="requestCleanUntracked"
        >
          <Trash2 class="h-3 w-3" /> 安全清理未跟踪 ({{ untrackedPaths.length }})
        </button>
      </div>

      <button
        type="button"
        class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-2.5 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
        @click="showStashPanel = !showStashPanel"
      >
        <Archive class="h-3 w-3" /> 暂存栈 ({{ stashes.length }})
      </button>
    </div>

    <!-- Quick Commit Box with One-Click Commit Convention Citation -->
    <div
      v-if="stagedItems.length > 0 || amendCommit"
      class="space-y-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 p-2.5"
    >
      <!-- Convention Prefix Strip -->
      <div class="space-y-1.5">
        <div class="flex items-center justify-between gap-2 text-[10.5px]">
          <span class="inline-flex items-center gap-1 font-medium text-[var(--text-secondary)]">
            <BookMarked class="h-3 w-3 text-[#f472b6]" />
            快捷引用提交规范
          </span>
          <button
            type="button"
            class="text-[var(--accent-cobalt)] hover:underline"
            @click="router.push('/conventions')"
          >
            管理规范 →
          </button>
        </div>

        <div class="flex flex-wrap items-center gap-1">
          <button
            v-for="rule in enabledConventions"
            :key="rule.id"
            type="button"
            class="gp-pressable inline-flex items-center gap-1 rounded-full border px-2 py-[1px] font-mono text-[10.5px] font-semibold transition-all"
            :class="
              matchedConventionRule?.id === rule.id
                ? 'ring-1 ring-[var(--accent-cobalt)]'
                : 'opacity-85 hover:opacity-100'
            "
            :style="conventionPillStyle(rule)"
            :title="`${rule.label}：${rule.description}\n示例：${rule.example}`"
            @click="applyConventionRule(rule)"
          >
            <span>{{ rule.prefix }}</span>
            <span class="font-sans text-[9.5px] font-normal opacity-80">{{ rule.label }}</span>
          </button>
        </div>

        <!-- Optional quick scope selector when a convention with scopes is active -->
        <div
          v-if="(activeConventionRule || matchedConventionRule)?.scopes.length"
          class="flex flex-wrap items-center gap-1 text-[10px]"
        >
          <span class="text-[var(--text-muted)]">作用域：</span>
          <button
            v-for="sc in (activeConventionRule || matchedConventionRule)!.scopes"
            :key="sc"
            type="button"
            class="rounded border px-1.5 py-0 font-mono transition-colors"
            :class="
              commitScope === sc
                ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)] text-[var(--accent-cobalt)]'
                : 'border-[var(--border-subtle)] bg-[var(--surface-card)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            "
            @click="applyScopeQuick(sc)"
          >
            {{ sc }}
          </button>
        </div>
      </div>

      <textarea
        ref="commitInputRef"
        v-model="commitMessage"
        rows="2"
        placeholder="点击上方规范快速填入，或直接输入提交说明（如 feat(ui): ...）"
        class="w-full resize-none rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 py-1.5 text-[12px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
      />

      <!-- Live Colored Convention Preview -->
      <div
        v-if="commitFirstLine"
        class="flex items-center justify-between gap-2 rounded bg-[var(--surface-card)]/70 px-2 py-1 text-[11px]"
      >
        <CommitMessageText :subject="commitFirstLine" class="min-w-0 flex-1" />
        <span
          v-if="matchedConventionRule"
          class="shrink-0 font-sans text-[10px] text-[var(--accent-pulse)]"
        >
          已匹配 {{ matchedConventionRule.prefix }}
        </span>
      </div>

      <div class="flex items-center justify-between gap-2">
        <label class="inline-flex items-center gap-1.5 text-[11px] text-[var(--text-secondary)]">
          <input v-model="amendCommit" type="checkbox" class="accent-[var(--accent-amber)]" />
          追加到上次提交
        </label>
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3 text-[11.5px] font-medium text-white disabled:opacity-45"
          :disabled="busy || !commitMessage.trim()"
          @click="requestCommit"
        >
          <GitCommitHorizontal class="h-3.5 w-3.5" />
          {{ amendCommit ? "追加并更新上次提交" : `立即提交 (${stagedItems.length} 已暂存)` }}
        </button>
      </div>
    </div>

    <!-- Stash Panel -->
    <div
      v-if="showStashPanel"
      class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 p-2.5 space-y-2"
    >
      <div class="flex items-center gap-1.5">
        <input
          v-model="stashMessage"
          type="text"
          placeholder="暂存备注（可选）..."
          class="h-7 flex-1 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-[11.5px] text-[var(--text-primary)] focus:outline-none"
        />
        <button
          type="button"
          class="gp-pressable h-7 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[11px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
          :disabled="busy || items.length === 0"
          @click="handleStashSave"
        >
          存入暂存栈
        </button>
      </div>
      <div v-if="stashes.length === 0" class="py-2 text-center text-[11px] text-[var(--text-muted)]">
        当前仓库暂无暂存栈记录
      </div>
      <div v-else class="space-y-1">
        <div
          v-for="st in stashes"
          :key="st.reference"
          class="flex items-center justify-between gap-2 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 py-1.5 text-[11.5px]"
        >
          <div class="min-w-0 flex-1">
            <div class="truncate font-mono text-[var(--text-primary)]">
              {{ st.reference }} · {{ st.message }}
            </div>
          </div>
          <div class="flex shrink-0 items-center gap-1">
            <button
              type="button"
              class="rounded border border-[var(--border-subtle)] px-1.5 py-0.5 text-[10.5px] text-[var(--accent-cobalt)] hover:bg-[var(--surface-hover)]"
              :disabled="busy"
              title="将暂存改动应用回工作区并移除此记录（执行前自动建安全快照）"
              @click="handleStashPop(st.index)"
            >
              弹出恢复
            </button>
            <button
              type="button"
              class="rounded border border-[var(--border-subtle)] px-1.5 py-0.5 text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
              :disabled="busy"
              title="将暂存改动应用回工作区，但保留暂存记录"
              @click="handleStashApply(st.index)"
            >
              应用保留
            </button>
            <button
              type="button"
              class="rounded border border-[var(--border-subtle)] px-1.5 py-0.5 text-[10.5px] text-[var(--accent-crimson)] hover:bg-[var(--surface-hover)]"
              :disabled="busy"
              title="删除此条暂存记录"
              @click="handleStashDrop(st.index)"
            >
              丢弃
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Changed Files List -->
    <div
      v-if="items.length === 0"
      class="rounded-[var(--radius-item)] border border-dashed border-[var(--border-subtle)] py-8 text-center text-[12px] text-[var(--text-muted)]"
    >
      工作区干净，暂无未提交改动
    </div>
    <div v-else class="space-y-1.5">
      <div
        v-for="f in items"
        :key="`${f.state}-${f.path}`"
        class="flex items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-1.5 text-[12px]"
      >
        <div class="flex min-w-0 flex-1 items-center gap-2">
          <FileCode2 class="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
          <span class="truncate font-mono text-[11px] text-[var(--text-primary)] selectable">
            {{ f.path }}
          </span>
        </div>
        <div class="flex shrink-0 items-center gap-1.5">
          <span
            class="whitespace-nowrap rounded-[var(--radius-pill)] px-1.5 py-0.5 text-[10px] font-medium"
            :class="
              f.state === 'conflicted'
                ? 'bg-[var(--accent-crimson-bg)] text-[var(--accent-crimson)]'
                : f.state === 'staged'
                  ? 'bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]'
                  : 'bg-[var(--accent-amber-bg)] text-[var(--accent-amber)]'
            "
          >
            {{
              f.state === "conflicted"
                ? "冲突"
                : f.state === "staged"
                  ? "已暂存"
                  : f.state === "unstaged"
                    ? "未暂存"
                    : "未跟踪"
            }}
          </span>
          <button
            v-if="f.state === 'conflicted'"
            type="button"
            class="gp-pressable inline-flex items-center gap-0.5 rounded bg-[var(--accent-crimson)] px-1.5 py-0.5 text-[10.5px] font-medium text-white hover:opacity-90"
            @click="openConflictResolver(f.path)"
          >
            <GitMerge class="h-2.5 w-2.5" /> 解决冲突
          </button>
          <button
            v-else
            type="button"
            class="gp-pressable inline-flex items-center gap-0.5 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-1.5 py-0.5 text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            title="对比代码差异与逐块暂存"
            @click="openFileDiff(f.path, f.state)"
          >
            <GitCompare class="h-2.5 w-2.5" /> 差异
          </button>
          <button
            v-if="f.state === 'unstaged'"
            type="button"
            class="gp-pressable rounded border border-[var(--border-subtle)] p-1 text-[var(--text-muted)] hover:bg-[var(--accent-crimson-bg)]/40 hover:text-[var(--accent-crimson)]"
            title="放弃此文件修改（还原前自动快照）"
            :disabled="busy"
            @click="requestDiscardFile(f.path)"
          >
            <Undo2 class="h-2.5 w-2.5" />
          </button>
          <button
            type="button"
            class="gp-pressable whitespace-nowrap rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-1.5 py-0.5 text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            :disabled="busy"
            @click="handleToggleFile(f.path, f.state)"
          >
            {{ f.state === "staged" ? "取消暂存" : "暂存" }}
          </button>
        </div>
      </div>
    </div>

    <FileDiffModal
      :open="diffTarget.open"
      :repository-id="repo.id"
      :file-path="diffTarget.filePath"
      :staged="diffTarget.staged"
      @close="diffTarget.open = false"
      @changed="emit('updated')"
    />

    <ConflictMergeModal
      :open="conflictTarget.open"
      :repository-id="repo.id"
      :file-path="conflictTarget.filePath"
      @close="conflictTarget.open = false"
      @resolved="emit('updated')"
    />

    <DangerousActionModal
      :open="confirmModal.open"
      :title="confirmModal.title"
      :description="confirmModal.description"
      :confirm-label="confirmModal.confirmLabel"
      :auto-snapshot-notice="confirmModal.autoSnapshotNotice"
      :required-branch-name="confirmModal.requiredBranchName"
      :danger-level="confirmModal.dangerLevel"
      @cancel="confirmModal.open = false"
      @confirm="(t) => confirmModal.onConfirm(t)"
    />
  </div>
</template>
