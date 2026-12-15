use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{
    CommitDetail, CommitFileItem, CommitItem, DailyCommitPoint, EventQuery, GitEventItem,
    HeatmapDayPoint, NamedCount, RepoActivityStat, StatisticsSummary, TimelinePage, TimelineQuery,
};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

pub struct UpsertCommitInput {
    pub commit_hash: String,
    pub short_hash: String,
    pub parent_hashes: String,
    pub is_merge: bool,
    pub author_name: String,
    pub author_email: String,
    pub authored_at: String,
    pub committed_at: String,
    pub subject: String,
    pub body: String,
    pub branch_hint: Option<String>,
    pub files_changed: i64,
    pub insertions: i64,
    pub deletions: i64,
    pub effective_files_changed: i64,
    pub effective_insertions: i64,
    pub effective_deletions: i64,
    pub is_outlier: bool,
    pub origin_kind: String,
    pub source_hint: Option<String>,
    pub files: Vec<UpsertCommitFileInput>,
}

pub struct UpsertCommitFileInput {
    pub file_path: String,
    pub status: String,
    pub insertions: i64,
    pub deletions: i64,
    pub is_generated: bool,
}

pub struct UpsertGitEventInput {
    pub event_type: String,
    pub ref_name: Option<String>,
    pub commit_hash: Option<String>,
    pub summary: String,
    pub occurred_at: String,
    pub dedupe_key: String,
}

impl Database {
    pub fn upsert_commits_batch(
        &self,
        repository_id: &str,
        common_git_dir: &str,
        commits: &[UpsertCommitInput],
    ) -> AppResult<usize> {
        if commits.is_empty() {
            return Ok(0);
        }
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            let mut inserted = 0usize;
            for c in commits {
                let existing_id: Option<String> = tx
                    .query_row(
                        "SELECT id FROM commits WHERE repository_id = ?1 AND commit_hash = ?2",
                        params![repository_id, c.commit_hash],
                        |row| row.get(0),
                    )
                    .optional()?;

                let commit_id = if let Some(eid) = existing_id {
                    tx.execute(
                        "UPDATE commits SET
                           branch_hint = COALESCE(?1, branch_hint),
                           parent_hashes = CASE WHEN ?2 != '' THEN ?2 ELSE parent_hashes END,
                           is_merge = CASE WHEN ?3 = 1 THEN 1 ELSE is_merge END,
                           origin_kind = CASE
                             WHEN ?4 IN ('local_unpushed', 'remote_fetched', 'local_synced') THEN ?4
                             ELSE origin_kind
                           END,
                           files_changed = CASE WHEN ?5 > 0 THEN ?5 ELSE files_changed END,
                           insertions = CASE WHEN ?6 > 0 OR ?7 > 0 THEN ?6 ELSE insertions END,
                           deletions = CASE WHEN ?6 > 0 OR ?7 > 0 THEN ?7 ELSE deletions END,
                           effective_files_changed = CASE WHEN ?5 > 0 THEN ?8 ELSE effective_files_changed END,
                           effective_insertions = CASE WHEN ?5 > 0 THEN ?9 ELSE effective_insertions END,
                           effective_deletions = CASE WHEN ?5 > 0 THEN ?10 ELSE effective_deletions END,
                           is_outlier = CASE WHEN ?5 > 0 THEN ?11 ELSE is_outlier END
                         WHERE id = ?12",
                        params![
                            c.branch_hint,
                            c.parent_hashes,
                            if c.is_merge { 1 } else { 0 },
                            c.origin_kind,
                            c.files_changed,
                            c.insertions,
                            c.deletions,
                            c.effective_files_changed,
                            c.effective_insertions,
                            c.effective_deletions,
                            if c.is_outlier { 1 } else { 0 },
                            eid
                        ],
                    )?;
                    eid
                } else {
                    let new_id = Uuid::new_v4().to_string();
                    tx.execute(
                        "INSERT INTO commits (
                           id, repository_id, common_git_dir, commit_hash, short_hash,
                           author_name, author_email, authored_at, committed_at,
                           subject, body, branch_hint, files_changed, insertions, deletions, source_hint,
                           parent_hashes, is_merge, origin_kind,
                           effective_files_changed, effective_insertions, effective_deletions, is_outlier
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
                        params![
                            new_id,
                            repository_id,
                            common_git_dir,
                            c.commit_hash,
                            c.short_hash,
                            c.author_name,
                            c.author_email,
                            c.authored_at,
                            c.committed_at,
                            c.subject,
                            c.body,
                            c.branch_hint,
                            c.files_changed,
                            c.insertions,
                            c.deletions,
                            c.source_hint,
                            c.parent_hashes,
                            if c.is_merge { 1 } else { 0 },
                            c.origin_kind,
                            c.effective_files_changed,
                            c.effective_insertions,
                            c.effective_deletions,
                            if c.is_outlier { 1 } else { 0 }
                        ],
                    )?;
                    inserted += 1;
                    new_id
                };

                for f in &c.files {
                    tx.execute(
                        "INSERT INTO commit_files (id, commit_id, file_path, status, insertions, deletions, is_generated)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                         ON CONFLICT(commit_id, file_path) DO UPDATE SET
                           status = excluded.status,
                           insertions = excluded.insertions,
                           deletions = excluded.deletions,
                           is_generated = excluded.is_generated",
                        params![
                            Uuid::new_v4().to_string(),
                            commit_id,
                            f.file_path,
                            f.status,
                            f.insertions,
                            f.deletions,
                            if f.is_generated { 1 } else { 0 }
                        ],
                    )?;
                }
            }
            tx.commit()?;
            Ok(inserted)
        })
    }

    pub fn insert_git_events_batch(
        &self,
        repository_id: &str,
        events: &[UpsertGitEventInput],
    ) -> AppResult<usize> {
        if events.is_empty() {
            return Ok(0);
        }
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            let mut count = 0usize;
            for ev in events {
                let changed = tx.execute(
                    "INSERT OR IGNORE INTO git_events (id, repository_id, event_type, ref_name, commit_hash, summary, occurred_at, dedupe_key)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        Uuid::new_v4().to_string(),
                        repository_id,
                        ev.event_type,
                        ev.ref_name,
                        ev.commit_hash,
                        ev.summary,
                        ev.occurred_at,
                        ev.dedupe_key
                    ],
                )?;
                count += changed;
            }
            tx.commit()?;
            Ok(count)
        })
    }

    pub fn list_commits(&self, query: &TimelineQuery) -> AppResult<TimelinePage> {
        let mut conditions = Vec::new();
        let mut args: Vec<rusqlite::types::Value> = Vec::new();

        if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let pattern = format!("%{}%", search.to_lowercase());
            let idx = args.len() + 1;
            conditions.push(format!(
                "(LOWER(c.subject) LIKE ?{idx} OR LOWER(r.name) LIKE ?{idx} OR LOWER(c.author_name) LIKE ?{idx} OR LOWER(COALESCE(c.branch_hint, '')) LIKE ?{idx} OR LOWER(c.short_hash) LIKE ?{idx})"
            ));
            args.push(rusqlite::types::Value::Text(pattern));
        }

        if let Some(repo_id) = query.repository_id.as_deref().filter(|s| !s.is_empty()) {
            let idx = args.len() + 1;
            conditions.push(format!("c.repository_id = ?{idx}"));
            args.push(rusqlite::types::Value::Text(repo_id.to_string()));
        }

        if let Some(branch) = query.branch.as_deref().filter(|s| !s.is_empty()) {
            let idx = args.len() + 1;
            conditions.push(format!("LOWER(COALESCE(c.branch_hint, '')) LIKE ?{idx}"));
            args.push(rusqlite::types::Value::Text(format!("%{}%", branch.to_lowercase())));
        }

        if let Some(author) = query.author.as_deref().filter(|s| !s.is_empty()) {
            let idx = args.len() + 1;
            conditions.push(format!("LOWER(c.author_name) LIKE ?{idx}"));
            args.push(rusqlite::types::Value::Text(format!("%{}%", author.to_lowercase())));
        }

        if query.only_local_unpushed.unwrap_or(false) {
            conditions.push("c.origin_kind = 'local_unpushed'".to_string());
        }

        match query.origin_kind.as_deref() {
            Some("local") => {
                conditions.push("c.origin_kind IN ('local_unpushed', 'local_synced')".to_string())
            }
            Some("local_unpushed") => conditions.push("c.origin_kind = 'local_unpushed'".to_string()),
            Some("local_synced") => conditions.push("c.origin_kind = 'local_synced'".to_string()),
            Some("remote_fetched") => conditions.push("c.origin_kind = 'remote_fetched'".to_string()),
            Some("imported") => conditions.push("c.origin_kind = 'imported'".to_string()),
            _ => {}
        }

        if query.exclude_merges.unwrap_or(false) {
            conditions.push("c.is_merge = 0".to_string());
        }

        if let Some(days) = query.range_days.filter(|d| *d > 0) {
            let cutoff = (chrono::Utc::now() - chrono::Duration::days(days)).to_rfc3339();
            let idx = args.len() + 1;
            conditions.push(format!("c.committed_at >= ?{idx}"));
            args.push(rusqlite::types::Value::Text(cutoff));
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };

        let limit = query.limit.unwrap_or(50).clamp(1, 300);
        let offset = query.offset.unwrap_or(0).max(0);

        self.with_conn(|conn| {
            let count_sql = format!(
                "SELECT COUNT(*) FROM commits c
                 JOIN repositories r ON r.id = c.repository_id
                 LEFT JOIN repository_status s ON s.repository_id = r.id
                 {where_clause}"
            );
            let params_refs: Vec<&dyn rusqlite::ToSql> =
                args.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
            let total: i64 = conn.query_row(&count_sql, params_refs.as_slice(), |row| row.get(0))?;

            let list_sql = format!(
                "SELECT c.id, c.repository_id, r.name, c.common_git_dir, c.commit_hash, c.short_hash,
                        c.author_name, c.author_email, c.authored_at, c.committed_at, c.subject, c.body,
                        c.branch_hint, c.files_changed, c.insertions, c.deletions, c.source_hint,
                        c.parent_hashes, c.is_merge, c.origin_kind,
                        c.effective_files_changed, c.effective_insertions, c.effective_deletions, c.is_outlier
                 FROM commits c
                 JOIN repositories r ON r.id = c.repository_id
                 LEFT JOIN repository_status s ON s.repository_id = r.id
                 {where_clause}
                 ORDER BY c.committed_at DESC
                 LIMIT {limit} OFFSET {offset}"
            );

            let mut stmt = conn.prepare(&list_sql)?;
            let items = stmt
                .query_map(params_refs.as_slice(), |row| {
                    Ok(CommitItem {
                        id: row.get(0)?,
                        repository_id: row.get(1)?,
                        repository_name: row.get(2)?,
                        common_git_dir: row.get(3)?,
                        commit_hash: row.get(4)?,
                        short_hash: row.get(5)?,
                        author_name: row.get(6)?,
                        author_email: row.get(7)?,
                        authored_at: row.get(8)?,
                        committed_at: row.get(9)?,
                        subject: row.get(10)?,
                        body: row.get(11)?,
                        branch_hint: row.get(12)?,
                        files_changed: row.get(13)?,
                        insertions: row.get(14)?,
                        deletions: row.get(15)?,
                        source_hint: row.get(16)?,
                        parent_hashes: row.get(17)?,
                        is_merge: row.get::<_, i64>(18)? != 0,
                        origin_kind: row.get(19)?,
                        effective_files_changed: row.get(20)?,
                        effective_insertions: row.get(21)?,
                        effective_deletions: row.get(22)?,
                        is_outlier: row.get::<_, i64>(23)? != 0,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;

            let has_more = offset + (items.len() as i64) < total;
            Ok(TimelinePage {
                items,
                total,
                has_more,
            })
        })
    }

    pub fn list_git_events(&self, query: &EventQuery) -> AppResult<Vec<GitEventItem>> {
        let limit = query.limit.unwrap_or(80).clamp(1, 300);
        self.with_conn(|conn| {
            let mut sql = String::from(
                "SELECT e.id, e.repository_id, r.name, e.event_type, e.ref_name, e.commit_hash, e.summary, e.occurred_at
                 FROM git_events e
                 JOIN repositories r ON r.id = e.repository_id",
            );
            let mut args: Vec<rusqlite::types::Value> = Vec::new();
            if let Some(repo_id) = query.repository_id.as_deref().filter(|s| !s.is_empty()) {
                sql.push_str(" WHERE e.repository_id = ?1");
                args.push(rusqlite::types::Value::Text(repo_id.to_string()));
            }
            sql.push_str(&format!(" ORDER BY e.occurred_at DESC LIMIT {limit}"));

            let mut stmt = conn.prepare(&sql)?;
            let params_refs: Vec<&dyn rusqlite::ToSql> =
                args.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
            let items = stmt
                .query_map(params_refs.as_slice(), |row| {
                    Ok(GitEventItem {
                        id: row.get(0)?,
                        repository_id: row.get(1)?,
                        repository_name: row.get(2)?,
                        event_type: row.get(3)?,
                        ref_name: row.get(4)?,
                        commit_hash: row.get(5)?,
                        summary: row.get(6)?,
                        occurred_at: row.get(7)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(items)
        })
    }

    pub fn get_commit_detail(&self, commit_id: &str) -> AppResult<CommitDetail> {
        self.with_conn(|conn| {
            let commit = conn
                .query_row(
                    "SELECT c.id, c.repository_id, r.name, c.common_git_dir, c.commit_hash, c.short_hash,
                            c.author_name, c.author_email, c.authored_at, c.committed_at, c.subject, c.body,
                            c.branch_hint, c.files_changed, c.insertions, c.deletions, c.source_hint,
                            c.parent_hashes, c.is_merge, c.origin_kind,
                            c.effective_files_changed, c.effective_insertions, c.effective_deletions, c.is_outlier
                     FROM commits c
                     JOIN repositories r ON r.id = c.repository_id
                     WHERE c.id = ?1",
                    [commit_id],
                    |row| {
                        Ok(CommitItem {
                            id: row.get(0)?,
                            repository_id: row.get(1)?,
                            repository_name: row.get(2)?,
                            common_git_dir: row.get(3)?,
                            commit_hash: row.get(4)?,
                            short_hash: row.get(5)?,
                            author_name: row.get(6)?,
                            author_email: row.get(7)?,
                            authored_at: row.get(8)?,
                            committed_at: row.get(9)?,
                            subject: row.get(10)?,
                            body: row.get(11)?,
                            branch_hint: row.get(12)?,
                            files_changed: row.get(13)?,
                            insertions: row.get(14)?,
                            deletions: row.get(15)?,
                            source_hint: row.get(16)?,
                            parent_hashes: row.get(17)?,
                            is_merge: row.get::<_, i64>(18)? != 0,
                            origin_kind: row.get(19)?,
                            effective_files_changed: row.get(20)?,
                            effective_insertions: row.get(21)?,
                            effective_deletions: row.get(22)?,
                            is_outlier: row.get::<_, i64>(23)? != 0,
                        })
                    },
                )
                .optional()?
                .ok_or_else(|| AppError::NotFound(format!("提交记录不存在: {commit_id}")))?;

            let mut stmt = conn.prepare(
                "SELECT id, commit_id, file_path, status, insertions, deletions, is_generated
                 FROM commit_files WHERE commit_id = ?1 ORDER BY is_generated ASC, file_path ASC",
            )?;
            let files = stmt
                .query_map([commit_id], |row| {
                    Ok(CommitFileItem {
                        id: row.get(0)?,
                        commit_id: row.get(1)?,
                        file_path: row.get(2)?,
                        status: row.get(3)?,
                        insertions: row.get(4)?,
                        deletions: row.get(5)?,
                        is_generated: row.get::<_, i64>(6)? != 0,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;

            Ok(CommitDetail { commit, files })
        })
    }

    pub fn update_commit_files_stats(
        &self,
        commit_id: &str,
        files: &[UpsertCommitFileInput],
    ) -> AppResult<()> {
        let files_changed = files.len() as i64;
        let insertions: i64 = files.iter().map(|f| f.insertions).sum();
        let deletions: i64 = files.iter().map(|f| f.deletions).sum();
        let eff_files: Vec<&UpsertCommitFileInput> =
            files.iter().filter(|f| !f.is_generated).collect();
        let effective_files_changed = eff_files.len() as i64;
        let effective_insertions: i64 = eff_files.iter().map(|f| f.insertions).sum();
        let effective_deletions: i64 = eff_files.iter().map(|f| f.deletions).sum();
        let is_outlier = if (effective_insertions + effective_deletions) > 50_000 {
            1
        } else {
            0
        };
        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            tx.execute(
                "UPDATE commits SET
                   files_changed = ?1, insertions = ?2, deletions = ?3,
                   effective_files_changed = ?4, effective_insertions = ?5, effective_deletions = ?6, is_outlier = ?7
                 WHERE id = ?8",
                params![
                    files_changed,
                    insertions,
                    deletions,
                    effective_files_changed,
                    effective_insertions,
                    effective_deletions,
                    is_outlier,
                    commit_id
                ],
            )?;
            for f in files {
                tx.execute(
                    "INSERT INTO commit_files (id, commit_id, file_path, status, insertions, deletions, is_generated)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT(commit_id, file_path) DO UPDATE SET
                       status = excluded.status,
                       insertions = excluded.insertions,
                       deletions = excluded.deletions,
                       is_generated = excluded.is_generated",
                    params![
                        Uuid::new_v4().to_string(),
                        commit_id,
                        f.file_path,
                        f.status,
                        f.insertions,
                        f.deletions,
                        if f.is_generated { 1 } else { 0 }
                    ],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn get_statistics(&self, days: i64) -> AppResult<StatisticsSummary> {
        let window_days = days.clamp(1, 365);
        let cutoff = (chrono::Utc::now() - chrono::Duration::days(window_days - 1))
            .format("%Y-%m-%d")
            .to_string();
        let heatmap_cutoff = (chrono::Utc::now() - chrono::Duration::days(364))
            .format("%Y-%m-%d")
            .to_string();

        self.with_conn(|conn| {
            let dedup_cte = "
                WITH dedup AS (
                  SELECT * FROM (
                    SELECT c.*,
                           ROW_NUMBER() OVER (PARTITION BY c.common_git_dir, c.commit_hash ORDER BY c.id ASC) AS rn
                    FROM commits c
                    WHERE SUBSTR(c.committed_at, 1, 10) >= ?1
                  ) WHERE rn = 1
                )
            ";

            let (
                active_projects,
                total_commits,
                total_files_changed,
                raw_insertions,
                raw_deletions,
                effective_files_changed,
                effective_insertions,
                effective_deletions,
                outlier_commit_count,
                merge_commit_count,
            ): (i64, i64, i64, i64, i64, i64, i64, i64, i64, i64) = conn.query_row(
                &format!(
                    "{dedup_cte}
                     SELECT
                       COUNT(DISTINCT repository_id),
                       COUNT(*),
                       COALESCE(SUM(files_changed), 0),
                       COALESCE(SUM(insertions), 0),
                       COALESCE(SUM(deletions), 0),
                       COALESCE(SUM(CASE WHEN is_merge = 0 AND is_outlier = 0 THEN effective_files_changed ELSE 0 END), 0),
                       COALESCE(SUM(CASE WHEN is_merge = 0 AND is_outlier = 0 THEN effective_insertions ELSE 0 END), 0),
                       COALESCE(SUM(CASE WHEN is_merge = 0 AND is_outlier = 0 THEN effective_deletions ELSE 0 END), 0),
                       COALESCE(SUM(CASE WHEN is_outlier = 1 THEN 1 ELSE 0 END), 0),
                       COALESCE(SUM(CASE WHEN is_merge = 1 THEN 1 ELSE 0 END), 0)
                     FROM dedup"
                ),
                [&cutoff],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                        row.get(7)?,
                        row.get(8)?,
                        row.get(9)?,
                    ))
                },
            )?;

            let mut daily_stmt = conn.prepare(&format!(
                "{dedup_cte}
                 SELECT SUBSTR(committed_at, 1, 10) AS day,
                        COUNT(*),
                        COALESCE(SUM(files_changed), 0),
                        COALESCE(SUM(insertions), 0),
                        COALESCE(SUM(deletions), 0),
                        COALESCE(SUM(CASE WHEN is_merge = 0 AND is_outlier = 0 THEN effective_insertions ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN is_merge = 0 AND is_outlier = 0 THEN effective_deletions ELSE 0 END), 0)
                 FROM dedup
                 GROUP BY day
                 ORDER BY day ASC"
            ))?;
            let raw_daily: std::collections::HashMap<String, DailyCommitPoint> = daily_stmt
                .query_map([&cutoff], |row| {
                    let date: String = row.get(0)?;
                    Ok((
                        date.clone(),
                        DailyCommitPoint {
                            date,
                            commits: row.get(1)?,
                            files_changed: row.get(2)?,
                            insertions: row.get(3)?,
                            deletions: row.get(4)?,
                            effective_insertions: row.get(5)?,
                            effective_deletions: row.get(6)?,
                        },
                    ))
                })?
                .collect::<rusqlite::Result<std::collections::HashMap<_, _>>>()?;

            let today = chrono::Local::now().date_naive();
            let mut daily_series = Vec::with_capacity(window_days as usize);
            for offset in (0..window_days).rev() {
                let d = today - chrono::Duration::days(offset);
                let key = d.format("%Y-%m-%d").to_string();
                if let Some(point) = raw_daily.get(&key) {
                    daily_series.push(point.clone());
                } else {
                    daily_series.push(DailyCommitPoint {
                        date: key,
                        commits: 0,
                        files_changed: 0,
                        insertions: 0,
                        deletions: 0,
                        effective_insertions: 0,
                        effective_deletions: 0,
                    });
                }
            }

            let mut top_stmt = conn.prepare(&format!(
                "{dedup_cte}
                 SELECT d.repository_id, r.name,
                        COUNT(*),
                        COALESCE(SUM(d.files_changed), 0),
                        COALESCE(SUM(d.insertions), 0),
                        COALESCE(SUM(d.deletions), 0),
                        COALESCE(SUM(CASE WHEN d.is_merge = 0 AND d.is_outlier = 0 THEN d.effective_insertions ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN d.is_merge = 0 AND d.is_outlier = 0 THEN d.effective_deletions ELSE 0 END), 0)
                 FROM dedup d
                 JOIN repositories r ON r.id = d.repository_id
                 GROUP BY d.repository_id, r.name
                 ORDER BY COUNT(*) DESC
                 LIMIT 8"
            ))?;
            let top_repositories = top_stmt
                .query_map([&cutoff], |row| {
                    Ok(RepoActivityStat {
                        repository_id: row.get(0)?,
                        repository_name: row.get(1)?,
                        commits: row.get(2)?,
                        files_changed: row.get(3)?,
                        insertions: row.get(4)?,
                        deletions: row.get(5)?,
                        effective_insertions: row.get(6)?,
                        effective_deletions: row.get(7)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;

            // Commit type breakdown (feat/fix/refactor/chore/docs/other)
            let mut subject_stmt = conn.prepare(&format!(
                "{dedup_cte} SELECT subject, origin_kind FROM dedup"
            ))?;
            let mut type_counts: std::collections::HashMap<&'static str, i64> =
                std::collections::HashMap::new();
            let mut origin_counts: std::collections::HashMap<String, i64> =
                std::collections::HashMap::new();
            let subj_rows = subject_stmt.query_map([&cutoff], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            for r in subj_rows {
                let (subj, origin) = r?;
                let kind = classify_commit_subject(&subj);
                *type_counts.entry(kind).or_insert(0) += 1;
                *origin_counts.entry(origin).or_insert(0) += 1;
            }
            let mut commit_type_breakdown: Vec<NamedCount> = type_counts
                .into_iter()
                .map(|(k, count)| NamedCount {
                    name: k.to_string(),
                    count,
                })
                .collect();
            commit_type_breakdown.sort_by(|a, b| b.count.cmp(&a.count));

            let mut origin_breakdown: Vec<NamedCount> = origin_counts
                .into_iter()
                .map(|(name, count)| NamedCount { name, count })
                .collect();
            origin_breakdown.sort_by(|a, b| b.count.cmp(&a.count));

            // 365-day heatmap
            let mut hm_stmt = conn.prepare(
                "WITH hm_dedup AS (
                   SELECT * FROM (
                     SELECT c.committed_at,
                            c.is_merge,
                            c.is_outlier,
                            c.insertions,
                            c.deletions,
                            c.effective_insertions,
                            c.effective_deletions,
                            ROW_NUMBER() OVER (PARTITION BY c.common_git_dir, c.commit_hash ORDER BY c.id ASC) AS rn
                     FROM commits c
                     WHERE SUBSTR(c.committed_at, 1, 10) >= ?1
                   ) WHERE rn = 1
                 )
                 SELECT SUBSTR(committed_at, 1, 10) AS day,
                        COUNT(*),
                        COALESCE(SUM(insertions), 0),
                        COALESCE(SUM(deletions), 0),
                        COALESCE(SUM(CASE WHEN is_merge = 0 AND is_outlier = 0 THEN effective_insertions ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN is_merge = 0 AND is_outlier = 0 THEN effective_deletions ELSE 0 END), 0)
                 FROM hm_dedup
                 GROUP BY day",
            )?;
            let hm_map: std::collections::HashMap<String, (i64, i64, i64, i64, i64)> = hm_stmt
                .query_map([&heatmap_cutoff], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        (
                            row.get::<_, i64>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, i64>(3)?,
                            row.get::<_, i64>(4)?,
                            row.get::<_, i64>(5)?,
                        ),
                    ))
                })?
                .collect::<rusqlite::Result<std::collections::HashMap<_, _>>>()?;
            let mut heatmap_series = Vec::with_capacity(365);
            for offset in (0..365).rev() {
                let d = today - chrono::Duration::days(offset);
                let key = d.format("%Y-%m-%d").to_string();
                let (commits, insertions, deletions, effective_insertions, effective_deletions) =
                    hm_map.get(&key).copied().unwrap_or((0, 0, 0, 0, 0));
                heatmap_series.push(HeatmapDayPoint {
                    date: key,
                    commits,
                    insertions,
                    deletions,
                    effective_insertions,
                    effective_deletions,
                });
            }

            Ok(StatisticsSummary {
                days: window_days,
                active_projects,
                total_commits,
                total_files_changed,
                total_insertions: raw_insertions,
                total_deletions: raw_deletions,
                effective_files_changed,
                effective_insertions,
                effective_deletions,
                effective_net_lines: effective_insertions - effective_deletions,
                raw_insertions,
                raw_deletions,
                outlier_commit_count,
                merge_commit_count,
                commit_type_breakdown,
                origin_breakdown,
                heatmap_series,
                daily_series,
                top_repositories,
            })
        })
    }
}

fn classify_commit_subject(subject: &str) -> &'static str {
    let lower = subject.trim().to_lowercase();
    for (prefix, label) in [
        ("feat", "feat"),
        ("fix", "fix"),
        ("refactor", "refactor"),
        ("chore", "chore"),
        ("docs", "docs"),
        ("perf", "perf"),
        ("test", "test"),
        ("ci", "ci"),
        ("build", "build"),
        ("style", "style"),
    ] {
        if lower.starts_with(&format!("{prefix}:")) || lower.starts_with(&format!("{prefix}(")) {
            return label;
        }
    }
    if lower.starts_with("merge ") {
        return "merge";
    }
    "other"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repositories::{UpsertRepoInput, UpsertStatusInput};
    use crate::models::RepoType;

    #[test]
    fn commit_deduplicates_by_repository_and_hash() {
        let db = Database::open_in_memory().unwrap();
        let repo_id = db
            .upsert_repository_and_status(
                &UpsertRepoInput {
                    id: "repo-1".into(),
                    name: "demo".into(),
                    root_path: "/tmp/demo".into(),
                    git_dir: "/tmp/demo/.git".into(),
                    common_git_dir: "/tmp/demo/.git".into(),
                    repo_type: RepoType::Normal,
                    remote_url_sanitized: None,
                    remote_platform: None,
                    is_accessible: true,
                    access_error: None,
                    last_commit_at: None,
                    last_activity_at: None,
                    last_modified_at: None,
                },
                &UpsertStatusInput {
                    repository_id: "repo-1".into(),
                    current_branch: Some("main".into()),
                    head_oid: Some("abc".into()),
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
                },
            )
            .unwrap();

        let commit = UpsertCommitInput {
            commit_hash: "1111111111111111111111111111111111111111".into(),
            short_hash: "1111111".into(),
            parent_hashes: String::new(),
            is_merge: false,
            author_name: "Alice".into(),
            author_email: "alice@example.com".into(),
            authored_at: "2026-12-13T10:00:00Z".into(),
            committed_at: "2026-12-13T10:00:00Z".into(),
            subject: "feat: init".into(),
            body: String::new(),
            branch_hint: Some("main".into()),
            files_changed: 2,
            insertions: 10,
            deletions: 3,
            effective_files_changed: 2,
            effective_insertions: 10,
            effective_deletions: 3,
            is_outlier: false,
            origin_kind: "local_unpushed".into(),
            source_hint: None,
            files: vec![],
        };

        let first = db
            .upsert_commits_batch(&repo_id, "/tmp/demo/.git", &[commit])
            .unwrap();
        assert_eq!(first, 1);

        let dup = UpsertCommitInput {
            commit_hash: "1111111111111111111111111111111111111111".into(),
            short_hash: "1111111".into(),
            parent_hashes: String::new(),
            is_merge: false,
            author_name: "Alice".into(),
            author_email: "alice@example.com".into(),
            authored_at: "2026-12-13T10:00:00Z".into(),
            committed_at: "2026-12-13T10:00:00Z".into(),
            subject: "feat: init".into(),
            body: String::new(),
            branch_hint: Some("feature/copy".into()),
            files_changed: 2,
            insertions: 10,
            deletions: 3,
            effective_files_changed: 2,
            effective_insertions: 10,
            effective_deletions: 3,
            is_outlier: false,
            origin_kind: "local_unpushed".into(),
            source_hint: None,
            files: vec![],
        };
        let second = db
            .upsert_commits_batch(&repo_id, "/tmp/demo/.git", &[dup])
            .unwrap();
        assert_eq!(second, 0);

        let page = db
            .list_commits(&TimelineQuery {
                search: None,
                repository_id: Some(repo_id),
                branch: None,
                author: None,
                only_local_unpushed: None,
                origin_kind: None,
                exclude_merges: None,
                range_days: None,
                limit: Some(10),
                offset: Some(0),
            })
            .unwrap();
        assert_eq!(page.total, 1);
    }

    #[test]
    fn statistics_filters_generated_files_dedups_common_dir_and_tracks_outliers() {
        let db = Database::open_in_memory().unwrap();
        let make_repo = |id: &str, name: &str, path: &str| UpsertRepoInput {
            id: id.into(),
            name: name.into(),
            root_path: path.into(),
            git_dir: format!("{path}/.git"),
            common_git_dir: "/tmp/shared/.git".into(),
            repo_type: RepoType::Normal,
            remote_url_sanitized: None,
            remote_platform: None,
            is_accessible: true,
            access_error: None,
            last_commit_at: None,
            last_activity_at: None,
            last_modified_at: None,
        };
        let make_status = |id: &str| UpsertStatusInput {
            repository_id: id.into(),
            current_branch: Some("main".into()),
            head_oid: Some("abc".into()),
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
        let r1 = db
            .upsert_repository_and_status(&make_repo("r1", "main-wt", "/tmp/w1"), &make_status("r1"))
            .unwrap();
        let r2 = db
            .upsert_repository_and_status(&make_repo("r2", "extra-wt", "/tmp/w2"), &make_status("r2"))
            .unwrap();

        let today = chrono::Utc::now().to_rfc3339();
        let c_normal = UpsertCommitInput {
            commit_hash: "aaaa1111".into(),
            short_hash: "aaaa111".into(),
            parent_hashes: "0000".into(),
            is_merge: false,
            author_name: "Dev".into(),
            author_email: "d@x.com".into(),
            authored_at: today.clone(),
            committed_at: today.clone(),
            subject: "feat: real code".into(),
            body: String::new(),
            branch_hint: Some("main".into()),
            files_changed: 2,
            insertions: 5020,
            deletions: 10,
            effective_files_changed: 1,
            effective_insertions: 20,
            effective_deletions: 10,
            is_outlier: false,
            origin_kind: "local_unpushed".into(),
            source_hint: None,
            files: vec![],
        };
        let c_outlier = UpsertCommitInput {
            commit_hash: "bbbb2222".into(),
            short_hash: "bbbb222".into(),
            parent_hashes: "aaaa1111".into(),
            is_merge: false,
            author_name: "Dev".into(),
            author_email: "d@x.com".into(),
            authored_at: today.clone(),
            committed_at: today.clone(),
            subject: "chore: bulk import".into(),
            body: String::new(),
            branch_hint: Some("main".into()),
            files_changed: 1,
            insertions: 90_000,
            deletions: 0,
            effective_files_changed: 1,
            effective_insertions: 90_000,
            effective_deletions: 0,
            is_outlier: true,
            origin_kind: "imported".into(),
            source_hint: None,
            files: vec![],
        };

        // Insert into both worktrees sharing common_git_dir
        db.upsert_commits_batch(&r1, "/tmp/shared/.git", &[c_normal, c_outlier])
            .unwrap();
        let c_normal_dup = UpsertCommitInput {
            commit_hash: "aaaa1111".into(),
            short_hash: "aaaa111".into(),
            parent_hashes: "0000".into(),
            is_merge: false,
            author_name: "Dev".into(),
            author_email: "d@x.com".into(),
            authored_at: today.clone(),
            committed_at: today,
            subject: "feat: real code".into(),
            body: String::new(),
            branch_hint: Some("main".into()),
            files_changed: 2,
            insertions: 5020,
            deletions: 10,
            effective_files_changed: 1,
            effective_insertions: 20,
            effective_deletions: 10,
            is_outlier: false,
            origin_kind: "local_unpushed".into(),
            source_hint: None,
            files: vec![],
        };
        db.upsert_commits_batch(&r2, "/tmp/shared/.git", &[c_normal_dup])
            .unwrap();

        let stats = db.get_statistics(7).unwrap();
        assert_eq!(stats.total_commits, 2); // deduplicated across common_git_dir
        assert_eq!(stats.effective_insertions, 20);
        assert_eq!(stats.effective_deletions, 10);
        assert_eq!(stats.effective_net_lines, 10);
        assert_eq!(stats.raw_insertions, 95020);
        assert_eq!(stats.outlier_commit_count, 1);

        let today_key = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let hm_today = stats
            .heatmap_series
            .iter()
            .find(|p| p.date == today_key)
            .expect("today should exist in 365-day heatmap");
        assert_eq!(hm_today.commits, 2);
        assert_eq!(hm_today.insertions, 95020);
        assert_eq!(hm_today.deletions, 10);
        assert_eq!(hm_today.effective_insertions, 20);
        assert_eq!(hm_today.effective_deletions, 10);
    }
}
