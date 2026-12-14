use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{
    AppSettings, OperationHistoryItem, SafetyOverview, SafetySnapshot, SkippedLargeFile,
};
use rusqlite::{params, OptionalExtension, Row};
use std::path::Path;
use walkdir::WalkDir;

pub struct InsertSnapshotInput {
    pub id: String,
    pub repository_id: String,
    pub common_git_dir: String,
    pub trigger_op: String,
    pub label: String,
    pub branch_name: Option<String>,
    pub head_oid: Option<String>,
    pub git_ref: Option<String>,
    pub tree_oid: Option<String>,
    pub untracked_backup_dir: Option<String>,
    pub untracked_file_count: i64,
    pub skipped_large_files: Vec<SkippedLargeFile>,
    pub staged_count: i64,
    pub unstaged_count: i64,
    pub size_bytes: u64,
    pub is_pinned: bool,
    pub expires_at: Option<String>,
    pub created_at: String,
}

pub struct InsertOperationHistoryInput {
    pub id: String,
    pub repository_id: String,
    pub operation_type: String,
    pub args_summary: String,
    pub before_branch: Option<String>,
    pub before_head: Option<String>,
    pub after_branch: Option<String>,
    pub after_head: Option<String>,
    pub snapshot_id: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
    pub duration_ms: i64,
    pub created_at: String,
}

pub fn collect_backup_rel_paths(backup_dir: Option<&str>) -> Vec<String> {
    let Some(dir_str) = backup_dir else {
        return Vec::new();
    };
    let root = Path::new(dir_str);
    if !root.exists() {
        return Vec::new();
    }
    let mut files = Vec::new();
    for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
        if entry.file_type().is_file() {
            if let Ok(rel) = entry.path().strip_prefix(root) {
                files.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    files.sort();
    files
}

fn map_snapshot_row(row: &Row<'_>) -> rusqlite::Result<SafetySnapshot> {
    let skipped_json: String = row.get(12)?;
    let skipped_large_files: Vec<SkippedLargeFile> =
        serde_json::from_str(&skipped_json).unwrap_or_default();
    let untracked_backup_dir: Option<String> = row.get(10)?;
    let untracked_files = collect_backup_rel_paths(untracked_backup_dir.as_deref());

    Ok(SafetySnapshot {
        id: row.get(0)?,
        repository_id: row.get(1)?,
        repository_name: row.get(2)?,
        root_path: row.get(3)?,
        common_git_dir: row.get(4)?,
        trigger_op: row.get(5)?,
        label: row.get(6)?,
        branch_name: row.get(7)?,
        head_oid: row.get(8)?,
        git_ref: row.get(9)?,
        tree_oid: row.get(17)?,
        untracked_backup_dir,
        untracked_file_count: row.get(11)?,
        untracked_files,
        skipped_large_files,
        staged_count: row.get(13)?,
        unstaged_count: row.get(14)?,
        size_bytes: row.get::<_, i64>(15)?.max(0) as u64,
        is_pinned: row.get::<_, i64>(16)? != 0,
        expires_at: row.get(18)?,
        created_at: row.get(19)?,
    })
}

const SNAPSHOT_SELECT_SQL: &str = "
SELECT
  ss.id,
  ss.repository_id,
  COALESCE(r.custom_name, r.name, '未知仓库'),
  COALESCE(r.root_path, ''),
  ss.common_git_dir,
  ss.trigger_op,
  ss.label,
  ss.branch_name,
  ss.head_oid,
  ss.git_ref,
  ss.untracked_backup_dir,
  ss.untracked_file_count,
  ss.skipped_large_files_json,
  ss.staged_count,
  ss.unstaged_count,
  ss.size_bytes,
  ss.is_pinned,
  ss.tree_oid,
  ss.expires_at,
  ss.created_at
FROM safety_snapshots ss
LEFT JOIN repositories r ON ss.repository_id = r.id
";

impl Database {
    pub fn insert_snapshot(&self, input: &InsertSnapshotInput) -> AppResult<()> {
        let skipped_json = serde_json::to_string(&input.skipped_large_files)?;
        self.with_conn(|conn| {
            conn.execute(
                "
                INSERT INTO safety_snapshots (
                  id, repository_id, common_git_dir, trigger_op, label,
                  branch_name, head_oid, git_ref, tree_oid, untracked_backup_dir,
                  untracked_file_count, skipped_large_files_json, staged_count, unstaged_count,
                  size_bytes, is_pinned, expires_at, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
                ",
                params![
                    input.id,
                    input.repository_id,
                    input.common_git_dir,
                    input.trigger_op,
                    input.label,
                    input.branch_name,
                    input.head_oid,
                    input.git_ref,
                    input.tree_oid,
                    input.untracked_backup_dir,
                    input.untracked_file_count,
                    skipped_json,
                    input.staged_count,
                    input.unstaged_count,
                    input.size_bytes as i64,
                    if input.is_pinned { 1 } else { 0 },
                    input.expires_at,
                    input.created_at,
                ],
            )?;
            Ok(())
        })
    }

    pub fn get_snapshot(&self, snapshot_id: &str) -> AppResult<SafetySnapshot> {
        self.with_conn(|conn| {
            let sql = format!("{SNAPSHOT_SELECT_SQL} WHERE ss.id = ?1");
            conn.query_row(&sql, [snapshot_id], map_snapshot_row)
                .optional()?
                .ok_or_else(|| AppError::NotFound(format!("未找到安全快照: {snapshot_id}")))
        })
    }

    pub fn list_snapshots(
        &self,
        repository_id: Option<&str>,
        trigger_op: Option<&str>,
        limit: i64,
    ) -> AppResult<Vec<SafetySnapshot>> {
        let clamped_limit = limit.clamp(1, 500);
        self.with_conn(|conn| {
            let mut sql = format!("{SNAPSHOT_SELECT_SQL} WHERE 1=1");
            let mut bind_values: Vec<String> = Vec::new();
            if let Some(repo) = repository_id.filter(|s| !s.is_empty()) {
                sql.push_str(&format!(" AND ss.repository_id = ?{}", bind_values.len() + 1));
                bind_values.push(repo.to_string());
            }
            if let Some(op) = trigger_op.filter(|s| !s.is_empty() && *s != "all") {
                sql.push_str(&format!(" AND ss.trigger_op = ?{}", bind_values.len() + 1));
                bind_values.push(op.to_string());
            }
            sql.push_str(&format!(
                " ORDER BY ss.is_pinned DESC, ss.created_at DESC LIMIT ?{}",
                bind_values.len() + 1
            ));

            let mut stmt = conn.prepare(&sql)?;
            let params_refs: Vec<&dyn rusqlite::ToSql> = bind_values
                .iter()
                .map(|v| v as &dyn rusqlite::ToSql)
                .chain(std::iter::once(&clamped_limit as &dyn rusqlite::ToSql))
                .collect();

            let rows = stmt
                .query_map(params_refs.as_slice(), map_snapshot_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn set_snapshot_pinned(&self, snapshot_id: &str, is_pinned: bool) -> AppResult<()> {
        self.with_conn(|conn| {
            let updated = conn.execute(
                "UPDATE safety_snapshots SET is_pinned = ?1 WHERE id = ?2",
                params![if is_pinned { 1 } else { 0 }, snapshot_id],
            )?;
            if updated == 0 {
                return Err(AppError::NotFound(format!("未找到安全快照: {snapshot_id}")));
            }
            Ok(())
        })
    }

    pub fn delete_snapshot_record(&self, snapshot_id: &str) -> AppResult<Option<SafetySnapshot>> {
        let existing = self.get_snapshot(snapshot_id).ok();
        self.with_conn(|conn| {
            conn.execute("DELETE FROM safety_snapshots WHERE id = ?1", [snapshot_id])?;
            Ok(())
        })?;
        Ok(existing)
    }

    /// Return non-pinned snapshots to prune because they are either expired or push total size over max_bytes.
    pub fn list_snapshots_to_cleanup(
        &self,
        now_rfc3339: &str,
        max_total_bytes: u64,
    ) -> AppResult<Vec<SafetySnapshot>> {
        self.with_conn(|conn| {
            let sql_expired = format!(
                "{SNAPSHOT_SELECT_SQL}
                 WHERE ss.is_pinned = 0 AND ss.expires_at IS NOT NULL AND ss.expires_at <= ?1
                 ORDER BY ss.created_at ASC"
            );
            let mut stmt_exp = conn.prepare(&sql_expired)?;
            let expired = stmt_exp
                .query_map([now_rfc3339], map_snapshot_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;

            let expired_ids: std::collections::HashSet<String> =
                expired.iter().map(|s| s.id.clone()).collect();

            let sql_all = format!(
                "{SNAPSHOT_SELECT_SQL} ORDER BY ss.created_at DESC"
            );
            let mut stmt_all = conn.prepare(&sql_all)?;
            let all = stmt_all
                .query_map([], map_snapshot_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;

            let mut remaining_bytes: u64 = all
                .iter()
                .filter(|s| !expired_ids.contains(&s.id))
                .map(|s| s.size_bytes)
                .sum();

            let mut to_prune = expired;
            if remaining_bytes > max_total_bytes {
                // Oldest non-pinned first (LRU by created_at)
                for snap in all.into_iter().rev() {
                    if remaining_bytes <= max_total_bytes {
                        break;
                    }
                    if snap.is_pinned || expired_ids.contains(&snap.id) {
                        continue;
                    }
                    remaining_bytes = remaining_bytes.saturating_sub(snap.size_bytes);
                    to_prune.push(snap);
                }
            }
            Ok(to_prune)
        })
    }

    pub fn get_safety_overview(&self, settings: &AppSettings) -> AppResult<SafetyOverview> {
        self.with_conn(|conn| {
            let (total_snapshots, pinned_snapshots, protected_repositories, total_size_bytes): (
                i64,
                i64,
                i64,
                i64,
            ) = conn.query_row(
                "
                SELECT
                  COUNT(*),
                  COALESCE(SUM(CASE WHEN is_pinned = 1 THEN 1 ELSE 0 END), 0),
                  COUNT(DISTINCT repository_id),
                  COALESCE(SUM(size_bytes), 0)
                FROM safety_snapshots
                ",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )?;
            Ok(SafetyOverview {
                total_snapshots,
                pinned_snapshots,
                protected_repositories,
                total_size_bytes: total_size_bytes.max(0) as u64,
                retention_days: settings.snapshot_retention_days,
                max_mb: settings.snapshot_max_mb,
                allow_force_push: settings.allow_force_push,
            })
        })
    }

    pub fn insert_operation_history(&self, input: &InsertOperationHistoryInput) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "
                INSERT INTO operation_history (
                  id, repository_id, operation_type, args_summary,
                  before_branch, before_head, after_branch, after_head,
                  snapshot_id, status, error_message, duration_ms, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                ",
                params![
                    input.id,
                    input.repository_id,
                    input.operation_type,
                    input.args_summary,
                    input.before_branch,
                    input.before_head,
                    input.after_branch,
                    input.after_head,
                    input.snapshot_id,
                    input.status,
                    input.error_message,
                    input.duration_ms,
                    input.created_at,
                ],
            )?;
            Ok(())
        })
    }

    pub fn list_operation_history(
        &self,
        repository_id: Option<&str>,
        operation_type: Option<&str>,
        status: Option<&str>,
        limit: i64,
    ) -> AppResult<Vec<OperationHistoryItem>> {
        let clamped_limit = limit.clamp(1, 500);
        self.with_conn(|conn| {
            let mut sql = String::from(
                "
                SELECT
                  oh.id,
                  oh.repository_id,
                  COALESCE(r.custom_name, r.name, '未知仓库'),
                  oh.operation_type,
                  oh.args_summary,
                  oh.before_branch,
                  oh.before_head,
                  oh.after_branch,
                  oh.after_head,
                  oh.snapshot_id,
                  oh.status,
                  oh.error_message,
                  oh.duration_ms,
                  oh.created_at
                FROM operation_history oh
                LEFT JOIN repositories r ON oh.repository_id = r.id
                WHERE 1=1
                ",
            );

            let mut bind_values: Vec<String> = Vec::new();
            if let Some(repo) = repository_id.filter(|s| !s.is_empty()) {
                sql.push_str(&format!(" AND oh.repository_id = ?{}", bind_values.len() + 1));
                bind_values.push(repo.to_string());
            }
            if let Some(op) = operation_type.filter(|s| !s.is_empty() && *s != "all") {
                sql.push_str(&format!(" AND oh.operation_type = ?{}", bind_values.len() + 1));
                bind_values.push(op.to_string());
            }
            if let Some(st) = status.filter(|s| !s.is_empty() && *s != "all") {
                sql.push_str(&format!(" AND oh.status = ?{}", bind_values.len() + 1));
                bind_values.push(st.to_string());
            }
            sql.push_str(&format!(
                " ORDER BY oh.created_at DESC LIMIT ?{}",
                bind_values.len() + 1
            ));

            let mut stmt = conn.prepare(&sql)?;
            let params_refs: Vec<&dyn rusqlite::ToSql> = bind_values
                .iter()
                .map(|v| v as &dyn rusqlite::ToSql)
                .chain(std::iter::once(&clamped_limit as &dyn rusqlite::ToSql))
                .collect();

            let rows = stmt
                .query_map(params_refs.as_slice(), |row| {
                    Ok(OperationHistoryItem {
                        id: row.get(0)?,
                        repository_id: row.get(1)?,
                        repository_name: row.get(2)?,
                        operation_type: row.get(3)?,
                        args_summary: row.get(4)?,
                        before_branch: row.get(5)?,
                        before_head: row.get(6)?,
                        after_branch: row.get(7)?,
                        after_head: row.get(8)?,
                        snapshot_id: row.get(9)?,
                        status: row.get(10)?,
                        error_message: row.get(11)?,
                        duration_ms: row.get(12)?,
                        created_at: row.get(13)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }
}
