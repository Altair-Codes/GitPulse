-- GitPulse 2.0 (v0.2.0) Foundation Migration: Classification, Effective Stats & Diagnostics

-- 1. repositories: 手动分组锁定标记与远程平台识别
ALTER TABLE repositories ADD COLUMN group_locked INTEGER NOT NULL DEFAULT 0;
ALTER TABLE repositories ADD COLUMN remote_platform TEXT;

UPDATE repositories SET group_locked = 1 WHERE group_id IS NOT NULL;

-- 2. commits: 父提交、Merge 标记、提交来源、有效代码统计与异常大提交标记
ALTER TABLE commits ADD COLUMN parent_hashes TEXT NOT NULL DEFAULT '';
ALTER TABLE commits ADD COLUMN is_merge INTEGER NOT NULL DEFAULT 0;
ALTER TABLE commits ADD COLUMN origin_kind TEXT NOT NULL DEFAULT 'imported';
ALTER TABLE commits ADD COLUMN effective_files_changed INTEGER NOT NULL DEFAULT 0;
ALTER TABLE commits ADD COLUMN effective_insertions INTEGER NOT NULL DEFAULT 0;
ALTER TABLE commits ADD COLUMN effective_deletions INTEGER NOT NULL DEFAULT 0;
ALTER TABLE commits ADD COLUMN is_outlier INTEGER NOT NULL DEFAULT 0;

UPDATE commits
SET effective_files_changed = files_changed,
    effective_insertions = insertions,
    effective_deletions = deletions
WHERE effective_files_changed = 0 AND files_changed > 0;

-- 3. commit_files: 生成/依赖/锁文件过滤标记
ALTER TABLE commit_files ADD COLUMN is_generated INTEGER NOT NULL DEFAULT 0;

-- 4. 标签系统与自动分类规则引擎
CREATE TABLE IF NOT EXISTS tags (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  color TEXT NOT NULL DEFAULT 'cobalt',
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS repository_tags (
  repository_id TEXT NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
  tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  source TEXT NOT NULL DEFAULT 'auto',
  created_at TEXT NOT NULL,
  PRIMARY KEY (repository_id, tag_id)
);

CREATE TABLE IF NOT EXISTS classification_rules (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1,
  priority INTEGER NOT NULL DEFAULT 100,
  match_type TEXT NOT NULL,
  pattern TEXT NOT NULL,
  target_group_id TEXT REFERENCES repository_groups(id) ON DELETE SET NULL,
  target_tag_name TEXT,
  target_tag_color TEXT DEFAULT 'cobalt',
  is_builtin INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

-- 5. 监听与扫描诊断日志表
CREATE TABLE IF NOT EXISTS diagnostic_logs (
  id TEXT PRIMARY KEY,
  level TEXT NOT NULL,
  category TEXT NOT NULL,
  repository_id TEXT REFERENCES repositories(id) ON DELETE SET NULL,
  message TEXT NOT NULL,
  duration_ms INTEGER,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_commits_common_hash ON commits(common_git_dir, commit_hash);
CREATE INDEX IF NOT EXISTS idx_commits_origin ON commits(origin_kind, committed_at DESC);
CREATE INDEX IF NOT EXISTS idx_diag_created ON diagnostic_logs(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_repo_tags_tag ON repository_tags(tag_id);

-- 预置常用自动分类规则（仅在缺失时插入，不覆盖用户修改）
INSERT OR IGNORE INTO classification_rules (
  id, name, enabled, priority, match_type, pattern, target_group_id, target_tag_name, target_tag_color, is_builtin, created_at
) VALUES
  ('rule-path-company', '公司项目目录归类', 1, 10, 'path_contains', '/company-project-folder/', 'grp-work', NULL, 'cobalt', 1, '2026-01-01T00:00:00Z'),
  ('rule-path-personal', '个人项目目录归类', 1, 20, 'path_contains', '/personal-project-folder/', 'grp-personal', NULL, 'pulse', 1, '2026-01-01T00:00:00Z'),
  ('rule-stack-java', 'Java / Maven 项目标签', 1, 30, 'marker_file', 'pom.xml', NULL, 'Java', 'amber', 1, '2026-01-01T00:00:00Z'),
  ('rule-stack-tauri', 'Tauri 桌面应用标签', 1, 35, 'marker_file', 'src-tauri/Cargo.toml', NULL, 'Tauri', 'pulse', 1, '2026-01-01T00:00:00Z'),
  ('rule-stack-rust', 'Rust 项目标签', 1, 40, 'marker_file', 'Cargo.toml', NULL, 'Rust', 'amber', 1, '2026-01-01T00:00:00Z'),
  ('rule-stack-node', 'Node.js 生态标签', 1, 45, 'marker_file', 'package.json', NULL, 'Node.js', 'cobalt', 1, '2026-01-01T00:00:00Z'),
  ('rule-name-web', 'Web 前端项目后缀标签', 1, 50, 'name_regex', '-web$', NULL, 'Web 前端', 'cobalt', 1, '2026-01-01T00:00:00Z'),
  ('rule-name-h5', 'H5 移动端后缀标签', 1, 55, 'name_regex', '-h5$', NULL, 'H5 移动端', 'pulse', 1, '2026-01-01T00:00:00Z');
