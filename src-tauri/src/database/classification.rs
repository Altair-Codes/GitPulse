use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{
    ClassificationApplyResult, ClassificationRule, ClassificationRuleInput, RepoTag,
};
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;
use uuid::Uuid;

impl Database {
    pub fn list_classification_rules(&self) -> AppResult<Vec<ClassificationRule>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, enabled, priority, match_type, pattern,
                        target_group_id, target_tag_name, COALESCE(target_tag_color, 'cobalt'),
                        is_builtin, created_at
                 FROM classification_rules
                 ORDER BY priority ASC, created_at ASC",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(ClassificationRule {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        enabled: row.get::<_, i64>(2)? != 0,
                        priority: row.get(3)?,
                        match_type: row.get(4)?,
                        pattern: row.get(5)?,
                        target_group_id: row.get(6)?,
                        target_tag_name: row.get(7)?,
                        target_tag_color: row.get(8)?,
                        is_builtin: row.get::<_, i64>(9)? != 0,
                        created_at: row.get(10)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn save_classification_rule(
        &self,
        input: &ClassificationRuleInput,
    ) -> AppResult<ClassificationRule> {
        let name = input.name.trim();
        let pattern = input.pattern.trim();
        if name.is_empty() || pattern.is_empty() {
            return Err(AppError::InvalidInput("规则名称与匹配表达式均不能为空".to_string()));
        }
        if !matches!(
            input.match_type.as_str(),
            "path_contains" | "name_regex" | "remote_contains" | "marker_file"
        ) {
            return Err(AppError::InvalidInput(format!(
                "不支持的匹配类型: {}",
                input.match_type
            )));
        }
        if input.match_type == "name_regex" {
            regex::Regex::new(pattern)
                .map_err(|e| AppError::InvalidInput(format!("正则表达式无效: {e}")))?;
        }
        let target_group_id = input
            .target_group_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let target_tag_name = input
            .target_tag_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        if target_group_id.is_none() && target_tag_name.is_none() {
            return Err(AppError::InvalidInput("请至少设置目标分组或目标标签之一".to_string()));
        }
        let target_tag_color = input
            .target_tag_color
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("cobalt")
            .to_string();

        let id = input
            .id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("rule-{}", Uuid::new_v4().simple()));
        let now = Utc::now().to_rfc3339();

        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO classification_rules (
                   id, name, enabled, priority, match_type, pattern,
                   target_group_id, target_tag_name, target_tag_color, is_builtin, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   enabled = excluded.enabled,
                   priority = excluded.priority,
                   match_type = excluded.match_type,
                   pattern = excluded.pattern,
                   target_group_id = excluded.target_group_id,
                   target_tag_name = excluded.target_tag_name,
                   target_tag_color = excluded.target_tag_color",
                params![
                    id,
                    name,
                    if input.enabled { 1 } else { 0 },
                    input.priority,
                    input.match_type,
                    pattern,
                    target_group_id,
                    target_tag_name,
                    target_tag_color,
                    now
                ],
            )?;
            let rule = conn.query_row(
                "SELECT id, name, enabled, priority, match_type, pattern,
                        target_group_id, target_tag_name, COALESCE(target_tag_color, 'cobalt'),
                        is_builtin, created_at
                 FROM classification_rules WHERE id = ?1",
                [&id],
                |row| {
                    Ok(ClassificationRule {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        enabled: row.get::<_, i64>(2)? != 0,
                        priority: row.get(3)?,
                        match_type: row.get(4)?,
                        pattern: row.get(5)?,
                        target_group_id: row.get(6)?,
                        target_tag_name: row.get(7)?,
                        target_tag_color: row.get(8)?,
                        is_builtin: row.get::<_, i64>(9)? != 0,
                        created_at: row.get(10)?,
                    })
                },
            )?;
            Ok(rule)
        })
    }

    pub fn delete_classification_rule(&self, rule_id: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM classification_rules WHERE id = ?1", [rule_id])?;
            Ok(())
        })
    }

    pub fn list_tags(&self) -> AppResult<Vec<RepoTag>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, color FROM tags ORDER BY name ASC",
            )?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(RepoTag {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        color: row.get(2)?,
                        source: "defined".to_string(),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn list_repo_tags(&self, repository_id: &str) -> AppResult<Vec<RepoTag>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.name, t.color, rt.source
                 FROM repository_tags rt
                 JOIN tags t ON t.id = rt.tag_id
                 WHERE rt.repository_id = ?1
                 ORDER BY t.name ASC",
            )?;
            let rows = stmt
                .query_map([repository_id], |row| {
                    Ok(RepoTag {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        color: row.get(2)?,
                        source: row.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn add_repository_tag(
        &self,
        repository_id: &str,
        tag_name: &str,
        color: &str,
    ) -> AppResult<Vec<RepoTag>> {
        let name = tag_name.trim();
        if name.is_empty() {
            return Err(AppError::InvalidInput("标签名称不能为空".to_string()));
        }
        let now = Utc::now().to_rfc3339();
        let tag_color = if color.trim().is_empty() { "cobalt" } else { color.trim() };

        self.with_conn(|conn| {
            let tx = conn.transaction()?;
            let existing_tag_id: Option<String> = tx
                .query_row("SELECT id FROM tags WHERE name = ?1", [name], |row| row.get(0))
                .optional()?;
            let tag_id = if let Some(tid) = existing_tag_id {
                tid
            } else {
                let new_id = format!("tag-{}", Uuid::new_v4().simple());
                tx.execute(
                    "INSERT INTO tags (id, name, color, created_at) VALUES (?1, ?2, ?3, ?4)",
                    params![new_id, name, tag_color, now],
                )?;
                new_id
            };
            tx.execute(
                "INSERT INTO repository_tags (repository_id, tag_id, source, created_at)
                 VALUES (?1, ?2, 'manual', ?3)
                 ON CONFLICT(repository_id, tag_id) DO UPDATE SET source = 'manual'",
                params![repository_id, tag_id, now],
            )?;
            tx.commit()?;
            Ok(())
        })?;
        self.list_repo_tags(repository_id)
    }

    pub fn remove_repository_tag(
        &self,
        repository_id: &str,
        tag_id: &str,
    ) -> AppResult<Vec<RepoTag>> {
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM repository_tags WHERE repository_id = ?1 AND tag_id = ?2",
                params![repository_id, tag_id],
            )?;
            Ok(())
        })?;
        self.list_repo_tags(repository_id)
    }

    pub fn apply_classification_updates(
        &self,
        group_updates: &[(String, String)],
        tag_updates: &[(String, Vec<(String, String)>)],
        skipped_locked: usize,
    ) -> AppResult<ClassificationApplyResult> {
        let now = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let tx = conn.transaction()?;

            let mut updated_groups = 0usize;
            for (repo_id, group_id) in group_updates {
                let changed = tx.execute(
                    "UPDATE repositories SET group_id = ?1, updated_at = ?2
                     WHERE id = ?3 AND COALESCE(group_locked, 0) = 0",
                    params![group_id, now, repo_id],
                )?;
                updated_groups += changed;
            }

            // Cache existing tag name -> id map
            let mut tag_map: HashMap<String, String> = {
                let mut stmt = tx.prepare("SELECT id, name FROM tags")?;
                let rows = stmt
                    .query_map([], |row| Ok((row.get::<_, String>(1)?, row.get::<_, String>(0)?)))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows.into_iter().collect()
            };

            let mut updated_tags = 0usize;
            for (repo_id, tags) in tag_updates {
                tx.execute(
                    "DELETE FROM repository_tags WHERE repository_id = ?1 AND source = 'auto'",
                    [repo_id],
                )?;
                for (tag_name, tag_color) in tags {
                    let tag_id = if let Some(tid) = tag_map.get(tag_name) {
                        tid.clone()
                    } else {
                        let new_id = format!("tag-{}", Uuid::new_v4().simple());
                        tx.execute(
                            "INSERT INTO tags (id, name, color, created_at) VALUES (?1, ?2, ?3, ?4)",
                            params![new_id, tag_name, tag_color, now],
                        )?;
                        tag_map.insert(tag_name.clone(), new_id.clone());
                        new_id
                    };
                    let changed = tx.execute(
                        "INSERT OR IGNORE INTO repository_tags (repository_id, tag_id, source, created_at)
                         VALUES (?1, ?2, 'auto', ?3)",
                        params![repo_id, tag_id, now],
                    )?;
                    updated_tags += changed;
                }
            }

            tx.commit()?;
            Ok(ClassificationApplyResult {
                updated_groups,
                updated_tags,
                skipped_locked,
            })
        })
    }
}
