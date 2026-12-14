use crate::error::{AppError, AppResult};
use crate::models::{ConflictBlock, ConflictFileDetail};
use crate::services::git::{run_git_raw, validate_relative_path};
use std::path::Path;

const MAX_CONFLICT_FILE_BYTES: u64 = 2 * 1024 * 1024; // 2 MB

pub async fn list_conflict_files(root: &Path) -> AppResult<Vec<String>> {
    let out = run_git_raw(root, &["diff", "--name-only", "--diff-filter=U", "-z"], 10).await?;
    if out.status_code != 0 {
        return Ok(Vec::new());
    }
    let mut files: Vec<String> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|b| !b.is_empty())
        .map(|b| String::from_utf8_lossy(b).to_string())
        .collect();
    files.sort();
    Ok(files)
}

pub async fn get_conflict_file_detail(
    root: &Path,
    file_path: &str,
) -> AppResult<ConflictFileDetail> {
    validate_relative_path(file_path)?;
    let full = root.join(file_path);
    if !full.is_file() {
        return Err(AppError::NotFound(format!("冲突文件不存在: {file_path}")));
    }
    let meta = std::fs::metadata(&full)?;
    if meta.len() > MAX_CONFLICT_FILE_BYTES {
        return Err(AppError::InvalidInput(format!(
            "文件体积超过 2 MB（{} 字节），建议使用外部 IDE 处理冲突",
            meta.len()
        )));
    }

    let raw_bytes = std::fs::read(&full)?;
    let raw_content = String::from_utf8_lossy(&raw_bytes).to_string();
    let blocks = parse_conflict_blocks(&raw_content);

    let base_content = read_git_stage(root, 1, file_path).await;
    let ours_content = read_git_stage(root, 2, file_path).await;
    let theirs_content = read_git_stage(root, 3, file_path).await;

    Ok(ConflictFileDetail {
        file_path: file_path.to_string(),
        raw_content,
        base_content,
        ours_content,
        theirs_content,
        blocks,
    })
}

async fn read_git_stage(root: &Path, stage: u8, file_path: &str) -> Option<String> {
    let spec = format!(":{stage}:{file_path}");
    let out = run_git_raw(root, &["show", &spec], 8).await.ok()?;
    if out.status_code == 0 {
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        None
    }
}

pub fn parse_conflict_blocks(content: &str) -> Vec<ConflictBlock> {
    let lines: Vec<&str> = content.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        if let Some(rest) = lines[i].strip_prefix("<<<<<<<") {
            let start_line = i;
            let ours_label = rest.trim().to_string();
            let mut ours_lines = Vec::new();
            let mut base_lines: Option<Vec<&str>> = None;
            let mut theirs_lines = Vec::new();
            let mut state = 0u8; // 0 = ours, 1 = base (diff3), 2 = theirs
            let mut theirs_label = String::new();
            i += 1;
            let mut closed = false;

            while i < lines.len() {
                let line = lines[i];
                if line.starts_with("|||||||") && state == 0 {
                    state = 1;
                    base_lines = Some(Vec::new());
                } else if line.starts_with("=======") && (state == 0 || state == 1) {
                    state = 2;
                } else if let Some(t_rest) = line.strip_prefix(">>>>>>>") {
                    theirs_label = t_rest.trim().to_string();
                    closed = true;
                    break;
                } else {
                    match state {
                        0 => ours_lines.push(line),
                        1 => {
                            if let Some(ref mut bl) = base_lines {
                                bl.push(line);
                            }
                        }
                        _ => theirs_lines.push(line),
                    }
                }
                i += 1;
            }

            if closed {
                blocks.push(ConflictBlock {
                    index: blocks.len(),
                    start_line,
                    end_line: i,
                    ours_label: if ours_label.is_empty() {
                        "当前分支 (我方)".to_string()
                    } else {
                        ours_label
                    },
                    theirs_label: if theirs_label.is_empty() {
                        "传入分支 (对方)".to_string()
                    } else {
                        theirs_label
                    },
                    ours_text: ours_lines.join("\n"),
                    base_text: base_lines.map(|b| b.join("\n")),
                    theirs_text: theirs_lines.join("\n"),
                });
            }
        }
        i += 1;
    }

    blocks
}
