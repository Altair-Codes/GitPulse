use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;

/// Coordinates write operations across worktrees sharing the same common_git_dir.
#[derive(Clone, Default)]
pub struct RepoWriteLockPool {
    locks: Arc<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>>,
}

impl RepoWriteLockPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn lock_for_common_dir(&self, common_git_dir: &str) -> Arc<Mutex<()>> {
        let key = normalize_lock_key(common_git_dir);
        let mut guard = self.locks.lock().await;
        guard
            .entry(key)
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }
}

fn normalize_lock_key(path_str: &str) -> PathBuf {
    let p = Path::new(path_str);
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}
