use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{
    BatchJobItemResult, BatchJobSummary, PipelineRepoRunResult, PipelineRunRecord,
    PipelineStageConfig, ReleasePipeline, SaveReleasePipelineInput,
};
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

impl Database {
    pub fn insert_batch_job(
        &self,
        job_id: &str,
        operation_type: &str,
        params_json: &str,
        total_count: usize,
        created_at: &str,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO batch_jobs (
                   id, operation_type, params_json, status,
                   total_count, succeeded_count, skipped_count, failed_count, cancelled_count,
                   duration_ms, created_at, finished_at
                 ) VALUES (?1, ?2, ?3, 'running', ?4, 0, 0, 0, 0, 0, ?5, NULL)",
                params![job_id, operation_type, params_json, total_count as i64, created_at],
            )?;
            Ok(())
        })
    }

    pub fn insert_batch_job_item(&self, item: &BatchJobItemResult) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO batch_job_items (
                   id, job_id, repository_id, repository_name, status,
                   message, snapshot_id, duration_ms, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    item.id,
                    item.job_id,
                    item.repository_id,
                    item.repository_name,
                    item.status,
                    item.message,
                    item.snapshot_id,
                    item.duration_ms,
                    item.created_at
                ],
            )?;
            Ok(())
        })
    }

    pub fn finalize_batch_job(
        &self,
        job_id: &str,
        status: &str,
        succeeded_count: usize,
        skipped_count: usize,
        failed_count: usize,
        cancelled_count: usize,
        duration_ms: i64,
        finished_at: &str,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE batch_jobs
                 SET status = ?2,
                     succeeded_count = ?3,
                     skipped_count = ?4,
                     failed_count = ?5,
                     cancelled_count = ?6,
                     duration_ms = ?7,
                     finished_at = ?8
                 WHERE id = ?1",
                params![
                    job_id,
                    status,
                    succeeded_count as i64,
                    skipped_count as i64,
                    failed_count as i64,
                    cancelled_count as i64,
                    duration_ms,
                    finished_at
                ],
            )?;
            Ok(())
        })
    }

    pub fn list_batch_jobs(&self, limit: usize) -> AppResult<Vec<BatchJobSummary>> {
        let clamped = limit.clamp(1, 100) as i64;
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, operation_type, status, total_count, succeeded_count,
                        skipped_count, failed_count, cancelled_count,
                        duration_ms, created_at, finished_at
                 FROM batch_jobs
                 ORDER BY created_at DESC
                 LIMIT ?1",
            )?;
            let mut jobs: Vec<BatchJobSummary> = stmt
                .query_map([clamped], |row| {
                    Ok(BatchJobSummary {
                        id: row.get(0)?,
                        operation_type: row.get(1)?,
                        status: row.get(2)?,
                        total_count: row.get::<_, i64>(3)?.max(0) as usize,
                        succeeded_count: row.get::<_, i64>(4)?.max(0) as usize,
                        skipped_count: row.get::<_, i64>(5)?.max(0) as usize,
                        failed_count: row.get::<_, i64>(6)?.max(0) as usize,
                        cancelled_count: row.get::<_, i64>(7)?.max(0) as usize,
                        duration_ms: row.get(8)?,
                        created_at: row.get(9)?,
                        finished_at: row.get(10)?,
                        items: Vec::new(),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drop(stmt);

            let mut item_stmt = conn.prepare(
                "SELECT id, job_id, repository_id, repository_name, status,
                        message, snapshot_id, duration_ms, created_at
                 FROM batch_job_items
                 WHERE job_id = ?1
                 ORDER BY created_at ASC",
            )?;

            for job in &mut jobs {
                job.items = item_stmt
                    .query_map([&job.id], |row| {
                        Ok(BatchJobItemResult {
                            id: row.get(0)?,
                            job_id: row.get(1)?,
                            repository_id: row.get(2)?,
                            repository_name: row.get(3)?,
                            status: row.get(4)?,
                            message: row.get(5)?,
                            snapshot_id: row.get(6)?,
                            duration_ms: row.get(7)?,
                            created_at: row.get(8)?,
                        })
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
            }

            Ok(jobs)
        })
    }

    // ================= Release Pipelines =================

    pub fn list_release_pipelines(&self) -> AppResult<Vec<ReleasePipeline>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, description, repository_ids_json, stages_json, created_at, updated_at
                 FROM release_pipelines
                 ORDER BY updated_at DESC",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    let repo_json: String = row.get(3)?;
                    let stages_json: String = row.get(4)?;
                    let repository_ids: Vec<String> =
                        serde_json::from_str(&repo_json).unwrap_or_default();
                    let stages: Vec<PipelineStageConfig> =
                        serde_json::from_str(&stages_json).unwrap_or_default();
                    Ok(ReleasePipeline {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        description: row.get(2)?,
                        repository_ids,
                        stages,
                        created_at: row.get(5)?,
                        updated_at: row.get(6)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn get_release_pipeline(&self, pipeline_id: &str) -> AppResult<ReleasePipeline> {
        self.with_conn(|conn| {
            let found = conn
                .query_row(
                    "SELECT id, name, description, repository_ids_json, stages_json, created_at, updated_at
                     FROM release_pipelines
                     WHERE id = ?1",
                    [pipeline_id],
                    |row| {
                        let repo_json: String = row.get(3)?;
                        let stages_json: String = row.get(4)?;
                        let repository_ids: Vec<String> =
                            serde_json::from_str(&repo_json).unwrap_or_default();
                        let stages: Vec<PipelineStageConfig> =
                            serde_json::from_str(&stages_json).unwrap_or_default();
                        Ok(ReleasePipeline {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            description: row.get(2)?,
                            repository_ids,
                            stages,
                            created_at: row.get(5)?,
                            updated_at: row.get(6)?,
                        })
                    },
                )
                .optional()?;
            found.ok_or_else(|| AppError::NotFound(format!("发布流水线不存在: {pipeline_id}")))
        })
    }

    pub fn save_release_pipeline(
        &self,
        input: &SaveReleasePipelineInput,
    ) -> AppResult<ReleasePipeline> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(AppError::InvalidInput("流水线名称不能为空".to_string()));
        }
        if input.stages.is_empty() {
            return Err(AppError::InvalidInput("至少需要配置一个分支流转阶段".to_string()));
        }
        let id = input
            .id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let now = Utc::now().to_rfc3339();
        let repo_json = serde_json::to_string(&input.repository_ids)?;
        let stages_json = serde_json::to_string(&input.stages)?;

        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO release_pipelines (
                   id, name, description, repository_ids_json, stages_json, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   description = excluded.description,
                   repository_ids_json = excluded.repository_ids_json,
                   stages_json = excluded.stages_json,
                   updated_at = excluded.updated_at",
                params![id, name, input.description.trim(), repo_json, stages_json, now],
            )?;
            Ok(())
        })?;

        self.get_release_pipeline(&id)
    }

    pub fn delete_release_pipeline(&self, pipeline_id: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM release_pipelines WHERE id = ?1", [pipeline_id])?;
            Ok(())
        })
    }

    pub fn insert_pipeline_run(&self, run: &PipelineRunRecord) -> AppResult<()> {
        let results_json = serde_json::to_string(&run.results)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO pipeline_runs (
                   id, pipeline_id, pipeline_name, stage_name, source_branch, target_branch,
                   status, total_count, succeeded_count, skipped_count, failed_count,
                   results_json, duration_ms, created_at, finished_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    run.id,
                    run.pipeline_id,
                    run.pipeline_name,
                    run.stage_name,
                    run.source_branch,
                    run.target_branch,
                    run.status,
                    run.total_count as i64,
                    run.succeeded_count as i64,
                    run.skipped_count as i64,
                    run.failed_count as i64,
                    results_json,
                    run.duration_ms,
                    run.created_at,
                    run.finished_at
                ],
            )?;
            Ok(())
        })
    }

    pub fn list_pipeline_runs(
        &self,
        pipeline_id: Option<&str>,
        limit: usize,
    ) -> AppResult<Vec<PipelineRunRecord>> {
        let clamped = limit.clamp(1, 100) as i64;
        self.with_conn(|conn| {
            let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<PipelineRunRecord> {
                let res_json: String = row.get(11)?;
                let results: Vec<PipelineRepoRunResult> =
                    serde_json::from_str(&res_json).unwrap_or_default();
                Ok(PipelineRunRecord {
                    id: row.get(0)?,
                    pipeline_id: row.get(1)?,
                    pipeline_name: row.get(2)?,
                    stage_name: row.get(3)?,
                    source_branch: row.get(4)?,
                    target_branch: row.get(5)?,
                    status: row.get(6)?,
                    total_count: row.get::<_, i64>(7)?.max(0) as usize,
                    succeeded_count: row.get::<_, i64>(8)?.max(0) as usize,
                    skipped_count: row.get::<_, i64>(9)?.max(0) as usize,
                    failed_count: row.get::<_, i64>(10)?.max(0) as usize,
                    results,
                    duration_ms: row.get(12)?,
                    created_at: row.get(13)?,
                    finished_at: row.get(14)?,
                })
            };

            if let Some(pid) = pipeline_id {
                let mut stmt = conn.prepare(
                    "SELECT id, pipeline_id, pipeline_name, stage_name, source_branch, target_branch,
                            status, total_count, succeeded_count, skipped_count, failed_count,
                            results_json, duration_ms, created_at, finished_at
                     FROM pipeline_runs
                     WHERE pipeline_id = ?1
                     ORDER BY created_at DESC
                     LIMIT ?2",
                )?;
                let rows = stmt
                    .query_map(params![pid, clamped], map_row)?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                Ok(rows)
            } else {
                let mut stmt = conn.prepare(
                    "SELECT id, pipeline_id, pipeline_name, stage_name, source_branch, target_branch,
                            status, total_count, succeeded_count, skipped_count, failed_count,
                            results_json, duration_ms, created_at, finished_at
                     FROM pipeline_runs
                     ORDER BY created_at DESC
                     LIMIT ?1",
                )?;
                let rows = stmt
                    .query_map([clamped], map_row)?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                Ok(rows)
            }
        })
    }
}
