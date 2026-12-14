use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::events::EVENT_PIPELINE_PROGRESS;
use crate::models::{
    PipelinePreflightResult, PipelineProgressPayload, PipelineRepoPreflight,
    PipelineRepoRunResult, PipelineRunRecord, PipelineStageConfig, ReleasePipeline, RepoSummary,
    RepoType, SaveReleasePipelineInput,
};
use crate::services::git::parser::parse_status_porcelain_v2;
use crate::services::git::{matches_protected_branch, run_git_raw};
use crate::services::git_write::GitWriteEngine;
use crate::services::safety::SnapshotService;
use chrono::Utc;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use uuid::Uuid;

#[derive(Clone)]
pub struct PipelineService {
    pub db: Database,
    pub git_writer: GitWriteEngine,
    pub snapshots: SnapshotService,
}

async fn local_ref_exists(root: &Path, branch: &str) -> bool {
    let r = format!("refs/heads/{branch}");
    run_git_raw(root, &["rev-parse", "--verify", "--quiet", &r], 5)
        .await
        .map(|o| o.status_code == 0)
        .unwrap_or(false)
}

async fn rev_list_count(root: &Path, range: &str) -> i64 {
    run_git_raw(root, &["rev-list", "--count", range], 6)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .and_then(|o| o.stdout_lossy().trim().parse::<i64>().ok())
        .unwrap_or(0)
}

async fn upstream_for_branch(root: &Path, branch: &str) -> Option<String> {
    let spec = format!("{branch}@{{upstream}}");
    let out = run_git_raw(
        root,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", &spec],
        5,
    )
    .await
    .ok()?;
    if out.status_code != 0 {
        return None;
    }
    let val = out.stdout_lossy().trim().to_string();
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

/// Non-destructive conflict prediction via `git merge-tree --write-tree <target> <source>` (Git 2.38+).
/// Returns `(Some(has_conflict), conflicting_files)` or `(None, [])` if unsupported by older Git.
async fn predict_merge_conflicts(
    root: &Path,
    target_branch: &str,
    source_branch: &str,
) -> (Option<bool>, Vec<String>) {
    let out = match run_git_raw(
        root,
        &["merge-tree", "--write-tree", "--name-only", target_branch, source_branch],
        10,
    )
    .await
    {
        Ok(o) => o,
        Err(_) => return (None, Vec::new()),
    };

    if out.status_code == 0 {
        return (Some(false), Vec::new());
    }

    if out.status_code == 1 {
        // First line is tree OID; subsequent non-empty lines before blank line are conflicted paths
        let stdout = out.stdout_lossy();
        let mut files = Vec::new();
        for (idx, line) in stdout.lines().enumerate() {
            if idx == 0 {
                continue;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                break;
            }
            if !trimmed.starts_with("CONFLICT") && !trimmed.starts_with("Auto-merging") {
                files.push(trimmed.to_string());
            }
        }
        return (Some(true), files);
    }

    // Older Git or unrelated histories error -> degrade gracefully without blocking
    (None, Vec::new())
}

impl PipelineService {
    pub fn new(db: Database, git_writer: GitWriteEngine, snapshots: SnapshotService) -> Self {
        Self {
            db,
            git_writer,
            snapshots,
        }
    }

    pub fn list_pipelines(&self) -> AppResult<Vec<ReleasePipeline>> {
        self.db.list_release_pipelines()
    }

    pub fn save_pipeline(&self, input: &SaveReleasePipelineInput) -> AppResult<ReleasePipeline> {
        self.db.save_release_pipeline(input)
    }

    pub fn delete_pipeline(&self, pipeline_id: &str) -> AppResult<()> {
        self.db.delete_release_pipeline(pipeline_id)
    }

    pub fn list_runs(
        &self,
        pipeline_id: Option<&str>,
        limit: usize,
    ) -> AppResult<Vec<PipelineRunRecord>> {
        self.db.list_pipeline_runs(pipeline_id, limit)
    }

    /// Run a complete dry-run preflight for a pipeline stage across all bound repositories.
    pub async fn preflight_stage(
        &self,
        pipeline_id: &str,
        stage_id: &str,
        repository_ids_override: Option<Vec<String>>,
    ) -> AppResult<PipelinePreflightResult> {
        let pipeline = self.db.get_release_pipeline(pipeline_id)?;
        let stage = pipeline
            .stages
            .iter()
            .find(|s| s.id == stage_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("流水线阶段不存在: {stage_id}")))?;

        let target_ids = repository_ids_override
            .filter(|ids| !ids.is_empty())
            .unwrap_or_else(|| pipeline.repository_ids.clone());
        if target_ids.is_empty() {
            return Err(AppError::InvalidInput(
                "当前流水线尚未绑定任何仓库，请先添加目标仓库".to_string(),
            ));
        }

        let settings = self.db.get_app_settings().unwrap_or_default();
        let is_protected_target =
            matches_protected_branch(&stage.target_branch, &settings.protected_branches);

        let mut repos = Vec::new();
        for rid in &target_ids {
            if let Ok(r) = self.db.get_repository_summary(rid) {
                repos.push(r);
            }
        }

        let sem = Arc::new(Semaphore::new(4));
        let mut join_set = JoinSet::new();
        for (idx, repo) in repos.into_iter().enumerate() {
            let sem_ref = sem.clone();
            let stage_clone = stage.clone();
            join_set.spawn(async move {
                let _permit = sem_ref.acquire_owned().await;
                let item =
                    preflight_single_repo(&repo, &stage_clone, is_protected_target).await;
                (idx, item)
            });
        }

        let mut indexed = Vec::new();
        while let Some(res) = join_set.join_next().await {
            if let Ok(pair) = res {
                indexed.push(pair);
            }
        }
        indexed.sort_by_key(|(i, _)| *i);
        let items: Vec<PipelineRepoPreflight> = indexed.into_iter().map(|(_, it)| it).collect();

        let ready_count = items
            .iter()
            .filter(|i| i.readiness == "ready" || i.readiness == "warning")
            .count();
        let noop_count = items.iter().filter(|i| i.readiness == "noop").count();
        let blocked_count = items.iter().filter(|i| i.readiness == "blocked").count();
        let protected_targets = if is_protected_target && ready_count > 0 {
            vec![stage.target_branch.clone()]
        } else {
            Vec::new()
        };

        Ok(PipelinePreflightResult {
            pipeline_id: pipeline.id,
            pipeline_name: pipeline.name,
            stage,
            total_count: items.len(),
            ready_count,
            noop_count,
            blocked_count,
            requires_protected_confirm: is_protected_target && ready_count > 0,
            protected_targets,
            items,
        })
    }

    /// Execute a pipeline stage sequentially across approved repositories with mandatory
    /// protected-branch confirmation and pre-merge safety snapshots.
    pub async fn execute_stage(
        &self,
        pipeline_id: &str,
        stage_id: &str,
        repository_ids: Option<Vec<String>>,
        confirm_protected_branch: Option<&str>,
        app: Option<&AppHandle>,
    ) -> AppResult<PipelineRunRecord> {
        let pipeline = self.db.get_release_pipeline(pipeline_id)?;
        let stage = pipeline
            .stages
            .iter()
            .find(|s| s.id == stage_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("流水线阶段不存在: {stage_id}")))?;

        let settings = self.db.get_app_settings().unwrap_or_default();
        let is_protected_target =
            matches_protected_branch(&stage.target_branch, &settings.protected_branches);

        if is_protected_target {
            let typed = confirm_protected_branch.map(str::trim).unwrap_or("");
            if typed != stage.target_branch {
                return Err(AppError::SafetyGuard(format!(
                    "目标分支「{}」命中受保护生产分支规则，必须明确输入目标分支名称二次确认后才能执行发布流水线",
                    stage.target_branch
                )));
            }
        }

        let target_ids = repository_ids
            .filter(|ids| !ids.is_empty())
            .unwrap_or_else(|| pipeline.repository_ids.clone());
        if target_ids.is_empty() {
            return Err(AppError::InvalidInput("未选择任何待发布仓库".to_string()));
        }

        let run_id = Uuid::new_v4().to_string();
        let started_at = Instant::now();
        let created_at = Utc::now().to_rfc3339();
        let mut results = Vec::with_capacity(target_ids.len());
        let mut succeeded_count = 0usize;
        let mut skipped_count = 0usize;
        let mut failed_count = 0usize;

        for (idx, repo_id) in target_ids.iter().enumerate() {
            let repo_started = Instant::now();
            let repo = match self.db.get_repository_summary(repo_id) {
                Ok(r) => r,
                Err(err) => {
                    failed_count += 1;
                    results.push(PipelineRepoRunResult {
                        repository_id: repo_id.clone(),
                        repository_name: repo_id.clone(),
                        status: "failed".to_string(),
                        message: err.to_string(),
                        snapshot_id: None,
                        merged_commits: 0,
                        pushed: false,
                        duration_ms: repo_started.elapsed().as_millis() as i64,
                    });
                    continue;
                }
            };
            let display_name = repo.custom_name.clone().unwrap_or_else(|| repo.name.clone());

            // Live re-verification right before mutating this repo
            let pre = preflight_single_repo(&repo, &stage, is_protected_target).await;
            if pre.readiness == "noop" {
                skipped_count += 1;
                let item = PipelineRepoRunResult {
                    repository_id: repo.id.clone(),
                    repository_name: display_name,
                    status: "skipped".to_string(),
                    message: format!(
                        "目标分支「{}」已包含「{}」全部提交，跳过合并",
                        stage.target_branch, stage.source_branch
                    ),
                    snapshot_id: None,
                    merged_commits: 0,
                    pushed: false,
                    duration_ms: repo_started.elapsed().as_millis() as i64,
                };
                emit_pipeline_progress(app, &run_id, &pipeline.id, &stage.name, target_ids.len(), idx + 1, &item);
                results.push(item);
                continue;
            }
            if pre.readiness == "blocked" {
                skipped_count += 1;
                let item = PipelineRepoRunResult {
                    repository_id: repo.id.clone(),
                    repository_name: display_name,
                    status: "skipped".to_string(),
                    message: format!("预检未通过已跳过：{}", pre.blockers.join("；")),
                    snapshot_id: None,
                    merged_commits: 0,
                    pushed: false,
                    duration_ms: repo_started.elapsed().as_millis() as i64,
                };
                emit_pipeline_progress(app, &run_id, &pipeline.id, &stage.name, target_ids.len(), idx + 1, &item);
                results.push(item);
                continue;
            }

            // Step 1: Pre-release safety snapshot
            let mut snapshot_id = None;
            if stage.create_snapshot_before {
                let label = format!(
                    "发布流水线「{}」({} -> {}) 前自动快照",
                    pipeline.name, stage.source_branch, stage.target_branch
                );
                match self
                    .snapshots
                    .create_snapshot(&repo, "pipeline_release", &label, app)
                    .await
                {
                    Ok(snap) => snapshot_id = Some(snap.id),
                    Err(err) => {
                        failed_count += 1;
                        let item = PipelineRepoRunResult {
                            repository_id: repo.id.clone(),
                            repository_name: display_name,
                            status: "failed".to_string(),
                            message: format!("发布前安全快照创建失败，已中止该仓库发布：{err}"),
                            snapshot_id: None,
                            merged_commits: 0,
                            pushed: false,
                            duration_ms: repo_started.elapsed().as_millis() as i64,
                        };
                        emit_pipeline_progress(app, &run_id, &pipeline.id, &stage.name, target_ids.len(), idx + 1, &item);
                        results.push(item);
                        continue;
                    }
                }
            }

            // Step 2: Switch to target branch if not already there
            if pre.current_branch.as_deref() != Some(stage.target_branch.as_str()) {
                if let Err(err) = self
                    .git_writer
                    .switch_branch(&repo.id, &stage.target_branch, app)
                    .await
                {
                    failed_count += 1;
                    let item = PipelineRepoRunResult {
                        repository_id: repo.id.clone(),
                        repository_name: display_name,
                        status: "failed".to_string(),
                        message: format!("切换目标分支「{}」失败：{err}", stage.target_branch),
                        snapshot_id,
                        merged_commits: 0,
                        pushed: false,
                        duration_ms: repo_started.elapsed().as_millis() as i64,
                    };
                    emit_pipeline_progress(app, &run_id, &pipeline.id, &stage.name, target_ids.len(), idx + 1, &item);
                    results.push(item);
                    continue;
                }
            }

            // Step 3: Merge source_branch into target_branch
            match self
                .git_writer
                .merge_branch(&repo.id, &stage.source_branch, stage.no_ff, app)
                .await
            {
                Ok(merge_res) => {
                    if snapshot_id.is_none() {
                        snapshot_id = merge_res.snapshot_id;
                    }
                    let mut pushed = false;
                    let mut msg = format!(
                        "已将「{}」合入「{}」（{} 次提交）",
                        stage.source_branch, stage.target_branch, pre.source_ahead_of_target
                    );

                    // Step 4: Optional non-force push
                    if stage.push_after_merge {
                        match self
                            .git_writer
                            .push(&repo.id, false, false, true, None, app)
                            .await
                        {
                            Ok(_) => {
                                pushed = true;
                                msg.push_str("，并已推送至远端");
                            }
                            Err(err) => {
                                failed_count += 1;
                                let item = PipelineRepoRunResult {
                                    repository_id: repo.id.clone(),
                                    repository_name: display_name,
                                    status: "failed".to_string(),
                                    message: format!("{msg}；但推送远端失败：{err}"),
                                    snapshot_id,
                                    merged_commits: pre.source_ahead_of_target,
                                    pushed: false,
                                    duration_ms: repo_started.elapsed().as_millis() as i64,
                                };
                                emit_pipeline_progress(app, &run_id, &pipeline.id, &stage.name, target_ids.len(), idx + 1, &item);
                                results.push(item);
                                continue;
                            }
                        }
                    }

                    succeeded_count += 1;
                    let item = PipelineRepoRunResult {
                        repository_id: repo.id.clone(),
                        repository_name: display_name,
                        status: "succeeded".to_string(),
                        message: msg,
                        snapshot_id,
                        merged_commits: pre.source_ahead_of_target,
                        pushed,
                        duration_ms: repo_started.elapsed().as_millis() as i64,
                    };
                    emit_pipeline_progress(app, &run_id, &pipeline.id, &stage.name, target_ids.len(), idx + 1, &item);
                    results.push(item);
                }
                Err(err) => {
                    let err_text = err.to_string();
                    let is_conflict =
                        err_text.contains("CONFLICT") || err_text.contains("Automatic merge failed");
                    failed_count += 1;
                    let item = PipelineRepoRunResult {
                        repository_id: repo.id.clone(),
                        repository_name: display_name,
                        status: if is_conflict { "conflict" } else { "failed" }.to_string(),
                        message: if is_conflict {
                            format!(
                                "合并发生冲突，请前往「分支拓扑 -> 冲突解决」处理或使用写前快照一键回滚：{err_text}"
                            )
                        } else {
                            format!("合并失败：{err_text}")
                        },
                        snapshot_id,
                        merged_commits: 0,
                        pushed: false,
                        duration_ms: repo_started.elapsed().as_millis() as i64,
                    };
                    emit_pipeline_progress(app, &run_id, &pipeline.id, &stage.name, target_ids.len(), idx + 1, &item);
                    results.push(item);
                }
            }
        }

        let status = if failed_count > 0 {
            "partial_failed"
        } else {
            "completed"
        };
        let duration_ms = started_at.elapsed().as_millis() as i64;
        let finished_at = Utc::now().to_rfc3339();

        let record = PipelineRunRecord {
            id: run_id,
            pipeline_id: pipeline.id,
            pipeline_name: pipeline.name,
            stage_name: stage.name,
            source_branch: stage.source_branch,
            target_branch: stage.target_branch,
            status: status.to_string(),
            total_count: results.len(),
            succeeded_count,
            skipped_count,
            failed_count,
            results,
            duration_ms,
            created_at,
            finished_at: Some(finished_at),
        };

        self.db.insert_pipeline_run(&record)?;
        Ok(record)
    }
}

fn emit_pipeline_progress(
    app: Option<&AppHandle>,
    run_id: &str,
    pipeline_id: &str,
    stage_name: &str,
    total_count: usize,
    completed_count: usize,
    latest: &PipelineRepoRunResult,
) {
    if let Some(handle) = app {
        let _ = handle.emit(
            EVENT_PIPELINE_PROGRESS,
            PipelineProgressPayload {
                run_id: run_id.to_string(),
                pipeline_id: pipeline_id.to_string(),
                stage_name: stage_name.to_string(),
                total_count,
                completed_count,
                latest_result: Some(latest.clone()),
            },
        );
    }
}

async fn preflight_single_repo(
    repo: &RepoSummary,
    stage: &PipelineStageConfig,
    is_protected_target: bool,
) -> PipelineRepoPreflight {
    let display_name = repo.custom_name.clone().unwrap_or_else(|| repo.name.clone());
    let root = PathBuf::from(&repo.root_path);
    let mut blockers = Vec::new();

    if repo.is_missing || !root.exists() {
        return PipelineRepoPreflight {
            repository_id: repo.id.clone(),
            repository_name: display_name,
            current_branch: repo.status.current_branch.clone(),
            source_exists: false,
            target_exists: false,
            dirty_count: 0,
            source_ahead_of_target: 0,
            source_unpushed: 0,
            target_behind_remote: 0,
            changed_files_count: 0,
            commit_subjects: Vec::new(),
            merge_conflict_likely: None,
            conflict_files: Vec::new(),
            is_protected_target,
            readiness: "blocked".to_string(),
            blockers: vec!["仓库目录不存在或已离线".to_string()],
        };
    }

    if matches!(repo.repo_type, RepoType::Bare) {
        return PipelineRepoPreflight {
            repository_id: repo.id.clone(),
            repository_name: display_name,
            current_branch: None,
            source_exists: false,
            target_exists: false,
            dirty_count: 0,
            source_ahead_of_target: 0,
            source_unpushed: 0,
            target_behind_remote: 0,
            changed_files_count: 0,
            commit_subjects: Vec::new(),
            merge_conflict_likely: None,
            conflict_files: Vec::new(),
            is_protected_target,
            readiness: "blocked".to_string(),
            blockers: vec!["Bare 仓库不支持分支合并流水线".to_string()],
        };
    }

    let st = run_git_raw(
        &root,
        &["--no-optional-locks", "status", "--porcelain=v2", "--branch", "-z"],
        8,
    )
    .await
    .ok()
    .filter(|o| o.status_code == 0)
    .map(|o| parse_status_porcelain_v2(&o.stdout));

    let (current_branch, dirty_count, conflicted_count) = match st {
        Some(ref s) => (
            s.current_branch.clone(),
            s.staged_count + s.unstaged_count + s.untracked_count + s.conflicted_count,
            s.conflicted_count,
        ),
        None => (repo.status.current_branch.clone(), 0, 0),
    };

    if conflicted_count > 0 {
        blockers.push(format!("存在 {conflicted_count} 个未解决合并冲突"));
    }
    if stage.require_clean_workspace && dirty_count > 0 {
        blockers.push(format!("工作区存在 {dirty_count} 项未提交修改"));
    }

    let source_exists = local_ref_exists(&root, &stage.source_branch).await;
    let target_exists = local_ref_exists(&root, &stage.target_branch).await;

    if !source_exists {
        blockers.push(format!("缺少来源分支「{}」", stage.source_branch));
    }
    if !target_exists {
        blockers.push(format!("缺少目标分支「{}」", stage.target_branch));
    }

    let mut source_ahead_of_target = 0;
    let mut source_unpushed = 0;
    let mut target_behind_remote = 0;
    let mut changed_files_count = 0;
    let mut commit_subjects = Vec::new();
    let mut merge_conflict_likely = None;
    let mut conflict_files = Vec::new();

    if source_exists && target_exists {
        let range = format!("{}..{}", stage.target_branch, stage.source_branch);
        source_ahead_of_target = rev_list_count(&root, &range).await;

        if source_ahead_of_target > 0 {
            if let Ok(log_out) =
                run_git_raw(&root, &["log", "-n", "15", "--format=%s", &range], 8).await
            {
                if log_out.status_code == 0 {
                    commit_subjects = log_out
                        .stdout_lossy()
                        .lines()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty())
                        .collect();
                }
            }

            let diff_range = format!("{}...{}", stage.target_branch, stage.source_branch);
            if let Ok(files_out) =
                run_git_raw(&root, &["diff", "--name-only", &diff_range], 8).await
            {
                if files_out.status_code == 0 {
                    changed_files_count = files_out
                        .stdout_lossy()
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .count() as i64;
                }
            }

            let (likely, cfiles) =
                predict_merge_conflicts(&root, &stage.target_branch, &stage.source_branch).await;
            merge_conflict_likely = likely;
            conflict_files = cfiles;
            if merge_conflict_likely == Some(true) {
                blockers.push(format!(
                    "无损冲突预演检测到潜在合并冲突（{} 个文件）",
                    conflict_files.len().max(1)
                ));
            }
        }

        if let Some(src_up) = upstream_for_branch(&root, &stage.source_branch).await {
            let unpushed_range = format!("{src_up}..{}", stage.source_branch);
            source_unpushed = rev_list_count(&root, &unpushed_range).await;
            if stage.require_source_pushed && source_unpushed > 0 {
                blockers.push(format!(
                    "来源分支「{}」仍有 {} 次本地提交未推送至远端",
                    stage.source_branch, source_unpushed
                ));
            }
        }

        if let Some(tgt_up) = upstream_for_branch(&root, &stage.target_branch).await {
            let behind_range = format!("{}..{tgt_up}", stage.target_branch);
            target_behind_remote = rev_list_count(&root, &behind_range).await;
            if target_behind_remote > 0 {
                blockers.push(format!(
                    "目标分支「{}」落后远端 {} 次提交，请先同步最新代码",
                    stage.target_branch, target_behind_remote
                ));
            }
        }
    }

    let readiness = if !blockers.is_empty() {
        "blocked"
    } else if source_ahead_of_target == 0 {
        "noop"
    } else if is_protected_target {
        "warning"
    } else {
        "ready"
    };

    PipelineRepoPreflight {
        repository_id: repo.id.clone(),
        repository_name: display_name,
        current_branch,
        source_exists,
        target_exists,
        dirty_count,
        source_ahead_of_target,
        source_unpushed,
        target_behind_remote,
        changed_files_count,
        commit_subjects,
        merge_conflict_likely,
        conflict_files,
        is_protected_target,
        readiness: readiness.to_string(),
        blockers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::git_write::locks::RepoWriteLockPool;
    use crate::services::notification::NotificationService;
    use crate::services::repository::RepositoryCoordinator;
    use std::process::Command;
    use tempfile::TempDir;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .current_dir(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "tester@example.com")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "tester@example.com")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {:?} failed: {}", args, String::from_utf8_lossy(&out.stderr));
    }

    #[tokio::test]
    async fn pipeline_preflight_detects_conflicts_enforces_protected_confirm_and_releases() {
        let tmp = TempDir::new().unwrap();
        let clean_repo = tmp.path().join("svc-clean");
        let conflict_repo = tmp.path().join("svc-conflict");
        let snap_dir = tmp.path().join("snaps");

        // Repo 1: clean merge from develop_sq -> master_sq
        std::fs::create_dir_all(&clean_repo).unwrap();
        git(&clean_repo, &["init", "-b", "master_sq"]);
        git(&clean_repo, &["config", "user.name", "Tester"]);
        git(&clean_repo, &["config", "user.email", "tester@example.com"]);
        git(&clean_repo, &["config", "core.autocrlf", "false"]);
        std::fs::write(clean_repo.join("app.txt"), "v1\n").unwrap();
        git(&clean_repo, &["add", "app.txt"]);
        git(&clean_repo, &["commit", "-m", "chore: init"]);
        git(&clean_repo, &["checkout", "-b", "develop_sq"]);
        std::fs::write(clean_repo.join("feature.txt"), "points\n").unwrap();
        git(&clean_repo, &["add", "feature.txt"]);
        git(&clean_repo, &["commit", "-m", "feat: add points feature"]);

        // Repo 2: real conflicting edits on develop_sq vs master_sq
        std::fs::create_dir_all(&conflict_repo).unwrap();
        git(&conflict_repo, &["init", "-b", "master_sq"]);
        git(&conflict_repo, &["config", "user.name", "Tester"]);
        git(&conflict_repo, &["config", "user.email", "tester@example.com"]);
        git(&conflict_repo, &["config", "core.autocrlf", "false"]);
        std::fs::write(conflict_repo.join("shared.txt"), "base\n").unwrap();
        git(&conflict_repo, &["add", "shared.txt"]);
        git(&conflict_repo, &["commit", "-m", "chore: init"]);
        git(&conflict_repo, &["checkout", "-b", "develop_sq"]);
        std::fs::write(conflict_repo.join("shared.txt"), "from develop\n").unwrap();
        git(&conflict_repo, &["add", "shared.txt"]);
        git(&conflict_repo, &["commit", "-m", "feat: dev change"]);
        git(&conflict_repo, &["checkout", "master_sq"]);
        std::fs::write(conflict_repo.join("shared.txt"), "from master\n").unwrap();
        git(&conflict_repo, &["add", "shared.txt"]);
        git(&conflict_repo, &["commit", "-m", "fix: master hotfix"]);

        let db = Database::open_in_memory_with_snapshot_dir(snap_dir).unwrap();
        let notifier = Arc::new(NotificationService::new());
        let coord = RepositoryCoordinator::new(db.clone(), notifier);
        let locks = RepoWriteLockPool::new();
        let snaps = SnapshotService::new(db.clone(), locks.clone());
        let writer = GitWriteEngine::new(db.clone(), coord.clone(), snaps.clone(), locks);
        let svc = PipelineService::new(db.clone(), writer, snaps);

        let clean_id = coord.sync_repository_path(&clean_repo, None, None, "test", false).await.unwrap();
        let conflict_id = coord.sync_repository_path(&conflict_repo, None, None, "test", false).await.unwrap();

        let saved = svc
            .save_pipeline(&SaveReleasePipelineInput {
                id: None,
                name: "物业双分支发布".to_string(),
                description: "develop_sq 合并至 master_sq".to_string(),
                repository_ids: vec![clean_id.clone(), conflict_id.clone()],
                stages: vec![PipelineStageConfig {
                    id: "stage-prod".to_string(),
                    name: "发布至生产".to_string(),
                    source_branch: "develop_sq".to_string(),
                    target_branch: "master_sq".to_string(),
                    no_ff: true,
                    push_after_merge: false,
                    require_clean_workspace: true,
                    require_source_pushed: false,
                    create_snapshot_before: true,
                }],
            })
            .unwrap();

        // 1. Preflight detects clean merge on clean_repo and conflict on conflict_repo
        let pre = svc.preflight_stage(&saved.id, "stage-prod", None).await.unwrap();
        assert!(pre.requires_protected_confirm);
        assert_eq!(pre.ready_count, 1);
        assert_eq!(pre.blocked_count, 1);
        let clean_pre = pre.items.iter().find(|i| i.repository_id == clean_id).unwrap();
        assert_eq!(clean_pre.source_ahead_of_target, 1);
        assert_eq!(clean_pre.merge_conflict_likely, Some(false));
        let conflict_pre = pre.items.iter().find(|i| i.repository_id == conflict_id).unwrap();
        assert_eq!(conflict_pre.readiness, "blocked");
        assert_eq!(conflict_pre.merge_conflict_likely, Some(true));

        // 2. Executing without confirming protected branch name MUST be rejected
        let rejected = svc.execute_stage(&saved.id, "stage-prod", None, None, None).await;
        assert!(rejected.is_err());

        // 3. Executing WITH explicit confirmation ("master_sq") succeeds on clean_repo, skips blocked conflict_repo, creates snapshot, persists run
        let run = svc
            .execute_stage(&saved.id, "stage-prod", None, Some("master_sq"), None)
            .await
            .unwrap();
        assert_eq!(run.succeeded_count, 1, "unexpected pipeline results: {:?}", run.results);
        assert_eq!(run.skipped_count, 1, "unexpected pipeline results: {:?}", run.results);
        assert_eq!(run.failed_count, 0, "unexpected pipeline results: {:?}", run.results);
        let clean_run = run.results.iter().find(|r| r.repository_id == clean_id).unwrap();
        assert_eq!(clean_run.status, "succeeded");
        assert!(clean_run.snapshot_id.is_some());
        assert!(clean_repo.join("feature.txt").exists());
        assert_eq!(svc.list_runs(Some(&saved.id), 10).unwrap().len(), 1);
    }
}
