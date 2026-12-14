use crate::database::branches::{UpsertBranchInput, UpsertWorktreeInput};
use crate::database::commits::{UpsertCommitFileInput, UpsertCommitInput, UpsertGitEventInput};
use crate::models::WorkspaceFileItem;
use sha_helper::simple_hash;

mod sha_helper {
    pub fn simple_hash(input: &str) -> String {
        // Deterministic FNV-1a 64-bit hex fingerprint for deduplication keys
        let mut hash: u64 = 0xcbf29ce484222325;
        for b in input.as_bytes() {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        format!("{hash:016x}")
    }
}

#[derive(Debug, Default)]
pub struct ParsedStatus {
    pub head_oid: Option<String>,
    pub current_branch: Option<String>,
    pub is_detached: bool,
    pub upstream_branch: Option<String>,
    pub ahead_count: i64,
    pub behind_count: i64,
    pub staged_count: i64,
    pub unstaged_count: i64,
    pub untracked_count: i64,
    pub conflicted_count: i64,
    pub workspace_items: Vec<WorkspaceFileItem>,
}

#[derive(Debug, Default)]
pub struct ParsedWorktree {
    pub worktree_path: String,
    pub head_oid: Option<String>,
    pub branch: Option<String>,
    pub is_bare: bool,
    pub is_detached: bool,
    pub is_locked: bool,
    pub is_prunable: bool,
}

/// Detect known AI tool footprints strictly from explicit path/branch conventions.
/// Returns `None` when there is no reliable evidence (never guesses from author).
pub fn detect_agent_hint(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    if lower.contains("/.codex/worktrees")
        || lower.contains("\\.codex\\worktrees")
        || lower.starts_with("codex/")
        || lower.contains("/codex/")
    {
        return Some("Codex".to_string());
    }
    if lower.contains("/.claude/worktrees")
        || lower.contains("\\.claude\\worktrees")
        || lower.starts_with("claude/")
        || lower.contains("/claude/")
    {
        return Some("Claude Code".to_string());
    }
    if lower.contains("antigravity/") || lower.contains("/.antigravity/") {
        return Some("Antigravity".to_string());
    }
    if lower.contains("cursor/") || lower.contains("/.cursor/worktrees") {
        return Some("Cursor".to_string());
    }
    None
}

/// Parse `git --no-optional-locks status --porcelain=v2 --branch -z`
pub fn parse_status_porcelain_v2(bytes: &[u8]) -> ParsedStatus {
    let mut parsed = ParsedStatus::default();
    let entries: Vec<&[u8]> = bytes.split(|b| *b == 0).filter(|s| !s.is_empty()).collect();
    let mut idx = 0;

    while idx < entries.len() {
        let entry = String::from_utf8_lossy(entries[idx]);
        if let Some(rest) = entry.strip_prefix("# ") {
            if let Some(oid) = rest.strip_prefix("branch.oid ") {
                if oid != "(initial)" {
                    parsed.head_oid = Some(oid.trim().to_string());
                }
            } else if let Some(head) = rest.strip_prefix("branch.head ") {
                let h = head.trim();
                if h == "(detached)" {
                    parsed.is_detached = true;
                    parsed.current_branch = Some("HEAD (detached)".to_string());
                } else {
                    parsed.is_detached = false;
                    parsed.current_branch = Some(h.to_string());
                }
            } else if let Some(upstream) = rest.strip_prefix("branch.upstream ") {
                let u = upstream.trim();
                if !u.is_empty() {
                    parsed.upstream_branch = Some(u.to_string());
                }
            } else if let Some(ab) = rest.strip_prefix("branch.ab ") {
                for token in ab.split_whitespace() {
                    if let Some(a) = token.strip_prefix('+') {
                        parsed.ahead_count = a.parse::<i64>().unwrap_or(0);
                    } else if let Some(b) = token.strip_prefix('-') {
                        parsed.behind_count = b.parse::<i64>().unwrap_or(0);
                    }
                }
            }
            idx += 1;
            continue;
        }

        if let Some(path) = entry.strip_prefix("? ") {
            parsed.untracked_count += 1;
            if parsed.workspace_items.len() < 300 {
                parsed.workspace_items.push(WorkspaceFileItem {
                    path: path.to_string(),
                    state: "untracked".to_string(),
                    status_code: "??".to_string(),
                });
            }
            idx += 1;
            continue;
        }

        if entry.starts_with("1 ") {
            // Format: 1 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <path>
            let parts: Vec<&str> = entry.splitn(9, ' ').collect();
            if parts.len() == 9 {
                let xy = parts[1];
                let path = parts[8].to_string();
                classify_xy(xy, &path, &mut parsed);
            }
            idx += 1;
            continue;
        }

        if entry.starts_with("2 ") {
            // Rename/copy entry consumes an extra NUL-separated origPath entry
            let parts: Vec<&str> = entry.splitn(10, ' ').collect();
            if parts.len() == 10 {
                let xy = parts[1];
                let path = parts[9].to_string();
                classify_xy(xy, &path, &mut parsed);
            }
            idx += 2;
            continue;
        }

        if entry.starts_with("u ") {
            // Unmerged conflict: u <XY> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>
            let parts: Vec<&str> = entry.splitn(11, ' ').collect();
            if parts.len() == 11 {
                let xy = parts[1];
                let path = parts[10].to_string();
                parsed.conflicted_count += 1;
                if parsed.workspace_items.len() < 300 {
                    parsed.workspace_items.push(WorkspaceFileItem {
                        path,
                        state: "conflicted".to_string(),
                        status_code: xy.to_string(),
                    });
                }
            }
            idx += 1;
            continue;
        }

        idx += 1;
    }

    parsed
}

fn classify_xy(xy: &str, path: &str, parsed: &mut ParsedStatus) {
    let bytes = xy.as_bytes();
    let x = bytes.first().copied().unwrap_or(b'.');
    let y = bytes.get(1).copied().unwrap_or(b'.');

    if x != b'.' {
        parsed.staged_count += 1;
        if parsed.workspace_items.len() < 300 {
            parsed.workspace_items.push(WorkspaceFileItem {
                path: path.to_string(),
                state: "staged".to_string(),
                status_code: xy.to_string(),
            });
        }
    }
    if y != b'.' {
        parsed.unstaged_count += 1;
        if parsed.workspace_items.len() < 300 {
            parsed.workspace_items.push(WorkspaceFileItem {
                path: path.to_string(),
                state: "unstaged".to_string(),
                status_code: xy.to_string(),
            });
        }
    }
}

/// Parse `git for-each-ref --format="%(refname)\x1f%(refname:short)\x1f%(HEAD)\x1f%(upstream:short)\x1f%(upstream:track,nobracket)\x1f%(objectname:short)\x1f%(committerdate:iso-strict)\x1f%(subject)" refs/heads refs/remotes`
pub fn parse_branches(stdout: &str) -> Vec<UpsertBranchInput> {
    let mut branches = Vec::new();
    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\x1f').collect();
        if cols.len() < 8 {
            continue;
        }
        let full_ref = cols[0].trim();
        let short_name = cols[1].trim().to_string();
        if full_ref.ends_with("/HEAD") {
            continue;
        }
        let is_remote = full_ref.starts_with("refs/remotes/");
        let is_current = cols[2].trim() == "*";
        let upstream = {
            let u = cols[3].trim();
            if u.is_empty() { None } else { Some(u.to_string()) }
        };
        let (ahead, behind) = parse_track_text(cols[4]);
        let head_oid = {
            let h = cols[5].trim();
            if h.is_empty() { None } else { Some(h.to_string()) }
        };
        let last_commit_at = {
            let t = cols[6].trim();
            if t.is_empty() { None } else { Some(t.to_string()) }
        };
        let last_commit_subject = {
            let s = cols[7].trim();
            if s.is_empty() { None } else { Some(s.to_string()) }
        };
        let agent_hint = if !is_remote {
            detect_agent_hint(&short_name)
        } else {
            None
        };

        branches.push(UpsertBranchInput {
            name: short_name,
            is_remote,
            is_current,
            upstream,
            head_oid,
            ahead,
            behind,
            last_commit_at,
            last_commit_subject,
            agent_hint,
        });
    }
    branches
}

fn parse_track_text(track: &str) -> (i64, i64) {
    let mut ahead = 0i64;
    let mut behind = 0i64;
    for part in track.split(',') {
        let p = part.trim();
        if let Some(num) = p.strip_prefix("ahead ") {
            ahead = num.trim().parse::<i64>().unwrap_or(0);
        } else if let Some(num) = p.strip_prefix("behind ") {
            behind = num.trim().parse::<i64>().unwrap_or(0);
        }
    }
    (ahead, behind)
}

pub fn is_generated_or_lock_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/").to_lowercase();
    let file_name = normalized.rsplit('/').next().unwrap_or(&normalized);
    if matches!(
        file_name,
        "package-lock.json"
            | "pnpm-lock.yaml"
            | "yarn.lock"
            | "cargo.lock"
            | "go.sum"
            | "composer.lock"
            | "podfile.lock"
            | "gemfile.lock"
            | "poetry.lock"
            | "uv.lock"
            | "flake.lock"
    ) {
        return true;
    }

    if file_name.contains(".generated.")
        || file_name.ends_with(".min.js")
        || file_name.ends_with(".min.css")
        || file_name.ends_with(".map")
        || file_name.ends_with(".bundle.js")
        || file_name.ends_with(".pb.go")
        || file_name.ends_with(".pb.ts")
        || file_name.ends_with(".g.dart")
        || file_name.ends_with(".freezed.dart")
    {
        return true;
    }

    for seg in [
        "dist/",
        "build/",
        "vendor/",
        "node_modules/",
        "target/",
        "generated/",
        "__generated__/",
    ] {
        if normalized.starts_with(seg) || normalized.contains(&format!("/{seg}")) {
            return true;
        }
    }

    false
}

pub fn recompute_commit_metrics(commit: &mut UpsertCommitInput) {
    commit.files_changed = commit.files.len() as i64;
    commit.insertions = commit.files.iter().map(|f| f.insertions).sum();
    commit.deletions = commit.files.iter().map(|f| f.deletions).sum();
    let effective_files: Vec<&UpsertCommitFileInput> =
        commit.files.iter().filter(|f| !f.is_generated).collect();
    commit.effective_files_changed = effective_files.len() as i64;
    commit.effective_insertions = effective_files.iter().map(|f| f.insertions).sum();
    commit.effective_deletions = effective_files.iter().map(|f| f.deletions).sum();
    commit.is_outlier = (commit.effective_insertions + commit.effective_deletions) > 50_000;
}

/// Parse `git log --all -n <limit> --format="COMMIT_START\x1f%H\x1f%h\x1f%P\x1f%an\x1f%ae\x1f%aI\x1f%cI\x1f%s\x1f%D" --numstat`
pub fn parse_commits_with_numstat(stdout: &str) -> Vec<UpsertCommitInput> {
    let mut result = Vec::new();
    let mut current: Option<UpsertCommitInput> = None;

    for line in stdout.lines() {
        if let Some(header) = line.strip_prefix("COMMIT_START\x1f") {
            if let Some(mut prev) = current.take() {
                recompute_commit_metrics(&mut prev);
                result.push(prev);
            }
            let cols: Vec<&str> = header.split('\x1f').collect();
            if cols.len() >= 9 {
                let parent_hashes = cols[2].trim().to_string();
                let is_merge = parent_hashes.split_whitespace().count() > 1;
                let refs_raw = cols[8].trim();
                let branch_hint = extract_branch_from_decorations(refs_raw);
                current = Some(UpsertCommitInput {
                    commit_hash: cols[0].trim().to_string(),
                    short_hash: cols[1].trim().to_string(),
                    parent_hashes,
                    is_merge,
                    author_name: cols[3].trim().to_string(),
                    author_email: cols[4].trim().to_string(),
                    authored_at: cols[5].trim().to_string(),
                    committed_at: cols[6].trim().to_string(),
                    subject: cols[7].trim().to_string(),
                    body: String::new(),
                    branch_hint,
                    files_changed: 0,
                    insertions: 0,
                    deletions: 0,
                    effective_files_changed: 0,
                    effective_insertions: 0,
                    effective_deletions: 0,
                    is_outlier: false,
                    origin_kind: "imported".to_string(),
                    source_hint: None,
                    files: Vec::new(),
                });
            }
            continue;
        }

        if let Some(ref mut commit) = current {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            // numstat line: "<ins>\t<del>\t<path>"
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() == 3 {
                let ins = parts[0].trim().parse::<i64>().unwrap_or(0);
                let del = parts[1].trim().parse::<i64>().unwrap_or(0);
                let path = parts[2].trim().to_string();
                let is_generated = is_generated_or_lock_path(&path);
                commit.files.push(UpsertCommitFileInput {
                    file_path: path,
                    status: "M".to_string(),
                    insertions: ins,
                    deletions: del,
                    is_generated,
                });
            }
        }
    }

    if let Some(mut last) = current.take() {
        recompute_commit_metrics(&mut last);
        result.push(last);
    }

    result
}

fn extract_branch_from_decorations(decorations: &str) -> Option<String> {
    if decorations.is_empty() {
        return None;
    }
    for raw in decorations.split(',') {
        let token = raw.trim();
        if let Some(after_head) = token.strip_prefix("HEAD -> ") {
            return Some(after_head.trim().to_string());
        }
    }
    for raw in decorations.split(',') {
        let token = raw.trim();
        if token == "HEAD" || token.starts_with("tag: ") || token.contains("/HEAD") {
            continue;
        }
        return Some(token.to_string());
    }
    None
}

/// Parse `git show --format= --numstat <hash>`
pub fn parse_numstat(stdout: &str) -> Vec<UpsertCommitFileInput> {
    let mut files = Vec::new();
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() == 3 {
            let ins = parts[0].trim().parse::<i64>().unwrap_or(0);
            let del = parts[1].trim().parse::<i64>().unwrap_or(0);
            let path = parts[2].trim().to_string();
            let is_generated = is_generated_or_lock_path(&path);
            files.push(UpsertCommitFileInput {
                file_path: path,
                status: "M".to_string(),
                insertions: ins,
                deletions: del,
                is_generated,
            });
        }
    }
    files
}

/// Parse `git worktree list --porcelain`
pub fn parse_worktrees(stdout: &str) -> Vec<ParsedWorktree> {
    let mut result = Vec::new();
    let mut current: Option<ParsedWorktree> = None;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if let Some(wt) = current.take() {
                if !wt.worktree_path.is_empty() {
                    result.push(wt);
                }
            }
            continue;
        }

        if let Some(path) = trimmed.strip_prefix("worktree ") {
            if let Some(wt) = current.take() {
                if !wt.worktree_path.is_empty() {
                    result.push(wt);
                }
            }
            current = Some(ParsedWorktree {
                worktree_path: path.to_string(),
                ..Default::default()
            });
        } else if let Some(ref mut wt) = current {
            if let Some(oid) = trimmed.strip_prefix("HEAD ") {
                wt.head_oid = Some(oid.to_string());
            } else if let Some(branch_ref) = trimmed.strip_prefix("branch ") {
                let short = branch_ref
                    .strip_prefix("refs/heads/")
                    .unwrap_or(branch_ref)
                    .to_string();
                wt.branch = Some(short);
            } else if trimmed == "bare" {
                wt.is_bare = true;
            } else if trimmed == "detached" {
                wt.is_detached = true;
            } else if trimmed == "locked" || trimmed.starts_with("locked ") {
                wt.is_locked = true;
            } else if trimmed == "prunable" || trimmed.starts_with("prunable ") {
                wt.is_prunable = true;
            }
        }
    }

    if let Some(wt) = current.take() {
        if !wt.worktree_path.is_empty() {
            result.push(wt);
        }
    }

    result
}

pub fn to_upsert_worktrees(
    parsed: Vec<ParsedWorktree>,
    dirty_map: &std::collections::HashMap<String, i64>,
) -> Vec<UpsertWorktreeInput> {
    parsed
        .into_iter()
        .enumerate()
        .map(|(idx, wt)| {
            let dirty_count = dirty_map.get(&wt.worktree_path).copied().unwrap_or(0);
            let agent_hint = detect_agent_hint(&wt.worktree_path)
                .or_else(|| wt.branch.as_deref().and_then(detect_agent_hint));
            UpsertWorktreeInput {
                worktree_path: wt.worktree_path,
                branch: wt.branch,
                head_oid: wt.head_oid,
                is_main: idx == 0,
                is_detached: wt.is_detached,
                is_bare: wt.is_bare,
                is_locked: wt.is_locked,
                is_prunable: wt.is_prunable,
                dirty_count,
                agent_hint,
            }
        })
        .collect()
}

/// Parse `git reflog -n 30 --date=iso-strict --format="%H\x1f%gd\x1f%gs"`
pub fn parse_reflog(stdout: &str) -> Vec<UpsertGitEventInput> {
    let mut events = Vec::new();
    for line in stdout.lines() {
        let cols: Vec<&str> = line.split('\x1f').collect();
        if cols.len() < 3 {
            continue;
        }
        let oid = cols[0].trim();
        let selector = cols[1].trim(); // e.g. HEAD@{2026-12-13T10:30:00+08:00}
        let summary = cols[2].trim();

        let occurred_at = extract_reflog_timestamp(selector)
            .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
        let ref_name = selector.split('@').next().map(|s| s.to_string());
        let lower = summary.to_lowercase();
        let event_type = if lower.starts_with("commit (amend)") {
            "amend"
        } else if lower.starts_with("commit") {
            "commit"
        } else if lower.starts_with("checkout:") {
            "checkout"
        } else if lower.starts_with("merge") {
            "merge"
        } else if lower.starts_with("rebase") {
            "rebase"
        } else if lower.starts_with("reset:") {
            "reset"
        } else if lower.starts_with("branch:") {
            "branch_create"
        } else {
            "other"
        };

        let dedupe_key = simple_hash(&format!("{oid}|{occurred_at}|{summary}"));
        events.push(UpsertGitEventInput {
            event_type: event_type.to_string(),
            ref_name,
            commit_hash: Some(oid.to_string()),
            summary: summary.to_string(),
            occurred_at,
            dedupe_key,
        });
    }
    events
}

fn extract_reflog_timestamp(selector: &str) -> Option<String> {
    let start = selector.find("@{")?;
    let rest = &selector[start + 2..];
    let end = rest.find('}')?;
    let inside = &rest[..end];
    // Verify it starts with a year digit
    if inside.chars().next()?.is_ascii_digit() {
        Some(inside.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_porcelain_v2_status_with_branch_and_dirty_files() {
        let raw = b"# branch.oid 8a92c1f000000000000000000000000000000000\0\
# branch.head main\0\
# branch.upstream origin/main\0\
# branch.ab +2 -1\0\
1 M. N... 100644 100644 100644 aaa bbb src/main.rs\0\
1 .M N... 100644 100644 100644 aaa bbb src/lib.rs\0\
2 R. N... 100644 100644 100644 aaa bbb R100 new_name.rs\0old_name.rs\0\
u UU N... 100644 100644 100644 100644 aaa bbb ccc conflict.rs\0\
? untracked.txt\0";

        let st = parse_status_porcelain_v2(raw);
        assert_eq!(st.current_branch.as_deref(), Some("main"));
        assert_eq!(st.upstream_branch.as_deref(), Some("origin/main"));
        assert_eq!(st.ahead_count, 2);
        assert_eq!(st.behind_count, 1);
        assert!(!st.is_detached);
        assert_eq!(st.staged_count, 2);
        assert_eq!(st.unstaged_count, 1);
        assert_eq!(st.conflicted_count, 1);
        assert_eq!(st.untracked_count, 1);
        assert_eq!(st.workspace_items.len(), 5);
    }

    #[test]
    fn parses_for_each_ref_branches() {
        let sample = "refs/heads/main\x1fmain\x1f*\x1forigin/main\x1fahead 2\x1f8a92c1f\x1f2026-12-13T10:32:15+08:00\x1ffeat: scheduler\n\
refs/heads/codex/fix-ui\x1fcodex/fix-ui\x1f \x1f\x1f\x1ff73a62b\x1f2026-12-13T09:10:00+08:00\x1ffix: layout\n\
refs/remotes/origin/HEAD\x1forigin/HEAD\x1f \x1f\x1f\x1f8a92c1f\x1f2026-12-13T10:00:00+08:00\x1fignored\n";
        let branches = parse_branches(sample);
        assert_eq!(branches.len(), 2);
        assert!(branches[0].is_current);
        assert_eq!(branches[0].ahead, 2);
        assert_eq!(branches[0].behind, 0);
        assert_eq!(branches[1].agent_hint.as_deref(), Some("Codex"));
    }

    #[test]
    fn parses_worktrees_porcelain() {
        let sample = "worktree /Users/dev/repo\nHEAD 1111111\nbranch refs/heads/main\n\n\
worktree /Users/dev/.codex/worktrees/ab12/repo\nHEAD 2222222\nbranch refs/heads/codex/feature\nlocked\n\n";
        let parsed = parse_worktrees(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1].branch.as_deref(), Some("codex/feature"));
        assert!(parsed[1].is_locked);
        let upserts = to_upsert_worktrees(parsed, &Default::default());
        assert!(upserts[0].is_main);
        assert!(!upserts[1].is_main);
        assert_eq!(upserts[1].agent_hint.as_deref(), Some("Codex"));
    }

    #[test]
    fn parses_commits_with_numstat_and_reflog() {
        let log = "COMMIT_START\x1f1111111111111111\x1f1111111\x1f0000000\x1fAlice\x1falice@x.com\x1f2026-12-13T10:00:00+08:00\x1f2026-12-13T10:01:00+08:00\x1ffeat: test\x1fHEAD -> main, origin/main\n\
12\t3\tsrc/app.ts\n\
5\t0\tREADME.md\n\
2400\t12\tpackage-lock.json\n";
        let commits = parse_commits_with_numstat(log);
        assert_eq!(commits.len(), 1);
        assert!(!commits[0].is_merge);
        assert_eq!(commits[0].files_changed, 3);
        assert_eq!(commits[0].insertions, 2417);
        assert_eq!(commits[0].effective_files_changed, 2);
        assert_eq!(commits[0].effective_insertions, 17);
        assert_eq!(commits[0].effective_deletions, 3);
        assert_eq!(commits[0].branch_hint.as_deref(), Some("main"));
        assert!(commits[0].files[2].is_generated);

        let reflog = "1111111\x1fHEAD@{2026-12-13T10:01:00+08:00}\x1fcommit: feat: test\n\
2222222\x1fHEAD@{2026-12-13T09:50:00+08:00}\x1fcheckout: moving from dev to main\n";
        let events = parse_reflog(reflog);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].event_type, "commit");
        assert_eq!(events[1].event_type, "checkout");
    }
}
