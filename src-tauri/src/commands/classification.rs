use crate::database::Database;
use crate::error::AppResult;
use crate::models::{
    ClassificationApplyResult, ClassificationPreview, ClassificationRule, ClassificationRuleInput,
    RepoTag,
};
use crate::services::classification::{apply_rules, preview_rules};
use tauri::State;

#[tauri::command]
pub async fn list_classification_rules(
    db: State<'_, Database>,
) -> AppResult<Vec<ClassificationRule>> {
    db.list_classification_rules()
}

#[tauri::command]
pub async fn save_classification_rule(
    db: State<'_, Database>,
    input: ClassificationRuleInput,
) -> AppResult<ClassificationRule> {
    db.save_classification_rule(&input)
}

#[tauri::command]
pub async fn delete_classification_rule(
    db: State<'_, Database>,
    rule_id: String,
) -> AppResult<()> {
    db.delete_classification_rule(&rule_id)
}

#[tauri::command]
pub async fn preview_classification_rules(
    db: State<'_, Database>,
) -> AppResult<ClassificationPreview> {
    let db_clone = db.inner().clone();
    tokio::task::spawn_blocking(move || preview_rules(&db_clone))
        .await
        .map_err(|e| crate::error::AppError::Internal(format!("预览分类规则失败: {e}")))?
}

#[tauri::command]
pub async fn apply_classification_rules(
    db: State<'_, Database>,
) -> AppResult<ClassificationApplyResult> {
    let db_clone = db.inner().clone();
    tokio::task::spawn_blocking(move || apply_rules(&db_clone))
        .await
        .map_err(|e| crate::error::AppError::Internal(format!("应用分类规则失败: {e}")))?
}

#[tauri::command]
pub async fn list_tags(db: State<'_, Database>) -> AppResult<Vec<RepoTag>> {
    db.list_tags()
}

#[tauri::command]
pub async fn add_repository_tag(
    db: State<'_, Database>,
    repo_id: String,
    name: String,
    color: Option<String>,
) -> AppResult<Vec<RepoTag>> {
    db.add_repository_tag(&repo_id, &name, color.as_deref().unwrap_or("cobalt"))
}

#[tauri::command]
pub async fn remove_repository_tag(
    db: State<'_, Database>,
    repo_id: String,
    tag_id: String,
) -> AppResult<Vec<RepoTag>> {
    db.remove_repository_tag(&repo_id, &tag_id)
}
