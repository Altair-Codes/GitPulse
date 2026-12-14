use crate::database::Database;
use crate::error::AppResult;
use crate::models::{BranchItem, BranchQuery, WorktreeGroup, WorktreeItem};
use chrono::Utc;
use rusqlite::params;
use std::collections::BTreeMap;
use uuid::Uuid;

pub struct UpsertBranchInput {
    pub name: String,
    pub is_remote: bool,
    pub is_current: bool,
    pub upstream: Option<String>,
    pub head_oid: Option<String>,
    pub ahead: i64,
    pub behind: i64,
    pub last_commit_at: Option<String>,
    pub last_commit_subject: Option<String>,
    pub agent_hint: Option<String>,
}

pub struct UpsertWorktreeInput {
    pub worktree_path: String,
    pub branch: Option<String>,
    pub head_oid: Option<String>,
    pub is_main: bool,
    pub is_detached: bool,
    pub is_bare: bool,
    pub is_locked: bool,
    pub is_prunable: bool,
    pub dirty_count: i64,
    pub agent_hint: Option<String>,
}

impl Database {
    pub fn replace_repository_branches(
        &self,
        repository_id: &str,
        branches: &[UpsertBranchInput],
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute(
                "DELETE FROM branches WHERE repository_id = ?1",
                [repository_id],
            )?;
            for b in branches {
                tx.execute(
                    "INSERT INTO branches (
                       id, repository_id, name, is_remote, is_current, upstream, head_oid,
                       ahead, behind, last_commit_at, last_commit_subject, agent_hint
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        Uuid::new_v4().to_string(),
                        repository_id,
                        b.name,
                        if b.is_remote { 1 } else { 0 },
                        if b.is_current { 1 } else { 0 },
                        b.upstream,
                        b.head_oid,
                        b.ahead,
                        b.behind,
                        b.last_commit_at,
                        b.last_commit_subject,
                        b.agent_hint
                    ],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn sync_worktrees_for_common_dir(
        &self,
        repository_id: &str,
        common_git_dir: &str,
        worktrees: &[UpsertWorktreeInput],
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute(
                "DELETE FROM worktrees WHERE common_git_dir = ?1",
                [common_git_dir],
            )?;
            for wt in worktrees {
                tx.execute(
                    "INSERT INTO worktrees (
                       id, repository_id, common_git_dir, worktree_path, branch, head_oid,
                       is_main, is_detached, is_bare, is_locked, is_prunable, dirty_count,
                       agent_hint, updated_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                     ON CONFLICT(worktree_path) DO UPDATE SET
                       repository_id = excluded.repository_id,
                       common_git_dir = excluded.common_git_dir,
                       branch = excluded.branch,
                       head_oid = excluded.head_oid,
                       is_main = excluded.is_main,
                       is_detached = excluded.is_detached,
                       is_bare = excluded.is_bare,
                       is_locked = excluded.is_locked,
                       is_prunable = excluded.is_prunable,
                       dirty_count = excluded.dirty_count,
                       agent_hint = excluded.agent_hint,
                       updated_at = excluded.updated_at",
                    params![
                        Uuid::new_v4().to_string(),
                        repository_id,
                        common_git_dir,
                        wt.worktree_path,
                        wt.branch,
                        wt.head_oid,
                        if wt.is_main { 1 } else { 0 },
                        if wt.is_detached { 1 } else { 0 },
                        if wt.is_bare { 1 } else { 0 },
                        if wt.is_locked { 1 } else { 0 },
                        if wt.is_prunable { 1 } else { 0 },
                        wt.dirty_count,
                        wt.agent_hint,
                        now
                    ],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn list_branches_for_repo(&self, repository_id: &str) -> AppResult<Vec<BranchItem>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT b.id, b.repository_id, r.name, b.name, b.is_remote, b.is_current,
                        b.upstream, b.head_oid, b.ahead, b.behind, b.last_commit_at,
                        b.last_commit_subject, b.agent_hint
                 FROM branches b
                 JOIN repositories r ON r.id = b.repository_id
                 WHERE b.repository_id = ?1
                 ORDER BY b.is_remote ASC, b.is_current DESC, b.last_commit_at DESC",
            )?;
            let rows = stmt
                .query_map([repository_id], |row| {
                    Ok(BranchItem {
                        id: row.get(0)?,
                        repository_id: row.get(1)?,
                        repository_name: row.get(2)?,
                        name: row.get(3)?,
                        is_remote: row.get::<_, i64>(4)? != 0,
                        is_current: row.get::<_, i64>(5)? != 0,
                        upstream: row.get(6)?,
                        head_oid: row.get(7)?,
                        ahead: row.get(8)?,
                        behind: row.get(9)?,
                        last_commit_at: row.get(10)?,
                        last_commit_subject: row.get(11)?,
                        agent_hint: row.get(12)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn list_branches(&self, query: &BranchQuery) -> AppResult<Vec<BranchItem>> {
        let mut conditions = vec!["r.is_missing = 0".to_string()];
        let mut args: Vec<rusqlite::types::Value> = Vec::new();

        if !query.include_remote.unwrap_or(false) {
            conditions.push("b.is_remote = 0".to_string());
        }

        if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let idx = args.len() + 1;
            conditions.push(format!(
                "(LOWER(b.name) LIKE ?{idx} OR LOWER(r.name) LIKE ?{idx} OR LOWER(COALESCE(b.last_commit_subject, '')) LIKE ?{idx})"
            ));
            args.push(rusqlite::types::Value::Text(format!("%{}%", search.to_lowercase())));
        }

        match query.filter.as_deref() {
            Some("ahead") => conditions.push("b.ahead > 0".to_string()),
            Some("behind") => conditions.push("b.behind > 0".to_string()),
            Some("no_upstream") => {
                conditions.push("b.is_remote = 0 AND (b.upstream IS NULL OR b.upstream = '')".to_string())
            }
            Some("agent") => conditions.push("b.agent_hint IS NOT NULL".to_string()),
            _ => {}
        }

        let sql = format!(
            "SELECT b.id, b.repository_id, r.name, b.name, b.is_remote, b.is_current,
                    b.upstream, b.head_oid, b.ahead, b.behind, b.last_commit_at,
                    b.last_commit_subject, b.agent_hint
             FROM branches b
             JOIN repositories r ON r.id = b.repository_id
             WHERE {}
             ORDER BY b.is_current DESC, b.ahead DESC, b.last_commit_at DESC
             LIMIT 500",
            conditions.join(" AND ")
        );

        self.with_conn(|conn| {
            let mut stmt = conn.prepare(&sql)?;
            let params_refs: Vec<&dyn rusqlite::ToSql> =
                args.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
            let rows = stmt
                .query_map(params_refs.as_slice(), |row| {
                    Ok(BranchItem {
                        id: row.get(0)?,
                        repository_id: row.get(1)?,
                        repository_name: row.get(2)?,
                        name: row.get(3)?,
                        is_remote: row.get::<_, i64>(4)? != 0,
                        is_current: row.get::<_, i64>(5)? != 0,
                        upstream: row.get(6)?,
                        head_oid: row.get(7)?,
                        ahead: row.get(8)?,
                        behind: row.get(9)?,
                        last_commit_at: row.get(10)?,
                        last_commit_subject: row.get(11)?,
                        agent_hint: row.get(12)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn list_worktrees_for_common_dir(&self, common_git_dir: &str) -> AppResult<Vec<WorktreeItem>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, repository_id, common_git_dir, worktree_path, branch, head_oid,
                        is_main, is_detached, is_bare, is_locked, is_prunable, dirty_count,
                        agent_hint, updated_at
                 FROM worktrees
                 WHERE common_git_dir = ?1
                 ORDER BY is_main DESC, worktree_path ASC",
            )?;
            let rows = stmt
                .query_map([common_git_dir], |row| {
                    Ok(WorktreeItem {
                        id: row.get(0)?,
                        repository_id: row.get(1)?,
                        common_git_dir: row.get(2)?,
                        worktree_path: row.get(3)?,
                        branch: row.get(4)?,
                        head_oid: row.get(5)?,
                        is_main: row.get::<_, i64>(6)? != 0,
                        is_detached: row.get::<_, i64>(7)? != 0,
                        is_bare: row.get::<_, i64>(8)? != 0,
                        is_locked: row.get::<_, i64>(9)? != 0,
                        is_prunable: row.get::<_, i64>(10)? != 0,
                        dirty_count: row.get(11)?,
                        agent_hint: row.get(12)?,
                        updated_at: row.get(13)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn list_worktree_groups(
        &self,
        repo_id: Option<&str>,
        only_extra: bool,
    ) -> AppResult<Vec<WorktreeGroup>> {
        self.with_conn(|conn| {
            let mut sql = String::from(
                "SELECT w.id, w.repository_id, r.name, w.common_git_dir, w.worktree_path, w.branch,
                        w.head_oid, w.is_main, w.is_detached, w.is_bare, w.is_locked, w.is_prunable,
                        w.dirty_count, w.agent_hint, w.updated_at
                 FROM worktrees w
                 JOIN repositories r ON r.id = w.repository_id
                 WHERE r.is_missing = 0",
            );
            let mut args: Vec<rusqlite::types::Value> = Vec::new();
            if let Some(id) = repo_id.filter(|s| !s.is_empty()) {
                sql.push_str(" AND w.repository_id = ?1");
                args.push(rusqlite::types::Value::Text(id.to_string()));
            }
            sql.push_str(" ORDER BY r.name ASC, w.is_main DESC, w.worktree_path ASC");

            let mut stmt = conn.prepare(&sql)?;
            let params_refs: Vec<&dyn rusqlite::ToSql> =
                args.iter().map(|v| v as &dyn rusqlite::ToSql).collect();

            let mut groups: BTreeMap<String, WorktreeGroup> = BTreeMap::new();
            let rows = stmt.query_map(params_refs.as_slice(), |row| {
                let common: String = row.get(3)?;
                let repo_id: String = row.get(1)?;
                let repo_name: String = row.get(2)?;
                let item = WorktreeItem {
                    id: row.get(0)?,
                    repository_id: repo_id.clone(),
                    common_git_dir: common.clone(),
                    worktree_path: row.get(4)?,
                    branch: row.get(5)?,
                    head_oid: row.get(6)?,
                    is_main: row.get::<_, i64>(7)? != 0,
                    is_detached: row.get::<_, i64>(8)? != 0,
                    is_bare: row.get::<_, i64>(9)? != 0,
                    is_locked: row.get::<_, i64>(10)? != 0,
                    is_prunable: row.get::<_, i64>(11)? != 0,
                    dirty_count: row.get(12)?,
                    agent_hint: row.get(13)?,
                    updated_at: row.get(14)?,
                };
                Ok((common, repo_id, repo_name, item))
            })?;

            for res in rows {
                let (common, rid, rname, item) = res?;
                groups
                    .entry(common.clone())
                    .or_insert_with(|| WorktreeGroup {
                        common_git_dir: common,
                        repository_id: rid,
                        repository_name: rname,
                        items: Vec::new(),
                    })
                    .items
                    .push(item);
            }

            let mut values: Vec<WorktreeGroup> = groups.into_values().collect();
            if only_extra && repo_id.is_none() {
                values.retain(|g| g.items.iter().any(|w| !w.is_main));
            }
            Ok(values)
        })
    }
}
