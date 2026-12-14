<script setup lang="ts">
import { ref } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { Activity, FolderPlus, Plus, Trash2 } from "lucide-vue-next";
import { isTauriRuntime } from "@/api/client";
import ClassificationRulesPanel from "@/components/settings/ClassificationRulesPanel.vue";
import { useAppStore } from "@/stores/app";
import type { ThemeMode, VibrancyMode } from "@/types/ipc";

const appStore = useAppStore();
const manualPath = ref("");
const newExclusion = ref("");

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
    <div class="mx-auto max-w-[880px] space-y-5 p-5">
      <!-- Top Quick Header (Version & Diagnostics) -->
      <div class="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-4 py-3">
        <div>
          <div class="flex items-center gap-2">
            <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">系统偏好与自动化控制</h2>
            <span class="rounded bg-[var(--accent-pulse-bg)] px-1.5 py-0.5 font-mono text-[10.5px] font-medium text-[var(--accent-pulse)]">
              GitPulse v0.2.0
            </span>
          </div>
          <p class="mt-0.5 text-[11.5px] text-[var(--text-muted)]">
            下方可直接预览并应用仓库自动分组与多标签规则，或打开实时监听与数据库诊断面板
          </p>
        </div>

        <button
          type="button"
          class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 text-[12px] font-medium text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
          @click="appStore.diagnosticsOpen = true"
        >
          <Activity class="h-3.5 w-3.5 text-[var(--accent-pulse)]" />
          监听与性能诊断
        </button>
      </div>

      <!-- Auto Classification Rules (Primary Feature) -->
      <ClassificationRulesPanel />

      <!-- Appearance & macOS Vibrancy -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
      <h2 class="text-[13.5px] font-semibold text-[var(--text-primary)]">外观与桌面材质</h2>
      <p class="mt-0.5 text-[12px] text-[var(--text-secondary)]">
        支持锚点波纹切换白日/夜晚模式；macOS 下默认按系统「减弱透明度」状态自动启停原生毛玻璃
      </p>

      <div class="mt-4 space-y-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div class="text-[12.5px] font-medium text-[var(--text-primary)]">界面主题</div>
            <div class="text-[11.5px] text-[var(--text-muted)]">支持白日、夜晚及跟随系统自动切换</div>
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

    <!-- Scan Paths & Exclusions -->
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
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
          class="flex items-center justify-between rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-2 text-[12px]"
        >
          <span class="truncate font-mono text-[var(--text-primary)] selectable">{{ sp.path }}</span>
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
    <section class="rounded-[var(--radius-card)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-4">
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
