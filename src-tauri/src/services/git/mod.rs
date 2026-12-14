pub mod conflicts;
pub mod diff;
pub mod graph;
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

/// Run a mutating or custom-env Git CLI command WITHOUT GIT_OPTIONAL_LOCKS=0.
pub async fn run_git_write_raw(
    cwd: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
    timeout_secs: u64,
) -> AppResult<GitOutput> {
    let _active_guard = ActiveProcessGuard::enter();
    let mut cmd = Command::new("git");
    cmd.current_dir(cwd)
        .args(args)
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    for &(k, v) in envs {
        cmd.env(k, v);
    }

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

pub fn validate_relative_path(path: &str) -> AppResult<()> {
    if path.is_empty() || path.contains('\0') {
        return Err(AppError::InvalidInput("文件路径不能为空或包含非法字符".to_string()));
    }
    let p = Path::new(path);
    if p.is_absolute() {
        return Err(AppError::InvalidInput("仅允许仓库内相对路径".to_string()));
    }
    for comp in p.components() {
        match comp {
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                return Err(AppError::InvalidInput(format!("非法相对路径: {path}")));
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn validate_commit_hash(hash: &str) -> AppResult<()> {
    let trimmed = hash.trim();
    if trimmed.len() < 4 || trimmed.len() > 64 || !trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::InvalidInput(format!("无效的 Commit Hash: {hash}")));
    }
    Ok(())
}

pub async fn validate_ref_name(cwd: &Path, branch: &str) -> AppResult<()> {
    let trimmed = branch.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('-')
        || trimmed.contains('\0')
        || trimmed.chars().any(|c| c.is_control())
    {
        return Err(AppError::InvalidInput(format!("无效的分支或引用名: {branch}")));
    }
    let check = run_git_raw(cwd, &["check-ref-format", "--branch", trimmed], 5).await?;
    if check.status_code != 0 {
        return Err(AppError::InvalidInput(format!("Git 分支命名不合法: {trimmed}")));
    }
    Ok(())
}

pub fn matches_protected_branch(branch: &str, patterns: &[String]) -> bool {
    let b = branch.trim();
    if b.is_empty() {
        return false;
    }
    for pat in patterns {
        let p = pat.trim();
        if p.is_empty() {
            continue;
        }
        if let Some(prefix) = p.strip_suffix('*') {
            if b.starts_with(prefix) {
                return true;
            }
        } else if b == p {
            return true;
        }
    }
    false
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
