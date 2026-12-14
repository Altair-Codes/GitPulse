<script setup lang="ts">
import { computed, onMounted, onUnmounted } from "vue";
import { useRoute, useRouter } from "vue-router";
import {
  Activity,
  AlertCircle,
  BarChart3,
  Folder,
  FolderGit2,
  GitBranch,
  History,
  Layers,
  LayoutDashboard,
  PanelLeftClose,
  PanelLeftOpen,
  Pause,
  Play,
  RefreshCw,
  Search,
  Settings,
  ShieldCheck,
} from "lucide-vue-next";
import ThemeToggle from "@/components/common/ThemeToggle.vue";
import CommandPalette from "@/components/common/CommandPalette.vue";
import DiagnosticsModal from "@/components/common/DiagnosticsModal.vue";
import ToastHost from "@/components/common/ToastHost.vue";
import RepoDetailDrawer from "@/components/repo/RepoDetailDrawer.vue";
import OnboardingWizard from "@/components/onboarding/OnboardingWizard.vue";
import { useCommandPalette } from "@/composables/useCommandPalette";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useAppStore } from "@/stores/app";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";

const route = useRoute();
const router = useRouter();
const appStore = useAppStore();
const repoStore = useRepositoriesStore();
const safetyStore = useSafetyStore();
const { openCommandPalette } = useCommandPalette();

const isMac = computed(() => appStore.capabilities.os === "macos");
const vibrancyActive = computed(() => {
  const mediaReduced =
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-reduced-transparency: reduce)").matches;
  return (
    appStore.capabilities.vibrancyActive &&
    !appStore.capabilities.reduceTransparency &&
    !mediaReduced
  );
});

const pendingCount = computed(
  () =>
    repoStore.dashboard.dirtyRepositories +
    repoStore.dashboard.unpushedRepositories +
    repoStore.dashboard.anomalyRepositories
);

const navItems = computed(() => [
  { path: "/", label: "全局概览", icon: LayoutDashboard, badge: null },
  {
    path: "/repositories",
    label: "所有仓库",
    icon: FolderGit2,
    badge: repoStore.dashboard.totalRepositories || null,
  },
  { path: "/activity", label: "提交动态", icon: Activity, badge: null },
  { path: "/branches", label: "分支视图", icon: GitBranch, badge: null },
  {
    path: "/worktrees",
    label: "Worktree",
    icon: Layers,
    badge: repoStore.dashboard.activeWorktrees || null,
  },
  {
    path: "/pending",
    label: "待处理",
    icon: AlertCircle,
    badge: pendingCount.value || null,
  },
  { path: "/statistics", label: "开发统计", icon: BarChart3, badge: null },
]);

const devToolItems = computed(() => [
  {
    path: "/safety",
    label: "安全快照",
    icon: ShieldCheck,
    badge: safetyStore.overview.totalSnapshots || null,
  },
  { path: "/history", label: "操作历史", icon: History, badge: null },
]);

const pageTitle = computed(() => {
  const found = [...navItems.value, ...devToolItems.value].find((n) => n.path === route.path);
  if (found) return found.label;
  if (route.path.startsWith("/repositories/")) return "仓库详情";
  if (route.path === "/settings") return "偏好设置";
  return "GitPulse";
});

const sidebarWidthClass = computed(() => {
  if (appStore.sidebarMode === "icon") return isMac.value ? "w-[76px]" : "w-[56px]";
  if (appStore.sidebarMode === "compact") return "w-[164px]";
  return "w-[216px]";
});

function navigateToGroup(groupId: string) {
  repoStore.loadRepositories({ groupId, statusFilter: "all" });
  router.push("/repositories");
}

function handleGlobalShortcut(e: KeyboardEvent) {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    openCommandPalette();
  }
}

onMounted(() => {
  window.addEventListener("keydown", handleGlobalShortcut);
});

onUnmounted(() => {
  window.removeEventListener("keydown", handleGlobalShortcut);
});
</script>

<template>
  <div class="flex h-screen w-screen overflow-hidden">
    <!-- Left Sidebar (Vibrancy-aware on macOS) -->
    <aside
      class="flex h-full shrink-0 flex-col border-r border-[var(--border-subtle)] transition-[width] duration-200 ease-out"
      :class="[
        sidebarWidthClass,
        vibrancyActive
          ? 'bg-[var(--surface-sidebar-vibrancy)]'
          : 'bg-[var(--surface-sidebar)]',
      ]"
    >
      <!-- macOS Traffic Lights Safe Drag Area -->
      <div
        data-tauri-drag-region
        class="flex shrink-0 items-center justify-end px-2.5"
        :class="isMac ? 'h-[38px]' : 'h-[12px]'"
      >
        <button
          v-if="isMac && !appStore.sidebarCollapsed"
          type="button"
          class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          title="切换侧栏宽度（完整 / 紧凑 / 纯图标）"
          @click="appStore.cycleSidebarMode()"
        >
          <PanelLeftClose class="h-3.5 w-3.5" />
        </button>
      </div>

      <!-- Brand Header -->
      <div
        data-tauri-drag-region
        class="flex items-center px-3 pb-3 pt-1"
        :class="appStore.sidebarCollapsed ? 'justify-center px-0' : 'justify-between'"
      >
        <div class="flex min-w-0 items-center gap-2">
          <div class="flex h-6 w-6 shrink-0 items-center justify-center rounded-[7px] bg-[var(--accent-pulse-bg)] text-[var(--accent-pulse)]">
            <Activity class="h-3.5 w-3.5" />
          </div>
          <div v-if="!appStore.sidebarCollapsed" class="min-w-0">
            <div class="truncate text-[13px] font-semibold tracking-[-0.02em] text-[var(--text-primary)]">
              GitPulse
            </div>
          </div>
        </div>

        <button
          v-if="!appStore.sidebarCollapsed && !isMac"
          type="button"
          class="gp-pressable rounded p-1 text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
          title="切换侧栏宽度（完整 / 紧凑 / 纯图标）"
          @click="appStore.cycleSidebarMode()"
        >
          <PanelLeftClose class="h-3.5 w-3.5" />
        </button>
      </div>

      <!-- Navigation List -->
      <nav class="gp-scroll flex-1 space-y-4 px-2 py-1">
        <div>
          <div
            v-if="!appStore.sidebarCollapsed"
            class="mb-1 px-2 text-[11px] font-medium text-[var(--text-muted)]"
          >
            工作空间
          </div>
          <div class="space-y-0.5">
            <button
              v-for="item in navItems"
              :key="item.path"
              type="button"
              class="gp-pressable flex w-full items-center justify-between rounded-[var(--radius-item)] px-2.5 py-1.5 text-[12.5px] font-medium transition-colors"
              :class="[
                route.path === item.path
                  ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]',
                appStore.sidebarCollapsed ? 'justify-center px-0' : '',
              ]"
              :title="appStore.sidebarCollapsed ? item.label : undefined"
              @click="router.push(item.path)"
            >
              <div class="flex items-center gap-2.5">
                <component
                  :is="item.icon"
                  class="h-4 w-4 shrink-0"
                  :class="
                    route.path === item.path
                      ? 'text-[var(--accent-pulse)]'
                      : 'text-[var(--text-muted)]'
                  "
                />
                <span v-if="!appStore.sidebarCollapsed">{{ item.label }}</span>
              </div>
              <span
                v-if="!appStore.sidebarCollapsed && item.badge"
                class="rounded-[var(--radius-pill)] bg-[var(--surface-subtle)] px-1.5 py-0 font-mono tabular-nums text-[10px] text-[var(--text-secondary)]"
              >
                {{ item.badge }}
              </span>
            </button>
          </div>
        </div>

        <!-- Dev Tools Section (Phase 2) -->
        <div>
          <div
            v-if="!appStore.sidebarCollapsed"
            class="mb-1 px-2 text-[11px] font-medium text-[var(--text-muted)]"
          >
            开发工具
          </div>
          <div class="space-y-0.5">
            <button
              v-for="item in devToolItems"
              :key="item.path"
              type="button"
              class="gp-pressable flex w-full items-center justify-between rounded-[var(--radius-item)] px-2.5 py-1.5 text-[12.5px] font-medium transition-colors"
              :class="[
                route.path === item.path
                  ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]',
                appStore.sidebarCollapsed ? 'justify-center px-0' : '',
              ]"
              :title="appStore.sidebarCollapsed ? item.label : undefined"
              @click="router.push(item.path)"
            >
              <div class="flex items-center gap-2.5">
                <component
                  :is="item.icon"
                  class="h-4 w-4 shrink-0"
                  :class="
                    route.path === item.path
                      ? 'text-[var(--accent-pulse)]'
                      : 'text-[var(--text-muted)]'
                  "
                />
                <span v-if="!appStore.sidebarCollapsed">{{ item.label }}</span>
              </div>
              <span
                v-if="!appStore.sidebarCollapsed && item.badge"
                class="rounded-[var(--radius-pill)] bg-[var(--surface-subtle)] px-1.5 py-0 font-mono tabular-nums text-[10px] text-[var(--text-secondary)]"
              >
                {{ item.badge }}
              </span>
            </button>
          </div>
        </div>

        <!-- Custom Groups -->
        <div v-if="!appStore.sidebarCollapsed && repoStore.groups.length > 0">
          <div class="mb-1 px-2 text-[11px] font-medium text-[var(--text-muted)]">
            项目分组
          </div>
          <div class="space-y-0.5">
            <button
              v-for="g in repoStore.groups"
              :key="g.id"
              type="button"
              class="gp-pressable flex w-full items-center justify-between rounded-[var(--radius-item)] px-2.5 py-1.5 text-[12.5px] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              @click="navigateToGroup(g.id)"
            >
              <div class="flex min-w-0 items-center gap-2.5">
                <Folder class="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
                <span class="truncate">{{ g.name }}</span>
              </div>
              <span class="font-mono tabular-nums text-[10px] text-[var(--text-muted)]">
                {{ g.repoCount }}
              </span>
            </button>
          </div>
        </div>
      </nav>

      <!-- Bottom Settings Link -->
      <div class="border-t border-[var(--border-subtle)]/70 p-2">
        <button
          type="button"
          class="gp-pressable flex w-full items-center gap-2.5 rounded-[var(--radius-item)] px-2.5 py-1.5 text-[12.5px] font-medium transition-colors"
          :class="[
            route.path === '/settings'
              ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]',
            appStore.sidebarCollapsed ? 'justify-center px-0' : '',
          ]"
          :title="appStore.sidebarCollapsed ? '偏好设置' : undefined"
          @click="router.push('/settings')"
        >
          <Settings class="h-4 w-4 shrink-0 text-[var(--text-muted)]" />
          <span v-if="!appStore.sidebarCollapsed">偏好设置</span>
        </button>
      </div>
    </aside>

    <!-- Main Workspace Shell -->
    <div class="flex min-w-0 flex-1 flex-col">
      <div class="flex min-h-0 flex-1 flex-col overflow-hidden bg-[var(--surface-canvas)]">
        <!-- Top Header Bar -->
        <header
          data-tauri-drag-region
          class="flex h-11 shrink-0 items-center justify-between border-b border-[var(--border-subtle)] px-4"
        >
          <div class="flex items-center gap-2.5">
            <button
              v-if="appStore.sidebarCollapsed"
              type="button"
              class="gp-pressable rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] p-1 text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              title="展开侧边栏"
              @click="appStore.cycleSidebarMode()"
            >
              <PanelLeftOpen class="h-3.5 w-3.5" />
            </button>
            <h1 class="text-[14px] font-semibold tracking-[-0.01em] text-[var(--text-primary)]">
              {{ pageTitle }}
            </h1>
            <span
              v-if="appStore.scanning && appStore.scanProgress"
              class="inline-flex items-center gap-1.5 rounded-[var(--radius-pill)] bg-[var(--accent-cobalt-bg)] px-2 py-0.5 tabular-nums text-[11px] text-[var(--accent-cobalt)]"
            >
              <RefreshCw class="h-3 w-3 animate-spin" />
              正在扫描 {{ appStore.scanProgress.foundRepos }} 个仓库
            </span>
          </div>

          <div class="flex items-center gap-2">
            <button
              type="button"
              class="gp-pressable inline-flex h-7 items-center gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[11.5px] text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              @click="openCommandPalette()"
            >
              <Search class="h-3.5 w-3.5" />
              <span class="hidden sm:inline">命令面板</span>
              <kbd class="rounded bg-[var(--surface-subtle)] px-1 font-mono text-[10px]">
                {{ isMac ? "⌘K" : "Ctrl+K" }}
              </kbd>
            </button>

            <button
              type="button"
              class="gp-pressable inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[11.5px] font-medium text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)] disabled:opacity-50"
              :disabled="appStore.scanning"
              title="重新扫描本地仓库"
              @click="appStore.triggerScan()"
            >
              <RefreshCw class="h-3.5 w-3.5" :class="{ 'animate-spin': appStore.scanning }" />
              <span class="hidden md:inline">扫描</span>
            </button>

            <button
              type="button"
              class="gp-pressable inline-flex h-7 w-7 items-center justify-center rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
              :title="appStore.watcherStatus.paused ? '恢复实时监听' : '暂停实时监听'"
              :aria-label="appStore.watcherStatus.paused ? '恢复实时监听' : '暂停实时监听'"
              @click="appStore.toggleWatcherPaused()"
            >
              <Play v-if="appStore.watcherStatus.paused" class="h-3.5 w-3.5 text-[var(--accent-pulse)]" />
              <Pause v-else class="h-3.5 w-3.5" />
            </button>

            <ThemeToggle @toggle="(e) => appStore.toggleDayNightTheme(e)" />
          </div>
        </header>

        <!-- Main Route + Optional Right Drawer -->
        <div class="flex min-h-0 flex-1 overflow-hidden">
          <main class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
            <router-view v-slot="{ Component }">
              <Transition name="gp-view" mode="out-in">
                <component :is="Component" />
              </Transition>
            </router-view>
          </main>

          <RepoDetailDrawer />
        </div>

        <!-- Bottom Telemetry Status Bar (Click to open diagnostics) -->
        <footer class="flex h-7 shrink-0 items-center justify-between border-t border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-4 text-[11px] tabular-nums text-[var(--text-muted)]">
          <button
            type="button"
            class="flex items-center gap-3 rounded px-1 py-0.5 transition-colors hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            title="点击查看监听与性能诊断详情"
            @click="appStore.diagnosticsOpen = true"
          >
            <span class="inline-flex items-center gap-1.5">
              <span
                class="h-2 w-2 rounded-full"
                :class="
                  appStore.watcherStatus.paused
                    ? 'bg-[var(--accent-amber)]'
                    : 'bg-[var(--accent-pulse)]'
                "
              />
              <span class="text-[var(--text-secondary)]">
                {{
                  appStore.watcherStatus.paused
                    ? "监听已暂停"
                    : `实时监听中 · ${appStore.watcherStatus.totalWatchedGit} 个元数据目录`
                }}
              </span>
            </span>
            <span class="hidden sm:inline">
              活跃工作区热监听 {{ appStore.watcherStatus.activeWorkspaceWatches }} 个
            </span>
            <span
              v-if="isMac && vibrancyActive"
              class="hidden rounded bg-[var(--surface-card)] px-1.5 py-0 text-[10px] md:inline"
            >
              macOS 毛玻璃已开启
            </span>
          </button>

          <button
            type="button"
            class="rounded px-1.5 py-0.5 hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
            title="点击查看扫描与同步诊断"
            @click="appStore.diagnosticsOpen = true"
          >
            最近同步：{{ formatRelativeTime(appStore.watcherStatus.lastSyncAt) }}
          </button>
        </footer>
      </div>
    </div>

    <CommandPalette />
    <DiagnosticsModal />
    <OnboardingWizard />
    <ToastHost />
  </div>
</template>
