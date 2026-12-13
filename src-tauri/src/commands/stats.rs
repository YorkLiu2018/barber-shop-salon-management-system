use crate::commands::{StateSnapshot, finish, run_db, snapshot};
use crate::models::customer_stats::{CustomerConsumptionStats, CustomerStatsQuery};
use crate::models::response::ApiResponse;
use crate::services::{auth, customer_stats};

#[tauri::command]
pub async fn get_customer_consumption_stats(
    app: tauri::AppHandle,
    query: CustomerStatsQuery,
) -> ApiResponse<CustomerConsumptionStats> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        customer_stats::customer_consumption(conn, &operator, query)
    })
    .await;
    finish(result)
}
