use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{AppSettings, ScanExclusion, ScanPath};
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

const SETTINGS_KEY: &str = "app_settings_v1";

impl Database {
    pub fn get_app_settings(&self) -> AppResult<AppSettings> {
        self.with_conn(|conn| {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT value_json FROM app_settings WHERE key = ?1",
                    [SETTINGS_KEY],
                    |row| row.get(0),
                )
                .optional()?;
            match raw {
                Some(json) => {
                    let parsed = serde_json::from_str::<AppSettings>(&json).unwrap_or_default();
                    Ok(parsed)
                }
                None => Ok(AppSettings::default()),
            }
        })
    }

    pub fn save_app_settings(&self, settings: &AppSettings) -> AppResult<AppSettings> {
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(settings)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO app_settings (key, value_json, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                params![SETTINGS_KEY, json, now],
            )?;
            Ok(settings.clone())
        })
    }

    pub fn list_scan_paths(&self) -> AppResult<Vec<ScanPath>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, path, enabled, max_depth, created_at FROM scan_paths ORDER BY created_at ASC",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(ScanPath {
                        id: row.get(0)?,
                        path: row.get(1)?,
                        enabled: row.get::<_, i64>(2)? != 0,
                        max_depth: row.get(3)?,
                        created_at: row.get(4)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn add_scan_path(&self, path: &str, max_depth: i64) -> AppResult<ScanPath> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput("扫描目录路径不能为空".to_string()));
        }
        let normalized = crate::platform::normalize_path(std::path::Path::new(trimmed))
            .to_string_lossy()
            .to_string();
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let depth = max_depth.clamp(1, 16);

        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO scan_paths (id, path, enabled, max_depth, created_at) VALUES (?1, ?2, 1, ?3, ?4)
                 ON CONFLICT(path) DO UPDATE SET enabled = 1, max_depth = excluded.max_depth",
                params![id, normalized, depth, now],
            )?;
            let row = conn.query_row(
                "SELECT id, path, enabled, max_depth, created_at FROM scan_paths WHERE path = ?1",
                [&normalized],
                |row| {
                    Ok(ScanPath {
                        id: row.get(0)?,
                        path: row.get(1)?,
                        enabled: row.get::<_, i64>(2)? != 0,
                        max_depth: row.get(3)?,
                        created_at: row.get(4)?,
                    })
                },
            )?;
            Ok(row)
        })
    }

    pub fn remove_scan_path(&self, id: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM scan_paths WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    pub fn list_scan_exclusions(&self) -> AppResult<Vec<ScanExclusion>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, pattern, is_default, enabled FROM scan_exclusions ORDER BY is_default DESC, pattern ASC",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(ScanExclusion {
                        id: row.get(0)?,
                        pattern: row.get(1)?,
                        is_default: row.get::<_, i64>(2)? != 0,
                        enabled: row.get::<_, i64>(3)? != 0,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn add_scan_exclusion(&self, pattern: &str) -> AppResult<ScanExclusion> {
        let trimmed = pattern.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidInput("排除规则不能为空".to_string()));
        }
        let id = Uuid::new_v4().to_string();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO scan_exclusions (id, pattern, is_default, enabled) VALUES (?1, ?2, 0, 1)
                 ON CONFLICT(pattern) DO UPDATE SET enabled = 1",
                params![id, trimmed],
            )?;
            let row = conn.query_row(
                "SELECT id, pattern, is_default, enabled FROM scan_exclusions WHERE pattern = ?1",
                [trimmed],
                |row| {
                    Ok(ScanExclusion {
                        id: row.get(0)?,
                        pattern: row.get(1)?,
                        is_default: row.get::<_, i64>(2)? != 0,
                        enabled: row.get::<_, i64>(3)? != 0,
                    })
                },
            )?;
            Ok(row)
        })
    }

    pub fn toggle_scan_exclusion(&self, id: &str, enabled: bool) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE scan_exclusions SET enabled = ?1 WHERE id = ?2",
                params![if enabled { 1 } else { 0 }, id],
            )?;
            Ok(())
        })
    }

    pub fn record_notification(
        &self,
        repository_id: Option<&str>,
        event_type: &str,
        title: &str,
        body: &str,
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO notification_history (id, repository_id, event_type, title, body, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    Uuid::new_v4().to_string(),
                    repository_id,
                    event_type,
                    title,
                    body,
                    now
                ],
            )?;
            Ok(())
        })
    }
}
