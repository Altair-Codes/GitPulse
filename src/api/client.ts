import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { DEFAULT_COLOR_SCHEME } from "@/composables/useColorScheme";
import {
  DEFAULT_COMMIT_CONVENTIONS,
  DEFAULT_COMMIT_GUIDELINE_NOTES,
} from "@/composables/useCommitConventions";
import type {
  AppSettings,
  BranchItem,
  CommitDetail,
  DashboardSummary,
  DiffPayload,
  ExternalTool,
  GitEventItem,
  PendingOverview,
  PlatformCapabilities,
  RepoDetail,
  RepoGroup,
  RepoSummary,
  ScanExclusion,
  ScanPath,
  StatisticsSummary,
  SuggestedScanPath,
  TimelinePage,
  WatcherStatus,
  WorktreeGroup,
} from "@/types/ipc";

export class IpcCommandError extends Error {
  readonly code?: string;

  constructor(message: string, code?: string) {
    super(message);
    this.name = "IpcCommandError";
    this.code = code;
  }

  override toString(): string {
    return this.message;
  }
}

export function formatErrorMessage(err: unknown): string {
  if (typeof err === "string") {
    return err.trim() || "未知错误";
  }
  if (err instanceof IpcCommandError) {
    return err.message.trim() || "未知错误";
  }
  if (err instanceof Error) {
    return err.message.trim() || err.name || "未知错误";
  }
  if (err && typeof err === "object") {
    const record = err as Record<string, unknown>;
    if (typeof record.message === "string" && record.message.trim()) {
      return record.message.trim();
    }
    if (typeof record.error === "string" && record.error.trim()) {
      return record.error.trim();
    }
    if (record.error && typeof record.error === "object") {
      return formatErrorMessage(record.error);
    }
    try {
      const json = JSON.stringify(err);
      if (json && json !== "{}") {
        return json;
      }
    } catch {
      // ignore circular object serialization failure
    }
    return "未知错误";
  }
  const text = String(err ?? "").trim();
  return text || "未知错误";
}

export function normalizeIpcError(err: unknown): IpcCommandError {
  if (err instanceof IpcCommandError) {
    return err;
  }
  const code =
    err &&
    typeof err === "object" &&
    "code" in err &&
    typeof (err as { code?: unknown }).code === "string"
      ? (err as { code: string }).code
      : undefined;
  return new IpcCommandError(formatErrorMessage(err), code);
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function invokeCommand<T>(
  cmd: string,
  args?: Record<string, unknown>,
  browserFallback?: () => T | Promise<T>
): Promise<T> {
  if (isTauriRuntime()) {
    try {
      return await invoke<T>(cmd, args);
    } catch (err) {
      throw normalizeIpcError(err);
    }
  }
  if (browserFallback) {
    return await browserFallback();
  }
  throw new IpcCommandError(`Tauri runtime unavailable for command: ${cmd}`);
}

export async function listenEvent<T>(
  eventName: string,
  handler: (payload: T) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<T>(eventName, (event) => handler(event.payload));
}

// Browser-only fallback fixtures when previewing UI outside Tauri
const now = Date.now();
const minsAgo = (m: number) => new Date(now - m * 60_000).toISOString();

const MOCK_GROUPS: RepoGroup[] = [
  { id: "grp-work", name: "公司项目", color: "cobalt", icon: "briefcase", sortOrder: 1, createdAt: minsAgo(10000), repoCount: 2 },
  { id: "grp-personal", name: "个人项目", color: "teal", icon: "folder", sortOrder: 2, createdAt: minsAgo(10000), repoCount: 2 },
  { id: "grp-ai", name: "AI 实验项目", color: "amber", icon: "sparkles", sortOrder: 3, createdAt: minsAgo(10000), repoCount: 1 },
];

const MOCK_REPOS: RepoSummary[] = [
  {
    id: "repo-ivory",
    name: "ivory-central",
    customName: null,
    rootPath: "~/Projects/ivory-central",
    gitDir: "~/Projects/ivory-central/.git",
    commonGitDir: "~/Projects/ivory-central/.git",
    repoType: "normal",
    remoteUrlSanitized: "https://github.com/team/ivory-central.git",
    remotePlatform: "github",
    groupId: "grp-work",
    groupName: "公司项目",
    groupLocked: true,
    isFavorite: true,
    isPinned: true,
    isMissing: false,
    isAccessible: true,
    accessError: null,
    lastCommitAt: minsAgo(2),
    lastActivityAt: minsAgo(2),
    lastModifiedAt: minsAgo(2),
    lastScannedAt: minsAgo(1),
    watchTier: "full_workspace",
    worktreeCount: 2,
    branchCount: 5,
    tags: [{ id: "tag-1", name: "TypeScript", color: "cobalt", source: "auto" }],
    branchBadges: [
      { name: "main", shortName: "main", kind: "head", isCurrent: true },
      { name: "develop", shortName: "develop", kind: "local", isCurrent: false },
      { name: "origin/develop", shortName: "develop", kind: "remote", isCurrent: false },
    ],
    status: {
      repositoryId: "repo-ivory",
      currentBranch: "main",
      headOid: "8a92c1f",
      isDetached: false,
      upstreamBranch: "origin/main",
      aheadCount: 2,
      behindCount: 0,
      stagedCount: 0,
      unstagedCount: 0,
      untrackedCount: 0,
      conflictedCount: 0,
      isMerging: false,
      isRebasing: false,
      isCherryPicking: false,
      lastFetchAt: minsAgo(25),
      latestCommitHash: "8a92c1f",
      latestCommitMessage: "feat: 新增智能体任务调度",
      latestCommitAuthor: "songh",
      workspaceItems: [],
      updatedAt: minsAgo(2),
    },
  },
  {
    id: "repo-homemeal",
    name: "homemeal",
    customName: null,
    rootPath: "~/Projects/homemeal",
    gitDir: "~/Projects/homemeal/.git",
    commonGitDir: "~/Projects/homemeal/.git",
    repoType: "normal",
    remoteUrlSanitized: "https://github.com/songh/homemeal.git",
    remotePlatform: "github",
    groupId: "grp-personal",
    groupName: "个人项目",
    groupLocked: true,
    isFavorite: false,
    isPinned: false,
    isMissing: false,
    isAccessible: true,
    accessError: null,
    lastCommitAt: minsAgo(18),
    lastActivityAt: minsAgo(4),
    lastModifiedAt: minsAgo(3),
    lastScannedAt: minsAgo(1),
    watchTier: "full_workspace",
    worktreeCount: 1,
    branchCount: 3,
    tags: [{ id: "tag-2", name: "Node.js", color: "cobalt", source: "auto" }],
    branchBadges: [
      { name: "develop", shortName: "develop", kind: "head", isCurrent: true },
      { name: "origin/develop", shortName: "develop", kind: "remote", isCurrent: false },
      { name: "main", shortName: "main", kind: "local", isCurrent: false },
      { name: "origin/main", shortName: "main", kind: "remote", isCurrent: false },
    ],
    status: {
      repositoryId: "repo-homemeal",
      currentBranch: "develop",
      headOid: "f73a62b",
      isDetached: false,
      upstreamBranch: "origin/develop",
      aheadCount: 0,
      behindCount: 0,
      stagedCount: 2,
      unstagedCount: 2,
      untrackedCount: 1,
      conflictedCount: 0,
      isMerging: false,
      isRebasing: false,
      isCherryPicking: false,
      lastFetchAt: minsAgo(40),
      latestCommitHash: "f73a62b",
      latestCommitMessage: "fix: 修复家庭切换异常",
      latestCommitAuthor: "songh",
      workspaceItems: [
        { path: "src/views/MenuView.vue", state: "staged", statusCode: "M." },
        { path: "src/stores/family.ts", state: "unstaged", statusCode: ".M" },
        { path: "src/components/DishTag.vue", state: "untracked", statusCode: "??" },
      ],
      updatedAt: minsAgo(3),
    },
  },
  {
    id: "repo-erp",
    name: "property-erp",
    customName: null,
    rootPath: "~/Projects/property-erp",
    gitDir: "~/Projects/property-erp/.git",
    commonGitDir: "~/Projects/property-erp/.git",
    repoType: "normal",
    remoteUrlSanitized: "https://git.corp.local/erp/property-erp.git",
    remotePlatform: "private",
    groupId: "grp-work",
    groupName: "公司项目",
    groupLocked: true,
    isFavorite: false,
    isPinned: false,
    isMissing: false,
    isAccessible: true,
    accessError: null,
    lastCommitAt: minsAgo(35),
    lastActivityAt: minsAgo(35),
    lastModifiedAt: minsAgo(35),
    lastScannedAt: minsAgo(1),
    watchTier: "full_workspace",
    worktreeCount: 1,
    branchCount: 4,
    tags: [{ id: "tag-3", name: "Java", color: "amber", source: "auto" }],
    branchBadges: [
      { name: "feature/report", shortName: "feature/report", kind: "head", isCurrent: true },
    ],
    status: {
      repositoryId: "repo-erp",
      currentBranch: "feature/report",
      headOid: "d21b8a3",
      isDetached: false,
      upstreamBranch: "origin/feature/report",
      aheadCount: 0,
      behindCount: 1,
      stagedCount: 0,
      unstagedCount: 0,
      untrackedCount: 0,
      conflictedCount: 0,
      isMerging: false,
      isRebasing: false,
      isCherryPicking: false,
      lastFetchAt: minsAgo(60),
      latestCommitHash: "d21b8a3",
      latestCommitMessage: "feat: 新增综合及时率",
      latestCommitAuthor: "songh",
      workspaceItems: [],
      updatedAt: minsAgo(35),
    },
  },
  {
    id: "repo-gitpulse-wt",
    name: "GitPulse-codex-wt",
    customName: null,
    rootPath: "~/.codex/worktrees/8a12/GitPulse",
    gitDir: "~/Projects/GitPulse/.git/worktrees/8a12",
    commonGitDir: "~/Projects/GitPulse/.git",
    repoType: "worktree",
    remoteUrlSanitized: "https://github.com/songh/GitPulse.git",
    remotePlatform: "github",
    groupId: "grp-ai",
    groupName: "AI 实验项目",
    groupLocked: true,
    isFavorite: true,
    isPinned: false,
    isMissing: false,
    isAccessible: true,
    accessError: null,
    lastCommitAt: minsAgo(55),
    lastActivityAt: minsAgo(12),
    lastModifiedAt: minsAgo(10),
    lastScannedAt: minsAgo(1),
    watchTier: "full_workspace",
    worktreeCount: 2,
    branchCount: 2,
    tags: [{ id: "tag-4", name: "Tauri", color: "pulse", source: "auto" }],
    branchBadges: [
      { name: "codex/watcher-tuning", shortName: "codex/watcher-tuning", kind: "head", isCurrent: true },
    ],
    status: {
      repositoryId: "repo-gitpulse-wt",
      currentBranch: "codex/watcher-tuning",
      headOid: "792c12d",
      isDetached: false,
      upstreamBranch: null,
      aheadCount: 1,
      behindCount: 0,
      stagedCount: 0,
      unstagedCount: 1,
      untrackedCount: 0,
      conflictedCount: 0,
      isMerging: false,
      isRebasing: false,
      isCherryPicking: false,
      lastFetchAt: null,
      latestCommitHash: "792c12d",
      latestCommitMessage: "refactor: 优化防抖事件队列",
      latestCommitAuthor: "songh",
      workspaceItems: [{ path: "src-tauri/src/services/watcher/mod.rs", state: "unstaged", statusCode: ".M" }],
      updatedAt: minsAgo(10),
    },
  },
];

let mockSettings: AppSettings = {
  theme: "dark",
  themePreset: "gitpulse-dark",
  layoutDensity: "normal",
  vibrancyMode: "auto",
  pollIntervalSecs: 60,
  debounceMs: 700,
  activeWorkspaceLimit: 30,
  closeToTray: true,
  launchAtLogin: false,
  notificationsEnabled: true,
  doNotDisturb: false,
  notifyOnCommit: true,
  notifyOnBranchChange: true,
  notifyOnAnomaly: true,
  preferredTerminal: "auto",
  preferredIde: "auto",
  customCliCommand: "codex",
  onboardingCompleted: true,
  allowForcePush: false,
  snapshotRetentionDays: 30,
  snapshotMaxMb: 500,
  protectedBranches: ["main", "master", "master_sq", "release/*"],
  colorScheme: { ...DEFAULT_COLOR_SCHEME },
  commitConventions: DEFAULT_COMMIT_CONVENTIONS,
  commitGuidelineNotes: DEFAULT_COMMIT_GUIDELINE_NOTES,
};

export const browserMock = {
  groups: () => [...MOCK_GROUPS],
  repos: () => [...MOCK_REPOS],
  dashboard: (): DashboardSummary => ({
    totalRepositories: MOCK_REPOS.length,
    todayCommits: 16,
    dirtyRepositories: MOCK_REPOS.filter(
      (r) =>
        r.status.stagedCount +
          r.status.unstagedCount +
          r.status.untrackedCount +
          r.status.conflictedCount >
        0
    ).length,
    unpushedRepositories: MOCK_REPOS.filter((r) => r.status.aheadCount > 0).length,
    anomalyRepositories: 0,
    activeWorktrees: 1,
    recentRepositories: MOCK_REPOS,
  }),
  repoDetail: (repoId: string): RepoDetail => {
    const summary = MOCK_REPOS.find((r) => r.id === repoId) ?? MOCK_REPOS[0];
    return {
      summary,
      branches: [
        {
          id: "b1",
          repositoryId: summary.id,
          repositoryName: summary.name,
          name: summary.status.currentBranch ?? "main",
          isRemote: false,
          isCurrent: true,
          upstream: summary.status.upstreamBranch,
          headOid: summary.status.headOid,
          ahead: summary.status.aheadCount,
          behind: summary.status.behindCount,
          lastCommitAt: summary.lastCommitAt,
          lastCommitSubject: summary.status.latestCommitMessage,
          agentHint: summary.status.currentBranch?.startsWith("codex/") ? "Codex" : null,
        },
      ],
      recentCommits: browserMock.timeline().items.filter((c) => c.repositoryId === summary.id),
      worktrees: browserMock.worktrees()[0].items,
      recentEvents: browserMock.events(summary.id),
    };
  },
  timeline: (): TimelinePage => ({
    total: 3,
    hasMore: false,
    items: [
      {
        id: "c1",
        repositoryId: "repo-ivory",
        repositoryName: "ivory-central",
        commonGitDir: "~/Projects/ivory-central/.git",
        commitHash: "8a92c1f49a01b2c3d4e5f60718293a4b5c6d7e8f",
        shortHash: "8a92c1f",
        authorName: "songh",
        authorEmail: "songh@example.com",
        authoredAt: minsAgo(2),
        committedAt: minsAgo(2),
        subject: "feat: 新增智能体任务调度",
        body: "",
        branchHint: "main",
        filesChanged: 12,
        insertions: 128,
        deletions: 35,
        sourceHint: null,
        parentHashes: "7777777",
        isMerge: false,
        originKind: "local_unpushed",
        effectiveFilesChanged: 12,
        effectiveInsertions: 128,
        effectiveDeletions: 35,
        isOutlier: false,
      },
      {
        id: "c2",
        repositoryId: "repo-homemeal",
        repositoryName: "homemeal",
        commonGitDir: "~/Projects/homemeal/.git",
        commitHash: "f73a62b49a01b2c3d4e5f60718293a4b5c6d7e8f",
        shortHash: "f73a62b",
        authorName: "songh",
        authorEmail: "songh@example.com",
        authoredAt: minsAgo(18),
        committedAt: minsAgo(18),
        subject: "fix: 修复家庭切换异常",
        body: "",
        branchHint: "develop",
        filesChanged: 3,
        insertions: 32,
        deletions: 8,
        sourceHint: null,
        parentHashes: "6666666",
        isMerge: false,
        originKind: "local_synced",
        effectiveFilesChanged: 3,
        effectiveInsertions: 32,
        effectiveDeletions: 8,
        isOutlier: false,
      },
      {
        id: "c3",
        repositoryId: "repo-erp",
        repositoryName: "property-erp",
        commonGitDir: "~/Projects/property-erp/.git",
        commitHash: "d21b8a349a01b2c3d4e5f60718293a4b5c6d7e8f",
        shortHash: "d21b8a3",
        authorName: "songh",
        authorEmail: "songh@example.com",
        authoredAt: minsAgo(35),
        committedAt: minsAgo(35),
        subject: "feat: 新增综合及时率",
        body: "",
        branchHint: "feature/report",
        filesChanged: 5,
        insertions: 86,
        deletions: 12,
        sourceHint: null,
        parentHashes: "5555555",
        isMerge: false,
        originKind: "remote_fetched",
        effectiveFilesChanged: 5,
        effectiveInsertions: 86,
        effectiveDeletions: 12,
        isOutlier: false,
      },
    ],
  }),
  commitDetail: (commitId: string): CommitDetail => {
    const commit =
      browserMock.timeline().items.find((c) => c.id === commitId) ??
      browserMock.timeline().items[0];
    return {
      commit,
      files: [
        { id: "cf1", commitId: commit.id, filePath: "src/scheduler/taskRunner.ts", status: "M", insertions: 74, deletions: 18, isGenerated: false },
        { id: "cf2", commitId: commit.id, filePath: "src/stores/queue.ts", status: "M", insertions: 54, deletions: 17, isGenerated: false },
      ],
    };
  },
  diff: (hash: string, filePath?: string | null): DiffPayload => ({
    commitHash: hash,
    filePath: filePath ?? null,
    truncated: false,
    diffText: `diff --git a/${filePath || "src/scheduler/taskRunner.ts"} b/${filePath || "src/scheduler/taskRunner.ts"}\nindex 32a1b4f..8a92c1f 100644\n--- a/${filePath || "src/scheduler/taskRunner.ts"}\n+++ b/${filePath || "src/scheduler/taskRunner.ts"}\n@@ -12,6 +12,9 @@ export function scheduleNext(queue: Task[]) {\n-  return queue.shift();\n+  const prioritized = queue.filter((t) => t.priority > 0);\n+  return prioritized[0] ?? queue.shift();\n }`,
  }),
  events: (repoId?: string | null): GitEventItem[] => [
    {
      id: "ev1",
      repositoryId: repoId || "repo-ivory",
      repositoryName: "ivory-central",
      eventType: "commit",
      refName: "HEAD",
      commitHash: "8a92c1f",
      summary: "commit: feat: 新增智能体任务调度",
      occurredAt: minsAgo(2),
    },
  ],
  branches: (): BranchItem[] => [
    {
      id: "br1",
      repositoryId: "repo-ivory",
      repositoryName: "ivory-central",
      name: "main",
      isRemote: false,
      isCurrent: true,
      upstream: "origin/main",
      headOid: "8a92c1f",
      ahead: 2,
      behind: 0,
      lastCommitAt: minsAgo(2),
      lastCommitSubject: "feat: 新增智能体任务调度",
      agentHint: null,
    },
    {
      id: "br2",
      repositoryId: "repo-gitpulse-wt",
      repositoryName: "GitPulse-codex-wt",
      name: "codex/watcher-tuning",
      isRemote: false,
      isCurrent: true,
      upstream: null,
      headOid: "792c12d",
      ahead: 1,
      behind: 0,
      lastCommitAt: minsAgo(55),
      lastCommitSubject: "refactor: 优化防抖事件队列",
      agentHint: "Codex",
    },
  ],
  worktrees: (): WorktreeGroup[] => [
    {
      commonGitDir: "~/Projects/GitPulse/.git",
      repositoryId: "repo-gitpulse-wt",
      repositoryName: "GitPulse",
      items: [
        {
          id: "wt1",
          repositoryId: "repo-gitpulse-wt",
          commonGitDir: "~/Projects/GitPulse/.git",
          worktreePath: "~/Projects/GitPulse",
          branch: "main",
          headOid: "54d01ab",
          isMain: true,
          isDetached: false,
          isBare: false,
          isLocked: false,
          isPrunable: false,
          dirtyCount: 0,
          agentHint: null,
          updatedAt: minsAgo(5),
        },
        {
          id: "wt2",
          repositoryId: "repo-gitpulse-wt",
          commonGitDir: "~/Projects/GitPulse/.git",
          worktreePath: "~/.codex/worktrees/8a12/GitPulse",
          branch: "codex/watcher-tuning",
          headOid: "792c12d",
          isMain: false,
          isDetached: false,
          isBare: false,
          isLocked: true,
          isPrunable: false,
          dirtyCount: 1,
          agentHint: "Codex",
          updatedAt: minsAgo(10),
        },
      ],
    },
  ],
  pending: (): PendingOverview => ({
    dirty: MOCK_REPOS.filter(
      (r) => r.status.stagedCount + r.status.unstagedCount + r.status.untrackedCount > 0
    ),
    unpushed: MOCK_REPOS.filter((r) => r.status.aheadCount > 0),
    anomalies: [],
  }),
  statistics: (days: number): StatisticsSummary => ({
    days,
    activeProjects: 4,
    totalCommits: 42,
    totalFilesChanged: 142,
    totalInsertions: 1840,
    totalDeletions: 412,
    effectiveFilesChanged: 118,
    effectiveInsertions: 1420,
    effectiveDeletions: 320,
    effectiveNetLines: 1100,
    rawInsertions: 1840,
    rawDeletions: 412,
    outlierCommitCount: 0,
    mergeCommitCount: 3,
    commitTypeBreakdown: [
      { name: "feat", count: 19 },
      { name: "fix", count: 11 },
      { name: "refactor", count: 6 },
      { name: "chore", count: 6 },
    ],
    originBreakdown: [
      { name: "local_unpushed", count: 8 },
      { name: "local_synced", count: 22 },
      { name: "remote_fetched", count: 12 },
    ],
    heatmapSeries: Array.from({ length: 365 }).map((_, i) => {
      const d = new Date(now - (364 - i) * 86_400_000);
      const commits = (i * 5 + 1) % 7 === 0 ? ((i % 4) + 1) : 0;
      const effectiveInsertions = commits > 0 ? commits * 48 + ((i * 13) % 70) : 0;
      const effectiveDeletions = commits > 0 ? commits * 14 + ((i * 7) % 25) : 0;
      return {
        date: d.toISOString().slice(0, 10),
        commits,
        insertions: commits > 0 ? Math.round(effectiveInsertions * 1.25) : 0,
        deletions: commits > 0 ? Math.round(effectiveDeletions * 1.2) : 0,
        effectiveInsertions,
        effectiveDeletions,
      };
    }),
    dailySeries: Array.from({ length: Math.min(days, 30) }).map((_, i) => {
      const d = new Date(now - (Math.min(days, 30) - 1 - i) * 86_400_000);
      return {
        date: d.toISOString().slice(0, 10),
        commits: ((i * 7 + 3) % 11) + 2,
        filesChanged: ((i * 5 + 8) % 24) + 4,
        insertions: 120 + i * 18,
        deletions: 30 + i * 4,
        effectiveInsertions: 96 + i * 14,
        effectiveDeletions: 24 + i * 3,
      };
    }),
    topRepositories: [
      { repositoryId: "repo-ivory", repositoryName: "ivory-central", commits: 16, filesChanged: 54, insertions: 720, deletions: 180, effectiveInsertions: 580, effectiveDeletions: 140 },
      { repositoryId: "repo-homemeal", repositoryName: "homemeal", commits: 11, filesChanged: 38, insertions: 490, deletions: 110, effectiveInsertions: 410, effectiveDeletions: 90 },
      { repositoryId: "repo-erp", repositoryName: "property-erp", commits: 9, filesChanged: 28, insertions: 360, deletions: 72, effectiveInsertions: 290, effectiveDeletions: 56 },
      { repositoryId: "repo-gitpulse-wt", repositoryName: "GitPulse", commits: 6, filesChanged: 22, insertions: 270, deletions: 50, effectiveInsertions: 140, effectiveDeletions: 34 },
    ],
  }),
  watcher: (): WatcherStatus => ({
    paused: false,
    totalWatchedGit: MOCK_REPOS.length,
    activeWorkspaceWatches: MOCK_REPOS.length,
    lastSyncAt: minsAgo(1),
    pollIntervalSecs: 60,
  }),
  platform: (): PlatformCapabilities => ({
    os: "macos",
    supportsVibrancy: true,
    reduceTransparency: false,
    vibrancyActive: true,
    gitAvailable: true,
    gitVersion: "2.54.0",
  }),
  tools: (): ExternalTool[] => [
    { id: "finder", name: "访达 (Finder)", kind: "file_manager", available: true, executable: "open" },
    { id: "terminal", name: "终端 (Terminal)", kind: "terminal", available: true, executable: "Terminal.app" },
    { id: "antigravity", name: "Antigravity", kind: "ide", available: true, executable: "Antigravity.app" },
    { id: "vscode", name: "Visual Studio Code", kind: "ide", available: true, executable: "Visual Studio Code.app" },
    { id: "codex_cli", name: "Codex CLI", kind: "ai_cli", available: true, executable: "codex" },
  ],
  settings: (): AppSettings => ({ ...mockSettings }),
  updateSettings: (patch: Partial<AppSettings>): AppSettings => {
    mockSettings = { ...mockSettings, ...patch };
    return { ...mockSettings };
  },
  suggestedPaths: (): SuggestedScanPath[] => [
    { path: "~/Projects", label: "常用项目目录 ~/Projects", exists: true, recommended: true },
    { path: "~/Developer", label: "Xcode/开发目录 ~/Developer", exists: true, recommended: true },
  ],
  scanPaths: (): ScanPath[] => [
    { id: "sp-1", path: "~/Projects", enabled: true, maxDepth: 6, createdAt: minsAgo(1000) },
  ],
  exclusions: (): ScanExclusion[] => [
    { id: "e1", pattern: "node_modules", isDefault: true, enabled: true },
    { id: "e2", pattern: "target", isDefault: true, enabled: true },
    { id: "e3", pattern: "dist", isDefault: true, enabled: true },
  ],
};
