use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::events::EVENT_BATCH_PROGRESS;
use crate::models::{
    BatchHealthCheckResult, BatchJobItemResult, BatchJobSummary, BatchOperationParams,
    BatchPreviewItem, BatchPreviewResult, BatchProgressPayload, HealthCheckIssue, RepoHealthReport,
    RepoListQuery, RepoSummary, RepoType,
};
use crate::services::git::parser::{parse_status_porcelain_v2, ParsedStatus};
use crate::services::git::{matches_protected_branch, run_git_raw};
use crate::services::git_write::GitWriteEngine;
use crate::services::repository::RepositoryCoordinator;
use crate::services::safety::SnapshotService;
use chrono::Utc;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use uuid::Uuid;

#[derive(Clone)]
pub struct BatchService {
    pub db: Database,
    pub coordinator: RepositoryCoordinator,
    pub git_writer: GitWriteEngine,
    pub snapshots: SnapshotService,
    active_cancels: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

async fn live_status(root: &Path) -> Option<ParsedStatus> {
    let out = run_git_raw(
        root,
        &["--no-optional-locks", "status", "--porcelain=v2", "--branch", "-z"],
        8,
    )
    .await
    .ok()?;
    if out.status_code != 0 {
        return None;
    }
    Some(parse_status_porcelain_v2(&out.stdout))
}

async fn branch_exists_local(root: &Path, branch: &str) -> bool {
    let ref_name = format!("refs/heads/{branch}");
    run_git_raw(root, &["rev-parse", "--verify", "--quiet", &ref_name], 5)
        .await
        .map(|o| o.status_code == 0)
        .unwrap_or(false)
}

async fn branch_exists_remote_any(root: &Path, branch: &str) -> bool {
    let ref_name = format!("refs/remotes/origin/{branch}");
    run_git_raw(root, &["rev-parse", "--verify", "--quiet", &ref_name], 5)
        .await
        .map(|o| o.status_code == 0)
        .unwrap_or(false)
}

async fn has_any_remote(root: &Path) -> bool {
    run_git_raw(root, &["remote"], 5)
        .await
        .ok()
        .filter(|o| o.status_code == 0)
        .map(|o| o.stdout_lossy().lines().any(|l| !l.trim().is_empty()))
        .unwrap_or(false)
}

fn live_dirty_total(st: &ParsedStatus) -> i64 {
    st.staged_count + st.unstaged_count + st.untracked_count + st.conflicted_count
}

fn has_in_progress_git_op(git_dir: &Path) -> Option<&'static str> {
    if git_dir.join("MERGE_HEAD").exists() {
        Some("合并 (Merge)")
    } else if git_dir.join("REBASE_HEAD").exists()
        || git_dir.join("rebase-merge").exists()
        || git_dir.join("rebase-apply").exists()
    {
        Some("变基 (Rebase)")
    } else if git_dir.join("CHERRY_PICK_HEAD").exists() {
        Some("提取 (Cherry-pick)")
    } else {
        None
    }
}

impl BatchService {
    pub fn new(
        db: Database,
        coordinator: RepositoryCoordinator,
        git_writer: GitWriteEngine,
        snapshots: SnapshotService,
    ) -> Self {
        Self {
            db,
            coordinator,
            git_writer,
            snapshots,
            active_cancels: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn cancel_batch_job(&self, job_id: &str) -> bool {
        if let Ok(map) = self.active_cancels.lock() {
            if let Some(flag) = map.get(job_id) {
                flag.store(true, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub fn list_batch_jobs(&self, limit: usize) -> AppResult<Vec<BatchJobSummary>> {
        self.db.list_batch_jobs(limit)
    }

    /// One-click sync across selected repositories (or all active non-missing repositories when omitted).
    pub async fn sync_all_repositories(
        &self,
        repository_ids: Option<Vec<String>>,
        pull_rebase: bool,
        max_concurrency: Option<usize>,
        app: Option<&AppHandle>,
    ) -> AppResult<BatchJobSummary> {
        let ids: Vec<String> = match repository_ids {
            Some(list) if !list.is_empty() => list,
            _ => self
                .db
                .list_repositories(&RepoListQuery::default())?
                .into_iter()
                .filter(|r| !r.is_missing)
                .map(|r| r.id)
                .collect(),
        };

        if ids.is_empty() {
            return Err(AppError::InvalidInput("暂无可同步的本地仓库".to_string()));
        }

        let params = BatchOperationParams {
            operation_type: "sync".to_string(),
            repository_ids: ids,
            branch_name: None,
            start_point: None,
            checkout_after_create: None,
            pull_rebase: Some(pull_rebase),
            set_upstream: None,
            snapshot_label: None,
            max_concurrency: Some(max_concurrency.unwrap_or(4)),
        };

        self.execute_batch_operation(&params, app).await
    }

    /// Non-destructive live pre-check for each selected repository before executing a batch operation.
    pub async fn preview_batch_operation(
        &self,
        params: &BatchOperationParams,
    ) -> AppResult<BatchPreviewResult> {
        if params.repository_ids.is_empty() {
            return Err(AppError::InvalidInput("请至少选择一个仓库".to_string()));
        }

        let op = params.operation_type.trim().to_string();
        let settings = self.db.get_app_settings().unwrap_or_default();
        let protected = Arc::new(settings.protected_branches);
        let sem = Arc::new(Semaphore::new(4));

        let mut repos = Vec::with_capacity(params.repository_ids.len());
        for repo_id in &params.repository_ids {
            if let Ok(r) = self.db.get_repository_summary(repo_id) {
                repos.push(r);
            }
        }

        let mut join_set = JoinSet::new();
        for (idx, repo) in repos.into_iter().enumerate() {
            let permit_sem = sem.clone();
            let op_type = op.clone();
            let branch_param = params.branch_name.clone();
            let set_upstream = params.set_upstream.unwrap_or(false);
            let protected_ref = protected.clone();

            join_set.spawn(async move {
                let _permit = permit_sem.acquire_owned().await;
                let item = evaluate_preview_item(
                    &repo,
                    &op_type,
                    branch_param.as_deref(),
                    set_upstream,
                    &protected_ref,
                )
                .await;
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
        let items: Vec<BatchPreviewItem> = indexed.into_iter().map(|(_, it)| it).collect();

        let ready_count = items.iter().filter(|i| i.readiness == "ready").count();
        let warning_count = items.iter().filter(|i| i.readiness == "warning").count();
        let skip_count = items.iter().filter(|i| i.readiness == "skip").count();
        let has_protected_branch_target = items
            .iter()
            .any(|i| i.readiness != "skip" && i.is_protected_branch);

        Ok(BatchPreviewResult {
            operation_type: op,
            total_count: items.len(),
            ready_count,
            warning_count,
            skip_count,
            has_protected_branch_target,
            items,
        })
    }

    /// Execute a batch operation with bounded concurrency, per-common-git-dir mutex protection,
    /// cooperative cancellation, live Tauri progress events, and SQLite audit persistence.
    pub async fn execute_batch_operation(
        &self,
        params: &BatchOperationParams,
        app: Option<&AppHandle>,
    ) -> AppResult<BatchJobSummary> {
        if params.repository_ids.is_empty() {
            return Err(AppError::InvalidInput("请至少选择一个仓库".to_string()));
        }

        let op = params.operation_type.trim().to_string();
        let job_id = Uuid::new_v4().to_string();
        let started_at = Instant::now();
        let created_at = Utc::now().to_rfc3339();
        let params_json = serde_json::to_string(params).unwrap_or_else(|_| "{}".to_string());

        let mut repos: Vec<RepoSummary> = Vec::new();
        for repo_id in &params.repository_ids {
            if let Ok(r) = self.db.get_repository_summary(repo_id) {
                repos.push(r);
            }
        }
        if repos.is_empty() {
            return Err(AppError::NotFound("未找到有效的目标仓库".to_string()));
        }

        let total_count = repos.len();
        self.db
            .insert_batch_job(&job_id, &op, &params_json, total_count, &created_at)?;

        let cancel_flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.active_cancels.lock() {
            map.insert(job_id.clone(), cancel_flag.clone());
        }

        // Emit initial progress snapshot
        if let Some(handle) = app {
            let _ = handle.emit(
                EVENT_BATCH_PROGRESS,
                BatchProgressPayload {
                    job_id: job_id.clone(),
                    operation_type: op.clone(),
                    status: "running".to_string(),
                    total_count,
                    completed_count: 0,
                    succeeded_count: 0,
                    skipped_count: 0,
                    failed_count: 0,
                    cancelled_count: 0,
                    latest_item: None,
                },
            );
        }

        let concurrency = params.max_concurrency.unwrap_or(4).clamp(1, 8);
        let sem = Arc::new(Semaphore::new(concurrency));
        let settings = self.db.get_app_settings().unwrap_or_default();
        let protected = Arc::new(settings.protected_branches);

        let mut join_set = JoinSet::new();
        for (idx, repo) in repos.into_iter().enumerate() {
            let sem_ref = sem.clone();
            let cancel_ref = cancel_flag.clone();
            let service = self.clone();
            let op_clone = op.clone();
            let job_id_clone = job_id.clone();
            let params_clone = params.clone();
            let protected_ref = protected.clone();
            let app_owned = app.cloned();

            join_set.spawn(async move {
                let _permit = sem_ref.acquire_owned().await;
                let item_started = Instant::now();
                let item_now = Utc::now().to_rfc3339();

                if cancel_ref.load(Ordering::SeqCst) {
                    return (
                        idx,
                        BatchJobItemResult {
                            id: Uuid::new_v4().to_string(),
                            job_id: job_id_clone,
                            repository_id: repo.id.clone(),
                            repository_name: repo.custom_name.clone().unwrap_or(repo.name.clone()),
                            status: "cancelled".to_string(),
                            message: "任务已取消，跳过执行".to_string(),
                            snapshot_id: None,
                            duration_ms: 0,
                            created_at: item_now,
                        },
                    );
                }

                // Re-check live preconditions right before executing so we never clobber dirty/conflicted repos
                let preview = evaluate_preview_item(
                    &repo,
                    &op_clone,
                    params_clone.branch_name.as_deref(),
                    params_clone.set_upstream.unwrap_or(false),
                    &protected_ref,
                )
                .await;

                if preview.readiness == "skip" {
                    return (
                        idx,
                        BatchJobItemResult {
                            id: Uuid::new_v4().to_string(),
                            job_id: job_id_clone,
                            repository_id: repo.id.clone(),
                            repository_name: repo.custom_name.clone().unwrap_or(repo.name.clone()),
                            status: "skipped".to_string(),
                            message: preview.reason,
                            snapshot_id: None,
                            duration_ms: item_started.elapsed().as_millis() as i64,
                            created_at: item_now,
                        },
                    );
                }

                let (status, message, snapshot_id) = execute_single_repo_op(
                    &service,
                    &repo,
                    &op_clone,
                    &params_clone,
                    app_owned.as_ref(),
                )
                .await;

                (
                    idx,
                    BatchJobItemResult {
                        id: Uuid::new_v4().to_string(),
                        job_id: job_id_clone,
                        repository_id: repo.id.clone(),
                        repository_name: repo.custom_name.clone().unwrap_or(repo.name.clone()),
                        status,
                        message,
                        snapshot_id,
                        duration_ms: item_started.elapsed().as_millis() as i64,
                        created_at: item_now,
                    },
                )
            });
        }

        let mut indexed_results = Vec::with_capacity(total_count);
        let mut succeeded_count = 0usize;
        let mut skipped_count = 0usize;
        let mut failed_count = 0usize;
        let mut cancelled_count = 0usize;

        while let Some(res) = join_set.join_next().await {
            if let Ok((idx, item)) = res {
                match item.status.as_str() {
                    "succeeded" => succeeded_count += 1,
                    "skipped" => skipped_count += 1,
                    "cancelled" => cancelled_count += 1,
                    _ => failed_count += 1,
                }
                let _ = self.db.insert_batch_job_item(&item);

                let completed_count =
                    succeeded_count + skipped_count + failed_count + cancelled_count;
                if let Some(handle) = app {
                    let _ = handle.emit(
                        EVENT_BATCH_PROGRESS,
                        BatchProgressPayload {
                            job_id: job_id.clone(),
                            operation_type: op.clone(),
                            status: "running".to_string(),
                            total_count,
                            completed_count,
                            succeeded_count,
                            skipped_count,
                            failed_count,
                            cancelled_count,
                            latest_item: Some(item.clone()),
                        },
                    );
                }
                indexed_results.push((idx, item));
            }
        }

        if let Ok(mut map) = self.active_cancels.lock() {
            map.remove(&job_id);
        }

        indexed_results.sort_by_key(|(i, _)| *i);
        let items: Vec<BatchJobItemResult> = indexed_results.into_iter().map(|(_, it)| it).collect();

        let final_status = if cancel_flag.load(Ordering::SeqCst) && cancelled_count > 0 {
            "cancelled"
        } else if failed_count > 0 {
            "partial_failed"
        } else {
            "completed"
        };

        let duration_ms = started_at.elapsed().as_millis() as i64;
        let finished_at = Utc::now().to_rfc3339();
        self.db.finalize_batch_job(
            &job_id,
            final_status,
            succeeded_count,
            skipped_count,
            failed_count,
            cancelled_count,
            duration_ms,
            &finished_at,
        )?;

        if let Some(handle) = app {
            let _ = handle.emit(
                EVENT_BATCH_PROGRESS,
                BatchProgressPayload {
                    job_id: job_id.clone(),
                    operation_type: op.clone(),
                    status: final_status.to_string(),
                    total_count,
                    completed_count: items.len(),
                    succeeded_count,
                    skipped_count,
                    failed_count,
                    cancelled_count,
                    latest_item: None,
                },
            );
        }

        Ok(BatchJobSummary {
            id: job_id,
            operation_type: op,
            status: final_status.to_string(),
            total_count,
            succeeded_count,
            skipped_count,
            failed_count,
            cancelled_count,
            duration_ms,
            created_at,
            finished_at: Some(finished_at),
            items,
        })
    }

    /// Run a comprehensive non-destructive health check across selected (or all) repositories.
    pub async fn run_batch_health_check(
        &self,
        repository_ids: Option<Vec<String>>,
    ) -> AppResult<BatchHealthCheckResult> {
        let repos: Vec<RepoSummary> = match repository_ids {
            Some(ids) if !ids.is_empty() => ids
                .iter()
                .filter_map(|id| self.db.get_repository_summary(id).ok())
                .collect(),
            _ => self.db.list_repositories(&RepoListQuery::default())?,
        };

        let sem = Arc::new(Semaphore::new(4));
        let mut join_set = JoinSet::new();

        for repo in repos {
            let sem_ref = sem.clone();
            join_set.spawn(async move {
                let _permit = sem_ref.acquire_owned().await;
                inspect_repo_health(&repo).await
            });
        }

        let mut reports = Vec::new();
        while let Some(res) = join_set.join_next().await {
            if let Ok(r) = res {
                reports.push(r);
            }
        }

        // Order: critical first, then warning, then healthy; alphabetically inside each tier
        reports.sort_by(|a, b| {
            let rank = |s: &str| match s {
                "critical" => 0,
                "warning" => 1,
                _ => 2,
            };
            rank(&a.health_status)
                .cmp(&rank(&b.health_status))
                .then_with(|| a.repository_name.cmp(&b.repository_name))
        });

        let healthy_count = reports.iter().filter(|r| r.health_status == "healthy").count();
        let warning_count = reports.iter().filter(|r| r.health_status == "warning").count();
        let critical_count = reports.iter().filter(|r| r.health_status == "critical").count();

        Ok(BatchHealthCheckResult {
            total_checked: reports.len(),
            healthy_count,
            warning_count,
            critical_count,
            reports,
        })
    }
}

async fn evaluate_preview_item(
    repo: &RepoSummary,
    op_type: &str,
    branch_param: Option<&str>,
    set_upstream: bool,
    protected_patterns: &[String],
) -> BatchPreviewItem {
    let display_name = repo.custom_name.clone().unwrap_or_else(|| repo.name.clone());
    let root = PathBuf::from(&repo.root_path);
    let git_dir = PathBuf::from(&repo.git_dir);

    let mut base = BatchPreviewItem {
        repository_id: repo.id.clone(),
        repository_name: display_name,
        current_branch: repo.status.current_branch.clone(),
        common_git_dir: repo.common_git_dir.clone(),
        readiness: "ready".to_string(),
        reason: "满足执行条件".to_string(),
        is_protected_branch: false,
        ahead_count: repo.status.ahead_count,
        behind_count: repo.status.behind_count,
        dirty_count: repo.status.staged_count
            + repo.status.unstaged_count
            + repo.status.untracked_count
            + repo.status.conflicted_count,
    };

    if repo.is_missing || !root.exists() {
        base.readiness = "skip".to_string();
        base.reason = "目录不存在或已离线，自动跳过".to_string();
        return base;
    }

    if !repo.is_accessible {
        base.readiness = "skip".to_string();
        base.reason = repo
            .access_error
            .clone()
            .unwrap_or_else(|| "无访问权限，自动跳过".to_string());
        return base;
    }

    if matches!(repo.repo_type, RepoType::Bare) && op_type != "fetch" && op_type != "sync" {
        base.readiness = "skip".to_string();
        base.reason = "Bare 仓库仅支持 Fetch，自动跳过".to_string();
        return base;
    }

    if matches!(repo.repo_type, RepoType::Bare) && op_type == "sync" {
        if repo.remote_url_sanitized.is_none() && !has_any_remote(&root).await {
            base.readiness = "skip".to_string();
            base.reason = "未配置远程仓库地址，跳过同步".to_string();
        } else {
            base.reason = "Bare 仓库将同步远端引用（不修改工作区）".to_string();
        }
        return base;
    }

    let st = match live_status(&root).await {
        Some(s) => s,
        None => {
            if op_type == "fetch" || op_type == "sync" {
                base.reason = "将尝试同步远端引用".to_string();
                return base;
            }
            base.readiness = "skip".to_string();
            base.reason = "无法实时读取 Git 状态，自动跳过".to_string();
            return base;
        }
    };

    let dirty = live_dirty_total(&st);
    base.current_branch = st.current_branch.clone();
    base.ahead_count = st.ahead_count;
    base.behind_count = st.behind_count;
    base.dirty_count = dirty;

    if let Some(ref cur) = st.current_branch {
        base.is_protected_branch = matches_protected_branch(cur, protected_patterns);
    }

    if op_type != "fetch" && op_type != "snapshot" && op_type != "health_check" {
        if st.conflicted_count > 0 {
            base.readiness = "skip".to_string();
            base.reason = format!("存在 {} 个未解决冲突文件，自动跳过", st.conflicted_count);
            return base;
        }
        if let Some(in_prog) = has_in_progress_git_op(&git_dir) {
            base.readiness = "skip".to_string();
            base.reason = format!("存在未完成的 {in_prog}，自动跳过");
            return base;
        }
    }

    match op_type {
        "fetch" => {
            if repo.remote_url_sanitized.is_none() {
                base.readiness = "skip".to_string();
                base.reason = "未配置远程仓库地址，跳过 Fetch".to_string();
            } else {
                base.reason = "将执行只读 Fetch 同步远端指针".to_string();
            }
        }
        "sync" => {
            if repo.remote_url_sanitized.is_none() && !has_any_remote(&root).await {
                base.readiness = "skip".to_string();
                base.reason = "未配置远程仓库地址，跳过同步".to_string();
            } else if st.is_detached || st.current_branch.is_none() {
                base.readiness = "warning".to_string();
                base.reason = "处于 Detached HEAD，将仅同步远端引用，不修改工作区".to_string();
            } else if st.upstream_branch.is_none() {
                base.readiness = "warning".to_string();
                base.reason = "当前分支未设置上游分支，将仅同步远端引用，不自动拉取".to_string();
            } else if dirty > 0 {
                base.readiness = "warning".to_string();
                base.reason = format!(
                    "工作区有 {dirty} 项未提交修改，将先同步远端引用；若落后将跳过自动合并"
                );
            } else if st.behind_count > 0 {
                base.reason = format!(
                    "落后上游 {} 次提交，将拉取远端提交并本地同步",
                    st.behind_count
                );
            } else {
                base.reason = "将 Fetch 远端并自动拉取最新提交到本地".to_string();
            }
        }
        "pull" => {
            if st.is_detached || st.current_branch.is_none() {
                base.readiness = "skip".to_string();
                base.reason = "处于 Detached HEAD，跳过 Pull".to_string();
            } else if st.upstream_branch.is_none() {
                base.readiness = "skip".to_string();
                base.reason = "当前分支未设置上游跟踪分支，跳过 Pull".to_string();
            } else if dirty > 0 {
                base.readiness = "skip".to_string();
                base.reason = format!("工作区存在 {dirty} 项未提交修改，为防覆盖自动跳过");
            } else if st.behind_count > 0 {
                base.reason = format!("落后上游 {} 次提交，将安全拉取更新", st.behind_count);
            } else {
                base.readiness = "warning".to_string();
                base.reason = "本地缓存显示未落后，仍将尝试向远端 Pull 检查更新".to_string();
            }
        }
        "push" => {
            if st.is_detached || st.current_branch.is_none() {
                base.readiness = "skip".to_string();
                base.reason = "处于 Detached HEAD，跳过 Push".to_string();
            } else if st.upstream_branch.is_none() && !set_upstream {
                base.readiness = "skip".to_string();
                base.reason = "未设置上游跟踪分支（可勾选自动关联上游后重试）".to_string();
            } else if st.upstream_branch.is_some() && st.ahead_count == 0 {
                base.readiness = "skip".to_string();
                base.reason = "无领先提交需要推送，自动跳过".to_string();
            } else if st.behind_count > 0 {
                base.readiness = "skip".to_string();
                base.reason = format!("落后上游 {} 次提交，请先 Pull 避免推送被拒", st.behind_count);
            } else if base.is_protected_branch {
                base.readiness = "warning".to_string();
                base.reason = format!(
                    "受保护分支「{}」，将非强制推送 {} 次提交",
                    st.current_branch.as_deref().unwrap_or("HEAD"),
                    st.ahead_count.max(1)
                );
            } else {
                base.reason = if st.upstream_branch.is_none() {
                    "将关联上游并推送当前分支".to_string()
                } else {
                    format!("将推送 {} 次领先提交至远端", st.ahead_count)
                };
            }
        }
        "switch_branch" => {
            let target = branch_param.map(str::trim).unwrap_or("");
            if target.is_empty() {
                base.readiness = "skip".to_string();
                base.reason = "未指定目标分支名称".to_string();
            } else if st.current_branch.as_deref() == Some(target) {
                base.readiness = "skip".to_string();
                base.reason = format!("当前已在分支「{target}」，无需切换");
            } else if dirty > 0 {
                base.readiness = "skip".to_string();
                base.reason = format!("工作区有 {dirty} 项未提交改动，为防冲突自动跳过");
            } else if !branch_exists_local(&root, target).await
                && !branch_exists_remote_any(&root, target).await
            {
                base.readiness = "skip".to_string();
                base.reason = format!("未找到分支「{target}」，自动跳过");
            } else {
                base.is_protected_branch = matches_protected_branch(target, protected_patterns);
                base.reason = format!("将安全切换至分支「{target}」");
            }
        }
        "create_branch" => {
            let target = branch_param.map(str::trim).unwrap_or("");
            if target.is_empty() {
                base.readiness = "skip".to_string();
                base.reason = "未指定新分支名称".to_string();
            } else if branch_exists_local(&root, target).await {
                base.readiness = "skip".to_string();
                base.reason = format!("本地已存在分支「{target}」，自动跳过");
            } else {
                base.reason = format!("将创建新分支「{target}」");
            }
        }
        "snapshot" => {
            base.reason = if dirty > 0 {
                format!("将备份 HEAD 与 {dirty} 项工作区改动至安全快照")
            } else {
                "将记录当前干净 HEAD 与分支指针快照".to_string()
            };
        }
        _ => {
            base.reason = "准备执行批量检查".to_string();
        }
    }

    base
}

async fn execute_single_repo_op(
    service: &BatchService,
    repo: &RepoSummary,
    op_type: &str,
    params: &BatchOperationParams,
    app: Option<&AppHandle>,
) -> (String, String, Option<String>) {
    match op_type {
        "fetch" => match service.coordinator.manual_fetch_repository(&repo.id, app).await {
            Ok(res) if res.success => ("succeeded".to_string(), res.message, None),
            Ok(res) => ("failed".to_string(), res.message, None),
            Err(err) => ("failed".to_string(), err.to_string(), None),
        },
        "pull" => {
            let rebase = params.pull_rebase.unwrap_or(false);
            match service.git_writer.pull(&repo.id, rebase, app).await {
                Ok(res) => ("succeeded".to_string(), res.message, res.snapshot_id),
                Err(err) => ("failed".to_string(), err.to_string(), None),
            }
        }
        "sync" => {
            let rebase = params.pull_rebase.unwrap_or(false);
            match service.git_writer.sync_repository(&repo.id, rebase, app).await {
                Ok(res) => match res.status.as_str() {
                    "pulled" | "up_to_date" => ("succeeded".to_string(), res.message, res.snapshot_id),
                    _ => ("skipped".to_string(), res.message, res.snapshot_id),
                },
                Err(err) => ("failed".to_string(), err.to_string(), None),
            }
        }
        "push" => {
            // Batch push NEVER performs force push!
            let set_upstream = params.set_upstream.unwrap_or(false);
            match service
                .git_writer
                .push(&repo.id, false, false, set_upstream, None, app)
                .await
            {
                Ok(res) => ("succeeded".to_string(), res.message, res.snapshot_id),
                Err(err) => ("failed".to_string(), err.to_string(), None),
            }
        }
        "switch_branch" => {
            let target = params.branch_name.as_deref().unwrap_or("").trim();
            match service.git_writer.switch_branch(&repo.id, target, app).await {
                Ok(res) => ("succeeded".to_string(), res.message, res.snapshot_id),
                Err(err) => ("failed".to_string(), err.to_string(), None),
            }
        }
        "create_branch" => {
            let target = params.branch_name.as_deref().unwrap_or("").trim();
            let checkout = params.checkout_after_create.unwrap_or(true);
            match service
                .git_writer
                .create_branch(&repo.id, target, params.start_point.as_deref(), checkout, app)
                .await
            {
                Ok(res) => ("succeeded".to_string(), res.message, res.snapshot_id),
                Err(err) => ("failed".to_string(), err.to_string(), None),
            }
        }
        "snapshot" => {
            let label = params
                .snapshot_label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("批量安全快照");
            match service
                .snapshots
                .create_snapshot(repo, "batch_snapshot", label, app)
                .await
            {
                Ok(snap) => (
                    "succeeded".to_string(),
                    format!("已创建安全快照（{}）", snap.label),
                    Some(snap.id),
                ),
                Err(err) => ("failed".to_string(), err.to_string(), None),
            }
        }
        other => (
            "failed".to_string(),
            format!("不支持的批量操作类型: {other}"),
            None,
        ),
    }
}

async fn inspect_repo_health(repo: &RepoSummary) -> RepoHealthReport {
    let display_name = repo.custom_name.clone().unwrap_or_else(|| repo.name.clone());
    let root = PathBuf::from(&repo.root_path);
    let git_dir = PathBuf::from(&repo.git_dir);
    let mut issues = Vec::new();
    let mut current_branch = repo.status.current_branch.clone();

    if repo.is_missing || !root.exists() {
        issues.push(HealthCheckIssue {
            code: "missing".to_string(),
            severity: "error".to_string(),
            title: "仓库目录已失效或离线".to_string(),
            detail: format!("路径 {} 当前不可访问，请检查外接磁盘或移动记录", repo.root_path),
        });
        return RepoHealthReport {
            repository_id: repo.id.clone(),
            repository_name: display_name,
            root_path: repo.root_path.clone(),
            current_branch,
            health_status: "critical".to_string(),
            issues,
        };
    }

    if !repo.is_accessible {
        issues.push(HealthCheckIssue {
            code: "inaccessible".to_string(),
            severity: "error".to_string(),
            title: "Git 目录访问受限".to_string(),
            detail: repo
                .access_error
                .clone()
                .unwrap_or_else(|| "可能触发 safe.directory 校验或系统目录权限不足".to_string()),
        });
    }

    if let Some(in_prog) = has_in_progress_git_op(&git_dir) {
        issues.push(HealthCheckIssue {
            code: "in_progress_op".to_string(),
            severity: "error".to_string(),
            title: format!("存在未完成的 {in_prog}"),
            detail: "建议前往工作区或冲突解决中心完成或安全中止该操作".to_string(),
        });
    }

    if let Some(st) = live_status(&root).await {
        current_branch = st.current_branch.clone();
        if st.conflicted_count > 0 {
            issues.push(HealthCheckIssue {
                code: "conflict".to_string(),
                severity: "error".to_string(),
                title: format!("存在 {} 个合并冲突文件", st.conflicted_count),
                detail: "请使用三方冲突编辑器解决冲突，或通过代码时光机恢复写前快照".to_string(),
            });
        }
        if st.is_detached {
            issues.push(HealthCheckIssue {
                code: "detached_head".to_string(),
                severity: "warning".to_string(),
                title: "处于游离头指针 (Detached HEAD)".to_string(),
                detail: "直接提交可能导致孤儿提交，建议新建分支或切换回正常分支".to_string(),
            });
        }
        if !st.is_detached && st.upstream_branch.is_none() && repo.remote_url_sanitized.is_some() {
            issues.push(HealthCheckIssue {
                code: "no_upstream".to_string(),
                severity: "info".to_string(),
                title: "当前分支未关联远程上游".to_string(),
                detail: format!(
                    "分支 {} 尚未设置 upstream，首次推送时可自动关联上游",
                    st.current_branch.as_deref().unwrap_or("HEAD")
                ),
            });
        }
        if st.behind_count > 0 {
            issues.push(HealthCheckIssue {
                code: "behind_remote".to_string(),
                severity: "warning".to_string(),
                title: format!("落后远端 {} 次提交", st.behind_count),
                detail: "建议及时执行批量 Pull 或手动合并以减少后续冲突".to_string(),
            });
        }
        let dirty = live_dirty_total(&st);
        if dirty >= 20 {
            issues.push(HealthCheckIssue {
                code: "large_dirty".to_string(),
                severity: "warning".to_string(),
                title: format!("大量未提交文件（{} 项）", dirty),
                detail: "AI 或本地修改了大量文件尚未提交，建议先创建安全快照再整理提交".to_string(),
            });
        } else if dirty > 0 {
            issues.push(HealthCheckIssue {
                code: "dirty_workspace".to_string(),
                severity: "info".to_string(),
                title: format!("工作区有 {} 项未提交改动", dirty),
                detail: format!(
                    "已暂存 {} · 未暂存 {} · 未跟踪 {}",
                    st.staged_count, st.unstaged_count, st.untracked_count
                ),
            });
        }
    }

    let health_status = if issues.iter().any(|i| i.severity == "error") {
        "critical"
    } else if issues.iter().any(|i| i.severity == "warning") {
        "warning"
    } else {
        "healthy"
    };

    RepoHealthReport {
        repository_id: repo.id.clone(),
        repository_name: display_name,
        root_path: repo.root_path.clone(),
        current_branch,
        health_status: health_status.to_string(),
        issues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::git_write::locks::RepoWriteLockPool;
    use crate::services::notification::NotificationService;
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

    fn init_repo(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        git(dir, &["init", "-b", "develop_sq"]);
        git(dir, &["config", "user.name", "Tester"]);
        git(dir, &["config", "user.email", "tester@example.com"]);
        git(dir, &["config", "core.autocrlf", "false"]);
        std::fs::write(dir.join("README.md"), "hello\n").unwrap();
        git(dir, &["add", "README.md"]);
        git(dir, &["commit", "-m", "chore: init"]);
        git(dir, &["branch", "master_sq"]);
    }

    #[tokio::test]
    async fn batch_preview_skips_dirty_and_executes_switch_create_snapshot_and_health() {
        let tmp = TempDir::new().unwrap();
        let clean_dir = tmp.path().join("repo-clean");
        let dirty_dir = tmp.path().join("repo-dirty");
        let snap_dir = tmp.path().join("snapshots");
        init_repo(&clean_dir);
        init_repo(&dirty_dir);
        std::fs::write(dirty_dir.join("README.md"), "dirty change\n").unwrap();

        let db = Database::open_in_memory_with_snapshot_dir(snap_dir).unwrap();
        let notifier = Arc::new(NotificationService::new());
        let coord = RepositoryCoordinator::new(db.clone(), notifier);
        let locks = RepoWriteLockPool::new();
        let snaps = SnapshotService::new(db.clone(), locks.clone());
        let writer = GitWriteEngine::new(db.clone(), coord.clone(), snaps.clone(), locks);
        let batch = BatchService::new(db.clone(), coord.clone(), writer, snaps);

        let clean_id = coord.sync_repository_path(&clean_dir, None, None, "test", false).await.unwrap();
        let dirty_id = coord.sync_repository_path(&dirty_dir, None, None, "test", false).await.unwrap();

        // 1. Preview switch_branch -> clean is ready, dirty is skipped!
        let switch_params = BatchOperationParams {
            operation_type: "switch_branch".to_string(),
            repository_ids: vec![clean_id.clone(), dirty_id.clone()],
            branch_name: Some("master_sq".to_string()),
            start_point: None,
            checkout_after_create: None,
            pull_rebase: None,
            set_upstream: None,
            snapshot_label: None,
            max_concurrency: Some(2),
        };
        let preview = batch.preview_batch_operation(&switch_params).await.unwrap();
        assert_eq!(preview.ready_count, 1);
        assert_eq!(preview.skip_count, 1);
        assert!(preview.has_protected_branch_target);

        // 2. Execute switch_branch -> 1 succeeded, 1 skipped (dirty never clobbered!)
        let job = batch.execute_batch_operation(&switch_params, None).await.unwrap();
        assert_eq!(job.succeeded_count, 1);
        assert_eq!(job.skipped_count, 1);
        assert_eq!(job.failed_count, 0);
        assert_eq!(db.get_repository_summary(&clean_id).unwrap().status.current_branch.as_deref(), Some("master_sq"));
        assert_eq!(db.get_repository_summary(&dirty_id).unwrap().status.current_branch.as_deref(), Some("develop_sq"));

        // 3. Batch snapshot creates snapshots for both repos even when dirty
        let snap_params = BatchOperationParams {
            operation_type: "snapshot".to_string(),
            repository_ids: vec![clean_id.clone(), dirty_id.clone()],
            branch_name: None,
            start_point: None,
            checkout_after_create: None,
            pull_rebase: None,
            set_upstream: None,
            snapshot_label: Some("发布前全量快照".to_string()),
            max_concurrency: Some(2),
        };
        let snap_job = batch.execute_batch_operation(&snap_params, None).await.unwrap();
        assert_eq!(snap_job.succeeded_count, 2);
        assert!(snap_job.items.iter().all(|it| it.snapshot_id.is_some()));

        // 4. Batch create_branch creates feature/q4 across both
        let create_params = BatchOperationParams {
            operation_type: "create_branch".to_string(),
            repository_ids: vec![clean_id.clone(), dirty_id.clone()],
            branch_name: Some("feature/q4".to_string()),
            start_point: None,
            checkout_after_create: Some(false),
            pull_rebase: None,
            set_upstream: None,
            snapshot_label: None,
            max_concurrency: Some(2),
        };
        let create_job = batch.execute_batch_operation(&create_params, None).await.unwrap();
        assert_eq!(create_job.succeeded_count, 2);

        // 5. History persisted & health check detects dirty workspace
        let jobs = batch.list_batch_jobs(10).unwrap();
        assert_eq!(jobs.len(), 3);
        let health = batch.run_batch_health_check(Some(vec![clean_id, dirty_id])).await.unwrap();
        assert_eq!(health.total_checked, 2);
        assert!(health.reports.iter().any(|r| r.issues.iter().any(|i| i.code == "dirty_workspace")));
    }

    #[tokio::test]
    async fn one_click_sync_fetches_pulls_clean_and_protects_dirty() {
        let tmp = TempDir::new().unwrap();
        let remote_dir = tmp.path().join("remote.git");
        let seed_dir = tmp.path().join("seed");
        let clean_dir = tmp.path().join("clone-clean");
        let dirty_dir = tmp.path().join("clone-dirty");
        let snap_dir = tmp.path().join("snapshots");

        std::fs::create_dir_all(&remote_dir).unwrap();
        git(&remote_dir, &["init", "--bare", "-b", "main"]);

        std::fs::create_dir_all(&seed_dir).unwrap();
        git(&seed_dir, &["init", "-b", "main"]);
        git(&seed_dir, &["config", "user.name", "Tester"]);
        git(&seed_dir, &["config", "user.email", "tester@example.com"]);
        git(&seed_dir, &["config", "core.autocrlf", "false"]);
        std::fs::write(seed_dir.join("README.md"), "v1\n").unwrap();
        git(&seed_dir, &["add", "README.md"]);
        git(&seed_dir, &["commit", "-m", "chore: initial commit"]);
        let remote_url = remote_dir.to_string_lossy().to_string();
        git(&seed_dir, &["remote", "add", "origin", &remote_url]);
        git(&seed_dir, &["push", "-u", "origin", "main"]);

        git(
            tmp.path(),
            &["-c", "core.autocrlf=false", "clone", &remote_url, clean_dir.to_str().unwrap()],
        );
        git(&clean_dir, &["config", "user.name", "Tester"]);
        git(&clean_dir, &["config", "user.email", "tester@example.com"]);
        git(&clean_dir, &["config", "core.autocrlf", "false"]);

        git(
            tmp.path(),
            &["-c", "core.autocrlf=false", "clone", &remote_url, dirty_dir.to_str().unwrap()],
        );
        git(&dirty_dir, &["config", "user.name", "Tester"]);
        git(&dirty_dir, &["config", "user.email", "tester@example.com"]);
        git(&dirty_dir, &["config", "core.autocrlf", "false"]);
        std::fs::write(dirty_dir.join("README.md"), "local uncommitted edit\n").unwrap();

        // Push a new commit to remote after both clones were created
        std::fs::write(seed_dir.join("CHANGELOG.md"), "v2\n").unwrap();
        git(&seed_dir, &["add", "CHANGELOG.md"]);
        git(&seed_dir, &["commit", "-m", "feat: remote update"]);
        git(&seed_dir, &["push", "origin", "main"]);

        let db = Database::open_in_memory_with_snapshot_dir(snap_dir).unwrap();
        let notifier = Arc::new(NotificationService::new());
        let coord = RepositoryCoordinator::new(db.clone(), notifier);
        let locks = RepoWriteLockPool::new();
        let snaps = SnapshotService::new(db.clone(), locks.clone());
        let writer = GitWriteEngine::new(db.clone(), coord.clone(), snaps.clone(), locks);
        let batch = BatchService::new(db.clone(), coord.clone(), writer, snaps);

        let clean_id = coord
            .sync_repository_path(&clean_dir, None, None, "test", false)
            .await
            .unwrap();
        let dirty_id = coord
            .sync_repository_path(&dirty_dir, None, None, "test", false)
            .await
            .unwrap();

        let job = batch
            .sync_all_repositories(None, false, Some(2), None)
            .await
            .unwrap();

        assert_eq!(job.operation_type, "sync");
        assert_eq!(job.total_count, 2);
        assert_eq!(job.succeeded_count, 1, "unexpected sync items: {:?}", job.items);
        assert_eq!(job.skipped_count, 1, "unexpected sync items: {:?}", job.items);
        assert_eq!(job.failed_count, 0, "unexpected sync items: {:?}", job.items);

        // Clean repo received the remote commit locally
        assert!(clean_dir.join("CHANGELOG.md").exists());
        let clean_summary = db.get_repository_summary(&clean_id).unwrap();
        assert_eq!(clean_summary.status.behind_count, 0);

        // Dirty repo kept local edit intact while behind_count updated via fetch
        assert_eq!(
            std::fs::read_to_string(dirty_dir.join("README.md"))
                .unwrap()
                .replace("\r\n", "\n"),
            "local uncommitted edit\n"
        );
        let dirty_summary = db.get_repository_summary(&dirty_id).unwrap();
        assert_eq!(dirty_summary.status.behind_count, 1);
    }
}
