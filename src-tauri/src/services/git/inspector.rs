use crate::database::branches::{UpsertBranchInput, UpsertWorktreeInput};
use crate::database::commits::{UpsertCommitInput, UpsertGitEventInput};
use crate::database::repositories::{UpsertRepoInput, UpsertStatusInput};
use crate::error::AppResult;
use crate::models::RepoType;
use crate::services::git::parser::{
    parse_branches, parse_commits_with_numstat, parse_numstat, parse_reflog,
    parse_status_porcelain_v2, parse_worktrees, recompute_commit_metrics, to_upsert_worktrees,
    ParsedStatus,
};
use crate::services::git::{
    detect_remote_platform, run_git_checked, run_git_raw, sanitize_remote_url,
};
use chrono::{DateTime, Utc};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub struct RepoSnapshot {
    pub repo: UpsertRepoInput,
    pub status: UpsertStatusInput,
    pub branches: Vec<UpsertBranchInput>,
    pub commits: Vec<UpsertCommitInput>,
    pub worktrees: Vec<UpsertWorktreeInput>,
    pub events: Vec<UpsertGitEventInput>,
}

fn canonicalize_path(p: &Path) -> PathBuf {
    crate::platform::normalize_path(p)
}

fn resolve_git_path(base: &Path, raw: &str) -> PathBuf {
    let candidate = Path::new(raw.trim());
    if candidate.is_absolute() {
        canonicalize_path(candidate)
    } else {
        canonicalize_path(&base.join(candidate))
    }
}

pub(crate) fn file_mtime_rfc3339(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let dt: DateTime<Utc> = modified.into();
    Some(dt.to_rfc3339())
}

pub async fn inspect_repository(
    candidate_path: &Path,
    hint_type: Option<RepoType>,
) -> AppResult<RepoSnapshot> {
    inspect_repository_with_options(candidate_path, hint_type, 5).await
}

pub async fn inspect_repository_with_options(
    candidate_path: &Path,
    hint_type: Option<RepoType>,
    max_merge_diffs: usize,
) -> AppResult<RepoSnapshot> {
    let abs_candidate = canonicalize_path(candidate_path);

    // Combine 3 rev-parse queries into 1 subprocess call
    let (is_bare, git_dir, common_git_dir) = match run_git_checked(
        &abs_candidate,
        &[
            "rev-parse",
            "--is-bare-repository",
            "--absolute-git-dir",
            "--git-common-dir",
        ],
        8,
    )
    .await
    {
        Ok(out) => {
            let text = out.stdout_lossy();
            let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            if lines.len() >= 3 {
                (
                    lines[0] == "true",
                    resolve_git_path(&abs_candidate, lines[1]),
                    resolve_git_path(&abs_candidate, lines[2]),
                )
            } else {
                let is_bare_out = run_git_checked(&abs_candidate, &["rev-parse", "--is-bare-repository"], 8).await?;
                let git_dir_out = run_git_checked(&abs_candidate, &["rev-parse", "--absolute-git-dir"], 8).await?;
                let common_dir_out = run_git_checked(&abs_candidate, &["rev-parse", "--git-common-dir"], 8).await?;
                (
                    is_bare_out.stdout_lossy().trim() == "true",
                    resolve_git_path(&abs_candidate, &git_dir_out.stdout_lossy()),
                    resolve_git_path(&abs_candidate, &common_dir_out.stdout_lossy()),
                )
            }
        }
        Err(e) => return Err(e),
    };

    let root_path = if is_bare {
        abs_candidate.clone()
    } else {
        match run_git_checked(&abs_candidate, &["rev-parse", "--show-toplevel"], 8).await {
            Ok(top) => resolve_git_path(&abs_candidate, &top.stdout_lossy()),
            Err(_) => abs_candidate.clone(),
        }
    };

    // Determine repo type accurately
    let dot_git_path = root_path.join(".git");
    let mut repo_type = if is_bare {
        RepoType::Bare
    } else if git_dir != common_git_dir {
        RepoType::Worktree
    } else if dot_git_path.is_file() {
        // A `.git` file pointing into `.git/modules/...` belongs to a submodule
        if git_dir.to_string_lossy().contains("modules") {
            RepoType::Submodule
        } else {
            RepoType::Worktree
        }
    } else {
        hint_type.unwrap_or(RepoType::Normal)
    };

    // Remote URL (sanitized)
    let remote_url_sanitized = run_git_raw(&root_path, &["remote", "get-url", "origin"], 5)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| sanitize_remote_url(&o.stdout_lossy()))
        .filter(|s| !s.is_empty());

    // Workspace & branch status (bare repos don't support working tree status)
    let mut parsed_status = if is_bare {
        ParsedStatus::default()
    } else {
        let status_out = run_git_raw(
            &root_path,
            &["--no-optional-locks", "status", "--porcelain=v2", "--branch", "-z"],
            12,
        )
        .await?;
        if status_out.status_code == 0 {
            parse_status_porcelain_v2(&status_out.stdout)
        } else {
            ParsedStatus::default()
        }
    };

    // Branches
    let branches_out = run_git_raw(
        &root_path,
        &[
            "for-each-ref",
            "--format=%(refname)%1f%(refname:short)%1f%(HEAD)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(objectname:short)%1f%(committerdate:iso-strict)%1f%(subject)",
            "refs/heads",
            "refs/remotes",
        ],
        10,
    )
    .await?;
    let branches = if branches_out.status_code == 0 {
        parse_branches(&branches_out.stdout_lossy())
    } else {
        Vec::new()
    };

    // Commits (handle unborn repos gracefully when git log returns non-zero)
    let commits_out = run_git_raw(
        &root_path,
        &[
            "log",
            "--exclude=refs/gitpulse/*",
            "--all",
            "-n",
            "40",
            "--format=COMMIT_START%x1f%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%aI%x1f%cI%x1f%s%x1f%D",
            "--numstat",
        ],
        12,
    )
    .await?;
    let mut commits = if commits_out.status_code == 0 {
        parse_commits_with_numstat(&commits_out.stdout_lossy())
    } else {
        if !is_bare {
            repo_type = RepoType::Unborn;
        }
        Vec::new()
    };

    // Enrich up to `max_merge_diffs` merge commits with first-parent numstat (-m is REQUIRED for merge commits)
    let mut merge_diff_budget = max_merge_diffs;
    for commit in &mut commits {
        if commit.is_merge && commit.files.is_empty() && merge_diff_budget > 0 {
            merge_diff_budget -= 1;
            if let Ok(dt_out) = run_git_raw(
                &root_path,
                &[
                    "diff-tree",
                    "-m",
                    "--first-parent",
                    "--no-commit-id",
                    "--numstat",
                    "-r",
                    &commit.commit_hash,
                ],
                6,
            )
            .await
            {
                if dt_out.status_code == 0 {
                    commit.files = parse_numstat(&dt_out.stdout_lossy());
                    recompute_commit_metrics(commit);
                }
            }
        }
    }

    if is_bare && parsed_status.current_branch.is_none() {
        if let Some(head_branch) = branches.iter().find(|b| b.is_current && !b.is_remote) {
            parsed_status.current_branch = Some(head_branch.name.clone());
        } else if let Some(first_local) = branches.iter().find(|b| !b.is_remote) {
            parsed_status.current_branch = Some(first_local.name.clone());
        }
    }

    // Worktrees
    let wt_out = run_git_raw(&root_path, &["worktree", "list", "--porcelain"], 8).await?;
    let parsed_worktrees = if wt_out.status_code == 0 {
        parse_worktrees(&wt_out.stdout_lossy())
    } else {
        Vec::new()
    };

    let mut dirty_map = HashMap::new();
    let current_dirty = parsed_status.staged_count
        + parsed_status.unstaged_count
        + parsed_status.untracked_count
        + parsed_status.conflicted_count;
    dirty_map.insert(root_path.to_string_lossy().to_string(), current_dirty);
    let worktrees = to_upsert_worktrees(parsed_worktrees, &dirty_map);

    // Reflog events
    let reflog_out = run_git_raw(
        &root_path,
        &[
            "reflog",
            "--all",
            "-n",
            "25",
            "--date=iso-strict",
            "--format=%H%x1f%gd%x1f%gs",
        ],
        8,
    )
    .await?;
    let events = if reflog_out.status_code == 0 {
        parse_reflog(&reflog_out.stdout_lossy())
    } else {
        Vec::new()
    };

    // Classify commit origin (local_unpushed | remote_fetched | local_synced | imported)
    let unpushed_hashes: HashSet<String> = if !commits.is_empty() {
        match run_git_raw(
            &root_path,
            &["rev-list", "--branches", "--not", "--remotes", "--max-count=80"],
            6,
        )
        .await
        {
            Ok(out) if out.status_code == 0 => out
                .stdout_lossy()
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect(),
            _ => HashSet::new(),
        }
    } else {
        HashSet::new()
    };

    let mut local_reflog_hashes: HashSet<String> = HashSet::new();
    let mut remote_reflog_hashes: HashSet<String> = HashSet::new();
    for ev in &events {
        if let Some(ref oid) = ev.commit_hash {
            let lower = ev.summary.to_lowercase();
            if lower.starts_with("pull")
                || lower.starts_with("fetch")
                || lower.contains("fast-forward")
                || (lower.starts_with("merge ") && lower.contains('/'))
            {
                remote_reflog_hashes.insert(oid.clone());
            } else if ev.event_type == "commit"
                || ev.event_type == "amend"
                || lower.starts_with("cherry-pick")
            {
                local_reflog_hashes.insert(oid.clone());
            }
        }
    }

    for commit in &mut commits {
        commit.origin_kind = if unpushed_hashes.contains(&commit.commit_hash) {
            "local_unpushed".to_string()
        } else if remote_reflog_hashes.contains(&commit.commit_hash) {
            "remote_fetched".to_string()
        } else if local_reflog_hashes.contains(&commit.commit_hash) {
            "local_synced".to_string()
        } else {
            "imported".to_string()
        };
    }

    let remote_platform = detect_remote_platform(remote_url_sanitized.as_deref());

    // Operation state flags
    let is_merging = git_dir.join("MERGE_HEAD").exists();
    let is_rebasing = git_dir.join("REBASE_HEAD").exists()
        || git_dir.join("rebase-merge").exists()
        || git_dir.join("rebase-apply").exists();
    let is_cherry_picking = git_dir.join("CHERRY_PICK_HEAD").exists();
    let last_fetch_at = file_mtime_rfc3339(&common_git_dir.join("FETCH_HEAD"));

    // Three distinct timestamps
    let last_commit_at = commits.first().map(|c| c.committed_at.clone());
    let latest_event_at = events.first().map(|e| e.occurred_at.clone());
    let index_mtime = file_mtime_rfc3339(&git_dir.join("index"));
    let head_mtime = file_mtime_rfc3339(&git_dir.join("HEAD"));

    let last_activity_at = [
        last_commit_at.clone(),
        latest_event_at,
        head_mtime,
    ]
    .into_iter()
    .flatten()
    .max();

    let mut latest_ws_mtime = index_mtime;
    if !parsed_status.workspace_items.is_empty() {
        for item in parsed_status.workspace_items.iter().take(20) {
            if let Some(mt) = file_mtime_rfc3339(&root_path.join(&item.path)) {
                if latest_ws_mtime.as_ref().map(|cur| mt > *cur).unwrap_or(true) {
                    latest_ws_mtime = Some(mt);
                }
            }
        }
    }
    let last_modified_at = [latest_ws_mtime, last_activity_at.clone()]
        .into_iter()
        .flatten()
        .max();

    let repo_name = root_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| root_path.to_string_lossy().to_string());

    let latest_commit = commits.first();
    let repo_id = Uuid::new_v4().to_string();

    Ok(RepoSnapshot {
        repo: UpsertRepoInput {
            id: repo_id.clone(),
            name: repo_name,
            root_path: root_path.to_string_lossy().to_string(),
            git_dir: git_dir.to_string_lossy().to_string(),
            common_git_dir: common_git_dir.to_string_lossy().to_string(),
            repo_type,
            remote_url_sanitized,
            remote_platform,
            is_accessible: true,
            access_error: None,
            last_commit_at,
            last_activity_at,
            last_modified_at,
        },
        status: UpsertStatusInput {
            repository_id: repo_id,
            current_branch: parsed_status.current_branch,
            head_oid: parsed_status.head_oid,
            is_detached: parsed_status.is_detached,
            upstream_branch: parsed_status.upstream_branch,
            ahead_count: parsed_status.ahead_count,
            behind_count: parsed_status.behind_count,
            staged_count: parsed_status.staged_count,
            unstaged_count: parsed_status.unstaged_count,
            untracked_count: parsed_status.untracked_count,
            conflicted_count: parsed_status.conflicted_count,
            is_merging,
            is_rebasing,
            is_cherry_picking,
            last_fetch_at,
            latest_commit_hash: latest_commit.map(|c| c.short_hash.clone()),
            latest_commit_message: latest_commit.map(|c| c.subject.clone()),
            latest_commit_author: latest_commit.map(|c| c.author_name.clone()),
            workspace_items: parsed_status.workspace_items,
        },
        branches,
        commits,
        worktrees,
        events,
    })
}
