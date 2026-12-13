use crate::error::{AppError, AppResult};
use crate::models::ExternalTool;
use crate::platform::which_binary;
use std::path::Path;
use std::process::Command;
use tauri::window::{Effect, EffectState, EffectsBuilder};
use tauri::WebviewWindow;

pub fn is_reduce_transparency_enabled() -> bool {
    let out = Command::new("defaults")
        .args(["read", "com.apple.universalaccess", "reduceTransparency"])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            s == "1" || s.eq_ignore_ascii_case("true")
        }
        _ => false,
    }
}

pub fn apply_sidebar_vibrancy(window: &WebviewWindow, enable: bool) {
    if enable {
        let effects = EffectsBuilder::new()
            .effect(Effect::Sidebar)
            .state(EffectState::FollowsWindowActiveState)
            .build();
        let _ = window.set_effects(effects);
    } else {
        let _ = window.set_effects(None);
    }
}

fn app_exists(app_name: &str) -> bool {
    Path::new(&format!("/Applications/{app_name}.app")).exists()
        || dirs::home_dir()
            .map(|h| h.join("Applications").join(format!("{app_name}.app")).exists())
            .unwrap_or(false)
}

pub fn detect_tools() -> Vec<ExternalTool> {
    let mut tools = vec![
        ExternalTool {
            id: "finder".to_string(),
            name: "访达 (Finder)".to_string(),
            kind: "file_manager".to_string(),
            available: true,
            executable: Some("open".to_string()),
        },
        ExternalTool {
            id: "terminal".to_string(),
            name: "终端 (Terminal)".to_string(),
            kind: "terminal".to_string(),
            available: true,
            executable: Some("Terminal.app".to_string()),
        },
    ];

    let mac_apps = [
        ("iterm", "iTerm2", "terminal", "iTerm"),
        ("warp", "Warp", "terminal", "Warp"),
        ("ghostty", "Ghostty", "terminal", "Ghostty"),
        ("antigravity", "Antigravity", "ide", "Antigravity"),
        ("cursor", "Cursor", "ide", "Cursor"),
        ("vscode", "Visual Studio Code", "ide", "Visual Studio Code"),
        ("idea", "IntelliJ IDEA", "ide", "IntelliJ IDEA"),
        ("webstorm", "WebStorm", "ide", "WebStorm"),
        ("zed", "Zed", "ide", "Zed"),
    ];

    for (id, name, kind, bundle) in mac_apps {
        tools.push(ExternalTool {
            id: id.to_string(),
            name: name.to_string(),
            kind: kind.to_string(),
            available: app_exists(bundle),
            executable: Some(format!("{bundle}.app")),
        });
    }

    for (id, name, bin) in [
        ("codex_cli", "Codex CLI", "codex"),
        ("claude_cli", "Claude Code", "claude"),
    ] {
        let found = which_binary(bin);
        tools.push(ExternalTool {
            id: id.to_string(),
            name: name.to_string(),
            kind: "ai_cli".to_string(),
            available: found.is_some(),
            executable: found,
        });
    }

    tools
}

pub fn open_tool(repo_path: &str, tool_id: &str, custom_command: Option<&str>) -> AppResult<()> {
    let target = Path::new(repo_path);
    if !target.exists() {
        return Err(AppError::NotFound(format!("目录不存在: {repo_path}")));
    }

    match tool_id {
        "finder" => {
            Command::new("open").arg(repo_path).spawn()?;
        }
        "terminal" => {
            Command::new("open")
                .args(["-a", "Terminal", repo_path])
                .spawn()?;
        }
        "iterm" => {
            Command::new("open")
                .args(["-a", "iTerm", repo_path])
                .spawn()?;
        }
        "warp" => {
            Command::new("open")
                .args(["-a", "Warp", repo_path])
                .spawn()?;
        }
        "ghostty" => {
            Command::new("open")
                .args(["-a", "Ghostty", repo_path])
                .spawn()?;
        }
        "antigravity" => {
            Command::new("open")
                .args(["-a", "Antigravity", repo_path])
                .spawn()?;
        }
        "cursor" => {
            Command::new("open")
                .args(["-a", "Cursor", repo_path])
                .spawn()?;
        }
        "vscode" => {
            Command::new("open")
                .args(["-a", "Visual Studio Code", repo_path])
                .spawn()?;
        }
        "idea" => {
            Command::new("open")
                .args(["-a", "IntelliJ IDEA", repo_path])
                .spawn()?;
        }
        "webstorm" => {
            Command::new("open")
                .args(["-a", "WebStorm", repo_path])
                .spawn()?;
        }
        "zed" => {
            Command::new("open")
                .args(["-a", "Zed", repo_path])
                .spawn()?;
        }
        "codex_cli" | "claude_cli" | "custom_cli" => {
            let cmd_name = match tool_id {
                "codex_cli" => "codex",
                "claude_cli" => "claude",
                _ => custom_command
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("codex"),
            };
            // Launch Terminal at repo_path via AppleScript passing safe single-quoted args
            let escaped_dir = repo_path.replace('\'', "'\\''");
            let safe_cmd: String = cmd_name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
                .collect();
            let script = format!(
                "tell application \"Terminal\"\nactivate\ndo script \"cd '{escaped_dir}' && {safe_cmd}\"\nend tell"
            );
            Command::new("osascript").args(["-e", &script]).spawn()?;
        }
        _ => {
            return Err(AppError::InvalidInput(format!("未知的外部工具: {tool_id}")));
        }
    }
    Ok(())
}
