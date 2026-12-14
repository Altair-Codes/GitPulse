pub mod inspector;
pub mod parser;

use crate::error::{AppError, AppResult};
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::process::Command;

static ACTIVE_GIT_PROCESSES: AtomicUsize = AtomicUsize::new(0);

pub fn active_git_process_count() -> usize {
    ACTIVE_GIT_PROCESSES.load(Ordering::Relaxed)
}

struct ActiveProcessGuard;

impl ActiveProcessGuard {
    fn enter() -> Self {
        ACTIVE_GIT_PROCESSES.fetch_add(1, Ordering::Relaxed);
        Self
    }
}

impl Drop for ActiveProcessGuard {
    fn drop(&mut self) {
        ACTIVE_GIT_PROCESSES.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Debug, Clone)]
pub struct GitOutput {
    pub status_code: i32,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

impl GitOutput {
    pub fn stdout_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stdout).to_string()
    }
}

pub async fn run_git_raw(cwd: &Path, args: &[&str], timeout_secs: u64) -> AppResult<GitOutput> {
    let _active_guard = ActiveProcessGuard::enter();
    let mut cmd = Command::new("git");
    cmd.current_dir(cwd)
        .args(args)
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            AppError::Git("未检测到 Git CLI，请确认已安装 git 并配置到 PATH".to_string())
        } else {
            AppError::Io(e)
        }
    })?;

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait_with_output())
        .await
        .map_err(|_| AppError::Timeout(format!("git {} 超时 ({}s)", args.join(" "), timeout_secs)))??;

    Ok(GitOutput {
        status_code: output.status.code().unwrap_or(-1),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
    })
}

pub async fn run_git_checked(cwd: &Path, args: &[&str], timeout_secs: u64) -> AppResult<GitOutput> {
    let out = run_git_raw(cwd, args, timeout_secs).await?;
    if out.status_code != 0 {
        return Err(AppError::Git(if out.stderr.is_empty() {
            format!("git {} 退出码 {}", args.join(" "), out.status_code)
        } else {
            out.stderr
        }));
    }
    Ok(out)
}

pub fn check_git_version_sync() -> Option<String> {
    let mut cmd = std::process::Command::new("git");
    cmd.arg("--version")
        .env("LC_ALL", "C")
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    text.strip_prefix("git version ")
        .map(|s| s.to_string())
        .or(Some(text))
}

/// Remove embedded credentials (token / user:password) from HTTP(S) remote URLs.
pub fn sanitize_remote_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(scheme_pos) = trimmed.find("://") {
        let scheme = &trimmed[..scheme_pos + 3];
        let rest = &trimmed[scheme_pos + 3..];
        if let Some(at_pos) = rest.find('@') {
            let host_and_path = &rest[at_pos + 1..];
            // Only strip if '@' appears before the first '/'
            let slash_pos = rest.find('/').unwrap_or(rest.len());
            if at_pos < slash_pos {
                return format!("{scheme}{host_and_path}");
            }
        }
    }
    trimmed.to_string()
}

pub fn detect_remote_platform(sanitized_url: Option<&str>) -> Option<String> {
    let url = sanitized_url?.trim().to_lowercase();
    if url.is_empty() {
        return None;
    }
    if url.contains("github.com") {
        Some("github".to_string())
    } else if url.contains("gitee.com") {
        Some("gitee".to_string())
    } else if url.contains("gitlab") {
        Some("gitlab".to_string())
    } else {
        Some("private".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_credentials_from_https_urls() {
        assert_eq!(
            sanitize_remote_url("https://oauth2:glpat-secret123@gitlab.com/team/repo.git"),
            "https://gitlab.com/team/repo.git"
        );
        assert_eq!(
            sanitize_remote_url("https://ghp_token@github.com/org/app.git"),
            "https://github.com/org/app.git"
        );
        assert_eq!(
            sanitize_remote_url("git@github.com:org/app.git"),
            "git@github.com:org/app.git"
        );
        assert_eq!(
            sanitize_remote_url("https://github.com/org/app.git"),
            "https://github.com/org/app.git"
        );
    }
}
