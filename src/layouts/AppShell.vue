<script setup lang="ts">
import { computed, onMounted, onUnmounted } from "vue";
import { useRoute, useRouter } from "vue-router";
import {
  Activity,
  AlertCircle,
  Archive,
  BarChart3,
  BookMarked,
  Boxes,
  Download,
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
  Sparkles,
  Workflow,
} from "lucide-vue-next";
import ThemeToggle from "@/components/common/ThemeToggle.vue";
import CommandPalette from "@/components/common/CommandPalette.vue";
import DiagnosticsModal from "@/components/common/DiagnosticsModal.vue";
import GlobalSyncPanel from "@/components/common/GlobalSyncPanel.vue";
import ToastHost from "@/components/common/ToastHost.vue";
import UpdateModal from "@/components/common/UpdateModal.vue";
import RepoDeleteModal from "@/components/repo/RepoDeleteModal.vue";
import RepoDetailDrawer from "@/components/repo/RepoDetailDrawer.vue";
import OnboardingWizard from "@/components/onboarding/OnboardingWizard.vue";
import { useCommandPalette } from "@/composables/useCommandPalette";
import { formatRelativeTime } from "@/composables/useRelativeTime";
import { useAppStore } from "@/stores/app";
import { useBatchStore } from "@/stores/batch";
import { useRepositoriesStore } from "@/stores/repositories";
import { useSafetyStore } from "@/stores/safety";
import { useUpdaterStore } from "@/stores/updater";

const route = useRoute();
const router = useRouter();
const appStore = useAppStore();
const batchStore = useBatchStore();
const repoStore = useRepositoriesStore();
const safetyStore = useSafetyStore();
const updaterStore = useUpdaterStore();
const { openCommandPalette } = useCommandPalette();

const isGlobalSyncing = computed(
  () => batchStore.running && batchStore.activeProgress?.operationType === "sync"
);

function handleHeaderOneClickSync() {
  if (isGlobalSyncing.value) {
    batchStore.syncPanelOpen = !batchStore.syncPanelOpen;
    return;
  }
  void batchStore.oneClickSyncAll();
}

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
  { path: "/", label: "全局概览", icon: LayoutDashboard, badge: null, badgeTone: "neutral" as const },
  {
    path: "/repositories",
    label: "所有仓库",
    icon: FolderGit2,
    badge: repoStore.dashboard.totalRepositories || null,
    badgeTone: "neutral" as const,
  },
  { path: "/activity", label: "提交动态", icon: Activity, badge: null, badgeTone: "neutral" as const },
  { path: "/branches", label: "分支拓扑", icon: GitBranch, badge: null, badgeTone: "neutral" as const },
  {
    path: "/worktrees",
    label: "Worktree",
    icon: Layers,
    badge: repoStore.dashboard.activeWorktrees || null,
    badgeTone: "neutral" as const,
  },
  {
    path: "/pending",
    label: "待处理",
    icon: AlertCircle,
    badge: pendingCount.value || null,
    badgeTone: "amber" as const,
  },
  { path: "/statistics", label: "开发统计", icon: BarChart3, badge: null, badgeTone: "neutral" as const },
]);

const devToolItems = computed(() => [
  {
    path: "/safety",
    label: "安全快照",
    icon: ShieldCheck,
    badge: safetyStore.overview.totalSnapshots || null,
  },
  { path: "/stashes", label: "暂存栈", icon: Archive, badge: null },
  { path: "/history", label: "操作历史", icon: History, badge: null },
  { path: "/batch", label: "批量管理", icon: Boxes, badge: null },
  { path: "/pipelines", label: "分支流水线", icon: Workflow, badge: null },
  { path: "/conventions", label: "提交规范", icon: BookMarked, badge: null },
]);

const GROUP_FOLDER_PALETTE = ["#38bdf8", "#34d399", "#f59e0b", "#a78bfa", "#f472b6", "#2dd4bf"];
function groupFolderColor(colorName: string | null | undefined, index: number): string {
  if (!colorName) return GROUP_FOLDER_PALETTE[index % GROUP_FOLDER_PALETTE.length];
  if (colorName.startsWith("#")) return colorName;
  switch (colorName) {
    case "cobalt":
    case "blue":
      return "#38bdf8";
    case "pulse":
    case "green":
      return "#34d399";
    case "amber":
    case "yellow":
      return "#f59e0b";
    case "crimson":
    case "red":
      return "#fb7185";
    case "violet":
    case "purple":
      return "#a78bfa";
    default:
      return GROUP_FOLDER_PALETTE[index % GROUP_FOLDER_PALETTE.length];
  }
}

const pageTitle = computed(() => {
  const found = [...navItems.value, ...devToolItems.value].find((n) => n.path === route.path);
  if (found) return found.label;
  if (route.path.startsWith("/repositories/")) return "仓库详情";
  if (route.path === "/settings") return "偏好设置";
  return "GitPulse";
});

const sidebarWidthClass = computed(() => {
  if (appStore.sidebarMode === "icon") return isMac.value ? "w-[76px]" : "w-[56px]";
  if (appStore.sidebarMode === "compact") return "w-[var(--gp-sidebar-w-compact)]";
  return "w-[var(--gp-sidebar-w-full)]";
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
        <div class="flex min-w-0 items-center gap-2.5">
          <div
            class="flex h-7 w-7 shrink-0 items-center justify-center rounded-[8px] bg-[var(--accent-pulse)] ring-1 ring-inset ring-white/15"
          >
            <svg class="h-4 w-4 text-white" viewBox="0 0 24 24" fill="none">
              <path
                d="M3 12h3.5l2.4-6 3.6 12 2.6-6H21"
                stroke="currentColor"
                stroke-width="2.2"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
              <circle cx="19.5" cy="12" r="1.7" fill="currentColor" />
            </svg>
          </div>
          <div v-if="!appStore.sidebarCollapsed" class="min-w-0">
            <div class="truncate text-[13.5px] font-semibold tracking-[-0.02em] text-[var(--text-primary)]">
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

      <!-- Navigation List (isolated scroll, hidden scrollbar, restrained single-accent craft) -->
      <nav class="gp-subscroll flex flex-1 flex-col gap-[var(--gp-sidebar-section-gap)] px-2 py-1">
        <div>
          <div
            v-if="!appStore.sidebarCollapsed"
            class="mb-1.5 px-2.5 text-[10.5px] font-medium tracking-[0.06em] text-[var(--text-muted)]/85"
          >
            工作空间
          </div>
          <div class="space-y-[var(--gp-sidebar-item-gap)]">
            <button
              v-for="item in navItems"
              :key="item.path"
              type="button"
              class="gp-pressable group relative flex w-full items-center justify-between rounded-[var(--radius-item)] px-[var(--gp-sidebar-item-px)] py-[var(--gp-sidebar-item-py)] text-[12.5px] transition-colors duration-150 ease-out"
              :class="[
                route.path === item.path && !(item.path === '/repositories' && repoStore.activeQuery.groupId)
                  ? 'bg-[var(--surface-active)] font-semibold text-[var(--text-primary)]'
                  : 'font-medium text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]',
                appStore.sidebarCollapsed ? 'justify-center px-0' : '',
              ]"
              :title="appStore.sidebarCollapsed ? item.label : undefined"
              @click="
                item.path === '/repositories'
                  ? (repoStore.loadRepositories({ groupId: null }), router.push(item.path))
                  : router.push(item.path)
              "
            >
              <span
                v-if="
                  route.path === item.path &&
                  !(item.path === '/repositories' && repoStore.activeQuery.groupId) &&
                  !appStore.sidebarCollapsed
                "
                class="absolute left-0 top-1/2 h-4 w-[2.5px] -translate-y-1/2 rounded-r-full bg-[var(--accent-cobalt)]"
              />
              <div class="flex min-w-0 items-center gap-2.5">
                <component
                  :is="item.icon"
                  class="h-4 w-4 shrink-0 transition-colors duration-150"
                  :stroke-width="1.75"
                  :class="
                    route.path === item.path && !(item.path === '/repositories' && repoStore.activeQuery.groupId)
                      ? 'text-[var(--accent-cobalt)]'
                      : 'text-[var(--text-muted)] group-hover:text-[var(--text-primary)]'
                  "
                />
                <span v-if="!appStore.sidebarCollapsed" class="truncate">{{ item.label }}</span>
              </div>
              <span
                v-if="!appStore.sidebarCollapsed && item.badge"
                class="shrink-0 rounded-[var(--radius-pill)] px-1.5 py-0.5 font-mono tabular-nums text-[10px] leading-none font-medium"
                :class="
                  item.badgeTone === 'amber'
                    ? 'bg-[var(--accent-amber-bg)] text-[var(--accent-amber)]'
                    : route.path === item.path
                      ? 'bg-[var(--surface-card)] text-[var(--text-primary)]'
                      : 'bg-[var(--surface-subtle)] text-[var(--text-secondary)]'
                "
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
            class="mb-1.5 px-2.5 text-[10.5px] font-medium tracking-[0.06em] text-[var(--text-muted)]/85"
          >
            开发工具
          </div>
          <div class="space-y-[var(--gp-sidebar-item-gap)]">
            <button
              v-for="item in devToolItems"
              :key="item.path"
              type="button"
              class="gp-pressable group relative flex w-full items-center justify-between rounded-[var(--radius-item)] px-[var(--gp-sidebar-item-px)] py-[var(--gp-sidebar-item-py)] text-[12.5px] transition-colors duration-150 ease-out"
              :class="[
                route.path === item.path
                  ? 'bg-[var(--surface-active)] font-semibold text-[var(--text-primary)]'
                  : 'font-medium text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]',
                appStore.sidebarCollapsed ? 'justify-center px-0' : '',
              ]"
              :title="appStore.sidebarCollapsed ? item.label : undefined"
              @click="router.push(item.path)"
            >
              <span
                v-if="route.path === item.path && !appStore.sidebarCollapsed"
                class="absolute left-0 top-1/2 h-4 w-[2.5px] -translate-y-1/2 rounded-r-full bg-[var(--accent-cobalt)]"
              />
              <div class="flex min-w-0 items-center gap-2.5">
                <component
                  :is="item.icon"
                  class="h-4 w-4 shrink-0 transition-colors duration-150"
                  :stroke-width="1.75"
                  :class="
                    route.path === item.path
                      ? 'text-[var(--accent-cobalt)]'
                      : 'text-[var(--text-muted)] group-hover:text-[var(--text-primary)]'
                  "
                />
                <span v-if="!appStore.sidebarCollapsed" class="truncate">{{ item.label }}</span>
              </div>
              <span
                v-if="!appStore.sidebarCollapsed && item.badge"
                class="shrink-0 rounded-[var(--radius-pill)] px-1.5 py-0.5 font-mono tabular-nums text-[10px] leading-none font-medium"
                :class="
                  route.path === item.path
                    ? 'bg-[var(--surface-card)] text-[var(--text-primary)]'
                    : 'bg-[var(--surface-subtle)] text-[var(--text-secondary)]'
                "
              >
                {{ item.badge }}
              </span>
            </button>
          </div>
        </div>

        <!-- Custom Groups -->
        <div v-if="!appStore.sidebarCollapsed && repoStore.groups.length > 0">
          <div class="mb-1.5 px-2.5 text-[10.5px] font-medium tracking-[0.06em] text-[var(--text-muted)]/85">
            项目分组
          </div>
          <div class="space-y-[var(--gp-sidebar-item-gap)]">
            <button
              v-for="(g, gIdx) in repoStore.groups"
              :key="g.id"
              type="button"
              class="gp-pressable group relative flex w-full items-center justify-between rounded-[var(--radius-item)] px-[var(--gp-sidebar-item-px)] py-[var(--gp-sidebar-item-py)] text-[12.5px] transition-colors duration-150 ease-out"
              :class="
                route.path === '/repositories' && repoStore.activeQuery.groupId === g.id
                  ? 'bg-[var(--surface-active)] font-semibold text-[var(--text-primary)]'
                  : 'font-medium text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]'
              "
              @click="navigateToGroup(g.id)"
            >
              <span
                v-if="route.path === '/repositories' && repoStore.activeQuery.groupId === g.id"
                class="absolute left-0 top-1/2 h-4 w-[2.5px] -translate-y-1/2 rounded-r-full bg-[var(--accent-cobalt)]"
              />
              <div class="flex min-w-0 items-center gap-2.5">
                <Folder
                  class="h-4 w-4 shrink-0 opacity-80 transition-opacity duration-150 group-hover:opacity-100"
                  :stroke-width="1.75"
                  :style="{ color: groupFolderColor(g.color, gIdx) }"
                />
                <span class="truncate">{{ g.name }}</span>
              </div>
              <span
                v-if="g.repoCount > 0"
                class="shrink-0 rounded-[var(--radius-pill)] bg-[var(--surface-subtle)] px-1.5 py-0.5 font-mono tabular-nums text-[10px] leading-none text-[var(--text-secondary)]"
              >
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
          class="gp-pressable group relative flex w-full items-center gap-2.5 rounded-[var(--radius-item)] px-[var(--gp-sidebar-item-px)] py-[var(--gp-sidebar-item-py)] text-[12.5px] transition-colors duration-150 ease-out"
          :class="[
            route.path === '/settings'
              ? 'bg-[var(--surface-active)] font-semibold text-[var(--text-primary)]'
              : 'font-medium text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]',
            appStore.sidebarCollapsed ? 'justify-center px-0' : '',
          ]"
          :title="appStore.sidebarCollapsed ? '偏好设置' : undefined"
          @click="router.push('/settings')"
        >
          <span
            v-if="route.path === '/settings' && !appStore.sidebarCollapsed"
            class="absolute left-0 top-1/2 h-4 w-[2.5px] -translate-y-1/2 rounded-r-full bg-[var(--accent-cobalt)]"
          />
          <Settings
            class="h-4 w-4 shrink-0 transition-colors duration-150"
            :stroke-width="1.75"
            :class="
              route.path === '/settings'
                ? 'text-[var(--accent-cobalt)]'
                : 'text-[var(--text-muted)] group-hover:text-[var(--text-primary)]'
            "
          />
          <span v-if="!appStore.sidebarCollapsed">偏好设置</span>
        </button>
      </div>
    </aside>

    <!-- Main Workspace Shell -->
    <div class="flex min-w-0 flex-1 flex-col overflow-hidden">
      <div class="flex min-h-0 flex-1 flex-col overflow-hidden bg-[var(--surface-canvas)]">
        <!-- Top Header Bar -->
        <header
          data-tauri-drag-region
          class="flex h-[var(--gp-header-h)] shrink-0 items-center justify-between border-b border-[var(--border-subtle)] px-[var(--gp-toolbar-px)]"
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
              v-if="updaterStore.hasUpdate"
              type="button"
              class="gp-pressable inline-flex h-[var(--gp-control-h)] items-center gap-1.5 rounded-[var(--radius-item)] border border-[var(--accent-amber)]/45 bg-[var(--accent-amber-bg)]/60 px-2.5 text-[11.5px] font-medium text-[var(--accent-amber)] hover:bg-[var(--accent-amber-bg)]"
              title="发现新版本，点击查看更新并一键热更"
              @click="updaterStore.updateDialogOpen = true"
            >
              <RefreshCw
                v-if="updaterStore.status === 'downloading' || updaterStore.status === 'installing'"
                class="h-3.5 w-3.5 animate-spin"
              />
              <Sparkles v-else class="h-3.5 w-3.5" />
              <span class="hidden sm:inline">
                {{
                  updaterStore.status === "downloading"
                    ? `更新中 ${updaterStore.progressPercent}%`
                    : updaterStore.status === "installing"
                      ? "安装更新中..."
                      : `新版本 v${updaterStore.availableVersion}`
                }}
              </span>
            </button>

            <button
              type="button"
              class="gp-pressable inline-flex h-[var(--gp-control-h)] items-center gap-1.5 rounded-[var(--radius-item)] border px-2.5 text-[11.5px] font-medium transition-colors"
              :class="
                isGlobalSyncing
                  ? 'border-[var(--accent-cobalt)]/50 bg-[var(--accent-cobalt-bg)] text-[var(--accent-cobalt)]'
                  : 'border-[var(--accent-pulse)]/35 bg-[var(--accent-pulse-bg)]/55 text-[var(--accent-pulse)] hover:bg-[var(--accent-pulse-bg)]'
              "
              :title="
                isGlobalSyncing
                  ? '点击展开或收起同步进度面板'
                  : '拉取所有仓库 Git 远端最新提交并安全同步到本地当前分支'
              "
              @click="handleHeaderOneClickSync"
            >
              <RefreshCw v-if="isGlobalSyncing" class="h-3.5 w-3.5 animate-spin" />
              <Download v-else class="h-3.5 w-3.5" />
              <span class="hidden sm:inline">
                {{
                  isGlobalSyncing
                    ? `同步中 ${batchStore.activeProgress?.completedCount ?? 0}/${batchStore.activeProgress?.totalCount ?? 0}`
                    : "一键同步"
                }}
              </span>
            </button>

            <button
              type="button"
              class="gp-pressable inline-flex h-[var(--gp-control-h)] items-center gap-2 rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] px-2.5 text-[11.5px] text-[var(--text-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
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
              class="gp-pressable inline-flex h-[var(--gp-control-h)] w-[var(--gp-control-h)] items-center justify-center rounded-[var(--radius-item)] border border-[var(--border-subtle)] bg-[var(--surface-card)] text-[var(--text-secondary)] hover:bg-[var(--surface-hover)] hover:text-[var(--text-primary)]"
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
          <!-- @container：页面内响应式统一按主内容区实际宽度（扣除侧栏与详情抽屉）判断，而非窗口视口 -->
          <main class="@container flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
            <router-view v-slot="{ Component }">
              <Transition name="gp-view" mode="out-in">
                <component :is="Component" />
              </Transition>
            </router-view>
          </main>

          <RepoDetailDrawer />
        </div>

        <!-- Bottom Telemetry Status Bar (Click to open diagnostics) -->
        <footer class="flex h-[var(--gp-footer-h)] shrink-0 items-center justify-between border-t border-[var(--border-subtle)] bg-[var(--surface-subtle)]/40 px-[var(--gp-toolbar-px)] text-[11px] tabular-nums text-[var(--text-muted)]">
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
    <GlobalSyncPanel />
    <UpdateModal />
    <RepoDeleteModal />
    <OnboardingWizard />
    <ToastHost />
  </div>
</template>
