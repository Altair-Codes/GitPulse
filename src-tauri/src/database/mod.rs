pub mod branches;
pub mod commits;
pub mod repositories;
pub mod settings;

use crate::error::AppResult;
use rusqlite::Connection;
use std::path::Path;
use std::sync::{Arc, Mutex};

const MIGRATION_0001: &str = include_str!("../../migrations/0001_init.sql");

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.configure_pragmas()?;
        db.run_migrations()?;
        Ok(db)
    }

    pub fn open_in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.configure_pragmas()?;
        db.run_migrations()?;
        Ok(db)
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
        let mut conn = self.conn.lock().map_err(|_| {
            crate::error::AppError::Internal("数据库连接锁已损坏".to_string())
        })?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);",
        )?;
        let already_applied: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = 1)",
                [],
                |row| row.get(0),
            )
            .unwrap_or(false);

        if !already_applied {
            let tx = conn.transaction()?;
            tx.execute_batch(MIGRATION_0001)?;
            tx.execute(
                "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (1, ?1)",
                [chrono::Utc::now().to_rfc3339()],
            )?;
            tx.commit()?;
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
        // 13 core tables + schema_migrations
        assert_eq!(count, 14);
    }
}
