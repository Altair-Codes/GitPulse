<script setup lang="ts">
import { computed } from "vue";
import { Palette, RotateCcw } from "lucide-vue-next";
import CommitMessageText from "@/components/common/CommitMessageText.vue";
import IdeaRefPillGroup from "@/components/graph/IdeaRefPillGroup.vue";
import {
  COLOR_SCHEME_PRESETS,
  DEFAULT_COLOR_SCHEME,
} from "@/composables/useColorScheme";
import { pushToast } from "@/composables/useToast";
import { useAppStore } from "@/stores/app";
import type { ColorSchemeSettings, CommitRefBadge } from "@/types/ipc";

const appStore = useAppStore();

const scheme = computed<ColorSchemeSettings>(() => appStore.settings.colorScheme);

const previewRefs: CommitRefBadge[] = [
  { name: "develop_sq", shortName: "develop_sq", kind: "head", isCurrent: true },
  { name: "origin/develop_sq", shortName: "develop_sq", kind: "remote", isCurrent: false },
  { name: "master_sq", shortName: "master_sq", kind: "local", isCurrent: false },
  { name: "origin/master_sq", shortName: "master_sq", kind: "remote", isCurrent: false },
];

type ColorKey = Exclude<keyof ColorSchemeSettings, "commitConventionEnabled">;

const baseColorFields: { key: ColorKey; label: string; hint: string }[] = [
  { key: "pathColor", label: "文件夹路径 / 远程链接", hint: "项目目录、Worktree 路径与远端地址" },
  { key: "branchCurrentColor", label: "当前检出分支胶囊", hint: "HEAD 所在活跃分支（如 develop_sq）" },
  { key: "branchLocalColor", label: "其他本地分支胶囊", hint: "同仓库已同步本地分支（如 master_sq）" },
  { key: "branchRemoteColor", label: "远端分支前缀 (origin)", hint: "远端追踪分支与双叠标底色" },
];

const commitColorFields: { key: ColorKey; tag: string; label: string }[] = [
  { key: "commitFeatColor", tag: "feat", label: "新功能" },
  { key: "commitFixColor", tag: "fix", label: "问题修复 / revert" },
  { key: "commitRefactorColor", tag: "refactor", label: "代码重构" },
  { key: "commitPerfColor", tag: "perf", label: "性能优化" },
  { key: "commitDocsColor", tag: "docs", label: "文档更新" },
  { key: "commitChoreColor", tag: "chore / ci", label: "工程配置与构建" },
  { key: "commitStyleColor", tag: "style", label: "样式与格式" },
  { key: "commitTestColor", tag: "test", label: "测试用例" },
  { key: "commitMergeColor", tag: "Merge", label: "分支合并提交" },
];

function handlePreviewColor(key: ColorKey, value: string) {
  appStore.previewColorScheme({
    ...scheme.value,
    [key]: value,
  });
}

async function handleCommitColor(key: ColorKey, value: string) {
  await appStore.saveColorScheme({
    ...scheme.value,
    [key]: value,
  });
}

async function toggleCommitConvention(enabled: boolean) {
  await appStore.saveColorScheme({
    ...scheme.value,
    commitConventionEnabled: enabled,
  });
}

async function applyPreset(presetScheme: ColorSchemeSettings, label: string) {
  await appStore.saveColorScheme({
    ...presetScheme,
    commitConventionEnabled: scheme.value.commitConventionEnabled,
  });
  pushToast("已切换语义配色方案", "success", label);
}

async function resetDefaults() {
  await appStore.saveColorScheme({ ...DEFAULT_COLOR_SCHEME });
  pushToast("已恢复默认语义配色", "info");
}
</script>

<template>
  <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div>
        <div class="flex items-center gap-1.5">
          <Palette class="h-4 w-4 text-[var(--accent-cobalt)]" />
          <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">
            语义配色与提交规范高亮
          </h2>
        </div>
        <p class="mt-0.5 text-[12px] text-[var(--text-secondary)]">
          自定义路径字体色、双分支胶囊配色，以及 Conventional Commits（feat / fix / refactor / Merge 等）彩色前缀
        </p>
      </div>

      <div class="flex flex-wrap items-center gap-1.5">
        <button
          v-for="preset in COLOR_SCHEME_PRESETS"
          :key="preset.id"
          type="button"
          class="gp-pressable rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 py-1 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          :title="preset.description"
          @click="applyPreset(preset.scheme, preset.label)"
        >
          {{ preset.label }}
        </button>
        <button
          type="button"
          class="gp-pressable inline-flex items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 py-1 text-[11.5px] text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          @click="resetDefaults"
        >
          <RotateCcw class="h-3 w-3" /> 恢复默认
        </button>
      </div>
    </div>

    <!-- Real-time Preview Card -->
    <div class="mt-3.5 space-y-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/45 p-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="min-w-0">
          <div class="flex items-center gap-2">
            <span class="text-[12.5px] font-semibold text-[var(--text-primary)]">
              roc-business-community-web
            </span>
            <span class="gp-path-text truncate font-mono text-[11px]">
              ~/Documents/company-project-folder/wu-guan/web
            </span>
          </div>
        </div>
        <IdeaRefPillGroup :refs="previewRefs" compact />
      </div>
      <div class="flex flex-wrap items-center gap-x-4 gap-y-1.5 border-t border-[var(--border-subtle)]/60 pt-2 text-[11.5px] text-[var(--text-secondary)]">
        <CommitMessageText subject="feat(finance): 收银台现金收款支持积分抵扣" :truncate="false" />
        <CommitMessageText subject="fix: 修复分页查询并发冲突异常" :truncate="false" />
        <CommitMessageText subject="refactor(ui): 优化分支双胶囊视觉层次" :truncate="false" />
        <CommitMessageText subject="Merge branch 'develop_sq' into master_sq" :truncate="false" />
      </div>
    </div>

    <!-- Base Semantic Colors (Paths & Branch Capsules) -->
    <div class="mt-4">
      <div class="mb-2 text-[11.5px] font-medium text-[var(--text-secondary)]">
        路径与分支双胶囊配色
      </div>
      <div class="grid grid-cols-1 gap-2 @min-[480px]:grid-cols-2">
        <label
          v-for="field in baseColorFields"
          :key="field.key"
          class="flex items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/30 px-3 py-2"
        >
          <div class="min-w-0">
            <div class="text-[12px] font-medium text-[var(--text-primary)]">{{ field.label }}</div>
            <div class="truncate text-[10.5px] text-[var(--text-muted)]">{{ field.hint }}</div>
          </div>
          <div class="flex shrink-0 items-center gap-2">
            <span class="font-mono text-[10.5px] uppercase text-[var(--text-muted)]">
              {{ scheme[field.key] }}
            </span>
            <input
              type="color"
              :value="scheme[field.key]"
              class="h-6 w-7 cursor-pointer rounded border border-[var(--border-strong)] bg-transparent p-0.5"
              @input="(e) => handlePreviewColor(field.key, (e.target as HTMLInputElement).value)"
              @change="(e) => handleCommitColor(field.key, (e.target as HTMLInputElement).value)"
            />
          </div>
        </label>
      </div>
    </div>

    <!-- Conventional Commits Color Customization -->
    <div class="mt-4 border-t border-[var(--border-subtle)]/60 pt-3.5">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div>
          <div class="text-[12px] font-medium text-[var(--text-primary)]">
            提交规范前缀彩色高亮（Conventional Commits）
          </div>
          <div class="text-[11px] text-[var(--text-muted)]">
            仅在提交信息符合规范（如 feat: / fix: / refactor: / Merge branch）时着重区分，普通自由提交保持原生排版
          </div>
        </div>
        <label class="inline-flex cursor-pointer items-center gap-2 text-[12px] text-[var(--text-secondary)]">
          <input
            type="checkbox"
            :checked="scheme.commitConventionEnabled"
            class="h-4 w-4 accent-[var(--accent-cobalt)]"
            @change="(e) => toggleCommitConvention((e.target as HTMLInputElement).checked)"
          />
          <span>{{ scheme.commitConventionEnabled ? "已开启" : "已关闭" }}</span>
        </label>
      </div>

      <div
        v-if="scheme.commitConventionEnabled"
        class="mt-3 grid grid-cols-1 gap-2 @min-[480px]:grid-cols-2 @min-[760px]:grid-cols-3"
      >
        <label
          v-for="item in commitColorFields"
          :key="item.key"
          class="flex items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/30 px-2.5 py-1.5"
        >
          <div class="flex min-w-0 items-center gap-2">
            <span
              class="inline-flex shrink-0 items-center rounded border px-1.5 py-0 font-mono text-[10.5px] font-semibold"
              :style="{
                color: scheme[item.key],
                backgroundColor: `color-mix(in srgb, ${scheme[item.key]} 14%, transparent)`,
                borderColor: `color-mix(in srgb, ${scheme[item.key]} 32%, transparent)`,
              }"
            >
              {{ item.tag }}
            </span>
            <span class="truncate text-[11.5px] text-[var(--text-secondary)]">{{ item.label }}</span>
          </div>
          <input
            type="color"
            :value="scheme[item.key]"
            class="h-5 w-6 shrink-0 cursor-pointer rounded border border-[var(--border-strong)] bg-transparent p-0.5"
            @input="(e) => handlePreviewColor(item.key, (e.target as HTMLInputElement).value)"
            @change="(e) => handleCommitColor(item.key, (e.target as HTMLInputElement).value)"
          />
        </label>
      </div>
    </div>
  </section>
</template>
