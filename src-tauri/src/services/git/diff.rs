use crate::error::{AppError, AppResult};
use crate::models::{CommitGraphNode, DiffHunk, RichDiffPayload};
use crate::services::git::graph::parse_graph_lines;
use crate::services::git::{run_git_raw, validate_relative_path};
use std::path::Path;

const MAX_DIFF_BYTES: usize = 256 * 1024;

pub fn parse_unified_diff_hunks(diff_text: &str) -> Vec<DiffHunk> {
    let mut hunks = Vec::new();
    let lines: Vec<&str> = diff_text.lines().collect();
    let mut i = 0usize;
    let mut file_header_lines: Vec<String> = Vec::new();

    while i < lines.len() {
        let line = lines[i];
        if line.starts_with("diff --git ") {
            file_header_lines.clear();
            file_header_lines.push(line.to_string());
            i += 1;
            while i < lines.len()
                && !lines[i].starts_with("@@ ")
                && !lines[i].starts_with("diff --git ")
            {
                file_header_lines.push(lines[i].to_string());
                i += 1;
            }
            continue;
        }

        if line.starts_with("@@ ") {
            let header = line.to_string();
            let (old_start, old_lines, new_start, new_lines) = parse_hunk_header(&header);
            let mut hunk_lines: Vec<String> = vec![header.clone()];
            i += 1;
            while i < lines.len()
                && !lines[i].starts_with("@@ ")
                && !lines[i].starts_with("diff --git ")
            {
                hunk_lines.push(lines[i].to_string());
                i += 1;
            }
            let mut patch = String::new();
            for h in &file_header_lines {
                patch.push_str(h);
                patch.push('\n');
            }
            for hl in &hunk_lines {
                patch.push_str(hl);
                patch.push('\n');
            }
            hunks.push(DiffHunk {
                header,
                old_start,
                old_lines,
                new_start,
                new_lines,
                patch,
                lines: hunk_lines,
            });
            continue;
        }
        i += 1;
    }

    hunks
}

fn parse_hunk_header(header: &str) -> (i64, i64, i64, i64) {
    // Example: @@ -12,6 +12,9 @@ fn foo()
    let mut old_start = 1;
    let mut old_lines = 0;
    let mut new_start = 1;
    let mut new_lines = 0;
    let parts: Vec<&str> = header.split_whitespace().collect();
    if parts.len() >= 3 {
        if let Some(old_spec) = parts[1].strip_prefix('-') {
            let mut nums = old_spec.split(',');
            old_start = nums.next().and_then(|s| s.parse().ok()).unwrap_or(1);
            old_lines = nums.next().and_then(|s| s.parse().ok()).unwrap_or(1);
        }
        if let Some(new_spec) = parts[2].strip_prefix('+') {
            let mut nums = new_spec.split(',');
            new_start = nums.next().and_then(|s| s.parse().ok()).unwrap_or(1);
            new_lines = nums.next().and_then(|s| s.parse().ok()).unwrap_or(1);
        }
    }
    (old_start, old_lines, new_start, new_lines)
}

fn build_rich_diff(title: String, file_path: Option<String>, raw: &[u8]) -> RichDiffPayload {
    let truncated = raw.len() > MAX_DIFF_BYTES;
    let slice = if truncated {
        &raw[..MAX_DIFF_BYTES]
    } else {
        raw
    };
    let diff_text = String::from_utf8_lossy(slice).to_string();
    let hunks = if truncated {
        Vec::new()
    } else {
        parse_unified_diff_hunks(&diff_text)
    };
    RichDiffPayload {
        title,
        file_path,
        diff_text,
        truncated,
        hunks,
    }
}

pub async fn get_workspace_file_diff(
    root: &Path,
    file_path: &str,
    staged: bool,
) -> AppResult<RichDiffPayload> {
    validate_relative_path(file_path)?;
    let args: Vec<&str> = if staged {
        vec!["diff", "--cached", "--patch", "--unified=3", "--", file_path]
    } else {
        vec!["diff", "--patch", "--unified=3", "--", file_path]
    };

    let out = run_git_raw(root, &args, 15).await?;
    if out.status_code == 0 && !out.stdout.is_empty() {
        return Ok(build_rich_diff(
            if staged {
                format!("已暂存差异 · {file_path}")
            } else {
                format!("工作区差异 · {file_path}")
            },
            Some(file_path.to_string()),
            &out.stdout,
        ));
    }

    // If unstaged diff is empty, check if the file is untracked and render its content as addition diff
    if !staged {
        let full_path = root.join(file_path);
        if full_path.is_file() {
            let no_idx = run_git_raw(
                root,
                &["diff", "--no-index", "--patch", "--unified=3", "--", "/dev/null", file_path],
                10,
            )
            .await?;
            // git diff --no-index returns 1 when files differ
            if !no_idx.stdout.is_empty() {
                return Ok(build_rich_diff(
                    format!("新增未跟踪文件 · {file_path}"),
                    Some(file_path.to_string()),
                    &no_idx.stdout,
                ));
            }
        }
    }

    Ok(RichDiffPayload {
        title: format!("工作区差异 · {file_path}"),
        file_path: Some(file_path.to_string()),
        diff_text: String::new(),
        truncated: false,
        hunks: Vec::new(),
    })
}

pub async fn get_range_diff(
    root: &Path,
    base_ref: &str,
    target_ref: &str,
    file_path: Option<&str>,
) -> AppResult<RichDiffPayload> {
    let base = base_ref.trim();
    let target = target_ref.trim();
    if base.is_empty() || base.starts_with('-') || target.is_empty() || target.starts_with('-') {
        return Err(AppError::InvalidInput("无效的对比引用".to_string()));
    }
    if let Some(fp) = file_path.filter(|s| !s.is_empty()) {
        validate_relative_path(fp)?;
    }

    let range = format!("{base}...{target}");
    let mut args = vec!["diff", "--patch", "--unified=3", &range];
    if let Some(fp) = file_path.filter(|s| !s.is_empty()) {
        args.push("--");
        args.push(fp);
    }
    let out = run_git_raw(root, &args, 20).await?;
    if out.status_code != 0 {
        return Err(AppError::Git(out.stderr));
    }

    Ok(build_rich_diff(
        format!("{base} ... {target}"),
        file_path.map(str::to_string),
        &out.stdout,
    ))
}

pub async fn get_file_history(
    root: &Path,
    file_path: &str,
    limit: usize,
) -> AppResult<Vec<CommitGraphNode>> {
    validate_relative_path(file_path)?;
    let clamped = limit.clamp(1, 120).to_string();
    let out = run_git_raw(
        root,
        &[
            "log",
            "--follow",
            "--decorate=full",
            "--parents",
            "-n",
            &clamped,
            "--format=%H%x1f%P%x1f%D%x1f%an%x1f%ae%x1f%aI%x1f%cI%x1f%s",
            "--",
            file_path,
        ],
        15,
    )
    .await?;
    if out.status_code != 0 {
        return Err(AppError::Git(out.stderr));
    }
    Ok(parse_graph_lines(&out.stdout_lossy()))
}
