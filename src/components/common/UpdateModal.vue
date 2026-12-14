<script setup lang="ts">
import { computed } from "vue";
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  Download,
  ExternalLink,
  RefreshCw,
  Sparkles,
  X,
} from "lucide-vue-next";
import { useUpdaterStore } from "@/stores/updater";

const updaterStore = useUpdaterStore();

function formatBytes(bytes: number): string {
  if (bytes <= 0) return "0 MB";
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

const formattedDate = computed(() => {
  if (!updaterStore.releaseDate) return null;
  const d = new Date(updaterStore.releaseDate);
  if (Number.isNaN(d.getTime())) return updaterStore.releaseDate;
  return d.toLocaleString();
});

const isDownloading = computed(
  () => updaterStore.status === "downloading" || updaterStore.status === "installing"
);

function closeDialog() {
  if (!isDownloading.value) {
    updaterStore.updateDialogOpen = false;
  }
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="updaterStore.updateDialogOpen"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs"
      @click.self="closeDialog"
    >
      <div class="flex max-h-[84vh] w-full max-w-[520px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-[var(--border-strong)] bg-[var(--surface-card)] shadow-[var(--shadow-popover)]">
        <!-- Header -->
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--surface-subtle)]/50 px-4 py-3">
          <div class="flex items-center gap-2">
            <Sparkles class="h-4 w-4 text-[var(--accent-pulse)]" />
            <h3 class="text-[14px] font-semibold text-[var(--text-primary)]">
              {{
                updaterStore.hasUpdate
                  ? `发现新版本 v${updaterStore.availableVersion}`
                  : "GitPulse 应用更新"
              }}
            </h3>
          </div>
          <button
            type="button"
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] disabled:opacity-40"
            :disabled="isDownloading"
            @click="updaterStore.updateDialogOpen = false"
          >
            <X class="h-4 w-4" />
          </button>
        </div>

        <!-- Body -->
        <div class="space-y-3.5 p-4 text-[12.5px]">
          <div class="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/55 px-3 py-2">
            <div class="flex items-center gap-2 font-mono text-[12px]">
              <span class="text-[var(--text-muted)]">v{{ updaterStore.currentVersion }}</span>
              <ArrowRight class="h-3.5 w-3.5 text-[var(--accent-pulse)]" />
              <span class="font-semibold text-[var(--accent-pulse)]">
                {{ updaterStore.availableVersion ? `v${updaterStore.availableVersion}` : "已是最新" }}
              </span>
            </div>
            <span v-if="formattedDate" class="text-[11px] text-[var(--text-muted)]">
              发布于 {{ formattedDate }}
            </span>
          </div>

          <!-- Release Notes -->
          <div v-if="updaterStore.releaseNotes" class="space-y-1">
            <div class="text-[11px] font-medium text-[var(--text-muted)]">更新说明</div>
            <div class="max-h-[190px] overflow-y-auto whitespace-pre-wrap rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 p-3 text-[12px] leading-relaxed text-[var(--text-secondary)]">
              {{ updaterStore.releaseNotes }}
            </div>
          </div>

          <!-- Download Progress -->
          <div
            v-if="isDownloading || updaterStore.status === 'ready'"
            class="space-y-1.5 rounded-[var(--radius-item)] border border-[var(--accent-cobalt)]/35 bg-[var(--accent-cobalt-bg)]/30 p-3"
          >
            <div class="flex items-center justify-between text-[11.5px]">
              <span class="inline-flex items-center gap-1.5 font-medium text-[var(--accent-cobalt)]">
                <RefreshCw v-if="isDownloading" class="h-3.5 w-3.5 animate-spin" />
                <CheckCircle2 v-else class="h-3.5 w-3.5 text-[var(--accent-pulse)]" />
                {{
                  updaterStore.status === "installing"
                    ? "正在校验签名并安装更新..."
                    : updaterStore.status === "ready"
                      ? "安装完成，即将自动重启..."
                      : "正在下载签名更新包..."
                }}
              </span>
              <span class="font-mono tabular-nums text-[11px] text-[var(--text-secondary)]">
                {{ updaterStore.progressPercent }}%
                <template v-if="updaterStore.totalBytes > 0">
                  ({{ formatBytes(updaterStore.downloadedBytes) }} / {{ formatBytes(updaterStore.totalBytes) }})
                </template>
              </span>
            </div>
            <div class="h-1.5 w-full overflow-hidden rounded-full bg-[var(--surface-card)]">
              <div
                class="h-full rounded-full bg-[var(--accent-cobalt)] transition-all duration-150"
                :style="{ width: `${updaterStore.progressPercent}%` }"
              />
            </div>
          </div>

          <!-- Error Banner -->
          <div
            v-if="updaterStore.errorMessage"
            class="flex items-start gap-2 rounded-[var(--radius-item)] border border-[var(--accent-crimson)]/40 bg-[var(--accent-crimson-bg)]/35 p-2.5 text-[11.5px] text-[var(--accent-crimson)]"
          >
            <AlertTriangle class="mt-0.5 h-3.5 w-3.5 shrink-0" />
            <div class="min-w-0 flex-1 break-all">{{ updaterStore.errorMessage }}</div>
          </div>
        </div>

        <!-- Footer -->
        <div class="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-4 py-3">
          <button
            type="button"
            class="inline-flex items-center gap-1 text-[11.5px] text-[var(--text-muted)] hover:text-[var(--text-primary)]"
            @click="updaterStore.openReleasesPage()"
          >
            <ExternalLink class="h-3.5 w-3.5" />
            前往 Releases 下载
          </button>

          <div class="flex items-center gap-2">
            <button
              type="button"
              class="rounded-[var(--radius-item)] border border-[var(--border-subtle)] px-3 py-1.5 text-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] disabled:opacity-45"
              :disabled="isDownloading"
              @click="updaterStore.updateDialogOpen = false"
            >
              稍后提醒
            </button>
            <button
              v-if="updaterStore.hasUpdate"
              type="button"
              class="gp-pressable inline-flex items-center gap-1.5 rounded-[var(--radius-item)] bg-[var(--accent-pulse)] px-3.5 py-1.5 text-[12px] font-medium text-white hover:opacity-90 disabled:opacity-50"
              :disabled="isDownloading"
              @click="updaterStore.downloadAndInstallUpdate()"
            >
              <RefreshCw v-if="isDownloading" class="h-3.5 w-3.5 animate-spin" />
              <Download v-else class="h-3.5 w-3.5" />
              {{
                isDownloading
                  ? "更新中..."
                  : updaterStore.status === "error"
                    ? "重试热更"
                    : "立即下载并重启更新"
              }}
            </button>
            <button
              v-else
              type="button"
              class="gp-pressable inline-flex items-center gap-1.5 rounded-[var(--radius-item)] bg-[var(--accent-cobalt)] px-3.5 py-1.5 text-[12px] font-medium text-white hover:opacity-90 disabled:opacity-50"
              :disabled="updaterStore.status === 'checking'"
              @click="updaterStore.checkForUpdates({ silent: false, openDialogIfAvailable: true })"
            >
              <RefreshCw
                class="h-3.5 w-3.5"
                :class="{ 'animate-spin': updaterStore.status === 'checking' }"
              />
              {{ updaterStore.status === "checking" ? "检查中..." : "重新检查更新" }}
            </button>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>
