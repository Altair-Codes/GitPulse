use crate::models::RepoType;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct DiscoveredRepo {
    pub path: PathBuf,
    pub hint_type: RepoType,
}

#[derive(Debug, Default)]
pub struct DiscoveryReport {
    pub discovered: Vec<DiscoveredRepo>,
    pub scanned_dirs: usize,
    pub skipped_inaccessible: usize,
}

fn is_bare_git_dir(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name == ".git" {
        return false;
    }
    let head = dir.join("HEAD");
    let objects = dir.join("objects");
    let refs = dir.join("refs");
    head.is_file() && objects.is_dir() && refs.is_dir()
}

pub fn discover_repositories_in_paths<F>(
    roots: &[(String, usize)],
    exclusions: &[String],
    mut on_progress: F,
) -> DiscoveryReport
where
    F: FnMut(usize, usize, &Path),
{
    let mut exclusion_names: HashSet<String> = HashSet::new();
    let mut exclusion_paths: HashSet<String> = HashSet::new();
    for raw in exclusions {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.contains('/') || trimmed.contains('\\') {
            let norm = crate::platform::normalize_path(Path::new(trimmed))
                .to_string_lossy()
                .trim_end_matches(['/', '\\'])
                .to_lowercase();
            if !norm.is_empty() {
                exclusion_paths.insert(norm);
            }
        } else {
            exclusion_names.insert(trimmed.to_lowercase());
        }
    }
    let mut seen_paths: HashSet<PathBuf> = HashSet::new();
    let mut report = DiscoveryReport::default();

    for (root_str, max_depth) in roots {
        let root = PathBuf::from(root_str);
        if !root.exists() {
            continue;
        }

        let mut iter = WalkDir::new(&root)
            .follow_links(false)
            .max_depth(*max_depth)
            .into_iter();

        while let Some(entry_res) = iter.next() {
            let entry = match entry_res {
                Ok(e) => e,
                Err(err) => {
                    if err
                        .io_error()
                        .map(|io| io.kind() == std::io::ErrorKind::PermissionDenied)
                        .unwrap_or(false)
                    {
                        report.skipped_inaccessible += 1;
                    }
                    continue;
                }
            };

            if !entry.file_type().is_dir() {
                continue;
            }

            let path = entry.path();
            let dir_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_lowercase();

            // Skip `.git` internals (also prevents scanning `.git/modules` twice unless discovered via submodule `.git` file)
            if dir_name == ".git" || exclusion_names.contains(&dir_name) {
                iter.skip_current_dir();
                continue;
            }

            if !exclusion_paths.is_empty() {
                let norm_path = crate::platform::normalize_path(path)
                    .to_string_lossy()
                    .trim_end_matches(['/', '\\'])
                    .to_lowercase();
                if exclusion_paths.contains(&norm_path) {
                    iter.skip_current_dir();
                    continue;
                }
            }

            // Skip macOS `.app` bundles and similar package dirs
            if dir_name.ends_with(".app") || dir_name.ends_with(".framework") {
                iter.skip_current_dir();
                continue;
            }

            report.scanned_dirs += 1;

            let dot_git = path.join(".git");
            if dot_git.is_dir() || dot_git.is_file() {
                let canon = crate::platform::normalize_path(path);
                if seen_paths.insert(canon.clone()) {
                    let is_nested = entry.depth() > 0 && has_git_ancestor(path, &root);
                    let hint_type = if dot_git.is_file() {
                        RepoType::Worktree
                    } else if is_nested {
                        RepoType::Nested
                    } else {
                        RepoType::Normal
                    };
                    report.discovered.push(DiscoveredRepo {
                        path: canon,
                        hint_type,
                    });
                }
            } else if is_bare_git_dir(path) {
                let canon = crate::platform::normalize_path(path);
                if seen_paths.insert(canon.clone()) {
                    report.discovered.push(DiscoveredRepo {
                        path: canon,
                        hint_type: RepoType::Bare,
                    });
                }
                // Bare repo internals (objects/refs) don't contain nested repos
                iter.skip_current_dir();
            }

            if report.scanned_dirs % 40 == 0 {
                on_progress(report.scanned_dirs, report.discovered.len(), path);
            }
        }
    }

    report
}

fn has_git_ancestor(path: &Path, scan_root: &Path) -> bool {
    let mut cur = path.parent();
    while let Some(parent) = cur {
        if parent.join(".git").exists() {
            return true;
        }
        if parent == scan_root {
            break;
        }
        cur = parent.parent();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use tempfile::TempDir;

    fn run_git_sync(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .current_dir(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "tester@example.com")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "tester@example.com")
            .output()
            .expect("spawn git");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn discovers_normal_worktree_bare_nested_and_unborn_repos() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        // 1. Normal repo with 1 commit + nested repo + worktree
        let main_repo = root.join("alpha");
        std::fs::create_dir_all(&main_repo).unwrap();
        run_git_sync(&main_repo, &["init", "-b", "main"]);
        std::fs::write(main_repo.join("README.md"), "hello").unwrap();
        run_git_sync(&main_repo, &["add", "."]);
        run_git_sync(&main_repo, &["commit", "-m", "init"]);

        // Worktree inside root
        let wt_dir = root.join("alpha-wt");
        run_git_sync(
            &main_repo,
            &[
                "worktree",
                "add",
                wt_dir.to_str().unwrap(),
                "-b",
                "codex/wt",
            ],
        );

        // Nested repo inside alpha
        let nested_repo = main_repo.join("packages").join("nested-lib");
        std::fs::create_dir_all(&nested_repo).unwrap();
        run_git_sync(&nested_repo, &["init", "-b", "main"]);

        // Excluded dir should be ignored
        let ignored = root.join("node_modules").join("fake-pkg");
        std::fs::create_dir_all(&ignored).unwrap();
        run_git_sync(&ignored, &["init"]);

        // 2. Bare repo
        let bare_repo = root.join("mirror.git");
        std::fs::create_dir_all(&bare_repo).unwrap();
        run_git_sync(&bare_repo, &["init", "--bare"]);

        // 3. Unborn repo
        let unborn_repo = root.join("unborn");
        std::fs::create_dir_all(&unborn_repo).unwrap();
        run_git_sync(&unborn_repo, &["init"]);

        let report = discover_repositories_in_paths(
            &[(root.to_string_lossy().to_string(), 6)],
            &["node_modules".to_string()],
            |_, _, _| {},
        );

        assert_eq!(report.discovered.len(), 5);
        assert!(report
            .discovered
            .iter()
            .any(|d| d.path.ends_with("alpha") && d.hint_type == RepoType::Normal));
        assert!(report
            .discovered
            .iter()
            .any(|d| d.path.ends_with("alpha-wt") && d.hint_type == RepoType::Worktree));
        assert!(report
            .discovered
            .iter()
            .any(|d| d.path.ends_with("nested-lib") && d.hint_type == RepoType::Nested));
        assert!(report
            .discovered
            .iter()
            .any(|d| d.path.ends_with("mirror.git") && d.hint_type == RepoType::Bare));
        assert!(report
            .discovered
            .iter()
            .any(|d| d.path.ends_with("unborn")));
    }
}
