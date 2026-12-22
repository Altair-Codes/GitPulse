<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  BookMarked,
  Check,
  Copy,
  Edit3,
  FileText,
  Plus,
  RotateCcw,
  Save,
  Sparkles,
  Trash2,
  X,
} from "lucide-vue-next";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import {
  buildFormattedPrefix,
  DEFAULT_COMMIT_CONVENTIONS,
  DEFAULT_COMMIT_GUIDELINE_NOTES,
  resolveRuleColorVar,
} from "@/composables/useCommitConventions";
import { pushToast } from "@/composables/useToast";
import { useAppStore } from "@/stores/app";
import type { CommitConventionRule } from "@/types/ipc";

const appStore = useAppStore();

const rules = computed<CommitConventionRule[]>(() => appStore.settings.commitConventions ?? []);
const enabledRules = computed(() => rules.value.filter((r) => r.enabled));

// Interactive commit message composer / tester
const composerPrefix = ref("feat");
const composerScope = ref("");
const composerBody = ref("新增本地 Git 提交规范模板引用");

const selectedComposerRule = computed(
  () =>
    rules.value.find((r) => r.prefix.toLowerCase() === composerPrefix.value.toLowerCase()) ??
    enabledRules.value[0] ??
    null
);

const composedMessage = computed(() => {
  const prefix = buildFormattedPrefix(composerPrefix.value || "feat", composerScope.value);
  return `${prefix}${composerBody.value.trim() || "简要说明本次改动"}`;
});

// Guidelines markdown/plain notes editor
const guidelineNotes = ref(appStore.settings.commitGuidelineNotes || DEFAULT_COMMIT_GUIDELINE_NOTES);
const notesDirty = computed(() => guidelineNotes.value !== (appStore.settings.commitGuidelineNotes || ""));
const savingNotes = ref(false);

watch(
  () => appStore.settings.commitGuidelineNotes,
  (val) => {
    if (val !== undefined && !notesDirty.value) {
      guidelineNotes.value = val;
    }
  }
);

// Add / Edit rule modal state
const editingRule = ref<{
  open: boolean;
  isNew: boolean;
  id: string;
  prefix: string;
  label: string;
  description: string;
  example: string;
  scopesText: string;
  useCustomColor: boolean;
  color: string;
  enabled: boolean;
}>({
  open: false,
  isNew: true,
  id: "",
  prefix: "",
  label: "",
  description: "",
  example: "",
  scopesText: "",
  useCustomColor: false,
  color: "#38bdf8",
  enabled: true,
});

function badgeStyle(rule: CommitConventionRule): Record<string, string> {
  const c = resolveRuleColorVar(rule);
  return {
    color: c,
    backgroundColor: `color-mix(in srgb, ${c} 14%, transparent)`,
    borderColor: `color-mix(in srgb, ${c} 34%, transparent)`,
  };
}

function openNewRuleDialog() {
  editingRule.value = {
    open: true,
    isNew: true,
    id: `conv-${Date.now()}`,
    prefix: "",
    label: "",
    description: "",
    example: "",
    scopesText: "ui, api",
    useCustomColor: true,
    color: "#f97316",
    enabled: true,
  };
}

function openEditRuleDialog(rule: CommitConventionRule) {
  editingRule.value = {
    open: true,
    isNew: false,
    id: rule.id,
    prefix: rule.prefix,
    label: rule.label,
    description: rule.description,
    example: rule.example,
    scopesText: rule.scopes.join(", "),
    useCustomColor: Boolean(rule.color),
    color: rule.color || "#38bdf8",
    enabled: rule.enabled,
  };
}

async function submitRuleDialog() {
  const form = editingRule.value;
  const cleanPrefix = form.prefix.trim().replace(/:+$/, "");
  if (!cleanPrefix || !/^[a-zA-Z][a-zA-Z0-9_-]{0,20}$/.test(cleanPrefix)) {
    pushToast("前缀格式不正确", "warning", "请使用英文字母开头的简短标识，如 feat、hotfix、release");
    return;
  }
  const cleanLabel = form.label.trim() || cleanPrefix;
  const scopes = form.scopesText
    .split(/[,，\s]+/)
    .map((s) => s.trim())
    .filter(Boolean);

  const nextRule: CommitConventionRule = {
    id: form.id,
    prefix: cleanPrefix,
    label: cleanLabel,
    description: form.description.trim() || `${cleanLabel}相关提交`,
    example:
      form.example.trim() ||
      `${cleanPrefix}${scopes[0] ? `(${scopes[0]})` : ""}: 示例提交说明`,
    template: scopes.length > 0 ? `${cleanPrefix}({scope}): ` : `${cleanPrefix}: `,
    scopes,
    color: form.useCustomColor ? form.color : null,
    enabled: form.enabled,
  };

  let nextList: CommitConventionRule[];
  if (form.isNew) {
    if (rules.value.some((r) => r.prefix.toLowerCase() === cleanPrefix.toLowerCase())) {
      pushToast("规范前缀已存在", "warning", `已存在名为 ${cleanPrefix} 的提交规范`);
      return;
    }
    nextList = [...rules.value, nextRule];
  } else {
    nextList = rules.value.map((r) => (r.id === form.id ? nextRule : r));
  }

  await appStore.saveCommitConventions(nextList);
  editingRule.value.open = false;
  pushToast(form.isNew ? "已新增提交规范" : "已更新提交规范", "success", `${cleanPrefix} · ${cleanLabel}`);
}

async function toggleRuleEnabled(rule: CommitConventionRule) {
  const nextList = rules.value.map((r) =>
    r.id === rule.id ? { ...r, enabled: !r.enabled } : r
  );
  await appStore.saveCommitConventions(nextList);
}

async function deleteRule(rule: CommitConventionRule) {
  const nextList = rules.value.filter((r) => r.id !== rule.id);
  await appStore.saveCommitConventions(nextList);
  pushToast("已移除提交规范", "info", rule.prefix);
}

async function restoreDefaultRules() {
  await appStore.saveCommitConventions(
    DEFAULT_COMMIT_CONVENTIONS.map((c) => ({ ...c, scopes: [...c.scopes] })),
    DEFAULT_COMMIT_GUIDELINE_NOTES
  );
  guidelineNotes.value = DEFAULT_COMMIT_GUIDELINE_NOTES;
  pushToast("已恢复默认提交规范与说明", "success");
}

async function saveNotes() {
  savingNotes.value = true;
  try {
    await appStore.saveCommitConventions(rules.value, guidelineNotes.value);
    pushToast("已保存团队提交规范备注", "success");
  } finally {
    savingNotes.value = false;
  }
}

async function copyText(text: string, label: string) {
  try {
    await navigator.clipboard.writeText(text);
    pushToast(`已复制${label}`, "success", text.slice(0, 60));
  } catch {
    pushToast("复制失败", "error");
  }
}

function buildRulesSummaryForCopy(): string {
  const lines = [
    "# Git 提交规范",
    "",
    ...enabledRules.value.map(
      (r) => `- \`${r.prefix}\`（${r.label}）：${r.description}（示例：\`${r.example}\`）`
    ),
    "",
    "## 补充约定",
    guidelineNotes.value.trim(),
  ];
  return lines.join("\n");
}
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full">
    <div class="mx-auto max-w-[1040px] space-y-[var(--gp-section-gap)] p-[var(--gp-page-p)]">
      <!-- Top Header Banner -->
      <section class="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-4 py-3.5">
        <div class="flex items-start gap-3">
          <div
            class="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px]"
            style="background: color-mix(in srgb, #f472b6 16%, transparent); color: #f472b6"
          >
            <BookMarked class="h-4.5 w-4.5" />
          </div>
          <div>
            <h1 class="text-[14.5px] font-semibold text-[var(--text-primary)]">
              Git 提交规范与快捷引用库
            </h1>
            <p class="mt-0.5 text-[12px] text-[var(--text-secondary)]">
              在此维护个人或团队的提交前缀规范与常用作用域；在任意仓库「工作区」提交代码时均可一键点击引用并实时彩色校验
            </p>
          </div>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            title="复制整套规范 Markdown 便于分享或粘贴给 AI 编程工具"
            @click="copyText(buildRulesSummaryForCopy(), '整套规范 Markdown')"
          >
            <Copy class="h-3.5 w-3.5" /> 复制规范文档
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-3 text-[12px] text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            @click="restoreDefaultRules"
          >
            <RotateCcw class="h-3.5 w-3.5" /> 恢复默认
          </button>
          <button
            type="button"
            class="gp-pressable inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3 text-[12px] font-medium text-white hover:opacity-90"
            @click="openNewRuleDialog"
          >
            <Plus class="h-3.5 w-3.5" /> 新增自定义规范
          </button>
        </div>
      </section>

      <!-- Interactive Commit Builder & Live Preview -->
      <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-1.5 text-[13px] font-semibold text-[var(--text-primary)]">
            <Sparkles class="h-4 w-4 text-[var(--accent-pulse)]" />
            <span>规范提交预览构造器</span>
          </div>
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[11.5px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
            @click="copyText(composedMessage, '规范提交文案')"
          >
            <Copy class="h-3 w-3" /> 复制生成文案
          </button>
        </div>

        <div class="mt-3 flex flex-wrap items-center gap-1.5">
          <button
            v-for="r in enabledRules"
            :key="r.id"
            type="button"
            class="gp-pressable inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 font-mono text-[11px] font-semibold transition-all"
            :class="composerPrefix === r.prefix ? 'ring-2 ring-[var(--accent-cobalt)]/50' : 'opacity-80 hover:opacity-100'"
            :style="badgeStyle(r)"
            @click="composerPrefix = r.prefix"
          >
            <span>{{ r.prefix }}</span>
            <span class="font-sans text-[10px] font-normal opacity-85">{{ r.label }}</span>
          </button>
        </div>

        <div class="mt-3 grid grid-cols-1 gap-2 @min-[560px]:grid-cols-[180px_1fr]">
          <div>
            <input
              v-model="composerScope"
              type="text"
              placeholder="作用域（可选，如 ui / api）"
              class="h-8 w-full rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[12px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
            />
            <div
              v-if="selectedComposerRule && selectedComposerRule.scopes.length > 0"
              class="mt-1.5 flex flex-wrap gap-1"
            >
              <button
                v-for="sc in selectedComposerRule.scopes"
                :key="sc"
                type="button"
                class="rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-1.5 py-0 font-mono text-[10px] text-[var(--text-secondary)] hover:border-[var(--accent-cobalt)] hover:text-[var(--text-primary)]"
                @click="composerScope = composerScope === sc ? '' : sc"
              >
                {{ sc }}
              </button>
            </div>
          </div>
          <input
            v-model="composerBody"
            type="text"
            placeholder="输入本次修改简述..."
            class="h-8 w-full rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 text-[12px] text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
          />
        </div>

        <div class="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 px-3 py-2 text-[12.5px]">
          <CommitMessageText :subject="composedMessage" :truncate="false" />
          <span class="font-mono text-[10.5px] text-[var(--text-muted)] selectable">
            {{ composedMessage }}
          </span>
        </div>
      </section>

      <!-- Convention Rules Table / Cards -->
      <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
        <div class="mb-3 flex items-center justify-between">
          <div>
            <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">
              提交类型清单（{{ enabledRules.length }} / {{ rules.length }} 已启用）
            </h2>
            <p class="mt-0.5 text-[11.5px] text-[var(--text-muted)]">
              启用的规范会直接显示在仓库「工作区」提交输入框上方，支持一键填入前缀与作用域
            </p>
          </div>
        </div>

        <div class="grid grid-cols-1 gap-2.5 @min-[720px]:grid-cols-2">
          <div
            v-for="rule in rules"
            :key="rule.id"
            class="flex flex-col justify-between gap-2 rounded-[var(--radius-item)] border p-3 transition-colors"
            :class="
              rule.enabled
                ? 'border-[var(--border-subtle)] bg-[var(--surface-subtle)]/25'
                : 'border-[var(--border-subtle)]/60 bg-[var(--surface-subtle)]/10 opacity-60'
            "
          >
            <div>
              <div class="flex items-center justify-between gap-2">
                <div class="flex items-center gap-2">
                  <span
                    class="inline-flex items-center rounded border px-2 py-0.5 font-mono text-[11.5px] font-semibold"
                    :style="badgeStyle(rule)"
                  >
                    {{ rule.prefix }}
                  </span>
                  <span class="text-[12.5px] font-semibold text-[var(--text-primary)]">
                    {{ rule.label }}
                  </span>
                </div>

                <div class="flex items-center gap-1">
                  <button
                    type="button"
                    class="gp-pressable rounded px-1.5 py-0.5 text-[10.5px] border border-[var(--border-subtle)]"
                    :class="rule.enabled ? 'text-[var(--accent-pulse)]' : 'text-[var(--text-muted)]'"
                    @click="toggleRuleEnabled(rule)"
                  >
                    {{ rule.enabled ? "已启用" : "已停用" }}
                  </button>
                  <button
                    type="button"
                    class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
                    title="编辑规范"
                    @click="openEditRuleDialog(rule)"
                  >
                    <Edit3 class="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--accent-crimson-bg)]/40 hover:text-[var(--accent-crimson)]"
                    title="删除规范"
                    @click="deleteRule(rule)"
                  >
                    <Trash2 class="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>

              <p class="mt-1.5 text-[11.5px] text-[var(--text-secondary)]">
                {{ rule.description }}
              </p>

              <div class="mt-2 rounded bg-[var(--surface-card)] px-2 py-1 text-[11px] text-[var(--text-secondary)]">
                <CommitMessageText :subject="rule.example" :truncate="false" />
              </div>
            </div>

            <div class="flex flex-wrap items-center justify-between gap-2 pt-1">
              <div class="flex flex-wrap items-center gap-1">
                <span class="text-[10.5px] text-[var(--text-muted)]">常用作用域：</span>
                <span
                  v-for="sc in rule.scopes"
                  :key="sc"
                  class="rounded bg-[var(--surface-subtle)] px-1.5 py-0 font-mono text-[10px] text-[var(--text-secondary)]"
                >
                  {{ sc }}
                </span>
                <span v-if="rule.scopes.length === 0" class="text-[10px] text-[var(--text-muted)]">无限定</span>
              </div>
              <button
                type="button"
                class="text-[10.5px] text-[var(--accent-cobalt)] hover:underline"
                @click="copyText(rule.example, '示例提交')"
              >
                复制示例
              </button>
            </div>
          </div>
        </div>
      </section>

      <!-- Team / Personal Guideline Notes -->
      <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-1.5">
            <FileText class="h-4 w-4 text-[var(--accent-cobalt)]" />
            <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">
              团队 / 个人提交规范备忘
            </h2>
          </div>
          <button
            type="button"
            class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3 text-[11.5px] font-medium text-white disabled:opacity-45"
            :disabled="!notesDirty || savingNotes"
            @click="saveNotes"
          >
            <Save class="h-3.5 w-3.5" /> {{ savingNotes ? "保存中..." : "保存备忘" }}
          </button>
        </div>
        <p class="mt-0.5 text-[11.5px] text-[var(--text-muted)]">
          记录团队分支命名规范、需求号关联格式、禁止提交文件清单或发版前检查项，本地持久化保存
        </p>
        <textarea
          v-model="guidelineNotes"
          rows="5"
          placeholder="在此编写团队 Git 提交规范与说明..."
          class="mt-3 w-full resize-y rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 p-3 font-mono text-[12px] leading-relaxed text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
        />
      </section>
    </div>

    <!-- Add / Edit Rule Modal -->
    <Teleport to="body">
      <div
        v-if="editingRule.open"
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs"
        @click.self="editingRule.open = false"
      >
        <div class="w-full max-w-[460px] rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] p-4 shadow-[var(--shadow-popover)]">
          <div class="flex items-center justify-between border-b border-[var(--border-subtle)] pb-2.5">
            <h3 class="text-[14px] font-semibold text-[var(--text-primary)]">
              {{ editingRule.isNew ? "新增自定义提交规范" : `编辑规范 · ${editingRule.prefix}` }}
            </h3>
            <button
              type="button"
              class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)]"
              @click="editingRule.open = false"
            >
              <X class="h-4 w-4" />
            </button>
          </div>

          <div class="mt-3 space-y-3 text-[12px]">
            <div class="grid grid-cols-2 gap-2.5">
              <div>
                <label class="mb-1 block text-[11px] text-[var(--text-secondary)]">提交前缀 (英文标识)</label>
                <input
                  v-model="editingRule.prefix"
                  type="text"
                  placeholder="例如：hotfix / release"
                  class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
                />
              </div>
              <div>
                <label class="mb-1 block text-[11px] text-[var(--text-secondary)]">中文名称</label>
                <input
                  v-model="editingRule.label"
                  type="text"
                  placeholder="例如：紧急热修"
                  class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
                />
              </div>
            </div>

            <div>
              <label class="mb-1 block text-[11px] text-[var(--text-secondary)]">适用场景说明</label>
              <input
                v-model="editingRule.description"
                type="text"
                placeholder="说明何时使用此提交规范..."
                class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
              />
            </div>

            <div>
              <label class="mb-1 block text-[11px] text-[var(--text-secondary)]">常用作用域（逗号分隔，提交时可一键点选）</label>
              <input
                v-model="editingRule.scopesText"
                type="text"
                placeholder="例如：ui, api, auth, billing"
                class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 font-mono text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
              />
            </div>

            <div>
              <label class="mb-1 block text-[11px] text-[var(--text-secondary)]">参考示例</label>
              <input
                v-model="editingRule.example"
                type="text"
                placeholder="例如：hotfix(pay): 修复支付宝回调重复入账"
                class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[var(--text-primary)] focus:border-[var(--accent-cobalt)] focus:outline-none"
              />
            </div>

            <div class="flex items-center justify-between rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-3 py-2">
              <label class="inline-flex cursor-pointer items-center gap-2 text-[11.5px] text-[var(--text-secondary)]">
                <input
                  v-model="editingRule.useCustomColor"
                  type="checkbox"
                  class="accent-[var(--accent-cobalt)]"
                />
                <span>为此规范指定专属高亮色（不勾选则跟随全局配色）</span>
              </label>
              <input
                v-if="editingRule.useCustomColor"
                v-model="editingRule.color"
                type="color"
                class="h-6 w-7 cursor-pointer rounded border border-[var(--border-strong)] bg-transparent p-0.5"
              />
            </div>
          </div>

          <div class="mt-4 flex justify-end gap-2">
            <button
              type="button"
              class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-1.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
              @click="editingRule.open = false"
            >
              取消
            </button>
            <button
              type="button"
              class="gp-pressable inline-flex items-center gap-1 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3.5 py-1.5 text-[12px] font-medium text-white"
              @click="submitRuleDialog"
            >
              <Check class="h-3.5 w-3.5" /> 保存规范
            </button>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>
