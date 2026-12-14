use crate::error::{AppError, AppResult};
use crate::models::{
    BranchCompareFile, BranchCompareResult, CommitGraphNode, CommitGraphPage, CommitRefBadge,
};
use crate::services::git::run_git_raw;
use std::collections::HashMap;
use std::path::Path;

const GRAPH_FORMAT: &str = "%H%x1f%P%x1f%D%x1f%an%x1f%ae%x1f%aI%x1f%cI%x1f%s";

fn validate_safe_ref_arg(ref_name: &str) -> AppResult<&str> {
    let trimmed = ref_name.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.contains('\0') {
        return Err(AppError::InvalidInput(format!("无效的引用名: {ref_name}")));
    }
    Ok(trimmed)
}

pub fn parse_decorate_refs(raw: &str) -> Vec<CommitRefBadge> {
    let mut badges = Vec::new();
    for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        // Ignore GitPulse internal snapshot refs and stash refs
        if token.contains("refs/gitpulse/") || token == "refs/stash" {
            continue;
        }
        if let Some(target) = token.strip_prefix("HEAD -> ") {
            let clean = target.strip_prefix("refs/heads/").unwrap_or(target);
            badges.push(CommitRefBadge {
                name: clean.to_string(),
                short_name: clean.to_string(),
                kind: "head".to_string(),
                is_current: true,
            });
        } else if token == "HEAD" {
            badges.push(CommitRefBadge {
                name: "HEAD".to_string(),
                short_name: "HEAD".to_string(),
                kind: "head".to_string(),
                is_current: true,
            });
        } else if let Some(tag_part) = token.strip_prefix("tag: ") {
            let clean = tag_part.strip_prefix("refs/tags/").unwrap_or(tag_part);
            badges.push(CommitRefBadge {
                name: clean.to_string(),
                short_name: clean.to_string(),
                kind: "tag".to_string(),
                is_current: false,
            });
        } else if let Some(local) = token.strip_prefix("refs/heads/") {
            badges.push(CommitRefBadge {
                name: local.to_string(),
                short_name: local.to_string(),
                kind: "local".to_string(),
                is_current: false,
            });
        } else if let Some(remote) = token.strip_prefix("refs/remotes/") {
            if remote.ends_with("/HEAD") {
                continue;
            }
            let short = remote
                .split_once('/')
                .map(|(_, b)| b)
                .unwrap_or(remote)
                .to_string();
            badges.push(CommitRefBadge {
                name: remote.to_string(),
                short_name: short,
                kind: "remote".to_string(),
                is_current: false,
            });
        } else if let Some(tag) = token.strip_prefix("refs/tags/") {
            badges.push(CommitRefBadge {
                name: tag.to_string(),
                short_name: tag.to_string(),
                kind: "tag".to_string(),
                is_current: false,
            });
        }
    }
    badges
}

pub fn parse_graph_lines(stdout: &str) -> Vec<CommitGraphNode> {
    let mut nodes = Vec::new();
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split('\x1f').collect();
        if parts.len() < 8 {
            continue;
        }
        let hash = parts[0].trim().to_string();
        if hash.is_empty() {
            continue;
        }
        let short_hash = hash[..7.min(hash.len())].to_string();
        let parents: Vec<String> = parts[1]
            .split_whitespace()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        let is_merge = parents.len() > 1;
        let refs = parse_decorate_refs(parts[2]);

        nodes.push(CommitGraphNode {
            hash,
            short_hash,
            parents,
            refs,
            author_name: parts[3].to_string(),
            author_email: parts[4].to_string(),
            authored_at: parts[5].to_string(),
            committed_at: parts[6].to_string(),
            subject: parts[7].to_string(),
            is_merge,
        });
    }
    nodes
}

pub async fn load_commit_graph(
    root: &Path,
    repo_id: &str,
    repo_name: &str,
    branch_filter: Option<&str>,
    only_local: bool,
    search: Option<&str>,
    limit: usize,
    offset: usize,
) -> AppResult<CommitGraphPage> {
    let clamped_limit = limit.clamp(10, 400);
    let fetch_count = clamped_limit + 1;

    let current_branch = run_git_raw(root, &["branch", "--show-current"], 5)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| o.stdout_lossy().trim().to_string())
        .filter(|s| !s.is_empty());

    let head_oid = run_git_raw(root, &["rev-parse", "--verify", "HEAD"], 5)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| o.stdout_lossy().trim().to_string())
        .filter(|s| !s.is_empty());

    let mut args: Vec<String> = vec![
        "log".into(),
        "--topo-order".into(),
        "--decorate=full".into(),
        "--parents".into(),
        format!("--max-count={fetch_count}"),
        format!("--skip={offset}"),
        format!("--format={GRAPH_FORMAT}"),
    ];

    if let Some(q) = search.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--regexp-ignore-case".into());
        args.push("--fixed-strings".into());
        args.push(format!("--grep={q}"));
    }

    if let Some(br) = branch_filter.map(str::trim).filter(|s| !s.is_empty() && *s != "all") {
        let safe = validate_safe_ref_arg(br)?;
        args.push(safe.to_string());
    } else if only_local {
        args.push("--branches".into());
        args.push("--tags".into());
        if head_oid.is_some() {
            args.push("HEAD".into());
        }
    } else {
        // Exclude internal GitPulse snapshot refs so they never clutter the user's branch graph
        args.push("--exclude=refs/gitpulse/*".into());
        args.push("--all".into());
    }

    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = run_git_raw(root, &arg_refs, 20).await?;

    // Unborn repository has no commits yet
    if out.status_code != 0 {
        if out.stderr.contains("does not have any commits") || head_oid.is_none() {
            return Ok(CommitGraphPage {
                repository_id: repo_id.to_string(),
                repository_name: repo_name.to_string(),
                current_branch,
                head_oid,
                nodes: Vec::new(),
                has_more: false,
            });
        }
        return Err(AppError::Git(out.stderr));
    }

    let mut nodes = parse_graph_lines(&out.stdout_lossy());
    let has_more = nodes.len() > clamped_limit;
    if has_more {
        nodes.truncate(clamped_limit);
    }

    Ok(CommitGraphPage {
        repository_id: repo_id.to_string(),
        repository_name: repo_name.to_string(),
        current_branch,
        head_oid,
        nodes,
        has_more,
    })
}

pub async fn compare_branches(
    root: &Path,
    base_ref: &str,
    target_ref: &str,
) -> AppResult<BranchCompareResult> {
    let base = validate_safe_ref_arg(base_ref)?;
    let target = validate_safe_ref_arg(target_ref)?;

    let merge_base = run_git_raw(root, &["merge-base", base, target], 10)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| o.stdout_lossy().trim().to_string())
        .filter(|s| !s.is_empty());

    let range_triple = format!("{base}...{target}");
    let range_double = format!("{base}..{target}");

    let counts_out = run_git_raw(
        root,
        &["rev-list", "--left-right", "--count", &range_triple],
        10,
    )
    .await?;
    let (behind_count, ahead_count) = if counts_out.status_code == 0 {
        let mut parts = counts_out.stdout_lossy();
        let nums: Vec<i64> = parts
            .split_whitespace()
            .filter_map(|s| s.parse::<i64>().ok())
            .collect();
        parts.clear();
        if nums.len() >= 2 {
            (nums[0], nums[1])
        } else {
            (0, 0)
        }
    } else {
        (0, 0)
    };

    let fmt_arg = format!("--format={GRAPH_FORMAT}");
    let commits_out = run_git_raw(
        root,
        &[
            "log",
            "--topo-order",
            "--decorate=full",
            "--parents",
            "-n",
            "100",
            &fmt_arg,
            &range_double,
        ],
        15,
    )
    .await?;
    let commits = if commits_out.status_code == 0 {
        parse_graph_lines(&commits_out.stdout_lossy())
    } else {
        Vec::new()
    };

    let status_out = run_git_raw(root, &["diff", "--name-status", &range_triple], 15).await?;
    let mut status_map: HashMap<String, String> = HashMap::new();
    if status_out.status_code == 0 {
        for line in status_out.stdout_lossy().lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() >= 2 {
                let code = cols[0].chars().next().unwrap_or('M').to_string();
                let path = cols.last().copied().unwrap_or("").to_string();
                if !path.is_empty() {
                    status_map.insert(path, code);
                }
            }
        }
    }

    let numstat_out = run_git_raw(root, &["diff", "--numstat", &range_triple], 15).await?;
    let mut files = Vec::new();
    if numstat_out.status_code == 0 {
        for line in numstat_out.stdout_lossy().lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() >= 3 {
                let insertions = cols[0].parse::<i64>().unwrap_or(0);
                let deletions = cols[1].parse::<i64>().unwrap_or(0);
                let path = cols[2].to_string();
                let status = status_map
                    .get(&path)
                    .cloned()
                    .unwrap_or_else(|| "M".to_string());
                files.push(BranchCompareFile {
                    path,
                    status,
                    insertions,
                    deletions,
                });
            }
        }
    }

    Ok(BranchCompareResult {
        base_ref: base.to_string(),
        target_ref: target.to_string(),
        merge_base,
        ahead_count,
        behind_count,
        commits,
        files,
    })
}
