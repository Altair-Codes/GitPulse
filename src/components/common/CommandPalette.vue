<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useRouter } from "vue-router";
import {
  DialogContent,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
} from "reka-ui";
import {
  Activity,
  Archive,
  BarChart3,
  Download,
  FolderGit2,
  GitBranch,
  History,
  Layers,
  LayoutDashboard,
  RefreshCw,
  Search,
  Settings,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  SunMoon,
} from "lucide-vue-next";
import { useCommandPalette } from "@/composables/useCommandPalette";
import { useAppStore } from "@/stores/app";
import { useBatchStore } from "@/stores/batch";
import { useRepositoriesStore } from "@/stores/repositories";
import { useUpdaterStore } from "@/stores/updater";

const router = useRouter();
const { isOpen, closeCommandPalette } = useCommandPalette();
const appStore = useAppStore();
const batchStore = useBatchStore();
const repoStore = useRepositoriesStore();
const updaterStore = useUpdaterStore();

const query = ref("");
const activeIndex = ref(0);

interface PaletteEntry {
  id: string;
  label: string;
  hint: string;
  group: string;
  icon: unknown;
  run: (e?: MouseEvent) => void;
}

const entries = computed<PaletteEntry[]>(() => {
  const navItems: PaletteEntry[] = [
    { id: "nav-dash", label: "全局概览", hint: "首页仪表盘", group: "导航", icon: LayoutDashboard, run: () => router.push("/") },
    { id: "nav-repos", label: "所有仓库", hint: "仓库列表与状态", group: "导航", icon: FolderGit2, run: () => router.push("/repositories") },
    { id: "nav-activity", label: "提交动态", hint: "跨项目时间线", group: "导航", icon: Activity, run: () => router.push("/activity") },
    { id: "nav-branches", label: "分支拓扑", hint: "IDEA 风格分支提交图与对比", group: "导航", icon: GitBranch, run: () => router.push("/branches") },
    { id: "nav-worktrees", label: "Worktree 视图", hint: "独立工作树", group: "导航", icon: Layers, run: () => router.push("/worktrees") },
    { id: "nav-stats", label: "开发统计", hint: "7 天 / 30 天趋势", group: "导航", icon: BarChart3, run: () => router.push("/statistics") },
    { id: "nav-safety", label: "安全快照（代码时光机）", hint: "恢复点与回滚保护", group: "导航", icon: ShieldCheck, run: () => router.push("/safety") },
    { id: "nav-stashes", label: "全局暂存栈 (Stash)", hint: "统一管理所有仓库暂存记录", group: "导航", icon: Archive, run: () => router.push("/stashes") },
    { id: "nav-history", label: "操作历史审计", hint: "Git 写操作审计流", group: "导航", icon: History, run: () => router.push("/history") },
    { id: "nav-settings", label: "偏好设置", hint: "扫描与监听配置", group: "导航", icon: Settings, run: () => router.push("/settings") },
  ];

  const actionItems: PaletteEntry[] = [
    {
      id: "act-sync-all",
      label: "一键同步所有 Git 仓库",
      hint: "拉取远端最新提交并安全同步到本地分支",
      group: "快捷操作",
      icon: Download,
      run: () => {
        void batchStore.oneClickSyncAll();
      },
    },
    {
      id: "act-check-update",
      label: "检查应用更新 / 一键热更",
      hint: "检查 GitHub Releases 新版本并自动下载升级",
      group: "快捷操作",
      icon: Sparkles,
      run: () => {
        void updaterStore.checkForUpdates({ silent: false, openDialogIfAvailable: true });
      },
    },
    {
      id: "act-scan",
      label: "立即重新扫描仓库",
      hint: "发现新增或失效项目",
      group: "快捷操作",
      icon: RefreshCw,
      run: () => {
        appStore.triggerScan();
      },
    },
    {
      id: "act-theme",
      label: "切换白日 / 夜晚模式",
      hint: "锚点波纹转场",
      group: "快捷操作",
      icon: SunMoon,
      run: (e) => {
        appStore.toggleDayNightTheme(e);
      },
    },
    {
      id: "act-density-compact",
      label: "切换布局密度：紧凑",
      hint: "高信息密度，单屏容纳更多仓库与提交",
      group: "快捷操作",
      icon: SlidersHorizontal,
      run: () => {
        void appStore.setLayoutDensity("compact");
      },
    },
    {
      id: "act-density-normal",
      label: "切换布局密度：正常（推荐）",
      hint: "均衡留白与信息效率，默认舒适阅读",
      group: "快捷操作",
      icon: SlidersHorizontal,
      run: () => {
        void appStore.setLayoutDensity("normal");
      },
    },
    {
      id: "act-density-relaxed",
      label: "切换布局密度：宽松",
      hint: "充裕行距与呼吸感，适合大屏从容浏览",
      group: "快捷操作",
      icon: SlidersHorizontal,
      run: () => {
        void appStore.setLayoutDensity("relaxed");
      },
    },
  ];

  const repoItems: PaletteEntry[] = repoStore.repositories.slice(0, 40).map((r) => ({
    id: `repo-${r.id}`,
    label: r.name,
    hint: `${r.status.currentBranch || "HEAD"} · ${r.rootPath}`,
    group: "本地仓库",
    icon: FolderGit2,
    run: () => {
      repoStore.openRepoDetail(r.id);
    },
  }));

  const all = [...actionItems, ...navItems, ...repoItems];
  const q = query.value.trim().toLowerCase();
  if (!q) return all.slice(0, 14);
  return all
    .filter(
      (item) =>
        item.label.toLowerCase().includes(q) || item.hint.toLowerCase().includes(q)
    )
    .slice(0, 14);
});

watch(isOpen, (open) => {
  if (open) {
    query.value = "";
    activeIndex.value = 0;
  }
});

watch(entries, (list) => {
  if (activeIndex.value >= list.length) {
    activeIndex.value = Math.max(0, list.length - 1);
  }
});

function executeEntry(entry: PaletteEntry, e?: MouseEvent) {
  closeCommandPalette();
  entry.run(e);
}

function onKeyDown(e: KeyboardEvent) {
  if (e.key === "ArrowDown") {
    e.preventDefault();
    if (entries.value.length > 0) {
      activeIndex.value = (activeIndex.value + 1) % entries.value.length;
    }
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    if (entries.value.length > 0) {
      activeIndex.value =
        (activeIndex.value - 1 + entries.value.length) % entries.value.length;
    }
  } else if (e.key === "Enter") {
    e.preventDefault();
    const target = entries.value[activeIndex.value];
    if (target) executeEntry(target);
  }
}
</script>

<template>
  <DialogRoot v-model:open="isOpen">
    <DialogPortal>
      <DialogOverlay class="fixed inset-0 z-50 bg-black/40 backdrop-blur-[2px]" />
      <DialogContent
        class="fixed left-1/2 top-[16%] z-50 w-[560px] max-w-[92vw] -translate-x-1/2 overflow-hidden rounded-[var(--radius-shell)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)] shadow-[var(--shadow-popover)]"
        @keydown="onKeyDown"
      >
        <div class="flex items-center gap-2.5 border-b border-[var(--border-subtle)] px-3.5 py-2.5">
          <Search class="h-4 w-4 text-[var(--text-muted)]" />
          <input
            v-model="query"
            type="text"
            autofocus
            placeholder="搜索仓库、页面或命令..."
            class="w-full bg-transparent text-[13px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
          />
          <kbd class="rounded border border-[var(--border-subtle)] bg-[var(--surface-subtle)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-muted)]">
            ESC
          </kbd>
        </div>

        <div class="gp-subscroll max-h-[340px] p-1.5">
          <div
            v-if="entries.length === 0"
            class="px-3 py-8 text-center text-[12px] text-[var(--text-muted)]"
          >
            没有匹配的仓库或命令
          </div>
          <button
            v-for="(item, idx) in entries"
            :key="item.id"
            type="button"
            class="flex w-full items-center justify-between rounded-[var(--radius-item)] px-2.5 py-2 text-left transition-colors"
            :class="
              idx === activeIndex
                ? 'bg-[var(--surface-active)] text-[var(--text-primary)]'
                : 'text-[var(--text-secondary)] hover:bg-[var(--surface-hover)]'
            "
            @mouseenter="activeIndex = idx"
            @click="(e) => executeEntry(item, e)"
          >
            <div class="flex min-w-0 items-center gap-2.5">
              <component :is="item.icon" class="h-4 w-4 shrink-0 text-[var(--text-muted)]" />
              <div class="min-w-0">
                <div class="truncate text-[13px] font-medium text-[var(--text-primary)]">
                  {{ item.label }}
                </div>
                <div class="truncate text-[11px] text-[var(--text-muted)]">
                  {{ item.hint }}
                </div>
              </div>
            </div>
            <span class="ml-3 shrink-0 rounded bg-[var(--surface-subtle)] px-1.5 py-0.5 text-[10px] text-[var(--text-muted)]">
              {{ item.group }}
            </span>
          </button>
        </div>
      </DialogContent>
    </DialogPortal>
  </DialogRoot>
</template>
