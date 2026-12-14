<script setup lang="ts">
import { watch } from "vue";
import { Activity, AlertTriangle, RefreshCw, Trash2, X } from "lucide-vue-next";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useAppStore } from "@/stores/app";

const appStore = useAppStore();

watch(
  () => appStore.diagnosticsOpen,
  (open) => {
    if (open) {
      appStore.loadDiagnostics().catch(() => {});
    }
  }
);

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="appStore.diagnosticsOpen"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs"
      @click.self="appStore.diagnosticsOpen = false"
    >
      <div class="flex max-h-[82vh] w-full max-w-[760px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
          <div class="flex items-center gap-2">
            <Activity class="h-4 w-4 text-[var(--accent-pulse)]" />
            <h3 class="text-[14px] font-semibold text-[var(--text-primary)]">
              监听与性能诊断面板
            </h3>
          </div>
          <div class="flex items-center gap-1.5">
            <button
              type="button"
              class="gp-pressable inline-flex items-center gap-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-2.5 py-1 text-[11.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              :disabled="appStore.loadingDiagnostics"
              @click="appStore.loadDiagnostics()"
            >
              <RefreshCw class="h-3 w-3" :class="{ 'animate-spin': appStore.loadingDiagnostics }" />
              刷新指标
            </button>
            <button
              type="button"
              class="gp-pressable rounded-[var(--radius-item)] p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              aria-label="关闭诊断面板"
              @click="appStore.diagnosticsOpen = false"
            >
              <X class="h-4 w-4" />
            </button>
          </div>
        </div>

        <div v-if="appStore.diagnostics" class="gp-scroll flex-1 space-y-4 p-4">
          <div class="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
            <div class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 p-3">
              <div class="text-[11px] text-[var(--text-muted)]">元数据监听 / 热监听</div>
              <div class="mt-1 font-mono text-[16px] font-semibold tabular-nums text-[var(--text-primary)]">
                {{ appStore.diagnostics.totalWatchedGit }} / {{ appStore.diagnostics.activeWorkspaceWatches }}
              </div>
            </div>
            <div class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 p-3">
              <div class="text-[11px] text-[var(--text-muted)]">活动 Git 子进程</div>
              <div class="mt-1 font-mono text-[16px] font-semibold tabular-nums text-[var(--accent-cobalt)]">
                {{ appStore.diagnostics.activeGitProcesses }}
              </div>
            </div>
            <div class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 p-3">
              <div class="text-[11px] text-[var(--text-muted)]">最近扫描耗时</div>
              <div class="mt-1 font-mono text-[16px] font-semibold tabular-nums text-[var(--text-primary)]">
                {{ (appStore.diagnostics.lastScanDurationMs / 1000).toFixed(2) }} s
              </div>
            </div>
            <div class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 p-3">
              <div class="text-[11px] text-[var(--text-muted)]">SQLite 数据库占用</div>
              <div class="mt-1 font-mono text-[16px] font-semibold tabular-nums text-[var(--text-primary)]">
                {{ formatBytes(appStore.diagnostics.dbSizeBytes) }}
              </div>
            </div>
          </div>

          <div v-if="appStore.diagnostics.failedRepositories.length > 0">
            <h4 class="mb-2 flex items-center gap-1.5 text-[12px] font-medium text-[var(--accent-crimson)]">
              <AlertTriangle class="h-3.5 w-3.5" />
              失效或访问受限仓库 ({{ appStore.diagnostics.failedRepositories.length }})
            </h4>
            <div class="space-y-1.5 rounded-[var(--radius-item)] border border-[var(--accent-crimson)]/30 bg-[var(--accent-crimson-bg)]/40 p-2.5 text-[12px]">
              <div
                v-for="r in appStore.diagnostics.failedRepositories"
                :key="r.id"
                class="flex items-center justify-between gap-2"
              >
                <div class="min-w-0 flex-1">
                  <span class="font-medium text-[var(--text-primary)]">{{ r.name }}</span>
                  <span class="ml-2 truncate font-mono text-[11px] text-[var(--text-muted)]">{{ r.rootPath }}</span>
                </div>
                <span class="shrink-0 text-[11px] text-[var(--accent-crimson)]">
                  {{ r.isMissing ? "目录缺失/离线" : r.accessError || "无访问权限" }}
                </span>
              </div>
            </div>
          </div>

          <div>
            <div class="mb-2 flex items-center justify-between">
              <h4 class="text-[12px] font-medium text-[var(--text-secondary)]">
                最近扫描与采集日志 ({{ appStore.diagnostics.recentLogs.length }})
              </h4>
              <button
                v-if="appStore.diagnostics.recentLogs.length > 0"
                type="button"
                class="gp-pressable inline-flex items-center gap-1 text-[11px] text-[var(--text-muted)] hover:text-[var(--accent-crimson)]"
                @click="appStore.clearDiagnosticsLogs()"
              >
                <Trash2 class="h-3 w-3" />
                清空日志
              </button>
            </div>
            <div
              v-if="appStore.diagnostics.recentLogs.length === 0"
              class="rounded-[var(--radius-item)] border border-dashed border-[var(--border-subtle)] py-6 text-center text-[12px] text-[var(--text-muted)]"
            >
              暂无异常或诊断记录，当前监听链路运行正常。
            </div>
            <div v-else class="space-y-1 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/30 p-2">
              <div
                v-for="log in appStore.diagnostics.recentLogs"
                :key="log.id"
                class="flex items-center justify-between gap-3 rounded px-2 py-1 text-[11.5px] hover:bg-[var(--surface-hover)]"
              >
                <div class="flex min-w-0 flex-1 items-center gap-2">
                  <span
                    class="shrink-0 rounded px-1.5 py-0 font-mono text-[10px]"
                    :class="
                      log.level === 'error'
                        ? 'bg-[var(--accent-crimson-bg)] text-[var(--accent-crimson)]'
                        : log.level === 'warn'
                          ? 'bg-[var(--accent-amber-bg)] text-[var(--accent-amber)]'
                          : 'bg-[var(--surface-subtle)] text-[var(--text-secondary)]'
                    "
                  >
                    {{ log.category }}
                  </span>
                  <span class="min-w-0 flex-1 truncate text-[var(--text-primary)]">
                    {{ log.message }}
                  </span>
                </div>
                <span class="shrink-0 font-mono tabular-nums text-[10.5px] text-[var(--text-muted)]">
                  {{ log.durationMs != null ? `${log.durationMs}ms · ` : "" }}{{ formatRelativeTime(log.createdAt) }}
                </span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
