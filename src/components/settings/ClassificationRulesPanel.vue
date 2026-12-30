<script setup lang="ts">
import { onMounted, ref } from "vue";
import { Eye, Lock, Play, Plus, Sparkles, Trash2 } from "lucide-vue-next";
import { classificationApi } from "@/api/classification";
import { pushToast } from "@/composables/useToast";
import { useRepositoriesStore } from "@/stores/repositories";
import type {
  ClassificationPreview,
  ClassificationRule,
  ClassificationRuleInput,
} from "@/types/ipc";

const repoStore = useRepositoriesStore();

const rules = ref<ClassificationRule[]>([]);
const preview = ref<ClassificationPreview | null>(null);
const loadingRules = ref(false);
const loadingPreview = ref(false);
const applying = ref(false);
const showCreate = ref(false);

const newRule = ref<ClassificationRuleInput>({
  name: "",
  enabled: true,
  priority: 60,
  matchType: "path_contains",
  pattern: "",
  targetGroupId: "",
  targetTagName: "",
  targetTagColor: "cobalt",
});

async function loadRules() {
  loadingRules.value = true;
  try {
    rules.value = await classificationApi.listRules();
  } finally {
    loadingRules.value = false;
  }
}

async function toggleRuleEnabled(rule: ClassificationRule) {
  await classificationApi.saveRule({
    id: rule.id,
    name: rule.name,
    enabled: !rule.enabled,
    priority: rule.priority,
    matchType: rule.matchType,
    pattern: rule.pattern,
    targetGroupId: rule.targetGroupId,
    targetTagName: rule.targetTagName,
    targetTagColor: rule.targetTagColor,
  });
  rule.enabled = !rule.enabled;
  preview.value = null;
}

async function submitNewRule() {
  try {
    await classificationApi.saveRule({
      ...newRule.value,
      targetGroupId: newRule.value.targetGroupId || null,
      targetTagName: newRule.value.targetTagName || null,
    });
    newRule.value = {
      name: "",
      enabled: true,
      priority: 60,
      matchType: "path_contains",
      pattern: "",
      targetGroupId: "",
      targetTagName: "",
      targetTagColor: "cobalt",
    };
    showCreate.value = false;
    preview.value = null;
    await loadRules();
    pushToast("已保存自动分类规则", "success");
  } catch (err) {
    pushToast("规则无效", "error", String(err));
  }
}

async function removeRule(id: string) {
  await classificationApi.deleteRule(id);
  preview.value = null;
  await loadRules();
}

async function runPreview() {
  loadingPreview.value = true;
  try {
    preview.value = await classificationApi.previewRules();
  } catch (err) {
    pushToast("预览失败", "error", String(err));
  } finally {
    loadingPreview.value = false;
  }
}

async function runApply() {
  applying.value = true;
  try {
    const res = await classificationApi.applyRules();
    await Promise.all([
      repoStore.loadGroups(),
      repoStore.loadTags(),
      repoStore.loadRepositories(),
      repoStore.loadDashboard(),
    ]);
    preview.value = null;
    pushToast(
      "自动分类已应用",
      "success",
      `更新分组 ${res.updatedGroups} 个 · 新增标签关联 ${res.updatedTags} 条 · 锁定保护跳过 ${res.skippedLocked} 个`
    );
  } catch (err) {
    pushToast("应用分类失败", "error", String(err));
  } finally {
    applying.value = false;
  }
}

function matchTypeLabel(mt: ClassificationRule["matchType"]): string {
  switch (mt) {
    case "path_contains":
      return "路径包含";
    case "name_regex":
      return "名称正则";
    case "remote_contains":
      return "远程地址包含";
    case "marker_file":
      return "特征文件存在";
  }
}

function groupNameById(gid: string | null): string | null {
  if (!gid) return null;
  return repoStore.groups.find((g) => g.id === gid)?.name ?? gid;
}

onMounted(loadRules);
</script>

<template>
  <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div>
        <h2 class="flex items-center gap-1.5 text-[13.5px] font-semibold text-[var(--text-primary)]">
          <Sparkles class="h-4 w-4 text-[var(--accent-cobalt)]" />
          自动分类与多标签规则引擎
        </h2>
        <p class="mt-0.5 text-[12px] text-[var(--text-secondary)]">
          根据目录、名称正则、远程域名或技术栈特征文件自动归类与打标；手选分组默认锁定，自动规则绝不覆盖
        </p>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          @click="showCreate = !showCreate"
        >
          <Plus class="h-3.5 w-3.5" />
          新增规则
        </button>
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[12px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
          :disabled="loadingPreview"
          @click="runPreview"
        >
          <Eye class="h-3.5 w-3.5" />
          {{ loadingPreview ? "预演中..." : "预览匹配结果" }}
        </button>
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3 text-[12px] font-medium text-white disabled:opacity-50"
          :disabled="applying"
          @click="runApply"
        >
          <Play class="h-3 w-3" />
          {{ applying ? "应用中..." : "一键应用规则" }}
        </button>
      </div>
    </div>

    <!-- Create Rule Form -->
    <div
      v-if="showCreate"
      class="mt-3 grid grid-cols-1 gap-2.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 p-3 text-[12px] @min-[480px]:grid-cols-2"
    >
      <input
        v-model="newRule.name"
        type="text"
        placeholder="规则名称（如：物业 ERP 前缀）"
        class="h-7 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[var(--text-primary)] focus:outline-none"
      />
      <div class="flex items-center gap-2">
        <select v-model="newRule.matchType" class="gp-select flex-1">
          <option value="path_contains">路径包含</option>
          <option value="name_regex">仓库名称正则</option>
          <option value="remote_contains">远程 URL 包含</option>
          <option value="marker_file">根目录存在文件</option>
        </select>
        <input
          v-model.number="newRule.priority"
          type="number"
          min="1"
          max="999"
          title="优先级（数字越小越优先）"
          class="h-7 w-16 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2 text-right font-mono text-[var(--text-primary)] focus:outline-none"
        />
      </div>
      <input
        v-model="newRule.pattern"
        type="text"
        placeholder="匹配值（如：^roc- 或 /company-project-folder/ 或 pom.xml）"
        class="h-7 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 font-mono text-[var(--text-primary)] focus:outline-none @min-[480px]:col-span-2"
      />
      <select v-model="newRule.targetGroupId" class="gp-select">
        <option value="">不设置主分组（仅打标签）</option>
        <option v-for="g in repoStore.groups" :key="g.id" :value="g.id">
          归入分组：{{ g.name }}
        </option>
      </select>
      <div class="flex items-center gap-2">
        <input
          v-model="newRule.targetTagName"
          type="text"
          placeholder="追加标签名（可选，如：物业ERP）"
          class="h-7 flex-1 rounded border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[var(--text-primary)] focus:outline-none"
        />
        <button
          type="button"
          class="gp-pressable h-7 rounded bg-[var(--accent-cobalt)] px-3 text-[12px] font-medium text-white"
          @click="submitNewRule"
        >
          保存
        </button>
      </div>
    </div>

    <!-- Rules List -->
    <div class="mt-3 divide-y divide-[var(--border-subtle)]/50 rounded-[var(--radius-item)] border border-[var(--border-subtle)]">
      <div
        v-for="r in rules"
        :key="r.id"
        class="flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-[12px]"
      >
        <div class="flex min-w-0 flex-1 items-center gap-2.5">
          <input
            type="checkbox"
            :checked="r.enabled"
            class="h-3.5 w-3.5 accent-[var(--accent-cobalt)]"
            @change="toggleRuleEnabled(r)"
          />
          <span class="font-medium text-[var(--text-primary)]" :class="{ 'opacity-50': !r.enabled }">
            {{ r.name }}
          </span>
          <span class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 text-[10.5px] text-[var(--text-secondary)]">
            {{ matchTypeLabel(r.matchType) }}
          </span>
          <code class="truncate rounded bg-[var(--surface-subtle)]/70 px-1.5 py-0 text-[11px] text-[var(--text-muted)]">
            {{ r.pattern }}
          </code>
        </div>

        <div class="flex shrink-0 items-center gap-2 text-[11px]">
          <span
            v-if="r.targetGroupId"
            class="rounded bg-[var(--accent-cobalt-bg)] px-1.5 py-0.5 text-[var(--accent-cobalt)]"
          >
            分组 → {{ groupNameById(r.targetGroupId) }}
          </span>
          <span
            v-if="r.targetTagName"
            class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0.5 text-[var(--accent-pulse)]"
          >
            +{{ r.targetTagName }}
          </span>
          <button
            v-if="!r.isBuiltin"
            type="button"
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--accent-crimson)]"
            title="删除规则"
            @click="removeRule(r.id)"
          >
            <Trash2 class="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </div>

    <!-- Preview Result -->
    <div
      v-if="preview"
      class="mt-4 rounded-[var(--radius-item)] border border-[var(--accent-cobalt)]/40 bg-[var(--surface-subtle)]/40 p-3"
    >
      <div class="mb-2 flex flex-wrap items-center justify-between gap-2 text-[12px]">
        <span class="font-semibold text-[var(--text-primary)]">
          规则匹配预览：拟更新分组 {{ preview.willUpdateGroups }} 个 · 更新标签仓库 {{ preview.willUpdateTags }} 个 · 锁定保护跳过 {{ preview.lockedGroupSkips }} 个
        </span>
        <button type="button" class="text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)]" @click="preview = null">
          收起预览
        </button>
      </div>
      <div v-if="preview.items.length === 0" class="py-3 text-center text-[11.5px] text-[var(--text-muted)]">
        当前所有未锁定仓库与规则状态已一致，无待变更项。
      </div>
      <div v-else class="gp-subscroll max-h-60 space-y-1">
        <div
          v-for="item in preview.items"
          :key="item.repositoryId"
          class="flex flex-wrap items-center justify-between gap-2 rounded px-2 py-1 text-[11.5px] hover:bg-[var(--surface-hover)]"
        >
          <div class="flex min-w-0 items-center gap-2">
            <span class="font-medium text-[var(--text-primary)]">{{ item.repositoryName }}</span>
            <span
              v-if="item.groupSkippedByLock"
              class="inline-flex items-center gap-0.5 rounded bg-[var(--accent-amber-bg)] px-1.5 text-[10px] text-[var(--accent-amber)]"
              title="已手选锁定主分组，跳过主分组变更"
            >
              <Lock class="h-2.5 w-2.5" /> 保留「{{ item.currentGroupName }}」
            </span>
            <span
              v-else-if="item.proposedGroupName && item.proposedGroupId !== item.currentGroupId"
              class="rounded bg-[var(--accent-cobalt-bg)] px-1.5 text-[10px] text-[var(--accent-cobalt)]"
            >
              {{ item.currentGroupName || "未分组" }} → {{ item.proposedGroupName }}
            </span>
          </div>
          <div class="flex flex-wrap items-center gap-1">
            <span
              v-for="t in item.proposedTags"
              :key="t"
              class="rounded bg-[var(--accent-pulse-bg)] px-1.5 text-[10px] text-[var(--accent-pulse)]"
            >
              #{{ t }}
            </span>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>
