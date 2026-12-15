use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{
    CommitRefBadge, DashboardSummary, PendingOverview, RepoGroup, RepoListQuery, RepoStatus,
    RepoSummary, RepoTag, RepoType, WorkspaceFileItem,
};
use chrono::Utc;
use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

pub struct UpsertRepoInput {
    pub id: String,
    pub name: String,
    pub root_path: String,
    pub git_dir: String,
    pub common_git_dir: String,
    pub repo_type: RepoType,
    pub remote_url_sanitized: Option<String>,
    pub remote_platform: Option<String>,
    pub is_accessible: bool,
    pub access_error: Option<String>,
    pub last_commit_at: Option<String>,
    pub last_activity_at: Option<String>,
    pub last_modified_at: Option<String>,
}

pub struct UpsertStatusInput {
    pub repository_id: String,
    pub current_branch: Option<String>,
    pub head_oid: Option<String>,
    pub is_detached: bool,
    pub upstream_branch: Option<String>,
    pub ahead_count: i64,
    pub behind_count: i64,
    pub staged_count: i64,
    pub unstaged_count: i64,
    pub untracked_count: i64,
    pub conflicted_count: i64,
    pub is_merging: bool,
    pub is_rebasing: bool,
    pub is_cherry_picking: bool,
    pub last_fetch_at: Option<String>,
    pub latest_commit_hash: Option<String>,
    pub latest_commit_message: Option<String>,
    pub latest_commit_author: Option<String>,
    pub workspace_items: Vec<WorkspaceFileItem>,
}

fn parse_tags_concat(raw: &str) -> Vec<RepoTag> {
    if raw.is_empty() {
        return Vec::new();
    }
    raw.split('\x1e')
        .filter_map(|entry| {
            let parts: Vec<&str> = entry.split('\x1f').collect();
            if parts.len() >= 4 {
                Some(RepoTag {
                    id: parts[0].to_string(),
                    name: parts[1].to_string(),
                    color: parts[2].to_string(),
                    source: parts[3].to_string(),
                })
            } else {
                None
            }
        })
        .collect()
}

fn parse_branch_badges_concat(raw: &str, status: &RepoStatus) -> Vec<CommitRefBadge> {
    let mut rows: Vec<(bool, String, String, String, i64, i64)> = raw
        .split('\x1e')
        .filter(|entry| !entry.is_empty())
        .filter_map(|entry| {
            let parts: Vec<&str> = entry.split('\x1f').collect();
            if parts.len() >= 6 {
                let name = parts[0].to_string();
                if name.is_empty() {
                    return None;
                }
                let is_current = parts[1] == "1";
                let upstream = parts[2].to_string();
                let ahead = parts[3].parse::<i64>().unwrap_or(0);
                let behind = parts[4].parse::<i64>().unwrap_or(0);
                let last_commit_at = parts[5].to_string();
                Some((is_current, last_commit_at, name, upstream, ahead, behind))
            } else {
                None
            }
        })
        .collect();

    // Sort: current branch first, then most recently committed branch, then name ascending
    rows.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    let mut out = Vec::new();
    for (is_current, _ts, name, upstream, ahead, behind) in rows.into_iter().take(4) {
        out.push(CommitRefBadge {
            name: name.clone(),
            short_name: name.clone(),
            kind: if is_current { "head" } else { "local" }.to_string(),
            is_current,
        });
        if !upstream.is_empty() && ahead == 0 && behind == 0 {
            let short = upstream
                .split_once('/')
                .map(|(_, rest)| rest.to_string())
                .unwrap_or_else(|| upstream.clone());
            out.push(CommitRefBadge {
                name: upstream,
                short_name: short,
                kind: "remote".to_string(),
                is_current: false,
            });
        }
    }

    // Fallback when branches table has not yet been populated for a repo
    if out.is_empty() {
        if let Some(cur) = status.current_branch.as_deref().filter(|s| !s.is_empty()) {
            out.push(CommitRefBadge {
                name: cur.to_string(),
                short_name: cur.to_string(),
                kind: "head".to_string(),
                is_current: true,
            });
            if let Some(up) = status.upstream_branch.as_deref().filter(|s| !s.is_empty()) {
                if status.ahead_count == 0 && status.behind_count == 0 {
                    let short = up
                        .split_once('/')
                        .map(|(_, rest)| rest.to_string())
                        .unwrap_or_else(|| up.to_string());
                    out.push(CommitRefBadge {
                        name: up.to_string(),
                        short_name: short,
                        kind: "remote".to_string(),
                        is_current: false,
                    });
                }
            }
        }
    }

    out
}

fn map_repo_summary(row: &Row<'_>) -> rusqlite::Result<RepoSummary> {
    let repo_id: String = row.get(0)?;
    let repo_type_str: String = row.get(5)?;
    let workspace_json: String = row.get(35)?;
    let workspace_items: Vec<WorkspaceFileItem> =
        serde_json::from_str(&workspace_json).unwrap_or_default();

    let status = RepoStatus {
        repository_id: repo_id.clone(),
        current_branch: row.get(18)?,
        head_oid: row.get(19)?,
        is_detached: row.get::<_, i64>(20)? != 0,
        upstream_branch: row.get(21)?,
        ahead_count: row.get(22)?,
        behind_count: row.get(23)?,
        staged_count: row.get(24)?,
        unstaged_count: row.get(25)?,
        untracked_count: row.get(26)?,
        conflicted_count: row.get(27)?,
        is_merging: row.get::<_, i64>(28)? != 0,
        is_rebasing: row.get::<_, i64>(29)? != 0,
        is_cherry_picking: row.get::<_, i64>(30)? != 0,
        last_fetch_at: row.get(31)?,
        latest_commit_hash: row.get(32)?,
        latest_commit_message: row.get(33)?,
        latest_commit_author: row.get(34)?,
        workspace_items,
        updated_at: row.get(36)?,
    };

    let tags_raw: String = row.get(42)?;
    let custom_name: Option<String> = row.get(43)?;
    let branches_raw: String = row.get(44)?;
    let branch_badges = parse_branch_badges_concat(&branches_raw, &status);

    Ok(RepoSummary {
        id: repo_id,
        name: row.get(1)?,
        custom_name,
        root_path: row.get(2)?,
        git_dir: row.get(3)?,
        common_git_dir: row.get(4)?,
        repo_type: RepoType::from_str(&repo_type_str),
        remote_url_sanitized: row.get(6)?,
        remote_platform: row.get(41)?,
        group_id: row.get(7)?,
        group_name: row.get(8)?,
        group_locked: row.get::<_, i64>(40)? != 0,
        is_favorite: row.get::<_, i64>(9)? != 0,
        is_pinned: row.get::<_, i64>(10)? != 0,
        is_missing: row.get::<_, i64>(11)? != 0,
        is_accessible: row.get::<_, i64>(12)? != 0,
        access_error: row.get(13)?,
        last_commit_at: row.get(14)?,
        last_activity_at: row.get(15)?,
        last_modified_at: row.get(16)?,
        last_scanned_at: row.get(17)?,
        watch_tier: row.get(37)?,
        worktree_count: row.get(38)?,
        branch_count: row.get(39)?,
        tags: parse_tags_concat(&tags_raw),
        branch_badges,
        status,
    })
}

const REPO_SELECT_BASE: &str = "
SELECT
  r.id, r.name, r.root_path, r.git_dir, r.common_git_dir, r.repo_type,
  r.remote_url_sanitized, r.group_id, g.name AS group_name,
  r.is_favorite, r.is_pinned, r.is_missing, r.is_accessible, r.access_error,
  r.last_commit_at, r.last_activity_at, r.last_modified_at, r.last_scanned_at,
  COALESCE(s.current_branch, ''), s.head_oid, COALESCE(s.is_detached, 0),
  s.upstream_branch, COALESCE(s.ahead_count, 0), COALESCE(s.behind_count, 0),
  COALESCE(s.staged_count, 0), COALESCE(s.unstaged_count, 0),
  COALESCE(s.untracked_count, 0), COALESCE(s.conflicted_count, 0),
  COALESCE(s.is_merging, 0), COALESCE(s.is_rebasing, 0), COALESCE(s.is_cherry_picking, 0),
  s.last_fetch_at, s.latest_commit_hash, s.latest_commit_message, s.latest_commit_author,
  COALESCE(s.workspace_items_json, '[]'), COALESCE(s.updated_at, r.updated_at),
  COALESCE(w.watch_tier, 'git_only'),
  (SELECT COUNT(*) FROM worktrees wt WHERE wt.common_git_dir = r.common_git_dir),
  (SELECT COUNT(*) FROM branches b WHERE b.repository_id = r.id AND b.is_remote = 0),
  COALESCE(r.group_locked, 0),
  r.remote_platform,
  COALESCE((
    SELECT GROUP_CONCAT(t.id || char(31) || t.name || char(31) || t.color || char(31) || rt.source, char(30))
    FROM repository_tags rt
    JOIN tags t ON t.id = rt.tag_id
    WHERE rt.repository_id = r.id
  ), ''),
  r.custom_name,
  COALESCE((
    SELECT GROUP_CONCAT(
      b.name || char(31) || b.is_current || char(31) || COALESCE(b.upstream, '') || char(31) || b.ahead || char(31) || b.behind || char(31) || COALESCE(b.last_commit_at, ''),
      char(30)
    )
    FROM branches b
    WHERE b.repository_id = r.id AND b.is_remote = 0
  ), '')
FROM repositories r
LEFT JOIN repository_groups g ON r.group_id = g.id
LEFT JOIN repository_status s ON r.id = s.repository_id
LEFT JOIN watch_tasks w ON r.id = w.repository_id
";

pub fn is_repo_present_on_disk(root_path: &str, git_dir: &str, repo_type: &str) -> bool {
    let root = std::path::Path::new(root_path);
    if !root.exists() {
        return false;
    }
    if repo_type == "bare" {
        let git = std::path::Path::new(git_dir);
        return git.exists() && git.join("HEAD").exists();
    }
    let dot_git = root.join(".git");
    let git = std::path::Path::new(git_dir);
    dot_git.exists() && git.exists()
}

impl Database {
    pub fn upsert_repository_and_status(
        &self,
        repo: &UpsertRepoInput,
        status: &UpsertStatusInput,
    ) -> AppResult<String> {
        let now = Utc::now().to_rfc3339();
        let workspace_json = serde_json::to_string(&status.workspace_items)?;
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            let existing_id: Option<String> = tx
                .query_row(
                    "SELECT id FROM repositories WHERE root_path = ?1",
                    [&repo.root_path],
                    |row| row.get(0),
                )
                .optional()?;

            let repo_id = existing_id.unwrap_or_else(|| repo.id.clone());

            tx.execute(
                "
                INSERT INTO repositories (
                  id, name, root_path, git_dir, common_git_dir, repo_type,
                  remote_url_sanitized, remote_platform, is_missing, is_accessible, access_error,
                  last_commit_at, last_activity_at, last_modified_at,
                  last_scanned_at, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, ?11, ?12, ?13, ?14, ?14, ?14)
                ON CONFLICT(root_path) DO UPDATE SET
                  name = excluded.name,
                  git_dir = excluded.git_dir,
                  common_git_dir = excluded.common_git_dir,
                  repo_type = excluded.repo_type,
                  remote_url_sanitized = COALESCE(excluded.remote_url_sanitized, repositories.remote_url_sanitized),
                  remote_platform = COALESCE(excluded.remote_platform, repositories.remote_platform),
                  is_missing = 0,
                  is_accessible = excluded.is_accessible,
                  access_error = excluded.access_error,
                  last_commit_at = COALESCE(excluded.last_commit_at, repositories.last_commit_at),
                  last_activity_at = CASE
                    WHEN excluded.last_activity_at IS NOT NULL AND (repositories.last_activity_at IS NULL OR excluded.last_activity_at > repositories.last_activity_at)
                      THEN excluded.last_activity_at
                    ELSE repositories.last_activity_at
                  END,
                  last_modified_at = CASE
                    WHEN excluded.last_modified_at IS NOT NULL AND (repositories.last_modified_at IS NULL OR excluded.last_modified_at > repositories.last_modified_at)
                      THEN excluded.last_modified_at
                    ELSE repositories.last_modified_at
                  END,
                  last_scanned_at = excluded.last_scanned_at,
                  updated_at = excluded.updated_at
                ",
                params![
                    repo_id,
                    repo.name,
                    repo.root_path,
                    repo.git_dir,
                    repo.common_git_dir,
                    repo.repo_type.as_str(),
                    repo.remote_url_sanitized,
                    repo.remote_platform,
                    if repo.is_accessible { 1 } else { 0 },
                    repo.access_error,
                    repo.last_commit_at,
                    repo.last_activity_at,
                    repo.last_modified_at,
                    now
                ],
            )?;

            tx.execute(
                "
                INSERT INTO repository_status (
                  repository_id, current_branch, head_oid, is_detached, upstream_branch,
                  ahead_count, behind_count, staged_count, unstaged_count, untracked_count,
                  conflicted_count, is_merging, is_rebasing, is_cherry_picking,
                  last_fetch_at, latest_commit_hash, latest_commit_message, latest_commit_author,
                  workspace_items_json, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
                ON CONFLICT(repository_id) DO UPDATE SET
                  current_branch = excluded.current_branch,
                  head_oid = excluded.head_oid,
                  is_detached = excluded.is_detached,
                  upstream_branch = excluded.upstream_branch,
                  ahead_count = excluded.ahead_count,
                  behind_count = excluded.behind_count,
                  staged_count = excluded.staged_count,
                  unstaged_count = excluded.unstaged_count,
                  untracked_count = excluded.untracked_count,
                  conflicted_count = excluded.conflicted_count,
                  is_merging = excluded.is_merging,
                  is_rebasing = excluded.is_rebasing,
                  is_cherry_picking = excluded.is_cherry_picking,
                  last_fetch_at = COALESCE(excluded.last_fetch_at, repository_status.last_fetch_at),
                  latest_commit_hash = excluded.latest_commit_hash,
                  latest_commit_message = excluded.latest_commit_message,
                  latest_commit_author = excluded.latest_commit_author,
                  workspace_items_json = excluded.workspace_items_json,
                  updated_at = excluded.updated_at
                ",
                params![
                    repo_id,
                    status.current_branch,
                    status.head_oid,
                    if status.is_detached { 1 } else { 0 },
                    status.upstream_branch,
                    status.ahead_count,
                    status.behind_count,
                    status.staged_count,
                    status.unstaged_count,
                    status.untracked_count,
                    status.conflicted_count,
                    if status.is_merging { 1 } else { 0 },
                    if status.is_rebasing { 1 } else { 0 },
                    if status.is_cherry_picking { 1 } else { 0 },
                    status.last_fetch_at,
                    status.latest_commit_hash,
                    status.latest_commit_message,
                    status.latest_commit_author,
                    workspace_json,
                    now
                ],
            )?;

            tx.execute(
                "
                INSERT INTO watch_tasks (repository_id, watch_tier, is_active, updated_at)
                VALUES (?1, 'git_only', 1, ?2)
                ON CONFLICT(repository_id) DO NOTHING
                ",
                params![repo_id, now],
            )?;

            tx.commit()?;
            Ok(repo_id)
        })
    }

    /// Remove all repository records whose directory or `.git` metadata no longer exists on disk.
    pub fn prune_missing_repositories(&self) -> AppResult<Vec<(String, String, String)>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, root_path, git_dir, repo_type FROM repositories",
            )?;
            let rows: Vec<(String, String, String, String, String)> = stmt
                .query_map([], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drop(stmt);

            let mut removed = Vec::new();
            let tx = conn.transaction()?;
            for (id, name, path, git_dir, repo_type) in rows {
                if !is_repo_present_on_disk(&path, &git_dir, &repo_type) {
                    tx.execute("DELETE FROM repositories WHERE id = ?1", [&id])?;
                    removed.push((id, name, path));
                }
            }
            tx.commit()?;
            Ok(removed)
        })
    }

    pub fn mark_missing_repositories(&self, active_root_paths: &[String]) -> AppResult<usize> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, root_path, git_dir, repo_type, is_missing FROM repositories",
            )?;
            let rows: Vec<(String, String, String, String, bool)> = stmt
                .query_map([], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get::<_, i64>(4)? != 0,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drop(stmt);

            let active_set: std::collections::HashSet<&str> =
                active_root_paths.iter().map(|s| s.as_str()).collect();
            let mut removed = 0usize;
            let tx = conn.transaction()?;
            for (id, path, git_dir, repo_type, already_missing) in rows {
                let present = is_repo_present_on_disk(&path, &git_dir, &repo_type);
                if (!active_set.contains(path.as_str()) || already_missing) && !present {
                    tx.execute("DELETE FROM repositories WHERE id = ?1", [&id])?;
                    removed += 1;
                }
            }
            tx.commit()?;
            Ok(removed)
        })
    }

    pub fn delete_repository_record(&self, repo_id: &str) -> AppResult<RepoSummary> {
        let summary = self.get_repository_summary(repo_id)?;
        self.with_conn(|conn| {
            conn.execute("DELETE FROM repositories WHERE id = ?1", [repo_id])?;
            Ok(())
        })?;
        Ok(summary)
    }

    pub fn list_repositories_sharing_common_dir(
        &self,
        common_git_dir: &str,
        exclude_repo_id: &str,
    ) -> AppResult<Vec<(String, String, String)>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, root_path FROM repositories
                 WHERE common_git_dir = ?1 AND id != ?2 AND is_missing = 0",
            )?;
            let rows = stmt
                .query_map(params![common_git_dir, exclude_repo_id], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn list_all_repo_root_paths(&self) -> AppResult<Vec<(String, String, String)>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT id, name, root_path FROM repositories")?;
            let rows = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn get_repository_summary(&self, repo_id: &str) -> AppResult<RepoSummary> {
        let sql = format!("{REPO_SELECT_BASE} WHERE r.id = ?1");
        self.with_conn(|conn| {
            conn.query_row(&sql, [repo_id], map_repo_summary)
                .optional()?
                .ok_or_else(|| AppError::NotFound(format!("仓库不存在: {repo_id}")))
        })
    }

    pub fn get_repository_summary_by_path(&self, root_path: &str) -> AppResult<Option<RepoSummary>> {
        let sql = format!("{REPO_SELECT_BASE} WHERE r.root_path = ?1");
        self.with_conn(|conn| Ok(conn.query_row(&sql, [root_path], map_repo_summary).optional()?))
    }

    pub fn get_all_repo_paths(&self) -> AppResult<Vec<(String, String, String, String, bool, bool)>> {
        // (id, root_path, git_dir, common_git_dir, is_pinned, is_favorite)
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, root_path, git_dir, common_git_dir, is_pinned, is_favorite
                 FROM repositories
                 WHERE is_missing = 0 AND is_accessible = 1
                 ORDER BY is_pinned DESC, is_favorite DESC, COALESCE(last_activity_at, last_commit_at, updated_at) DESC",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get::<_, i64>(4)? != 0,
                        row.get::<_, i64>(5)? != 0,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn get_poll_candidates(
        &self,
    ) -> AppResult<Vec<(String, String, String, String, String, String, bool)>> {
        // (id, root_path, git_dir, common_git_dir, repo_type, last_scanned_at, is_dirty_or_anomaly)
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT r.id, r.root_path, r.git_dir, r.common_git_dir, r.repo_type, r.last_scanned_at,
                        CASE
                          WHEN COALESCE(s.staged_count,0) + COALESCE(s.unstaged_count,0)
                               + COALESCE(s.untracked_count,0) + COALESCE(s.conflicted_count,0) > 0
                               OR COALESCE(s.is_detached,0) = 1
                               OR COALESCE(s.is_merging,0) = 1
                               OR COALESCE(s.is_rebasing,0) = 1
                               OR COALESCE(s.ahead_count,0) > 0
                          THEN 1 ELSE 0
                        END AS needs_poll
                 FROM repositories r
                 LEFT JOIN repository_status s ON s.repository_id = r.id
                 WHERE r.is_missing = 0 AND r.is_accessible = 1
                 ORDER BY r.is_pinned DESC, r.is_favorite DESC, COALESCE(r.last_activity_at, r.last_commit_at, r.updated_at) DESC",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get::<_, i64>(6)? != 0,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn update_watch_tiers(&self, full_workspace_ids: &[String]) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let full_set: std::collections::HashSet<&str> =
            full_workspace_ids.iter().map(|s| s.as_str()).collect();
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT repository_id, watch_tier FROM watch_tasks")?;
            let existing: Vec<(String, String)> = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drop(stmt);

            let tx = conn.transaction()?;
            for (id, current) in existing {
                if current == "paused" {
                    continue;
                }
                let target = if full_set.contains(id.as_str()) {
                    "full_workspace"
                } else {
                    "git_only"
                };
                if current != target {
                    tx.execute(
                        "UPDATE watch_tasks SET watch_tier = ?1, updated_at = ?2 WHERE repository_id = ?3",
                        params![target, now, id],
                    )?;
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn list_repositories(&self, query: &RepoListQuery) -> AppResult<Vec<RepoSummary>> {
        let mut conditions = Vec::new();
        let mut args: Vec<rusqlite::types::Value> = Vec::new();

        if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let pattern = format!("%{}%", search.to_lowercase());
            let idx = args.len() + 1;
            conditions.push(format!(
                "(LOWER(r.name) LIKE ?{idx} OR LOWER(COALESCE(r.custom_name, '')) LIKE ?{idx} OR LOWER(r.root_path) LIKE ?{idx} OR LOWER(COALESCE(s.current_branch, '')) LIKE ?{idx} OR LOWER(COALESCE(s.latest_commit_message, '')) LIKE ?{idx})"
            ));
            args.push(rusqlite::types::Value::Text(pattern));
        }

        if let Some(group_id) = query.group_id.as_deref().filter(|s| !s.is_empty()) {
            let idx = args.len() + 1;
            conditions.push(format!("r.group_id = ?{idx}"));
            args.push(rusqlite::types::Value::Text(group_id.to_string()));
        }

        if let Some(tag_id) = query.tag_id.as_deref().filter(|s| !s.is_empty()) {
            let idx = args.len() + 1;
            conditions.push(format!(
                "EXISTS (SELECT 1 FROM repository_tags rt WHERE rt.repository_id = r.id AND rt.tag_id = ?{idx})"
            ));
            args.push(rusqlite::types::Value::Text(tag_id.to_string()));
        }

        if let Some(repo_type) = query.repo_type.as_deref().filter(|s| !s.is_empty() && *s != "all") {
            let idx = args.len() + 1;
            conditions.push(format!("r.repo_type = ?{idx}"));
            args.push(rusqlite::types::Value::Text(repo_type.to_string()));
        }

        match query.status_filter.as_deref() {
            Some("dirty") => {
                conditions.push("r.is_missing = 0".to_string());
                conditions.push(
                    "(COALESCE(s.staged_count,0) + COALESCE(s.unstaged_count,0) + COALESCE(s.untracked_count,0) + COALESCE(s.conflicted_count,0)) > 0".to_string(),
                );
            }
            Some("unpushed") => {
                conditions.push("r.is_missing = 0".to_string());
                conditions.push("COALESCE(s.ahead_count, 0) > 0".to_string());
            }
            Some("anomaly") => {
                conditions.push("r.is_missing = 0".to_string());
                conditions.push(
                    "(COALESCE(s.conflicted_count,0) > 0 OR COALESCE(s.is_detached,0) = 1 OR COALESCE(s.is_merging,0) = 1 OR COALESCE(s.is_rebasing,0) = 1 OR COALESCE(s.is_cherry_picking,0) = 1 OR r.is_accessible = 0)".to_string(),
                );
            }
            Some("favorite") => {
                conditions.push("r.is_missing = 0".to_string());
                conditions.push("r.is_favorite = 1".to_string());
            }
            Some("missing") => conditions.push("r.is_missing = 1".to_string()),
            _ => conditions.push("r.is_missing = 0".to_string()),
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };

        let order_clause = match query.sort_by.as_deref() {
            Some("last_activity_at") => {
                " ORDER BY r.is_pinned DESC, COALESCE(r.last_activity_at, r.last_commit_at, r.updated_at) DESC"
            }
            Some("last_modified_at") => {
                " ORDER BY r.is_pinned DESC, COALESCE(r.last_modified_at, r.last_activity_at, r.updated_at) DESC"
            }
            Some("name") => " ORDER BY r.is_pinned DESC, LOWER(COALESCE(r.custom_name, r.name)) ASC",
            _ => {
                " ORDER BY r.is_pinned DESC, COALESCE(r.last_commit_at, r.last_activity_at, r.updated_at) DESC"
            }
        };

        let limit_clause = query
            .limit
            .map(|l| format!(" LIMIT {}", l.clamp(1, 2000)))
            .unwrap_or_default();

        let sql = format!("{REPO_SELECT_BASE}{where_clause}{order_clause}{limit_clause}");

        self.with_conn(|conn| {
            let mut stmt = conn.prepare(&sql)?;
            let params_refs: Vec<&dyn rusqlite::ToSql> =
                args.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
            let rows = stmt
                .query_map(params_refs.as_slice(), map_repo_summary)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn get_dashboard_summary(&self) -> AppResult<DashboardSummary> {
        let today_prefix = Utc::now().format("%Y-%m-%d").to_string();
        let today_like = format!("{today_prefix}%");

        self.with_conn(|conn| {
            let total_repositories: i64 = conn.query_row(
                "SELECT COUNT(*) FROM repositories WHERE is_missing = 0",
                [],
                |row| row.get(0),
            )?;
            let today_commits: i64 = conn.query_row(
                "SELECT COUNT(*) FROM commits WHERE DATE(committed_at, 'localtime') = DATE('now', 'localtime') OR committed_at LIKE ?1",
                [&today_like],
                |row| row.get(0),
            )?;
            let dirty_repositories: i64 = conn.query_row(
                "SELECT COUNT(*) FROM repository_status s JOIN repositories r ON r.id = s.repository_id
                 WHERE r.is_missing = 0 AND (s.staged_count + s.unstaged_count + s.untracked_count + s.conflicted_count) > 0",
                [],
                |row| row.get(0),
            )?;
            let unpushed_repositories: i64 = conn.query_row(
                "SELECT COUNT(*) FROM repository_status s JOIN repositories r ON r.id = s.repository_id
                 WHERE r.is_missing = 0 AND s.ahead_count > 0",
                [],
                |row| row.get(0),
            )?;
            let anomaly_repositories: i64 = conn.query_row(
                "SELECT COUNT(*) FROM repositories r LEFT JOIN repository_status s ON r.id = s.repository_id
                 WHERE r.is_missing = 0 AND (r.is_accessible = 0 OR COALESCE(s.conflicted_count,0) > 0 OR COALESCE(s.is_detached,0) = 1 OR COALESCE(s.is_merging,0) = 1 OR COALESCE(s.is_rebasing,0) = 1)",
                [],
                |row| row.get(0),
            )?;
            let active_worktrees: i64 = conn.query_row(
                "SELECT COUNT(*) FROM worktrees WHERE is_main = 0",
                [],
                |row| row.get(0),
            )?;

            Ok((
                total_repositories,
                today_commits,
                dirty_repositories,
                unpushed_repositories,
                anomaly_repositories,
                active_worktrees,
            ))
        })
        .and_then(
            |(
                total_repositories,
                today_commits,
                dirty_repositories,
                unpushed_repositories,
                anomaly_repositories,
                active_worktrees,
            )| {
                let recent_repositories = self.list_repositories(&RepoListQuery {
                    search: None,
                    group_id: None,
                    tag_id: None,
                    status_filter: None,
                    repo_type: None,
                    sort_by: Some("last_activity_at".to_string()),
                    limit: Some(15),
                })?;
                Ok(DashboardSummary {
                    total_repositories,
                    today_commits,
                    dirty_repositories,
                    unpushed_repositories,
                    anomaly_repositories,
                    active_worktrees,
                    recent_repositories,
                })
            },
        )
    }

    pub fn get_pending_overview(&self) -> AppResult<PendingOverview> {
        let dirty = self.list_repositories(&RepoListQuery {
            search: None,
            group_id: None,
            tag_id: None,
            status_filter: Some("dirty".to_string()),
            repo_type: None,
            sort_by: Some("last_modified_at".to_string()),
            limit: Some(200),
        })?;
        let unpushed = self.list_repositories(&RepoListQuery {
            search: None,
            group_id: None,
            tag_id: None,
            status_filter: Some("unpushed".to_string()),
            repo_type: None,
            sort_by: Some("last_commit_at".to_string()),
            limit: Some(200),
        })?;
        let anomalies = self.list_repositories(&RepoListQuery {
            search: None,
            group_id: None,
            tag_id: None,
            status_filter: Some("anomaly".to_string()),
            repo_type: None,
            sort_by: Some("last_activity_at".to_string()),
            limit: Some(200),
        })?;
        Ok(PendingOverview {
            dirty,
            unpushed,
            anomalies,
        })
    }

    pub fn set_repository_favorite(&self, repo_id: &str, is_favorite: bool) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE repositories SET is_favorite = ?1, updated_at = ?2 WHERE id = ?3",
                params![if is_favorite { 1 } else { 0 }, now, repo_id],
            )?;
            Ok(())
        })
    }

    pub fn set_repository_pinned(&self, repo_id: &str, is_pinned: bool) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE repositories SET is_pinned = ?1, updated_at = ?2 WHERE id = ?3",
                params![if is_pinned { 1 } else { 0 }, now, repo_id],
            )?;
            Ok(())
        })
    }

    pub fn set_repository_custom_name(
        &self,
        repo_id: &str,
        custom_name: Option<&str>,
    ) -> AppResult<()> {
        let cleaned = custom_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let updated = conn.execute(
                "UPDATE repositories SET custom_name = ?1, updated_at = ?2 WHERE id = ?3",
                params![cleaned, now, repo_id],
            )?;
            if updated == 0 {
                return Err(AppError::NotFound(format!("仓库不存在: {repo_id}")));
            }
            Ok(())
        })
    }

    pub fn set_repository_group(&self, repo_id: &str, group_id: Option<&str>) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let locked = if group_id.is_some() { 1 } else { 0 };
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE repositories SET group_id = ?1, group_locked = ?2, updated_at = ?3 WHERE id = ?4",
                params![group_id, locked, now, repo_id],
            )?;
            Ok(())
        })
    }

    pub fn list_groups(&self) -> AppResult<Vec<RepoGroup>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT g.id, g.name, g.color, g.icon, g.sort_order, g.created_at,
                        (SELECT COUNT(*) FROM repositories r WHERE r.group_id = g.id AND r.is_missing = 0)
                 FROM repository_groups g
                 ORDER BY g.sort_order ASC, g.name ASC",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(RepoGroup {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        color: row.get(2)?,
                        icon: row.get(3)?,
                        sort_order: row.get(4)?,
                        created_at: row.get(5)?,
                        repo_count: row.get(6)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn create_group(&self, name: &str, color: &str) -> AppResult<RepoGroup> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput("分组名称不能为空".to_string()));
        }
        let id = format!("grp-{}", Uuid::new_v4().simple());
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let max_order: i64 = conn.query_row(
                "SELECT COALESCE(MAX(sort_order), 0) FROM repository_groups",
                [],
                |row| row.get(0),
            )?;
            conn.execute(
                "INSERT INTO repository_groups (id, name, color, icon, sort_order, created_at) VALUES (?1, ?2, ?3, 'folder', ?4, ?5)",
                params![id, trimmed, color, max_order + 1, now],
            )?;
            Ok(RepoGroup {
                id,
                name: trimmed.to_string(),
                color: color.to_string(),
                icon: "folder".to_string(),
                sort_order: max_order + 1,
                created_at: now,
                repo_count: 0,
            })
        })
    }

    pub fn delete_group(&self, group_id: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM repository_groups WHERE id = ?1", [group_id])?;
            Ok(())
        })
    }
}
