use crate::database::Database;
use crate::error::AppResult;
use crate::models::StatisticsSummary;

pub fn load_statistics(db: &Database, days: i64) -> AppResult<StatisticsSummary> {
    db.get_statistics(days)
}
