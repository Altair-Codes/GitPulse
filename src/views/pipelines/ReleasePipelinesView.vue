<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useRouter } from "vue-router";
import {
  AlertTriangle,
  ArrowRight,
  Camera,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Edit3,
  GitBranch,
  GitMerge,
  History,
  Play,
  Plus,
  RefreshCw,
  ShieldAlert,
  Trash2,
  Workflow,
  X,
} from "lucide-vue-next";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import DangerousActionModal from "@/components/safety/DangerousActionModal.vue";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useAppStore } from "@/stores/app";
import { usePipelinesStore } from "@/stores/pipelines";
import { useRepositoriesStore } from "@/stores/repositories";
import type { PipelineStageConfig, ReleasePipeline } from "@/types/ipc";

const router = useRouter();
const appStore = useAppStore();
const repoStore = useRepositoriesStore();
const pipeStore = usePipelinesStore();

const activeStageId = ref<string>("");
const approvedRepoIds = ref<string[]>([]);
const expandedCommitsRepo = ref<Record<string, boolean>>({});
const showHistory = ref(false);

// Protected-branch double-confirmation modal
const confirmModal = ref<{
  open: boolean;
  title: string;
  description: string;
  requiredBranchName: string | null;
}>({
  open: false,
  title: "",
  description: "",
  requiredBranchName: null,
});

// Create / Edit Pipeline modal
const editor = ref<{
  open: boolean;
  id: string | null;
  name: string;
  description: string;
  repositoryIds: string[];
  stages: PipelineStageConfig[];
  repoSearch: string;
}>({
  open: false,
  id: null,
  name: "",
  description: "",
  repositoryIds: [],
  stages: [],
  repoSearch: "",
});

const selectedPipeline = computed<ReleasePipeline | null>(
  () => pipeStore.pipelines.find((p) => p.id === pipeStore.selectedPipelineId) ?? null
);

const activeStage = computed<PipelineStageConfig | null>(() => {
  if (!selectedPipeline.value) return null;
  return (
    selectedPipeline.value.stages.find((s) => s.id === activeStageId.value) ??
    selectedPipeline.value.stages[0] ??
    null
  );
});

const editorFilteredRepos = computed(() => {
  const q = editor.value.repoSearch.trim().toLowerCase();
  if (!q) return repoStore.repositories;
  return repoStore.repositories.filter((r) =>
    `${r.name} ${r.customName || ""} ${r.rootPath} ${r.groupName || ""}`
      .toLowerCase()
      .includes(q)
  );
});

function isBranchProtected(branchName: string): boolean {
  return appStore.settings.protectedBranches.some((pat) => {
    const p = pat.trim();
    if (!p) return false;
    return p.endsWith("*") ? branchName.startsWith(p.slice(0, -1)) : branchName === p;
  });
}

function openCreateEditor(template: "dual" | "triple" = "dual") {
  const stages: PipelineStageConfig[] =
    template === "triple"
      ? [
          {
            id: `st-${Date.now()}-1`,
            name: "合入测试分支",
            sourceBranch: "develop",
            targetBranch: "release",
            noFf: true,
            pushAfterMerge: false,
            requireCleanWorkspace: true,
            requireSourcePushed: false,
            createSnapshotBefore: true,
          },
          {
            id: `st-${Date.now()}-2`,
            name: "发布生产主分支",
            sourceBranch: "release",
            targetBranch: "main",
            noFf: true,
            pushAfterMerge: false,
            requireCleanWorkspace: true,
            requireSourcePushed: true,
            createSnapshotBefore: true,
          },
        ]
      : [
          {
            id: `st-${Date.now()}-1`,
            name: "开发合入生产",
            sourceBranch: "develop_sq",
            targetBranch: "master_sq",
            noFf: true,
            pushAfterMerge: false,
            requireCleanWorkspace: true,
            requireSourcePushed: false,
            createSnapshotBefore: true,
          },
        ];

  editor.value = {
    open: true,
    id: null,
    name: template === "triple" ? "三段式发布流水线" : "双分支快速发布",
    description:
      template === "triple"
        ? "develop → release → main 分阶段预检发布"
        : "develop_sq → master_sq 多仓库统一预检合并",
    repositoryIds: [],
    stages,
    repoSearch: "",
  };
}

function openEditEditor(pipeline: ReleasePipeline) {
  editor.value = {
    open: true,
    id: pipeline.id,
    name: pipeline.name,
    description: pipeline.description,
    repositoryIds: [...pipeline.repositoryIds],
    stages: pipeline.stages.map((s) => ({ ...s })),
    repoSearch: "",
  };
}

function addStageToEditor() {
  editor.value.stages.push({
    id: `st-${Date.now()}-${editor.value.stages.length + 1}`,
    name: `阶段 ${editor.value.stages.length + 1}`,
    sourceBranch: "develop",
    targetBranch: "main",
    noFf: true,
    pushAfterMerge: false,
    requireCleanWorkspace: true,
    requireSourcePushed: false,
    createSnapshotBefore: true,
  });
}

function importGroupIntoEditor(groupId: string) {
  const ids = repoStore.repositories
    .filter((r) => r.groupId === groupId)
    .map((r) => r.id);
  editor.value.repositoryIds = Array.from(new Set([...editor.value.repositoryIds, ...ids]));
}

function toggleEditorRepo(repoId: string) {
  if (editor.value.repositoryIds.includes(repoId)) {
    editor.value.repositoryIds = editor.value.repositoryIds.filter((id) => id !== repoId);
  } else {
    editor.value.repositoryIds = [...editor.value.repositoryIds, repoId];
  }
}

async function submitEditor() {
  if (!editor.value.name.trim() || editor.value.stages.length === 0) return;
  await pipeStore.savePipeline({
    id: editor.value.id,
    name: editor.value.name,
    description: editor.value.description,
    repositoryIds: editor.value.repositoryIds,
    stages: editor.value.stages,
  });
  editor.value.open = false;
}

async function handleRunPreflight() {
  if (!selectedPipeline.value || !activeStage.value) return;
  const res = await pipeStore.runPreflight(selectedPipeline.value.id, activeStage.value.id);
  approvedRepoIds.value = res.items
    .filter((i) => i.readiness === "ready" || i.readiness === "warning")
    .map((i) => i.repositoryId);
}

function requestExecuteRelease() {
  if (!selectedPipeline.value || !activeStage.value || !pipeStore.preflightResult) return;
  if (approvedRepoIds.value.length === 0) return;

  if (pipeStore.preflightResult.requiresProtectedConfirm) {
    confirmModal.value = {
      open: true,
      title: `受保护分支发布确认 · ${activeStage.value.targetBranch}`,
      description: `即将把「${activeStage.value.sourceBranch}」合入受保护生产分支「${activeStage.value.targetBranch}」（共 ${approvedRepoIds.value.length} 个仓库）${
        activeStage.value.pushAfterMerge ? "并推送至远端" : ""
      }。请输入目标分支名确认。`,
      requiredBranchName: activeStage.value.targetBranch,
    };
    return;
  }

  void runConfirmedRelease(null);
}

async function runConfirmedRelease(typedBranch: string | null) {
  confirmModal.value.open = false;
  if (!selectedPipeline.value || !activeStage.value) return;
  await pipeStore.executeStage(
    selectedPipeline.value.id,
    activeStage.value.id,
    approvedRepoIds.value,
    typedBranch
  );
  // Refresh preflight state after execution
  await handleRunPreflight();
}

watch(selectedPipeline, (p) => {
  pipeStore.preflightResult = null;
  pipeStore.liveResults = [];
  if (p) {
    activeStageId.value = p.stages[0]?.id ?? "";
    void pipeStore.loadRunHistory(p.id);
  }
});

onMounted(async () => {
  await pipeStore.ensureListeners();
  if (repoStore.repositories.length === 0) {
    await repoStore.loadRepositories();
  }
  await pipeStore.loadPipelines();
  if (pipeStore.selectedPipelineId) {
    await pipeStore.loadRunHistory(pipeStore.selectedPipelineId);
  }
});
</script>

<template>
  <div class="flex min-h-0 flex-1 overflow-hidden">
    <!-- Left Pipelines List -->
    <aside class="flex w-[clamp(200px,30%,270px)] shrink-0 flex-col border-r border-[var(--border-subtle)] bg-[var(--surface-card)]/60">
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-3.5 py-3">
        <div class="flex items-center gap-1.5 text-[12.5px] font-semibold text-[var(--text-primary)]">
          <Workflow class="h-4 w-4 text-[#f97316]" />
          <span>发布流水线方案</span>
        </div>
        <button
          type="button"
          class="gp-pressable inline-flex h-6 items-center gap-1 rounded bg-[var(--accent-cobalt)] px-2 text-[11px] font-medium text-white"
          @click="openCreateEditor('dual')"
        >
          <Plus class="h-3 w-3" /> 新建
        </button>
      </div>

      <div class="gp-scroll flex-1 space-y-1.5 p-2.5">
        <div
          v-if="pipeStore.pipelines.length === 0"
          class="space-y-2 rounded-[var(--radius-item)] border border-dashed border-[var(--border-subtle)] p-3 text-center text-[11.5px] text-[var(--text-muted)]"
        >
          <p>还没有配置发布流水线</p>
          <div class="flex flex-col gap-1.5 pt-1">
            <button
              type="button"
              class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-1.5 text-[11px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
              @click="openCreateEditor('dual')"
            >
              + 模板：develop_sq → master_sq
            </button>
            <button
              type="button"
              class="gp-pressable rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-1.5 text-[11px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
              @click="openCreateEditor('triple')"
            >
              + 模板：develop → release → main
            </button>
          </div>
        </div>

        <div
          v-for="pipe in pipeStore.pipelines"
          :key="pipe.id"
          role="button"
          tabindex="0"
          class="group cursor-pointer rounded-[var(--radius-item)] border p-2.5 transition-colors"
          :class="
            pipeStore.selectedPipelineId === pipe.id
              ? 'border-[var(--accent-cobalt)]/55 bg-[var(--surface-active)]'
              : 'border-[var(--border-subtle)] bg-[var(--surface-card)] hover:bg-[var(--surface-hover)]'
          "
          @click="pipeStore.selectedPipelineId = pipe.id"
        >
          <div class="flex items-start justify-between gap-1.5">
            <div class="min-w-0">
              <div class="truncate text-[12.5px] font-semibold text-[var(--text-primary)]">
                {{ pipe.name }}
              </div>
              <div class="mt-0.5 truncate text-[11px] text-[var(--text-muted)]">
                {{ pipe.description || `${pipe.stages.length} 个阶段` }}
              </div>
            </div>
            <div class="flex shrink-0 items-center gap-0.5 opacity-0 group-hover:opacity-100" @click.stop>
              <button
                type="button"
                class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-subtle)] hover:text-[var(--text-primary)]"
                title="编辑流水线"
                @click="openEditEditor(pipe)"
              >
                <Edit3 class="h-3 w-3" />
              </button>
              <button
                type="button"
                class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--accent-crimson-bg)]/40 hover:text-[var(--accent-crimson)]"
                title="删除流水线"
                @click="pipeStore.deletePipeline(pipe.id)"
              >
                <Trash2 class="h-3 w-3" />
              </button>
            </div>
          </div>

          <div class="mt-2 flex items-center justify-between font-mono text-[10.5px] text-[var(--text-secondary)]">
            <span>{{ pipe.repositoryIds.length }} 个仓库</span>
            <span>{{ pipe.stages.length }} 阶段</span>
          </div>
        </div>
      </div>
    </aside>

    <!-- Main Pipeline Execution Workspace -->
    <div class="gp-scroll min-h-0 flex-1 p-5">
      <div v-if="!selectedPipeline" class="pt-10">
        <EmptyState
          :icon="Workflow"
          title="自定义多仓库分支发布流水线"
          description="为前端/后端微服务群组配置开发、测试、生产分支流转规则，发布前自动完成脏工作区校验与无损冲突预演，命中受保护分支强制二次确认。"
          action-label="新建发布流水线"
          @action="openCreateEditor('dual')"
        />
      </div>

      <div v-else class="w-full space-y-4">
        <!-- Header Card -->
        <section class="flex flex-wrap items-start justify-between gap-3 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
          <div>
            <h1 class="text-[15px] font-semibold text-[var(--text-primary)]">{{ selectedPipeline.name }}</h1>
            <p class="mt-0.5 text-[12px] text-[var(--text-secondary)]">
              {{ selectedPipeline.description || "自定义多仓库分支流转与受保护生产发布" }} · 已绑定 {{ selectedPipeline.repositoryIds.length }} 个仓库
            </p>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <button
              type="button"
              class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              @click="showHistory = !showHistory"
            >
              <History class="h-3.5 w-3.5" /> 发布记录 ({{ pipeStore.runHistory.length }})
            </button>
            <button
              type="button"
              class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
              @click="openEditEditor(selectedPipeline)"
            >
              <Edit3 class="h-3.5 w-3.5" /> 配置仓库与阶段
            </button>
          </div>
        </section>

        <!-- Visual Stage Selector Flow -->
        <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
          <div class="mb-2.5 flex items-center justify-between gap-2">
            <span class="text-[12.5px] font-semibold text-[var(--text-primary)]">选择要预检与发布的分支流转阶段</span>
            <button
              type="button"
              class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3.5 text-[12px] font-medium text-white disabled:opacity-45"
              :disabled="!activeStage || pipeStore.preflighting || selectedPipeline.repositoryIds.length === 0"
              @click="handleRunPreflight"
            >
              <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': pipeStore.preflighting }" />
              {{ pipeStore.preflighting ? "正在无损冲突预演..." : "开始发布预检 (Dry-Run)" }}
            </button>
          </div>

          <div class="flex flex-wrap items-center gap-2.5">
            <template v-for="(st, idx) in selectedPipeline.stages" :key="st.id">
              <ArrowRight v-if="idx > 0" class="h-4 w-4 shrink-0 text-[var(--text-muted)]" />
              <button
                type="button"
                class="gp-pressable flex flex-col gap-1 rounded-[var(--radius-item)] border px-3.5 py-2.5 text-left transition-all"
                :class="
                  activeStage?.id === st.id
                    ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)]/28 ring-1 ring-[var(--accent-cobalt)]/35'
                    : 'border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 hover:border-[var(--border-strong)]'
                "
                @click="activeStageId = st.id; pipeStore.preflightResult = null"
              >
                <div class="flex items-center gap-1.5 text-[12px] font-semibold text-[var(--text-primary)]">
                  <span>{{ st.name }}</span>
                  <ShieldAlert
                    v-if="isBranchProtected(st.targetBranch)"
                    class="h-3.5 w-3.5 text-[var(--accent-amber)]"
                    title="目标分支受本地生产保护规则约束，执行前必须二次确认"
                  />
                </div>
                <div class="flex items-center gap-1.5 font-mono text-[11px]">
                  <span style="color: var(--gp-color-branch-local)">{{ st.sourceBranch }}</span>
                  <ArrowRight class="h-3 w-3 text-[var(--text-muted)]" />
                  <span style="color: var(--gp-color-branch-current)">{{ st.targetBranch }}</span>
                </div>
                <div class="mt-0.5 flex flex-wrap gap-1 text-[10px] text-[var(--text-muted)]">
                  <span v-if="st.createSnapshotBefore" class="rounded bg-[var(--surface-card)] px-1.5 py-0">写前快照</span>
                  <span v-if="st.noFf" class="rounded bg-[var(--surface-card)] px-1.5 py-0">--no-ff</span>
                  <span v-if="st.pushAfterMerge" class="rounded bg-[var(--accent-cobalt-bg)] px-1.5 py-0 text-[var(--accent-cobalt)]">合并后推送</span>
                </div>
              </button>
            </template>
          </div>
        </section>

        <!-- Dry-Run Preflight Report -->
        <section
          v-if="pipeStore.preflightResult"
          class="space-y-3 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4"
        >
          <div class="flex flex-wrap items-center justify-between gap-2.5">
            <div class="flex flex-wrap items-center gap-2">
              <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">
                发布预检结果 · {{ pipeStore.preflightResult.stage.sourceBranch }} → {{ pipeStore.preflightResult.stage.targetBranch }}
              </h2>
              <span class="rounded bg-[var(--accent-pulse-bg)] px-2 py-0.5 font-mono text-[11px] text-[var(--accent-pulse)]">
                可发布 {{ pipeStore.preflightResult.readyCount }}
              </span>
              <span class="rounded bg-[var(--surface-subtle)] px-2 py-0.5 font-mono text-[11px] text-[var(--text-muted)]">
                无需合并 {{ pipeStore.preflightResult.noopCount }}
              </span>
              <span
                v-if="pipeStore.preflightResult.blockedCount > 0"
                class="rounded bg-[var(--accent-crimson-bg)] px-2 py-0.5 font-mono text-[11px] text-[var(--accent-crimson)]"
              >
                阻塞 {{ pipeStore.preflightResult.blockedCount }}
              </span>
            </div>

            <button
              type="button"
              class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] px-4 text-[12px] font-medium text-white disabled:opacity-45"
              :class="
                pipeStore.preflightResult.requiresProtectedConfirm
                  ? 'bg-[var(--accent-amber)]'
                  : 'bg-[var(--accent-pulse)]'
              "
              :disabled="approvedRepoIds.length === 0 || pipeStore.executing"
              @click="requestExecuteRelease"
            >
              <Play class="h-3.5 w-3.5" />
              {{
                pipeStore.executing
                  ? "正在顺序发布..."
                  : `确认发布选中的 ${approvedRepoIds.length} 个仓库`
              }}
            </button>
          </div>

          <div
            v-if="pipeStore.preflightResult.requiresProtectedConfirm"
            class="flex items-center gap-2 rounded-[var(--radius-item)] border border-[var(--accent-amber)]/40 bg-[var(--accent-amber-bg)]/30 px-3 py-2 text-[11.5px] text-[var(--accent-amber)]"
          >
            <ShieldAlert class="h-4 w-4 shrink-0" />
            <span>
              目标分支「{{ pipeStore.preflightResult.stage.targetBranch }}」属于受保护生产分支。点击发布按钮时将要求输入分支名称二次确认，且每个仓库合并前均自动创建安全快照。
            </span>
          </div>

          <div class="space-y-2">
            <div
              v-for="item in pipeStore.preflightResult.items"
              :key="item.repositoryId"
              class="rounded-[var(--radius-item)] border p-3"
              :class="
                item.readiness === 'blocked'
                  ? 'border-[var(--accent-crimson)]/35 bg-[var(--accent-crimson-bg)]/10'
                  : item.readiness === 'noop'
                    ? 'border-[var(--border-subtle)] bg-[var(--surface-subtle)]/25 opacity-75'
                    : 'border-[var(--border-subtle)] bg-[var(--surface-subtle)]/35'
              "
            >
              <div class="flex flex-wrap items-center justify-between gap-2">
                <label class="flex min-w-0 flex-1 cursor-pointer items-center gap-2.5">
                  <input
                    type="checkbox"
                    :disabled="item.readiness === 'blocked' || item.readiness === 'noop'"
                    :checked="approvedRepoIds.includes(item.repositoryId)"
                    class="h-4 w-4 accent-[var(--accent-cobalt)] disabled:opacity-40"
                    @change="
                      approvedRepoIds = approvedRepoIds.includes(item.repositoryId)
                        ? approvedRepoIds.filter((id) => id !== item.repositoryId)
                        : [...approvedRepoIds, item.repositoryId]
                    "
                  />
                  <span class="truncate text-[13px] font-semibold text-[var(--text-primary)]">
                    {{ item.repositoryName }}
                  </span>
                  <span
                    class="rounded px-1.5 py-0 font-mono text-[10px]"
                    :class="
                      item.readiness === 'ready'
                        ? 'bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]'
                        : item.readiness === 'warning'
                          ? 'bg-[var(--accent-amber-bg)] text-[var(--accent-amber)]'
                          : item.readiness === 'noop'
                            ? 'bg-[var(--surface-card)] text-[var(--text-muted)]'
                            : 'bg-[var(--accent-crimson-bg)] text-[var(--accent-crimson)]'
                    "
                  >
                    {{
                      item.readiness === 'ready'
                        ? '就绪'
                        : item.readiness === 'warning'
                          ? '受保护就绪'
                          : item.readiness === 'noop'
                            ? '已是最新'
                            : '已阻塞'
                    }}
                  </span>
                </label>

                <div class="flex flex-wrap items-center gap-2 font-mono text-[11px]">
                  <span v-if="item.sourceAheadOfTarget > 0" class="text-[var(--accent-cobalt)]">
                    {{ item.sourceAheadOfTarget }} 提交 · {{ item.changedFilesCount }} 文件
                  </span>
                  <span
                    v-if="item.mergeConflictLikely === false"
                    class="inline-flex items-center gap-1 rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-pulse)]"
                  >
                    <CheckCircle2 class="h-3 w-3" /> 无冲突预演通过
                  </span>
                  <span
                    v-else-if="item.mergeConflictLikely === true"
                    class="inline-flex items-center gap-1 rounded bg-[var(--accent-crimson-bg)] px-1.5 py-0 text-[10px] text-[var(--accent-crimson)]"
                  >
                    <AlertTriangle class="h-3 w-3" /> 预计合并冲突
                  </span>
                  <button
                    v-if="item.commitSubjects.length > 0"
                    type="button"
                    class="inline-flex items-center gap-0.5 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                    @click="expandedCommitsRepo[item.repositoryId] = !expandedCommitsRepo[item.repositoryId]"
                  >
                    <ChevronDown v-if="expandedCommitsRepo[item.repositoryId]" class="h-3.5 w-3.5" />
                    <ChevronRight v-else class="h-3.5 w-3.5" />
                    变更清单
                  </button>
                </div>
              </div>

              <!-- Blockers -->
              <div v-if="item.blockers.length > 0" class="mt-2 space-y-0.5 pl-6 text-[11px] text-[var(--accent-crimson)]">
                <div v-for="(b, bIdx) in item.blockers" :key="bIdx">• {{ b }}</div>
                <div v-if="item.conflictFiles.length > 0" class="font-mono text-[10.5px] opacity-85">
                  冲突文件预览：{{ item.conflictFiles.join("、") }}
                </div>
              </div>

              <!-- Expandable Commits to be Released -->
              <div
                v-if="expandedCommitsRepo[item.repositoryId] && item.commitSubjects.length > 0"
                class="mt-2 space-y-1 border-t border-[var(--border-subtle)]/60 pl-6 pt-2 text-[11.5px]"
              >
                <div v-for="(subj, sIdx) in item.commitSubjects" :key="sIdx">
                  <CommitMessageText :subject="subj" :truncate="false" />
                </div>
              </div>
            </div>
          </div>
        </section>

        <!-- Live Execution Results -->
        <section
          v-if="pipeStore.liveResults.length > 0"
          class="space-y-2 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4"
        >
          <h2 class="text-[13px] font-semibold text-[var(--text-primary)]">本次发布执行日志</h2>
          <div class="space-y-1.5 text-[11.5px]">
            <div
              v-for="res in pipeStore.liveResults"
              :key="res.repositoryId"
              class="flex flex-wrap items-center justify-between gap-2 rounded bg-[var(--surface-subtle)]/45 px-3 py-2"
            >
              <div class="flex min-w-0 items-center gap-2">
                <span
                  class="shrink-0 rounded px-1.5 py-0 font-mono text-[10px]"
                  :class="
                    res.status === 'succeeded'
                      ? 'bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]'
                      : res.status === 'skipped'
                        ? 'bg-[var(--surface-card)] text-[var(--text-muted)]'
                        : 'bg-[var(--accent-crimson-bg)] text-[var(--accent-crimson)]'
                  "
                >
                  {{ res.status === 'succeeded' ? '成功' : res.status === 'conflict' ? '合并冲突' : res.status === 'skipped' ? '已跳过' : '失败' }}
                </span>
                <span class="shrink-0 font-semibold text-[var(--text-primary)]">{{ res.repositoryName }}</span>
                <span class="truncate text-[var(--text-secondary)]" :title="res.message">{{ res.message }}</span>
              </div>

              <div class="flex shrink-0 items-center gap-2">
                <button
                  v-if="res.snapshotId"
                  type="button"
                  class="inline-flex items-center gap-1 text-[10.5px] text-[var(--accent-pulse)] hover:underline"
                  @click="router.push('/safety')"
                >
                  <Camera class="h-3 w-3" /> 已存快照
                </button>
                <button
                  v-if="res.status === 'conflict'"
                  type="button"
                  class="inline-flex items-center gap-1 rounded bg-[var(--accent-crimson)] px-2 py-0.5 text-[10.5px] text-white"
                  @click="router.push({ path: '/branches', query: { repoId: res.repositoryId } })"
                >
                  <GitMerge class="h-3 w-3" /> 去解决冲突
                </button>
                <span class="font-mono text-[10.5px] text-[var(--text-muted)]">{{ res.durationMs }}ms</span>
              </div>
            </div>
          </div>
        </section>

        <!-- Release History -->
        <section
          v-if="showHistory && pipeStore.runHistory.length > 0"
          class="space-y-2 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4"
        >
          <h2 class="text-[13px] font-semibold text-[var(--text-primary)]">历史发布记录</h2>
          <div class="space-y-2 text-[11.5px]">
            <div
              v-for="run in pipeStore.runHistory"
              :key="run.id"
              class="rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/35 p-2.5"
            >
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2">
                  <span class="font-semibold text-[var(--text-primary)]">{{ run.stageName }}</span>
                  <span class="font-mono text-[11px] text-[var(--text-secondary)]">
                    {{ run.sourceBranch }} → {{ run.targetBranch }}
                  </span>
                  <span class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 font-mono text-[10px] text-[var(--accent-pulse)]">
                    成功 {{ run.succeededCount }}
                  </span>
                  <span v-if="run.failedCount > 0" class="rounded bg-[var(--accent-crimson-bg)] px-1.5 py-0 font-mono text-[10px] text-[var(--accent-crimson)]">
                    失败 {{ run.failedCount }}
                  </span>
                </div>
                <span class="font-mono text-[10.5px] text-[var(--text-muted)]">
                  {{ formatRelativeTime(run.createdAt) }}
                </span>
              </div>
            </div>
          </div>
        </section>
      </div>
    </div>

    <!-- Pipeline Create / Edit Modal -->
    <Teleport to="body">
      <div
        v-if="editor.open"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs"
        @click.self="editor.open = false"
      >
        <div class="flex max-h-[88vh] w-full max-w-[780px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
          <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
            <h3 class="text-[14px] font-semibold text-[var(--text-primary)]">
              {{ editor.id ? "编辑分支发布流水线" : "新建自定义分支发布流水线" }}
            </h3>
            <button type="button" class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)]" @click="editor.open = false">
              <X class="h-4 w-4" />
            </button>
          </div>

          <div class="gp-scroll flex-1 space-y-4 p-4 text-[12px]">
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div>
                <label class="mb-1 block text-[11px] text-[var(--text-secondary)]">流水线名称</label>
                <input
                  v-model="editor.name"
                  type="text"
                  placeholder="例如：物业前端统一发布"
                  class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[var(--text-primary)] focus:outline-none"
                />
              </div>
              <div>
                <label class="mb-1 block text-[11px] text-[var(--text-secondary)]">用途说明</label>
                <input
                  v-model="editor.description"
                  type="text"
                  placeholder="描述涉及的项目与发布节奏"
                  class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[var(--text-primary)] focus:outline-none"
                />
              </div>
            </div>

            <!-- Stages Config -->
            <div class="space-y-2">
              <div class="flex items-center justify-between">
                <span class="text-[12px] font-semibold text-[var(--text-primary)]">自定义分支流转阶段</span>
                <button
                  type="button"
                  class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-0.5 text-[11px] text-[var(--accent-cobalt)]"
                  @click="addStageToEditor"
                >
                  <Plus class="h-3 w-3" /> 添加阶段
                </button>
              </div>
              <div
                v-for="(st, idx) in editor.stages"
                :key="st.id"
                class="space-y-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/35 p-3"
              >
                <div class="grid grid-cols-1 gap-2 sm:grid-cols-3">
                  <input
                    v-model="st.name"
                    type="text"
                    placeholder="阶段名（如 发布生产）"
                    class="h-7 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-[11.5px] text-[var(--text-primary)]"
                  />
                  <input
                    v-model="st.sourceBranch"
                    type="text"
                    placeholder="来源分支（如 develop_sq）"
                    class="h-7 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 font-mono text-[11.5px] text-[var(--text-primary)]"
                  />
                  <div class="flex items-center gap-1.5">
                    <input
                      v-model="st.targetBranch"
                      type="text"
                      placeholder="目标分支（如 master_sq）"
                      class="h-7 flex-1 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 font-mono text-[11.5px] text-[var(--text-primary)]"
                    />
                    <button
                      v-if="editor.stages.length > 1"
                      type="button"
                      class="rounded p-1 text-[var(--text-muted)] hover:text-[var(--accent-crimson)]"
                      @click="editor.stages.splice(idx, 1)"
                    >
                      <Trash2 class="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
                <div class="flex flex-wrap items-center gap-4 text-[11px] text-[var(--text-secondary)]">
                  <label class="inline-flex items-center gap-1.5">
                    <input v-model="st.createSnapshotBefore" type="checkbox" class="accent-[var(--accent-pulse)]" /> 合并前建快照
                  </label>
                  <label class="inline-flex items-center gap-1.5">
                    <input v-model="st.requireCleanWorkspace" type="checkbox" class="accent-[var(--accent-cobalt)]" /> 工作区须干净
                  </label>
                  <label class="inline-flex items-center gap-1.5">
                    <input v-model="st.requireSourcePushed" type="checkbox" class="accent-[var(--accent-cobalt)]" /> 来源须已推送
                  </label>
                  <label class="inline-flex items-center gap-1.5">
                    <input v-model="st.noFf" type="checkbox" class="accent-[var(--accent-cobalt)]" /> 保留合并提交 (--no-ff)
                  </label>
                  <label class="inline-flex items-center gap-1.5">
                    <input v-model="st.pushAfterMerge" type="checkbox" class="accent-[var(--accent-amber)]" /> 合并后自动推送
                  </label>
                </div>
              </div>
            </div>

            <!-- Bind Repositories -->
            <div class="space-y-2">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <span class="text-[12px] font-semibold text-[var(--text-primary)]">
                  绑定参与发布的仓库（已选 {{ editor.repositoryIds.length }}）
                </span>
                <div class="flex flex-wrap items-center gap-1.5">
                  <button
                    v-for="g in repoStore.groups"
                    :key="g.id"
                    type="button"
                    class="rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 py-0.5 text-[10.5px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                    @click="importGroupIntoEditor(g.id)"
                  >
                    + 导入「{{ g.name }}」
                  </button>
                </div>
              </div>
              <input
                v-model="editor.repoSearch"
                type="text"
                placeholder="搜索仓库名称或路径..."
                class="h-7 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--text-primary)]"
              />
              <div class="max-h-[190px] divide-y divide-[var(--border-subtle)]/40 overflow-y-auto rounded border border-[var(--border-subtle)]">
                <label
                  v-for="r in editorFilteredRepos"
                  :key="r.id"
                  class="flex cursor-pointer items-center justify-between gap-2 px-2.5 py-1.5 hover:bg-[var(--surface-hover)]"
                >
                  <div class="flex min-w-0 items-center gap-2">
                    <input
                      type="checkbox"
                      :checked="editor.repositoryIds.includes(r.id)"
                      class="accent-[var(--accent-cobalt)]"
                      @change="toggleEditorRepo(r.id)"
                    />
                    <span class="truncate font-medium text-[var(--text-primary)]">{{ r.customName || r.name }}</span>
                  </div>
                  <span class="shrink-0 font-mono text-[10.5px] text-[var(--text-muted)]">
                    {{ r.status.currentBranch || "HEAD" }}
                  </span>
                </label>
              </div>
            </div>
          </div>

          <div class="flex justify-end gap-2 border-t border-[var(--border-subtle)] px-4 py-3">
            <button
              type="button"
              class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-1.5 text-[12px] text-[var(--text-secondary)]"
              @click="editor.open = false"
            >
              取消
            </button>
            <button
              type="button"
              class="gp-pressable rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-4 py-1.5 text-[12px] font-medium text-white disabled:opacity-45"
              :disabled="!editor.name.trim() || editor.stages.length === 0"
              @click="submitEditor"
            >
              保存发布流水线
            </button>
          </div>
        </div>
      </div>
    </Teleport>

    <!-- Protected Production Branch Confirmation Modal -->
    <DangerousActionModal
      :open="confirmModal.open"
      :title="confirmModal.title"
      :description="confirmModal.description"
      confirm-label="确认创建快照并执行发布"
      auto-snapshot-notice="每个待发布仓库在切换与合并前都将强制创建安全快照，随时可一键回滚"
      :required-branch-name="confirmModal.requiredBranchName"
      danger-level="danger"
      @cancel="confirmModal.open = false"
      @confirm="(typed) => runConfirmedRelease(typed)"
    />
  </div>
</template>
