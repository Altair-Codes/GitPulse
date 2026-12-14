pub mod batch;
pub mod branches;
pub mod classification;
pub mod commits;
pub mod diagnostics;
pub mod repositories;
pub mod safety;
pub mod settings;

use crate::error::AppResult;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MIGRATION_0001: &str = include_str!("../../migrations/0001_init.sql");
const MIGRATION_0002: &str = include_str!("../../migrations/0002_v2_foundation.sql");
const MIGRATION_0003: &str = include_str!("../../migrations/0003_safety_and_write_ops.sql");
const MIGRATION_0004: &str = include_str!("../../migrations/0004_v4_visual_git.sql");
const MIGRATION_0005: &str = include_str!("../../migrations/0005_v5_batch_and_pipelines.sql");

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
    db_path: Option<PathBuf>,
    snapshot_dir_override: Option<PathBuf>,
}

impl Database {
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
            db_path: Some(path.to_path_buf()),
            snapshot_dir_override: None,
        };
        db.configure_pragmas()?;
        db.run_migrations()?;
        Ok(db)
    }

    pub fn open_in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
            db_path: None,
            snapshot_dir_override: None,
        };
        db.configure_pragmas()?;
        db.run_migrations()?;
        Ok(db)
    }

    pub fn open_in_memory_with_snapshot_dir(snapshot_dir: PathBuf) -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
            db_path: None,
            snapshot_dir_override: Some(snapshot_dir),
        };
        db.configure_pragmas()?;
        db.run_migrations()?;
        Ok(db)
    }

    pub fn snapshot_root_dir(&self) -> PathBuf {
        if let Some(ref custom) = self.snapshot_dir_override {
            return custom.clone();
        }
        if let Some(ref p) = self.db_path {
            if let Some(parent) = p.parent() {
                return parent.join("snapshots");
            }
        }
        std::env::temp_dir().join("gitpulse-snapshots-ephemeral")
    }

    pub fn db_size_bytes(&self) -> u64 {
        let Some(ref main_path) = self.db_path else {
            return 0;
        };
        let mut total = std::fs::metadata(main_path).map(|m| m.len()).unwrap_or(0);
        for suffix in ["-wal", "-shm"] {
            let sidecar = PathBuf::from(format!("{}{}", main_path.to_string_lossy(), suffix));
            total += std::fs::metadata(&sidecar).map(|m| m.len()).unwrap_or(0);
        }
        total
    }

    fn configure_pragmas(&self) -> AppResult<()> {
        let conn = self.conn.lock().map_err(|_| {
            crate::error::AppError::Internal("数据库连接锁已损坏".to_string())
        })?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;
            PRAGMA temp_store = MEMORY;
            ",
        )?;
        Ok(())
    }

    fn run_migrations(&self) -> AppResult<()> {
        let migrations: &[(i64, &str)] = &[
            (1, MIGRATION_0001),
            (2, MIGRATION_0002),
            (3, MIGRATION_0003),
            (4, MIGRATION_0004),
            (5, MIGRATION_0005),
        ];
        let mut conn = self.conn.lock().map_err(|_| {
            crate::error::AppError::Internal("数据库连接锁已损坏".to_string())
        })?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);",
        )?;

        for &(version, sql) in migrations {
            let already_applied: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
                    [version],
                    |row| row.get(0),
                )
                .unwrap_or(false);

            if !already_applied {
                let tx = conn.transaction()?;
                tx.execute_batch(sql)?;
                tx.execute(
                    "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                    rusqlite::params![version, chrono::Utc::now().to_rfc3339()],
                )?;
                tx.commit()?;
            }
        }
        Ok(())
    }

    pub fn with_conn<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&mut Connection) -> AppResult<T>,
    {
        let mut conn = self.conn.lock().map_err(|_| {
            crate::error::AppError::Internal("数据库连接锁已损坏".to_string())
        })?;
        f(&mut conn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_is_idempotent_and_creates_all_13_tables() {
        let db = Database::open_in_memory().expect("open in-memory db");
        db.run_migrations().expect("idempotent re-run");
        let count: i64 = db
            .with_conn(|conn| {
                let c = conn.query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
                    [],
                    |row| row.get(0),
                )?;
                Ok(c)
            })
            .expect("count tables");
        // 13 core tables + 4 v2 tables + 2 v3 tables + 4 v5 tables (batch_jobs, batch_job_items, release_pipelines, pipeline_runs) + schema_migrations
        assert_eq!(count, 24);
    }

    #[test]
    fn migration_0001_to_0002_preserves_existing_repos_and_locks_manual_groups() {
        let conn = Connection::open_in_memory().unwrap();
        let db = Database {
            conn: Arc::new(Mutex::new(conn)),
            db_path: None,
            snapshot_dir_override: None,
        };
        db.configure_pragmas().unwrap();
        db.with_conn(|c| {
            c.execute_batch(MIGRATION_0001)?;
            c.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (1, '2026-01-01T00:00:00Z')",
                [],
            )?;
            c.execute(
                "INSERT INTO repositories (
                   id, name, root_path, git_dir, common_git_dir, repo_type, group_id,
                   last_scanned_at, created_at, updated_at
                 ) VALUES ('r1', 'legacy-repo', '/tmp/legacy-repo', '/tmp/legacy-repo/.git', '/tmp/legacy-repo/.git', 'normal', 'grp-work', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                [],
            )?;
            Ok(())
        })
        .unwrap();

        db.run_migrations().unwrap();

        let (group_id, locked): (Option<String>, i64) = db
            .with_conn(|c| {
                let row = c.query_row(
                    "SELECT group_id, group_locked FROM repositories WHERE id = 'r1'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                Ok(row)
            })
            .unwrap();
        assert_eq!(group_id.as_deref(), Some("grp-work"));
        assert_eq!(locked, 1);
    }

    #[test]
    fn migration_0002_to_0003_preserves_data_and_legacy_settings() {
        let conn = Connection::open_in_memory().unwrap();
        let db = Database {
            conn: Arc::new(Mutex::new(conn)),
            db_path: None,
            snapshot_dir_override: None,
        };
        db.configure_pragmas().unwrap();
        db.with_conn(|c| {
            c.execute_batch(MIGRATION_0001)?;
            c.execute_batch(MIGRATION_0002)?;
            c.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (1, '2026-01-01T00:00:00Z'), (2, '2026-01-02T00:00:00Z')",
                [],
            )?;
            c.execute(
                "INSERT INTO repositories (
                   id, name, root_path, git_dir, common_git_dir, repo_type, group_id, group_locked,
                   last_scanned_at, created_at, updated_at
                 ) VALUES ('r-v2', 'v2-repo', '/tmp/v2-repo', '/tmp/v2-repo/.git', '/tmp/v2-repo/.git', 'normal', 'grp-personal', 1, '2026-01-02T00:00:00Z', '2026-01-02T00:00:00Z', '2026-01-02T00:00:00Z')",
                [],
            )?;
            // Insert legacy v0.2.0 AppSettings JSON missing Phase 2 fields
            c.execute(
                "INSERT INTO app_settings (key, value_json, updated_at) VALUES ('app_settings_v1', ?1, '2026-01-02T00:00:00Z')",
                [r#"{"theme":"dark","pollIntervalSecs":90,"onboardingCompleted":true}"#],
            )?;
            Ok(())
        })
        .unwrap();

        db.run_migrations().unwrap();

        let repo = db.get_repository_summary("r-v2").expect("v2 repo preserved");
        assert_eq!(repo.name, "v2-repo");
        assert_eq!(repo.group_id.as_deref(), Some("grp-personal"));

        let settings = db.get_app_settings().expect("legacy settings preserved");
        assert_eq!(settings.theme, "dark");
        assert_eq!(settings.poll_interval_secs, 90);
        assert!(settings.onboarding_completed);
        assert!(!settings.allow_force_push);
        assert_eq!(settings.snapshot_retention_days, 30);
        assert_eq!(settings.snapshot_max_mb, 500);
        assert!(!settings.protected_branches.is_empty());
    }
}
