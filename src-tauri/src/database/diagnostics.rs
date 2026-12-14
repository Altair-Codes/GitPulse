use crate::database::Database;
use crate::error::AppResult;
use crate::models::{DiagnosticLogItem, FailedRepoInfo};
use chrono::Utc;
use rusqlite::params;
use uuid::Uuid;

impl Database {
    pub fn append_diagnostic_log(
        &self,
        level: &str,
        category: &str,
        repository_id: Option<&str>,
        message: &str,
        duration_ms: Option<i64>,
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let id = Uuid::new_v4().to_string();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO diagnostic_logs (id, level, category, repository_id, message, duration_ms, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, level, category, repository_id, message, duration_ms, now],
            )?;
            // Trim oldest rows beyond 200 entries
            conn.execute(
                "DELETE FROM diagnostic_logs
                 WHERE id NOT IN (
                   SELECT id FROM diagnostic_logs ORDER BY created_at DESC LIMIT 200
                 )",
                [],
            )?;
            Ok(())
        })
    }

    pub fn list_diagnostic_logs(&self, limit: i64) -> AppResult<Vec<DiagnosticLogItem>> {
        let safe_limit = limit.clamp(1, 200);
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT d.id, d.level, d.category, d.repository_id, r.name, d.message, d.duration_ms, d.created_at
                 FROM diagnostic_logs d
                 LEFT JOIN repositories r ON r.id = d.repository_id
                 ORDER BY d.created_at DESC
                 LIMIT ?1",
            )?;
            let rows = stmt
                .query_map([safe_limit], |row| {
                    Ok(DiagnosticLogItem {
                        id: row.get(0)?,
                        level: row.get(1)?,
                        category: row.get(2)?,
                        repository_id: row.get(3)?,
                        repository_name: row.get(4)?,
                        message: row.get(5)?,
                        duration_ms: row.get(6)?,
                        created_at: row.get(7)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn clear_diagnostic_logs(&self) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM diagnostic_logs", [])?;
            Ok(())
        })
    }

    pub fn list_failed_repositories(&self) -> AppResult<(i64, Vec<FailedRepoInfo>)> {
        self.with_conn(|conn| {
            let total: i64 = conn.query_row(
                "SELECT COUNT(*) FROM repositories WHERE is_missing = 0",
                [],
                |row| row.get(0),
            )?;
            let mut stmt = conn.prepare(
                "SELECT id, name, root_path, is_missing, is_accessible, access_error
                 FROM repositories
                 WHERE is_missing = 1 OR is_accessible = 0
                 ORDER BY updated_at DESC
                 LIMIT 50",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(FailedRepoInfo {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        root_path: row.get(2)?,
                        is_missing: row.get::<_, i64>(3)? != 0,
                        is_accessible: row.get::<_, i64>(4)? != 0,
                        access_error: row.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok((total, rows))
        })
    }
}
