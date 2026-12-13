use crate::database::Database;
use crate::error::AppResult;
use crate::models::StatisticsSummary;
use crate::services::statistics::load_statistics;
use tauri::State;

#[tauri::command]
pub async fn get_statistics(
    db: State<'_, Database>,
    days: Option<i64>,
) -> AppResult<StatisticsSummary> {
    load_statistics(&db, days.unwrap_or(7))
}
