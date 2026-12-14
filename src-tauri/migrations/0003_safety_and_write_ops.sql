-- GitPulse 2.0 Phase 2 (v0.3.0): Safety Snapshots & Git Write Operation History

CREATE TABLE IF NOT EXISTS safety_snapshots (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  common_git_dir TEXT NOT NULL,
  trigger_op TEXT NOT NULL,
  label TEXT NOT NULL,
  branch_name TEXT,
  head_oid TEXT,
  git_ref TEXT,
  tree_oid TEXT,
  untracked_backup_dir TEXT,
  untracked_file_count INTEGER NOT NULL DEFAULT 0,
  skipped_large_files_json TEXT NOT NULL DEFAULT '[]',
  staged_count INTEGER NOT NULL DEFAULT 0,
  unstaged_count INTEGER NOT NULL DEFAULT 0,
  size_bytes INTEGER NOT NULL DEFAULT 0,
  is_pinned INTEGER NOT NULL DEFAULT 0,
  expires_at TEXT,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_safety_snapshots_repo_time
  ON safety_snapshots(repository_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_safety_snapshots_cleanup
  ON safety_snapshots(is_pinned, expires_at);

CREATE TABLE IF NOT EXISTS operation_history (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  operation_type TEXT NOT NULL,
  args_summary TEXT NOT NULL,
  before_branch TEXT,
  before_head TEXT,
  after_branch TEXT,
  after_head TEXT,
  snapshot_id TEXT REFERENCES safety_snapshots(id) ON DELETE SET NULL,
  status TEXT NOT NULL,
  error_message TEXT,
  duration_ms INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_operation_history_repo_time
  ON operation_history(repository_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_operation_history_time
  ON operation_history(created_at DESC);
