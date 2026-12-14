use crate::database::Database;
use crate::error::AppResult;
use crate::models::{
    ClassificationApplyResult, ClassificationPreview, ClassificationPreviewItem,
    ClassificationRule, RepoListQuery, RepoSummary,
};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::Path;

struct CompiledRule {
    rule: ClassificationRule,
    regex: Option<Regex>,
}

fn compile_rules(rules: Vec<ClassificationRule>) -> Vec<CompiledRule> {
    rules
        .into_iter()
        .filter(|r| r.enabled)
        .map(|rule| {
            let regex = if rule.match_type == "name_regex" {
                Regex::new(&rule.pattern).ok()
            } else {
                None
            };
            CompiledRule { rule, regex }
        })
        .collect()
}

fn rule_matches_repo(compiled: &CompiledRule, repo: &RepoSummary) -> bool {
    let r = &compiled.rule;
    match r.match_type.as_str() {
        "path_contains" => {
            let norm_path = repo.root_path.replace('\\', "/").to_lowercase();
            let norm_pat = r.pattern.replace('\\', "/").to_lowercase();
            norm_path.contains(&norm_pat)
        }
        "name_regex" => compiled
            .regex
            .as_ref()
            .map(|re| re.is_match(&repo.name))
            .unwrap_or(false),
        "remote_contains" => repo
            .remote_url_sanitized
            .as_deref()
            .map(|u| u.to_lowercase().contains(&r.pattern.to_lowercase()))
            .unwrap_or(false),
        "marker_file" => {
            let target = Path::new(&repo.root_path).join(r.pattern.trim());
            target.exists()
        }
        _ => false,
    }
}

struct EvaluatedPlan {
    preview: ClassificationPreview,
    group_updates: Vec<(String, String)>,
    tag_updates: Vec<(String, Vec<(String, String)>)>,
}

fn evaluate_plan(db: &Database) -> AppResult<EvaluatedPlan> {
    let rules = compile_rules(db.list_classification_rules()?);
    let groups = db.list_groups()?;
    let group_names: HashMap<String, String> =
        groups.into_iter().map(|g| (g.id, g.name)).collect();

    let repos = db.list_repositories(&RepoListQuery {
        search: None,
        group_id: None,
        tag_id: None,
        status_filter: None,
        repo_type: None,
        sort_by: Some("name".to_string()),
        limit: Some(2000),
    })?;

    let mut items = Vec::with_capacity(repos.len());
    let mut group_updates = Vec::new();
    let mut tag_updates = Vec::new();
    let mut will_update_groups = 0usize;
    let mut locked_group_skips = 0usize;
    let mut will_update_tags = 0usize;

    for repo in repos {
        if repo.is_missing {
            continue;
        }
        let mut proposed_group_id: Option<String> = None;
        let mut proposed_tags: Vec<(String, String)> = Vec::new();
        let mut seen_tag_names: HashSet<String> = HashSet::new();
        let mut matched_rule_names: Vec<String> = Vec::new();

        for cr in &rules {
            if !rule_matches_repo(cr, &repo) {
                continue;
            }
            matched_rule_names.push(cr.rule.name.clone());
            if proposed_group_id.is_none() {
                if let Some(ref gid) = cr.rule.target_group_id {
                    if group_names.contains_key(gid) {
                        proposed_group_id = Some(gid.clone());
                    }
                }
            }
            if let Some(ref tname) = cr.rule.target_tag_name {
                if seen_tag_names.insert(tname.clone()) {
                    proposed_tags.push((tname.clone(), cr.rule.target_tag_color.clone()));
                }
            }
        }

        let mut group_skipped_by_lock = false;
        if let Some(ref target_gid) = proposed_group_id {
            if repo.group_locked {
                if repo.group_id.as_ref() != Some(target_gid) {
                    group_skipped_by_lock = true;
                    locked_group_skips += 1;
                }
            } else if repo.group_id.as_ref() != Some(target_gid) {
                will_update_groups += 1;
                group_updates.push((repo.id.clone(), target_gid.clone()));
            }
        }

        let current_auto_names: HashSet<&str> = repo
            .tags
            .iter()
            .filter(|t| t.source == "auto")
            .map(|t| t.name.as_str())
            .collect();
        let proposed_tag_names: Vec<String> =
            proposed_tags.iter().map(|(n, _)| n.clone()).collect();
        let proposed_auto_set: HashSet<&str> =
            proposed_tag_names.iter().map(|s| s.as_str()).collect();
        if current_auto_names != proposed_auto_set {
            will_update_tags += 1;
            tag_updates.push((repo.id.clone(), proposed_tags));
        }

        let proposed_group_name = proposed_group_id
            .as_ref()
            .and_then(|gid| group_names.get(gid).cloned());

        let has_change = group_skipped_by_lock
            || (!matched_rule_names.is_empty()
                && (proposed_group_id.as_ref() != repo.group_id.as_ref()
                    || current_auto_names != proposed_auto_set));

        if has_change {
            items.push(ClassificationPreviewItem {
                repository_id: repo.id,
                repository_name: repo.name,
                root_path: repo.root_path,
                current_group_id: repo.group_id,
                current_group_name: repo.group_name,
                proposed_group_id,
                proposed_group_name,
                group_locked: repo.group_locked,
                group_skipped_by_lock,
                current_tags: repo.tags,
                proposed_tags: proposed_tag_names,
                matched_rule_names,
            });
        }
    }

    let total_repositories = items.len();
    Ok(EvaluatedPlan {
        preview: ClassificationPreview {
            total_repositories,
            will_update_groups,
            locked_group_skips,
            will_update_tags,
            items,
        },
        group_updates,
        tag_updates,
    })
}

pub fn preview_rules(db: &Database) -> AppResult<ClassificationPreview> {
    let db_clone = db.clone();
    // Run file marker checks off caller async thread if awaited via spawn_blocking
    Ok(evaluate_plan(&db_clone)?.preview)
}

pub fn apply_rules(db: &Database) -> AppResult<ClassificationApplyResult> {
    let plan = evaluate_plan(db)?;
    db.apply_classification_updates(
        &plan.group_updates,
        &plan.tag_updates,
        plan.preview.locked_group_skips,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repositories::{UpsertRepoInput, UpsertStatusInput};
    use crate::models::{ClassificationRuleInput, RepoType};
    use tempfile::TempDir;

    #[test]
    fn classification_rules_preview_respects_group_locked_and_multi_tags() {
        let tmp = TempDir::new().unwrap();
        let locked_dir = tmp.path().join("company-project-folder").join("erp-web");
        let auto_dir = tmp.path().join("company-project-folder").join("order-h5");
        std::fs::create_dir_all(&locked_dir).unwrap();
        std::fs::create_dir_all(&auto_dir).unwrap();
        std::fs::write(auto_dir.join("package.json"), "{}").unwrap();

        let db = Database::open_in_memory().unwrap();
        let make_status = |id: &str| UpsertStatusInput {
            repository_id: id.into(),
            current_branch: Some("main".into()),
            head_oid: None,
            is_detached: false,
            upstream_branch: None,
            ahead_count: 0,
            behind_count: 0,
            staged_count: 0,
            unstaged_count: 0,
            untracked_count: 0,
            conflicted_count: 0,
            is_merging: false,
            is_rebasing: false,
            is_cherry_picking: false,
            last_fetch_at: None,
            latest_commit_hash: None,
            latest_commit_message: None,
            latest_commit_author: None,
            workspace_items: vec![],
        };

        let r_locked = db
            .upsert_repository_and_status(
                &UpsertRepoInput {
                    id: "r-locked".into(),
                    name: "erp-web".into(),
                    root_path: locked_dir.to_string_lossy().to_string(),
                    git_dir: locked_dir.join(".git").to_string_lossy().to_string(),
                    common_git_dir: locked_dir.join(".git").to_string_lossy().to_string(),
                    repo_type: RepoType::Normal,
                    remote_url_sanitized: None,
                    remote_platform: None,
                    is_accessible: true,
                    access_error: None,
                    last_commit_at: None,
                    last_activity_at: None,
                    last_modified_at: None,
                },
                &make_status("r-locked"),
            )
            .unwrap();
        db.set_repository_group(&r_locked, Some("grp-personal")).unwrap();

        let r_auto = db
            .upsert_repository_and_status(
                &UpsertRepoInput {
                    id: "r-auto".into(),
                    name: "order-h5".into(),
                    root_path: auto_dir.to_string_lossy().to_string(),
                    git_dir: auto_dir.join(".git").to_string_lossy().to_string(),
                    common_git_dir: auto_dir.join(".git").to_string_lossy().to_string(),
                    repo_type: RepoType::Normal,
                    remote_url_sanitized: None,
                    remote_platform: None,
                    is_accessible: true,
                    access_error: None,
                    last_commit_at: None,
                    last_activity_at: None,
                    last_modified_at: None,
                },
                &make_status("r-auto"),
            )
            .unwrap();

        db.save_classification_rule(&ClassificationRuleInput {
            id: None,
            name: "测试正则验证".into(),
            enabled: true,
            priority: 60,
            match_type: "name_regex".into(),
            pattern: "^order-".into(),
            target_group_id: None,
            target_tag_name: Some("订单域".into()),
            target_tag_color: Some("amber".into()),
        })
        .unwrap();

        let preview = preview_rules(&db).unwrap();
        assert_eq!(preview.locked_group_skips, 1);
        assert_eq!(preview.will_update_groups, 1);
        assert!(preview.will_update_tags >= 2);

        let res = apply_rules(&db).unwrap();
        assert_eq!(res.updated_groups, 1);
        assert_eq!(res.skipped_locked, 1);

        let locked_summary = db.get_repository_summary(&r_locked).unwrap();
        assert_eq!(locked_summary.group_id.as_deref(), Some("grp-personal"));

        let auto_summary = db.get_repository_summary(&r_auto).unwrap();
        assert_eq!(auto_summary.group_id.as_deref(), Some("grp-work"));
        let tag_names: Vec<&str> = auto_summary.tags.iter().map(|t| t.name.as_str()).collect();
        assert!(tag_names.contains(&"Node.js"));
        assert!(tag_names.contains(&"H5 移动端"));
        assert!(tag_names.contains(&"订单域"));
    }
}
