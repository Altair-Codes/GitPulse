<script setup lang="ts">
import { computed, ref } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { Activity, Check, Download, FolderPlus, Moon, Plus, RefreshCw, ShieldCheck, Sparkles, Sun, Trash2 } from "lucide-vue-next";
import { isTauriRuntime } from "@/api/client";
import ClassificationRulesPanel from "@/components/settings/ClassificationRulesPanel.vue";
import ColorSchemeSettingsPanel from "@/components/settings/ColorSchemeSettingsPanel.vue";
import { currentThemePreset, THEME_PRESETS } from "@/composables/useTheme";
import { DENSITY_OPTIONS, layoutDensity } from "@/composables/useDensity";
import { useAppStore } from "@/stores/app";
import { useRepositoriesStore } from "@/stores/repositories";
import { useUpdaterStore } from "@/stores/updater";
import type { ThemeMode, VibrancyMode } from "@/types/ipc";

const darkThemePresets = computed(() => THEME_PRESETS.filter((p) => p.appearance === "dark"));
const lightThemePresets = computed(() => THEME_PRESETS.filter((p) => p.appearance === "light"));
const themeFilter = ref<"all" | "dark" | "light">("all");

const appStore = useAppStore();
const repoStore = useRepositoriesStore();
const updaterStore = useUpdaterStore();
const manualPath = ref("");
const newExclusion = ref("");
const newProtectedBranch = ref("");

async function handleAddProtectedBranch() {
  const val = newProtectedBranch.value.trim();
  if (!val) return;
  if (!appStore.settings.protectedBranches.includes(val)) {
    await appStore.updateSettings({
      protectedBranches: [...appStore.settings.protectedBranches, val],
    });
  }
  newProtectedBranch.value = "";
}

async function removeProtectedBranch(pat: string) {
  await appStore.updateSettings({
    protectedBranches: appStore.settings.protectedBranches.filter((b) => b !== pat),
  });
}

const themeOptions: { id: ThemeMode; label: string }[] = [
  { id: "light", label: "白日" },
  { id: "dark", label: "夜晚" },
  { id: "system", label: "跟随系统" },
];

async function handleAddDirectory() {
  if (isTauriRuntime()) {
    const picked = await open({ directory: true, multiple: false, title: "选择扫描根目录" });
    if (typeof picked === "string") {
      await appStore.addScanPath(picked);
    }
  } else if (manualPath.value.trim()) {
    await appStore.addScanPath(manualPath.value.trim());
    manualPath.value = "";
  }
}

async function handleAddExclusion() {
  const val = newExclusion.value.trim();
  if (!val) return;
  await appStore.addExclusion(val);
  newExclusion.value = "";
}
</script>

<template>
  <div class="gp-scroll min-h-0 flex-1 w-full">
    <div class="mx-auto max-w-[980px] space-y-[var(--gp-section-gap)] p-[var(--gp-page-p)]">
      <!-- Top Quick Header (Version, Updater & Diagnostics) -->
      <div class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-[var(--gp-card-p)] py-3.5">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div class="flex items-center gap-2">
              <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">系统偏好与自动化控制</h2>
              <span class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0.5 font-mono text-[10.5px] font-medium text-[var(--accent-pulse)]">
                GitPulse v{{ updaterStore.currentVersion }}
              </span>
            </div>
            <p class="mt-0.5 text-[11.5px] text-[var(--text-muted)]">
              支持应用内一键热更升级，下方也可直接预览并应用自动分组规则或打开性能诊断面板
            </p>
          </div>

          <div class="flex flex-wrap items-center gap-2">
            <button
              type="button"
              class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border px-2.5 text-[12px] font-medium transition-colors disabled:opacity-50"
              :class="
                updaterStore.hasUpdate
                  ? 'border-[var(--accent-pulse)]/45 bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)] hover:opacity-90'
                  : 'border-[var(--border-subtle)] bg-[var(--surface-subtle)] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]'
              "
              :disabled="updaterStore.status === 'checking'"
              @click="
                updaterStore.hasUpdate
                  ? (updaterStore.updateDialogOpen = true)
                  : updaterStore.checkForUpdates({ silent: false, openDialogIfAvailable: true })
              "
            >
              <RefreshCw
                v-if="updaterStore.isBusy"
                class="h-3.5 w-3.5 animate-spin"
              />
              <Download v-else-if="updaterStore.hasUpdate" class="h-3.5 w-3.5" />
              <Sparkles v-else class="h-3.5 w-3.5 text-[var(--accent-cobalt)]" />
              {{
                updaterStore.status === "checking"
                  ? "检查更新中..."
                  : updaterStore.status === "downloading"
                    ? `下载中 ${updaterStore.progressPercent}%`
                    : updaterStore.status === "installing"
                      ? "正在安装..."
                      : updaterStore.hasUpdate
                        ? `发现 v${updaterStore.availableVersion} · 一键热更`
                        : "检查更新"
              }}
            </button>

            <button
              type="button"
              class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[12px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
              @click="appStore.diagnosticsOpen = true"
            >
              <Activity class="h-3.5 w-3.5 text-[var(--accent-pulse)]" />
              监听与性能诊断
            </button>
          </div>
        </div>

        <div
          v-if="updaterStore.status !== 'idle'"
          class="mt-2.5 flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)]/60 pt-2 text-[11.5px]"
        >
          <div class="text-[var(--text-secondary)]">
            <template v-if="updaterStore.hasUpdate">
              检测到新版本 <span class="font-mono font-semibold text-[var(--accent-pulse)]">v{{ updaterStore.availableVersion }}</span>
              <span v-if="updaterStore.status === 'downloading'" class="ml-2 font-mono text-[var(--accent-cobalt)]">
                ({{ updaterStore.progressPercent }}%)
              </span>
            </template>
            <template v-else-if="updaterStore.status === 'up_to_date'">
              当前已运行最新版本 <span class="font-mono text-[var(--accent-pulse)]">v{{ updaterStore.currentVersion }}</span>
            </template>
            <template v-else-if="updaterStore.status === 'checking'">
              正在从 GitHub Releases 检查更新清单...
            </template>
            <template v-else-if="updaterStore.errorMessage">
              <span class="text-[var(--accent-amber)]">检查失败：{{ updaterStore.errorMessage }}</span>
            </template>
          </div>

          <button
            v-if="updaterStore.hasUpdate && !updaterStore.isBusy"
            type="button"
            class="font-medium text-[var(--accent-pulse)] hover:underline"
            @click="updaterStore.downloadAndInstallUpdate()"
          >
            立即下载并重启热更 →
          </button>
        </div>
      </div>

      <!-- Safety Snapshot & Write Guardrails (Phase 2) -->
      <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
        <div class="flex items-center gap-2">
          <ShieldCheck class="h-4 w-4 text-[var(--accent-pulse)]" />
          <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">安全快照与写操作护栏</h2>
        </div>
        <p class="mt-0.5 text-[12px] text-[var(--text-secondary)]">
          执行 Merge、Rebase、Reset、删除分支、清理未跟踪文件及 Stash Pop 前自动建快照；快照失败自动中止写操作
        </p>

        <div class="mt-3 divide-y divide-[var(--border-subtle)]/60 text-[12.5px]">
          <div class="flex items-center justify-between py-2.5">
            <div>
              <div class="font-medium text-[var(--text-primary)]">快照默认保留天数</div>
              <div class="text-[11.5px] text-[var(--text-muted)]">置顶快照不受自动过期天数影响</div>
            </div>
            <input
              type="number"
              min="1"
              max="365"
              :value="appStore.settings.snapshotRetentionDays"
              class="h-7 w-20 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 text-right font-mono tabular-nums text-[12px]"
              @change="
                (e) =>
                  appStore.updateSettings({
                    snapshotRetentionDays: Math.max(1, Number((e.target as HTMLInputElement).value) || 30),
                  })
              "
            />
          </div>

          <div class="flex items-center justify-between py-2.5">
            <div>
              <div class="font-medium text-[var(--text-primary)]">本地快照磁盘配额（MB）</div>
              <div class="text-[11.5px] text-[var(--text-muted)]">超限时按 LRU 清理非置顶旧快照，默认 500 MB</div>
            </div>
            <input
              type="number"
              min="50"
              max="20480"
              :value="appStore.settings.snapshotMaxMb"
              class="h-7 w-20 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 text-right font-mono tabular-nums text-[12px]"
              @change="
                (e) =>
                  appStore.updateSettings({
                    snapshotMaxMb: Math.max(50, Number((e.target as HTMLInputElement).value) || 500),
                  })
              "
            />
          </div>

          <div class="py-2.5">
            <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
              <div>
                <div class="font-medium text-[var(--text-primary)]">受保护分支规则</div>
                <div class="text-[11.5px] text-[var(--text-muted)]">
                  命中以下分支执行危险写操作或推送时必须输入完整分支名二次确认（支持尾通配 *）
                </div>
              </div>
              <div class="flex items-center gap-1.5">
                <input
                  v-model="newProtectedBranch"
                  type="text"
                  placeholder="例如：prod/*"
                  class="h-7 w-32 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 font-mono text-[11.5px] text-[var(--text-primary)] focus:outline-none"
                  @keydown.enter="handleAddProtectedBranch"
                />
                <button
                  type="button"
                  class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-2 text-[11.5px]"
                  @click="handleAddProtectedBranch"
                >
                  <Plus class="h-3.5 w-3.5" /> 添加
                </button>
              </div>
            </div>
            <div class="flex flex-wrap gap-1.5">
              <span
                v-for="pat in appStore.settings.protectedBranches"
                :key="pat"
                class="inline-flex items-center gap-1 rounded-[var(--radius-pill)] border border-[var(--accent-cobalt)]/35 bg-[var(--accent-cobalt-bg)]/40 px-2 py-0.5 font-mono text-[11px] text-[var(--accent-cobalt)]"
              >
                {{ pat }}
                <button
                  type="button"
                  class="hover:text-[var(--accent-crimson)]"
                  title="移除规则"
                  @click="removeProtectedBranch(pat)"
                >
                  ×
                </button>
              </span>
            </div>
          </div>

          <div class="flex items-center justify-between py-2.5">
            <div>
              <div class="font-medium text-[var(--accent-crimson)]">允许强制推送（Force Push）</div>
              <div class="text-[11.5px] text-[var(--text-muted)]">
                默认关闭。启用后仍需输入完整目标分支名二次确认才可执行，切勿对团队共享分支使用
              </div>
            </div>
            <input
              type="checkbox"
              :checked="appStore.settings.allowForcePush"
              class="h-4 w-4 accent-[var(--accent-crimson)]"
              @change="
                (e) =>
                  appStore.updateSettings({
                    allowForcePush: (e.target as HTMLInputElement).checked,
                  })
              "
            />
          </div>
        </div>
      </section>

      <!-- Auto Classification Rules (Primary Feature) -->
      <ClassificationRulesPanel />

      <!-- Appearance, Layout Density & 40 Mainstream Day/Night Themes (20 Dark + 20 Light) -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
      <!-- Layout Density Selector (Compact / Normal / Relaxed) -->
      <div class="mb-5 border-b border-[var(--border-subtle)]/60 pb-5">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">界面布局密度</h2>
            <p class="mt-0.5 text-[12px] text-[var(--text-secondary)]">
              调整全局侧边栏、表格行高、卡片内边距与列表留白，切换后立即生效
            </p>
          </div>
          <span class="rounded bg-[var(--surface-subtle)] px-2 py-0.5 text-[11px] text-[var(--text-muted)]">
            当前：{{ DENSITY_OPTIONS.find((d) => d.id === layoutDensity)?.label ?? "正常" }}
          </span>
        </div>

        <div class="mt-3 grid grid-cols-1 gap-2.5 sm:grid-cols-3">
          <button
            v-for="opt in DENSITY_OPTIONS"
            :key="opt.id"
            type="button"
            class="gp-pressable flex flex-col gap-2.5 rounded-[var(--radius-item)] border p-3 text-left transition-all"
            :class="
              layoutDensity === opt.id
                ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)]/22 ring-1 ring-[var(--accent-cobalt)]/40'
                : 'border-[var(--border-subtle)] bg-[var(--surface-subtle)]/35 hover:border-[var(--border-strong)]'
            "
            @click="appStore.setLayoutDensity(opt.id)"
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-1.5">
                <span class="text-[12.5px] font-semibold text-[var(--text-primary)]">
                  {{ opt.label }}
                </span>
                <span
                  v-if="opt.badge"
                  class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0 text-[10px] font-medium text-[var(--accent-pulse)]"
                >
                  {{ opt.badge }}
                </span>
              </div>
              <span
                v-if="layoutDensity === opt.id"
                class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[var(--accent-cobalt)] text-white"
              >
                <Check class="h-2.5 w-2.5" />
              </span>
            </div>

            <!-- Visual Density Preview Bars -->
            <div
              class="flex flex-col rounded-[6px] border border-[var(--border-subtle)] bg-[var(--surface-canvas)] px-2.5 py-2"
              :class="opt.id === 'compact' ? 'gap-1' : opt.id === 'relaxed' ? 'gap-2.5' : 'gap-1.5'"
            >
              <div class="flex items-center gap-1.5">
                <span class="h-1.5 w-1.5 rounded-full bg-[var(--accent-pulse)]" />
                <span class="h-1.5 flex-1 rounded-full bg-[var(--text-primary)]/20" />
                <span class="h-1.5 w-7 rounded-full bg-[var(--accent-cobalt)]/35" />
              </div>
              <div class="flex items-center gap-1.5">
                <span class="h-1.5 w-1.5 rounded-full bg-[var(--accent-amber)]" />
                <span class="h-1.5 w-2/3 rounded-full bg-[var(--text-primary)]/15" />
                <span class="ml-auto h-1.5 w-6 rounded-full bg-[var(--text-muted)]/25" />
              </div>
              <div class="flex items-center gap-1.5">
                <span class="h-1.5 w-1.5 rounded-full bg-[var(--accent-cobalt)]" />
                <span class="h-1.5 w-4/5 rounded-full bg-[var(--text-primary)]/15" />
              </div>
            </div>

            <div class="text-[11px] leading-snug text-[var(--text-muted)]">
              {{ opt.description }}
            </div>
          </button>
        </div>
      </div>

      <div class="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">
            外观与主流开发主题（日夜各 {{ darkThemePresets.length }} 套 · 共 {{ THEME_PRESETS.length }} 套）
          </h2>
          <p class="mt-0.5 text-[12px] text-[var(--text-secondary)]">
            覆盖 GitHub、IDEA、One Dark/Light、Catppuccin、Tokyo Night、Nord、Gruvbox、Solarized、Rosé Pine、Kanagawa、Everforest、Night Owl、Ayu、Material 等并支持波纹切换
          </p>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <div class="flex items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] p-0.5">
            <button
              v-for="tab in [
                { id: 'all', label: `全部 (${THEME_PRESETS.length})` },
                { id: 'dark', label: `夜晚 (${darkThemePresets.length})` },
                { id: 'light', label: `白日 (${lightThemePresets.length})` },
              ] as const"
              :key="tab.id"
              type="button"
              class="gp-pressable rounded-[var(--radius-pill)] px-2.5 py-1 text-[11.5px] font-medium"
              :class="
                themeFilter === tab.id
                  ? 'bg-[var(--surface-card)] text-[var(--text-primary)] shadow-xs'
                  : 'text-[var(--text-secondary)]'
              "
              @click="themeFilter = tab.id"
            >
              {{ tab.label }}
            </button>
          </div>
          <div class="flex items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] p-0.5">
            <button
              v-for="opt in themeOptions"
              :key="opt.id"
              type="button"
              class="gp-pressable rounded-[var(--radius-pill)] px-3 py-1 text-[12px] font-medium"
              :class="
                appStore.settings.theme === opt.id
                  ? 'bg-[var(--surface-card)] text-[var(--text-primary)] shadow-xs'
                  : 'text-[var(--text-secondary)]'
              "
              @click="(e) => appStore.setThemeWithTransition(opt.id, e)"
            >
              {{ opt.label }}
            </button>
          </div>
        </div>
      </div>

      <div class="mt-4 space-y-5">
        <!-- Dark Themes (20) -->
        <div v-if="themeFilter !== 'light'">
          <div class="mb-2.5 flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--text-secondary)]">
            <Moon class="h-3.5 w-3.5 text-[#818cf8]" />
            <span>夜晚深色主题（{{ darkThemePresets.length }} 套）</span>
          </div>
          <div class="grid grid-cols-1 gap-2.5 @min-[480px]:grid-cols-2 @min-[680px]:grid-cols-3 @min-[900px]:grid-cols-5">
            <button
              v-for="preset in darkThemePresets"
              :key="preset.id"
              type="button"
              class="gp-pressable group relative flex flex-col gap-2 rounded-[var(--radius-item)] border p-2.5 text-left transition-all"
              :class="
                currentThemePreset.id === preset.id
                  ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)]/25 ring-1 ring-[var(--accent-cobalt)]/40'
                  : 'border-[var(--border-subtle)] bg-[var(--surface-subtle)]/35 hover:border-[var(--border-strong)]'
              "
              @click="(e) => appStore.setThemePresetWithTransition(preset.id, e)"
            >
              <!-- Mini Window Color Swatch Preview -->
              <div
                class="flex h-10 w-full overflow-hidden rounded-[6px] border border-white/10"
                :style="{ backgroundColor: preset.swatches.canvas }"
              >
                <div
                  class="flex w-7 shrink-0 flex-col gap-1 border-r border-white/10 p-1.5"
                  :style="{ backgroundColor: preset.swatches.sidebar }"
                >
                  <span class="h-1.5 w-3.5 rounded-full" :style="{ backgroundColor: preset.swatches.accent1 }" />
                  <span class="h-1 w-4 rounded-full bg-white/25" />
                  <span class="h-1 w-3 rounded-full bg-white/15" />
                </div>
                <div class="flex flex-1 flex-col justify-between p-1.5">
                  <div class="flex items-center gap-1">
                    <span class="h-2 w-8 rounded-full" :style="{ backgroundColor: preset.swatches.card }" />
                    <span class="h-2 w-4 rounded-full" :style="{ backgroundColor: preset.swatches.accent2 }" />
                    <span class="h-2 w-3 rounded-full" :style="{ backgroundColor: preset.swatches.accent3 }" />
                  </div>
                  <div class="flex gap-1">
                    <span class="h-2.5 flex-1 rounded-[3px]" :style="{ backgroundColor: preset.swatches.card }" />
                    <span class="h-2.5 w-8 rounded-[3px]" :style="{ backgroundColor: preset.swatches.card }" />
                  </div>
                </div>
              </div>

              <div class="flex items-center justify-between gap-2">
                <div class="min-w-0">
                  <div class="truncate text-[12px] font-semibold text-[var(--text-primary)]">
                    {{ preset.name }}
                  </div>
                  <div class="truncate text-[10.5px] text-[var(--text-muted)]">
                    {{ preset.subtitle }}
                  </div>
                </div>
                <span
                  v-if="currentThemePreset.id === preset.id"
                  class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[var(--accent-cobalt)] text-white"
                >
                  <Check class="h-2.5 w-2.5" />
                </span>
              </div>
            </button>
          </div>
        </div>

        <!-- Light Themes (20) -->
        <div v-if="themeFilter !== 'dark'">
          <div class="mb-2.5 flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--text-secondary)]">
            <Sun class="h-3.5 w-3.5 text-[#f59e0b]" />
            <span>白日浅色主题（{{ lightThemePresets.length }} 套）</span>
          </div>
          <div class="grid grid-cols-1 gap-2.5 @min-[480px]:grid-cols-2 @min-[680px]:grid-cols-3 @min-[900px]:grid-cols-5">
            <button
              v-for="preset in lightThemePresets"
              :key="preset.id"
              type="button"
              class="gp-pressable group relative flex flex-col gap-2 rounded-[var(--radius-item)] border p-2.5 text-left transition-all"
              :class="
                currentThemePreset.id === preset.id
                  ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt-bg)]/25 ring-1 ring-[var(--accent-cobalt)]/40'
                  : 'border-[var(--border-subtle)] bg-[var(--surface-subtle)]/35 hover:border-[var(--border-strong)]'
              "
              @click="(e) => appStore.setThemePresetWithTransition(preset.id, e)"
            >
              <div
                class="flex h-10 w-full overflow-hidden rounded-[6px] border border-black/10"
                :style="{ backgroundColor: preset.swatches.canvas }"
              >
                <div
                  class="flex w-7 shrink-0 flex-col gap-1 border-r border-black/10 p-1.5"
                  :style="{ backgroundColor: preset.swatches.sidebar }"
                >
                  <span class="h-1.5 w-3.5 rounded-full" :style="{ backgroundColor: preset.swatches.accent2 }" />
                  <span class="h-1 w-4 rounded-full bg-black/20" />
                  <span class="h-1 w-3 rounded-full bg-black/10" />
                </div>
                <div class="flex flex-1 flex-col justify-between p-1.5">
                  <div class="flex items-center gap-1">
                    <span class="h-2 w-7 rounded-full border border-black/10" :style="{ backgroundColor: preset.swatches.card }" />
                    <span class="h-2 w-4 rounded-full" :style="{ backgroundColor: preset.swatches.accent1 }" />
                    <span class="h-2 w-3 rounded-full" :style="{ backgroundColor: preset.swatches.accent3 }" />
                  </div>
                  <div class="flex gap-1">
                    <span class="h-2.5 flex-1 rounded-[3px] border border-black/8" :style="{ backgroundColor: preset.swatches.card }" />
                    <span class="h-2.5 w-7 rounded-[3px] border border-black/8" :style="{ backgroundColor: preset.swatches.card }" />
                  </div>
                </div>
              </div>

              <div class="flex items-center justify-between gap-2">
                <div class="min-w-0">
                  <div class="truncate text-[12px] font-semibold text-[var(--text-primary)]">
                    {{ preset.name }}
                  </div>
                  <div class="truncate text-[10.5px] text-[var(--text-muted)]">
                    {{ preset.subtitle }}
                  </div>
                </div>
                <span
                  v-if="currentThemePreset.id === preset.id"
                  class="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[var(--accent-cobalt)] text-white"
                >
                  <Check class="h-2.5 w-2.5" />
                </span>
              </div>
            </button>
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-subtle)]/60 pt-3">
          <div>
            <div class="text-[12.5px] font-medium text-[var(--text-primary)]">
              侧边栏毛玻璃材质（macOS）
            </div>
            <div class="text-[11.5px] text-[var(--text-muted)]">
              当前系统：{{ appStore.capabilities.os }} · 系统减弱透明度：
              {{ appStore.capabilities.reduceTransparency ? "已开启（自动降级纯色）" : "未开启" }}
            </div>
          </div>
          <select
            :value="appStore.settings.vibrancyMode"
            :disabled="!appStore.capabilities.supportsVibrancy"
            class="gp-select h-8 disabled:opacity-50"
            @change="
              (e) =>
                appStore.setVibrancyMode((e.target as HTMLSelectElement).value as VibrancyMode)
            "
          >
            <option value="auto">跟随系统自动判断（推荐）</option>
            <option value="enabled">强制尝试启用</option>
            <option value="disabled">始终使用纯色表面</option>
          </select>
        </div>
      </div>
    </section>

    <!-- Customizable Semantic Color & Conventional Commit Highlighting -->
    <ColorSchemeSettingsPanel />

    <!-- Scan Paths & Exclusions -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
      <div class="flex items-center justify-between">
        <div>
          <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">扫描根目录</h2>
          <p class="mt-0.5 text-[12px] text-[var(--text-secondary)]">
            自动识别普通仓库、Worktree、Submodule、嵌套、Bare 与未提交空仓库
          </p>
        </div>
        <button
          type="button"
          class="gp-pressable inline-flex items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-3 py-1.5 text-[12px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
          @click="handleAddDirectory"
        >
          <FolderPlus class="h-3.5 w-3.5" />
          添加目录
        </button>
      </div>

      <div class="mt-3 space-y-1.5">
        <div
          v-for="sp in appStore.scanPaths"
          :key="sp.id"
          class="flex items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-2 text-[12px]"
        >
          <span class="gp-path-text truncate font-mono selectable">{{ sp.path }}</span>
          <div class="flex shrink-0 items-center gap-1.5">
            <button
              type="button"
              class="gp-pressable inline-flex h-6 items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)] disabled:opacity-45"
              :disabled="appStore.scanning"
              title="仅扫描此目录"
              @click="appStore.triggerScan([sp.path])"
            >
              <RefreshCw class="h-3 w-3" :class="{ 'animate-spin': appStore.scanning }" />
              扫描此目录
            </button>
            <button
              type="button"
              class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--accent-crimson)]"
              title="移除目录"
              @click="appStore.removeScanPath(sp.id)"
            >
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <!-- Bottom Scan Trigger Bar (Moved from Top Header per User Request) -->
        <div class="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)]/70 bg-[var(--surface-subtle)]/40 px-3 py-2 text-[11.5px]">
          <div class="text-[var(--text-muted)]">
            <span v-if="appStore.scanning && appStore.scanProgress" class="text-[var(--accent-cobalt)]">
              正在扫描目录（已发现 {{ appStore.scanProgress.foundRepos }} 个仓库）...
            </span>
            <span v-else>
              已配置 {{ appStore.scanPaths.length }} 个扫描根目录；已删目录会自动清理，也可在仓库右键或详情页执行双重确认删除
            </span>
          </div>
          <div class="flex items-center gap-2">
            <button
              type="button"
              class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] font-medium text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              @click="repoStore.pruneMissingRepositories()"
            >
              <Trash2 class="h-3.5 w-3.5" />
              清理失效记录
            </button>
            <button
              type="button"
              class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3 text-[12px] font-medium text-white hover:opacity-90 disabled:opacity-45"
              :disabled="appStore.scanning || appStore.scanPaths.length === 0"
              @click="appStore.triggerScan()"
            >
              <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': appStore.scanning }" />
              {{ appStore.scanning ? "扫描中..." : "立即扫描全部目录" }}
            </button>
          </div>
        </div>
      </div>

      <div class="mt-4 border-t border-[var(--border-subtle)]/60 pt-3">
        <div class="mb-2 flex items-center justify-between">
          <span class="text-[12.5px] font-medium text-[var(--text-primary)]">排除目录规则</span>
          <div class="flex items-center gap-1.5">
            <input
              v-model="newExclusion"
              type="text"
              placeholder="新增排除目录名..."
              class="h-7 w-40 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 text-[12px] text-[var(--text-primary)] focus:outline-none"
              @keydown.enter="handleAddExclusion"
            />
            <button
              type="button"
              class="gp-pressable inline-flex h-7 items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-2 text-[12px]"
              @click="handleAddExclusion"
            >
              <Plus class="h-3.5 w-3.5" />
              添加
            </button>
          </div>
        </div>
        <div class="flex flex-wrap gap-1.5">
          <button
            v-for="ex in appStore.exclusions"
            :key="ex.id"
            type="button"
            class="rounded-[var(--radius-pill)] border px-2 py-0.5 font-mono text-[11px] transition-colors"
            :class="
              ex.enabled
                ? 'border-[var(--accent-cobalt)]/40 bg-[var(--accent-cobalt-bg)] text-[var(--accent-cobalt)]'
                : 'border-[var(--border-subtle)] text-[var(--text-muted)] line-through'
            "
            @click="appStore.toggleExclusion(ex.id, !ex.enabled)"
          >
            {{ ex.pattern }}
          </button>
        </div>
      </div>
    </section>

    <!-- Watcher, Tray, Notifications & External CLI -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-[var(--gp-card-p)]">
      <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">监听策略、后台托盘与工具集成</h2>

      <div class="mt-3 divide-y divide-[var(--border-subtle)]/60 text-[12.5px]">
        <div class="flex items-center justify-between py-2.5">
          <div>
            <div class="font-medium text-[var(--text-primary)]">关闭主窗口后保留托盘常驻</div>
            <div class="text-[11.5px] text-[var(--text-muted)]">关闭窗口不会退出进程，持续监听后台 Git 活动</div>
          </div>
          <input
            type="checkbox"
            :checked="appStore.settings.closeToTray"
            class="h-4 w-4 accent-[var(--accent-cobalt)]"
            @change="
              (e) =>
                appStore.updateSettings({
                  closeToTray: (e.target as HTMLInputElement).checked,
                })
            "
          />
        </div>

        <div class="flex items-center justify-between py-2.5">
          <div>
            <div class="font-medium text-[var(--text-primary)]">开机自动启动</div>
            <div class="text-[11.5px] text-[var(--text-muted)]">系统登录后自动拉起后台监控中枢</div>
          </div>
          <input
            type="checkbox"
            :checked="appStore.settings.launchAtLogin"
            class="h-4 w-4 accent-[var(--accent-cobalt)]"
            @change="
              (e) =>
                appStore.updateSettings({
                  launchAtLogin: (e.target as HTMLInputElement).checked,
                })
            "
          />
        </div>

        <div class="flex items-center justify-between py-2.5">
          <div>
            <div class="font-medium text-[var(--text-primary)]">系统桌面通知</div>
            <div class="text-[11.5px] text-[var(--text-muted)]">新提交、切换分支或发现冲突异常时提醒</div>
          </div>
          <div class="flex items-center gap-4">
            <label class="inline-flex items-center gap-1.5 text-[12px] text-[var(--text-secondary)]">
              <input
                type="checkbox"
                :checked="appStore.settings.doNotDisturb"
                class="accent-[var(--accent-amber)]"
                @change="
                  (e) =>
                    appStore.updateSettings({
                      doNotDisturb: (e.target as HTMLInputElement).checked,
                    })
                "
              />
              勿扰模式
            </label>
            <input
              type="checkbox"
              :checked="appStore.settings.notificationsEnabled"
              class="h-4 w-4 accent-[var(--accent-cobalt)]"
              @change="
                (e) =>
                  appStore.updateSettings({
                    notificationsEnabled: (e.target as HTMLInputElement).checked,
                  })
              "
            />
          </div>
        </div>

        <div class="flex items-center justify-between py-2.5">
          <div>
            <div class="font-medium text-[var(--text-primary)]">低频轮询兜底间隔（秒）</div>
            <div class="text-[11.5px] text-[var(--text-muted)]">默认 60 秒，并发上限 4，防止休眠唤醒漏事件</div>
          </div>
          <input
            type="number"
            min="15"
            max="600"
            :value="appStore.settings.pollIntervalSecs"
            class="h-7 w-20 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 text-right font-mono tabular-nums text-[12px]"
            @change="
              (e) =>
                appStore.updateSettings({
                  pollIntervalSecs: Number((e.target as HTMLInputElement).value),
                })
            "
          />
        </div>

        <div class="flex items-center justify-between py-2.5">
          <div>
            <div class="font-medium text-[var(--text-primary)]">自定义 AI CLI 启动命令</div>
            <div class="text-[11.5px] text-[var(--text-muted)]">用于仓库快捷菜单在项目目录中直接拉起</div>
          </div>
          <input
            type="text"
            :value="appStore.settings.customCliCommand"
            class="h-7 w-36 rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2 font-mono text-[12px]"
            @change="
              (e) =>
                appStore.updateSettings({
                  customCliCommand: (e.target as HTMLInputElement).value,
                })
            "
          />
        </div>
      </div>

      <!-- Detected Environment -->
      <div class="mt-3 flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-item)] bg-[var(--surface-subtle)]/60 p-3 text-[11.5px] text-[var(--text-secondary)]">
        <div>
          <div>
            Git CLI：{{
              appStore.capabilities.gitAvailable
                ? `已就绪 (${appStore.capabilities.gitVersion})`
                : "未检测到 Git，请确认系统 PATH"
            }}
          </div>
          <div class="mt-1">
            已探测工具：{{
              appStore.externalTools
                .filter((t) => t.available)
                .map((t) => t.name)
                .join(" · ")
            }}
          </div>
        </div>
        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[12px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
          @click="appStore.diagnosticsOpen = true"
        >
          <Activity class="h-3.5 w-3.5 text-[var(--accent-pulse)]" />
          监听与性能诊断
        </button>
      </div>
    </section>
    </div>
  </div>
</template>
