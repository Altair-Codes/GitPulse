-- GitPulse (仓脉) Initial SQLite Schema (13 Core Tables)

CREATE TABLE IF NOT EXISTS schema_migrations (
  version INTEGER PRIMARY KEY,
  applied_at TEXT NOT NULL
);

-- 1. 仓库分类分组
CREATE TABLE IF NOT EXISTS repository_groups (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  color TEXT NOT NULL DEFAULT 'teal',
  icon TEXT NOT NULL DEFAULT 'folder',
  sort_order INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

INSERT OR IGNORE INTO repository_groups (id, name, color, icon, sort_order, created_at) VALUES
  ('grp-work', '公司项目', 'cobalt', 'briefcase', 1, '2026-01-01T00:00:00Z'),
  ('grp-personal', '个人项目', 'teal', 'folder', 2, '2026-01-01T00:00:00Z'),
  ('grp-ai', 'AI 实验项目', 'amber', 'sparkles', 3, '2026-01-01T00:00:00Z');

-- 2. 本地仓库基本信息
CREATE TABLE IF NOT EXISTS repositories (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  root_path TEXT NOT NULL UNIQUE,
  git_dir TEXT NOT NULL,
  common_git_dir TEXT NOT NULL,
  repo_type TEXT NOT NULL DEFAULT 'normal', -- normal | worktree | submodule | nested | bare | unborn
  remote_url_sanitized TEXT,
  group_id TEXT REFERENCES repository_groups(id) ON DELETE SET NULL,
  is_favorite INTEGER NOT NULL DEFAULT 0,
  is_pinned INTEGER NOT NULL DEFAULT 0,
  is_missing INTEGER NOT NULL DEFAULT 0,
  is_accessible INTEGER NOT NULL DEFAULT 1,
  access_error TEXT,
  last_commit_at TEXT,
  last_activity_at TEXT,
  last_modified_at TEXT,
  last_scanned_at TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_repositories_group ON repositories(group_id);
CREATE INDEX IF NOT EXISTS idx_repositories_pinned_commit ON repositories(is_pinned DESC, last_commit_at DESC);
CREATE INDEX IF NOT EXISTS idx_repositories_activity ON repositories(last_activity_at DESC);
CREATE INDEX IF NOT EXISTS idx_repositories_modified ON repositories(last_modified_at DESC);

-- 3. 仓库最新状态
CREATE TABLE IF NOT EXISTS repository_status (
  repository_id TEXT PRIMARY KEY REFERENCES repositories(id) ON DELETE CASCADE,
  current_branch TEXT,
  head_oid TEXT,
  is_detached INTEGER NOT NULL DEFAULT 0,
  upstream_branch TEXT,
  ahead_count INTEGER NOT NULL DEFAULT 0,
  behind_count INTEGER NOT NULL DEFAULT 0,
  staged_count INTEGER NOT NULL DEFAULT 0,
  unstaged_count INTEGER NOT NULL DEFAULT 0,
  untracked_count INTEGER NOT NULL DEFAULT 0,
  conflicted_count INTEGER NOT NULL DEFAULT 0,
  is_merging INTEGER NOT NULL DEFAULT 0,
  is_rebasing INTEGER NOT NULL DEFAULT 0,
  is_cherry_picking INTEGER NOT NULL DEFAULT 0,
  last_fetch_at TEXT,
  latest_commit_hash TEXT,
  latest_commit_message TEXT,
  latest_commit_author TEXT,
  workspace_items_json TEXT NOT NULL DEFAULT '[]',
  updated_at TEXT NOT NULL
);

-- 4. 分支及上游信息
CREATE TABLE IF NOT EXISTS branches (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  is_remote INTEGER NOT NULL DEFAULT 0,
  is_current INTEGER NOT NULL DEFAULT 0,
  upstream TEXT,
  head_oid TEXT,
  ahead INTEGER NOT NULL DEFAULT 0,
  behind INTEGER NOT NULL DEFAULT 0,
  last_commit_at TEXT,
  last_commit_subject TEXT,
  agent_hint TEXT,
  UNIQUE(repository_id, name, is_remote)
);

CREATE INDEX IF NOT EXISTS idx_branches_repo ON branches(repository_id, is_remote, is_current DESC);

-- 5. 提交记录缓存 (repository_id + commit_hash 去重)
CREATE TABLE IF NOT EXISTS commits (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  common_git_dir TEXT NOT NULL,
  commit_hash TEXT NOT NULL,
  short_hash TEXT NOT NULL,
  author_name TEXT NOT NULL,
  author_email TEXT NOT NULL,
  authored_at TEXT NOT NULL,
  committed_at TEXT NOT NULL,
  subject TEXT NOT NULL,
  body TEXT NOT NULL DEFAULT '',
  branch_hint TEXT,
  files_changed INTEGER NOT NULL DEFAULT 0,
  insertions INTEGER NOT NULL DEFAULT 0,
  deletions INTEGER NOT NULL DEFAULT 0,
  source_hint TEXT,
  UNIQUE(repository_id, commit_hash)
);

CREATE INDEX IF NOT EXISTS idx_commits_committed_at ON commits(committed_at DESC);
CREATE INDEX IF NOT EXISTS idx_commits_repo_committed ON commits(repository_id, committed_at DESC);

-- 6. 提交涉及的文件
CREATE TABLE IF NOT EXISTS commit_files (
  id TEXT PRIMARY KEY,
  commit_id TEXT NOT NULL REFERENCES commits(id) ON DELETE CASCADE,
  file_path TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'M',
  insertions INTEGER NOT NULL DEFAULT 0,
  deletions INTEGER NOT NULL DEFAULT 0,
  UNIQUE(commit_id, file_path)
);

CREATE INDEX IF NOT EXISTS idx_commit_files_commit ON commit_files(commit_id);

-- 7. Git 活动事件
CREATE TABLE IF NOT EXISTS git_events (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  event_type TEXT NOT NULL,
  ref_name TEXT,
  commit_hash TEXT,
  summary TEXT NOT NULL,
  occurred_at TEXT NOT NULL,
  dedupe_key TEXT NOT NULL UNIQUE
);

CREATE INDEX IF NOT EXISTS idx_git_events_occurred ON git_events(occurred_at DESC);
CREATE INDEX IF NOT EXISTS idx_git_events_repo ON git_events(repository_id, occurred_at DESC);

-- 8. Git 工作树信息
CREATE TABLE IF NOT EXISTS worktrees (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  common_git_dir TEXT NOT NULL,
  worktree_path TEXT NOT NULL UNIQUE,
  branch TEXT,
  head_oid TEXT,
  is_main INTEGER NOT NULL DEFAULT 0,
  is_detached INTEGER NOT NULL DEFAULT 0,
  is_bare INTEGER NOT NULL DEFAULT 0,
  is_locked INTEGER NOT NULL DEFAULT 0,
  is_prunable INTEGER NOT NULL DEFAULT 0,
  dirty_count INTEGER NOT NULL DEFAULT 0,
  agent_hint TEXT,
  updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_worktrees_common ON worktrees(common_git_dir);

-- 9. 自动扫描目录配置
CREATE TABLE IF NOT EXISTS scan_paths (
  id TEXT PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  enabled INTEGER NOT NULL DEFAULT 1,
  max_depth INTEGER NOT NULL DEFAULT 6,
  created_at TEXT NOT NULL
);

-- 10. 扫描排除目录
CREATE TABLE IF NOT EXISTS scan_exclusions (
  id TEXT PRIMARY KEY,
  pattern TEXT NOT NULL UNIQUE,
  is_default INTEGER NOT NULL DEFAULT 1,
  enabled INTEGER NOT NULL DEFAULT 1
);

INSERT OR IGNORE INTO scan_exclusions (id, pattern, is_default, enabled) VALUES
  ('exc-node-modules', 'node_modules', 1, 1),
  ('exc-target', 'target', 1, 1),
  ('exc-dist', 'dist', 1, 1),
  ('exc-build', 'build', 1, 1),
  ('exc-vendor', 'vendor', 1, 1),
  ('exc-next', '.next', 1, 1),
  ('exc-nuxt', '.nuxt', 1, 1),
  ('exc-venv-dot', '.venv', 1, 1),
  ('exc-venv', 'venv', 1, 1),
  ('exc-pycache', '__pycache__', 1, 1),
  ('exc-gradle', '.gradle', 1, 1),
  ('exc-library', 'Library', 1, 1),
  ('exc-applications', 'Applications', 1, 1),
  ('exc-trash', '.Trash', 1, 1),
  ('exc-appdata', 'AppData', 1, 1),
  ('exc-windows', 'Windows', 1, 1);

-- 11. 监听任务及运行状态
CREATE TABLE IF NOT EXISTS watch_tasks (
  repository_id TEXT PRIMARY KEY REFERENCES repositories(id) ON DELETE CASCADE,
  watch_tier TEXT NOT NULL DEFAULT 'git_only', -- git_only | full_workspace | paused
  is_active INTEGER NOT NULL DEFAULT 1,
  last_event_at TEXT,
  last_error TEXT,
  updated_at TEXT NOT NULL
);

-- 12. 软件个性化设置
CREATE TABLE IF NOT EXISTS app_settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

-- 13. 消息通知记录
CREATE TABLE IF NOT EXISTS notification_history (
  id TEXT PRIMARY KEY,
  repository_id TEXT REFERENCES repositories(id) ON DELETE SET NULL,
  event_type TEXT NOT NULL,
  title TEXT NOT NULL,
  body TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_notifications_created ON notification_history(created_at DESC);
