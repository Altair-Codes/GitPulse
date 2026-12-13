use crate::error::{AppError, AppResult};
use crate::models::ExternalTool;
use crate::platform::which_binary;
use std::path::Path;
use std::process::Command;

pub fn detect_tools() -> Vec<ExternalTool> {
    let mut tools = vec![
        ExternalTool {
            id: "explorer".to_string(),
            name: "文件资源管理器".to_string(),
            kind: "file_manager".to_string(),
            available: true,
            executable: Some("explorer.exe".to_string()),
        },
        ExternalTool {
            id: "wt".to_string(),
            name: "Windows Terminal".to_string(),
            kind: "terminal".to_string(),
            available: which_binary("wt").is_some(),
            executable: which_binary("wt"),
        },
        ExternalTool {
            id: "powershell".to_string(),
            name: "PowerShell".to_string(),
            kind: "terminal".to_string(),
            available: true,
            executable: Some("powershell.exe".to_string()),
        },
    ];

    for (id, name, kind, bin) in [
        ("vscode", "Visual Studio Code", "ide", "code"),
        ("cursor", "Cursor", "ide", "cursor"),
        ("antigravity", "Antigravity", "ide", "antigravity"),
        ("idea", "IntelliJ IDEA", "ide", "idea64"),
        ("codex_cli", "Codex CLI", "ai_cli", "codex"),
        ("claude_cli", "Claude Code", "ai_cli", "claude"),
    ] {
        let exe = which_binary(bin);
        tools.push(ExternalTool {
            id: id.to_string(),
            name: name.to_string(),
            kind: kind.to_string(),
            available: exe.is_some(),
            executable: exe,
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
        "explorer" => {
            Command::new("explorer.exe").arg(repo_path).spawn()?;
        }
        "wt" => {
            Command::new("wt.exe").args(["-d", repo_path]).spawn()?;
        }
        "powershell" => {
            Command::new("cmd.exe")
                .args(["/C", "start", "powershell.exe", "-NoExit"])
                .current_dir(repo_path)
                .spawn()?;
        }
        "vscode" => {
            Command::new("cmd.exe")
                .args(["/C", "code", repo_path])
                .spawn()?;
        }
        "cursor" => {
            Command::new("cmd.exe")
                .args(["/C", "cursor", repo_path])
                .spawn()?;
        }
        "antigravity" => {
            Command::new("cmd.exe")
                .args(["/C", "antigravity", repo_path])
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
            let safe_cmd: String = cmd_name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect();
            Command::new("cmd.exe")
                .args(["/C", "start", "cmd.exe", "/K", &safe_cmd])
                .current_dir(repo_path)
                .spawn()?;
        }
        _ => {
            return Err(AppError::InvalidInput(format!("未知的外部工具: {tool_id}")));
        }
    }
    Ok(())
}
