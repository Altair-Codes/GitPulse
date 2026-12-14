#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

use crate::error::AppResult;
use crate::models::{ExternalTool, PlatformCapabilities, SuggestedScanPath};
use crate::services::git::check_git_version_sync;
use std::path::{Path, PathBuf};
use tauri::WebviewWindow;

/// Canonicalize a path and strip Windows verbatim `\\?\` prefix so paths match `git` and `notify` outputs.
pub fn normalize_path(p: &Path) -> PathBuf {
    let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    #[cfg(windows)]
    {
        let s = canon.to_string_lossy();
        if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc}"));
        }
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    canon
}

pub fn get_platform_capabilities(vibrancy_mode: &str) -> PlatformCapabilities {
    let git_version = check_git_version_sync();
    let git_available = git_version.is_some();

    #[cfg(target_os = "macos")]
    {
        let reduce_transparency = macos::is_reduce_transparency_enabled();
        let vibrancy_active = match vibrancy_mode {
            "disabled" => false,
            "enabled" => !reduce_transparency,
            _ => !reduce_transparency,
        };
        PlatformCapabilities {
            os: "macos".to_string(),
            supports_vibrancy: true,
            reduce_transparency,
            vibrancy_active,
            git_available,
            git_version,
        }
    }

    #[cfg(target_os = "windows")]
    {
        let _ = vibrancy_mode;
        PlatformCapabilities {
            os: "windows".to_string(),
            supports_vibrancy: false,
            reduce_transparency: false,
            vibrancy_active: false,
            git_available,
            git_version,
        }
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let _ = vibrancy_mode;
        PlatformCapabilities {
            os: std::env::consts::OS.to_string(),
            supports_vibrancy: false,
            reduce_transparency: false,
            vibrancy_active: false,
            git_available,
            git_version,
        }
    }
}

pub fn apply_window_vibrancy(window: &WebviewWindow, vibrancy_mode: &str) -> PlatformCapabilities {
    let caps = get_platform_capabilities(vibrancy_mode);

    #[cfg(target_os = "macos")]
    {
        macos::apply_sidebar_vibrancy(window, caps.vibrancy_active);
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
    }

    caps
}

pub fn detect_external_tools() -> Vec<ExternalTool> {
    #[cfg(target_os = "macos")]
    {
        macos::detect_tools()
    }
    #[cfg(target_os = "windows")]
    {
        windows::detect_tools()
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        Vec::new()
    }
}

pub fn open_in_external_tool(
    repo_path: &str,
    tool_id: &str,
    custom_command: Option<&str>,
) -> AppResult<()> {
    #[cfg(target_os = "macos")]
    {
        macos::open_tool(repo_path, tool_id, custom_command)
    }
    #[cfg(target_os = "windows")]
    {
        windows::open_tool(repo_path, tool_id, custom_command)
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let _ = (repo_path, tool_id, custom_command);
        Ok(())
    }
}

pub fn detect_default_scan_paths() -> Vec<SuggestedScanPath> {
    let mut list = Vec::new();
    if let Some(home) = dirs::home_dir() {
        let candidates = [
            ("Projects", "常用项目目录 ~/Projects", true),
            ("Developer", "Xcode/开发目录 ~/Developer", true),
            ("Workspace", "工作区目录 ~/Workspace", true),
            ("Code", "代码目录 ~/Code", true),
            ("Documents", "文稿目录 ~/Documents", false),
            ("Desktop", "桌面目录 ~/Desktop", false),
        ];
        for (folder, label, recommended) in candidates {
            let p = home.join(folder);
            let exists = p.is_dir();
            list.push(SuggestedScanPath {
                path: p.to_string_lossy().to_string(),
                label: label.to_string(),
                exists,
                recommended: recommended && exists,
            });
        }
    }

    #[cfg(target_os = "windows")]
    {
        for drive in ["C:\\Projects", "D:\\Projects", "D:\\Workspace", "E:\\Development"] {
            let p = PathBuf::from(drive);
            if p.is_dir() {
                list.push(SuggestedScanPath {
                    path: drive.to_string(),
                    label: format!("磁盘开发目录 {drive}"),
                    exists: true,
                    recommended: true,
                });
            }
        }
    }

    // Also include current working parent if useful and not already present
    let _ = PathBuf::new();
    list
}

pub fn which_binary(name: &str) -> Option<String> {
    let path_var = std::env::var_os("PATH")?;
    #[allow(unused_mut)]
    let mut dirs_to_search: Vec<PathBuf> = std::env::split_paths(&path_var).collect();

    #[cfg(target_os = "macos")]
    {
        dirs_to_search.push(PathBuf::from("/opt/homebrew/bin"));
        dirs_to_search.push(PathBuf::from("/usr/local/bin"));
    }

    for dir in dirs_to_search {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().to_string());
        }
        #[cfg(target_os = "windows")]
        {
            for ext in ["exe", "cmd", "bat"] {
                let with_ext = dir.join(format!("{name}.{ext}"));
                if with_ext.is_file() {
                    return Some(with_ext.to_string_lossy().to_string());
                }
            }
        }
    }
    None
}
