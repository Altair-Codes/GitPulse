<script setup lang="ts">
import { ref, watch } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { DialogContent, DialogOverlay, DialogPortal, DialogRoot } from "reka-ui";
import { Check, FolderPlus, Radar } from "lucide-vue-next";
import { isTauriRuntime } from "@/api/client";
import { useAppStore } from "@/stores/app";
import { useRepositoriesStore } from "@/stores/repositories";

const appStore = useAppStore();
const repoStore = useRepositoriesStore();

const selected = ref<string[]>([]);
const manualInput = ref("");

watch(
  () => appStore.suggestedPaths,
  (list) => {
    if (selected.value.length === 0) {
      selected.value = list.filter((p) => p.recommended).map((p) => p.path);
    }
  },
  { immediate: true }
);

function togglePath(path: string) {
  if (selected.value.includes(path)) {
    selected.value = selected.value.filter((p) => p !== path);
  } else {
    selected.value = [...selected.value, path];
  }
}

async function pickDirectory() {
  if (isTauriRuntime()) {
    const dir = await open({ directory: true, multiple: false, title: "选择项目根目录" });
    if (typeof dir === "string" && !selected.value.includes(dir)) {
      selected.value = [...selected.value, dir];
    }
  } else if (manualInput.value.trim()) {
    selected.value = [...selected.value, manualInput.value.trim()];
    manualInput.value = "";
  }
}

async function startScan() {
  await appStore.finishOnboarding(selected.value);
  await Promise.all([
    repoStore.loadDashboard(),
    repoStore.loadRepositories(),
    repoStore.loadGroups(),
    repoStore.loadPending(),
  ]);
}
</script>

<template>
  <DialogRoot :open="appStore.showOnboarding">
    <DialogPortal>
      <DialogOverlay class="fixed inset-0 z-50 bg-black/50 backdrop-blur-[3px]" />
      <DialogContent class="fixed left-1/2 top-1/2 z-50 w-[540px] max-w-[92vw] -translate-x-1/2 -translate-y-1/2 rounded-[var(--radius-shell)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)] p-6 shadow-[var(--shadow-popover)]">
        <div class="flex items-center gap-2.5">
          <div class="flex h-9 w-9 items-center justify-center rounded-[var(--radius-card)] bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]">
            <Radar class="h-5 w-5" />
          </div>
          <div>
            <h2 class="text-[16px] font-semibold tracking-[-0.015em] text-[var(--text-primary)]">
              欢迎使用 GitPulse（仓脉）
            </h2>
            <p class="text-[12px] text-[var(--text-secondary)]">
              确认需要自动发现和监控的本地代码目录（默认只读、纯本地运行）
            </p>
          </div>
        </div>

        <div class="mt-4 space-y-2">
          <div
            v-for="item in appStore.suggestedPaths"
            :key="item.path"
            class="flex cursor-pointer items-center justify-between rounded-[var(--radius-item)] border px-3 py-2 text-[12px]"
            :class="
              selected.includes(item.path)
                ? 'border-[var(--accent-cobalt)]/50 bg-[var(--accent-cobalt-bg)]'
                : 'border-[var(--border-subtle)] bg-[var(--surface-card)]'
            "
            @click="togglePath(item.path)"
          >
            <div class="min-w-0">
              <div class="font-medium text-[var(--text-primary)]">{{ item.label }}</div>
              <div class="truncate font-mono text-[11px] text-[var(--text-muted)]">{{ item.path }}</div>
            </div>
            <div class="flex items-center gap-2">
              <span v-if="!item.exists" class="text-[11px] text-[var(--text-muted)]">目录不存在</span>
              <span
                class="flex h-4 w-4 items-center justify-center rounded border"
                :class="
                  selected.includes(item.path)
                    ? 'border-[var(--accent-cobalt)] bg-[var(--accent-cobalt)] text-white'
                    : 'border-[var(--border-strong)]'
                "
              >
                <Check v-if="selected.includes(item.path)" class="h-3 w-3" />
              </span>
            </div>
          </div>

          <div
            v-for="extra in selected.filter((p) => !appStore.suggestedPaths.some((s) => s.path === p))"
            :key="extra"
            class="flex items-center justify-between rounded-[var(--radius-item)] border border-[var(--accent-cobalt)]/50 bg-[var(--accent-cobalt-bg)] px-3 py-2 text-[12px]"
          >
            <span class="truncate font-mono text-[var(--text-primary)]">{{ extra }}</span>
            <button
              type="button"
              class="text-[11px] text-[var(--accent-crimson)] hover:underline"
              @click="togglePath(extra)"
            >
              移除
            </button>
          </div>
        </div>

        <div class="mt-3 flex items-center gap-2">
          <button
            type="button"
            class="gp-pressable inline-flex items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-3 py-1.5 text-[12px] text-[var(--text-primary)] hover:bg-[var(--surface-hover)]"
            @click="pickDirectory"
          >
            <FolderPlus class="h-3.5 w-3.5" />
            添加自定义目录
          </button>
        </div>

        <div
          v-if="appStore.scanning && appStore.scanProgress"
          class="mt-4 rounded-[var(--radius-item)] bg-[var(--surface-subtle)] px-3 py-2 text-[12px] text-[var(--text-secondary)] tabular-nums"
        >
          正在扫描：已遍历 {{ appStore.scanProgress.scannedDirs }} 个目录，发现
          {{ appStore.scanProgress.foundRepos }} 个 Git 仓库...
        </div>

        <div class="mt-6 flex items-center justify-end gap-2">
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] px-3 py-1.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]"
            :disabled="appStore.scanning"
            @click="appStore.skipOnboarding()"
          >
            稍后设置
          </button>
          <button
            type="button"
            class="gp-pressable rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-4 py-1.5 text-[12px] font-medium text-white hover:opacity-95 disabled:opacity-50"
            :disabled="appStore.scanning"
            @click="startScan"
          >
            {{ appStore.scanning ? "正在扫描..." : `开始扫描 (${selected.length})` }}
          </button>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
