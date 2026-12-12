use tauri::State;

use crate::errors::AppError;
use crate::models::health::HealthInfo;
use crate::models::response::ApiResponse;
use crate::services::health::collect_health;
use crate::state::AppState;

#[tauri::command]
pub fn health_check(state: State<'_, AppState>) -> ApiResponse<HealthInfo> {
    let result = (|| -> Result<HealthInfo, AppError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| AppError::Internal("数据库连接锁已损坏".to_string()))?;
        collect_health(&conn, &state.db_path, env!("CARGO_PKG_VERSION"))
    })();

    match result {
        Ok(info) => ApiResponse::ok(info),
        Err(error) => {
            log::error!("health_check failed: {error:?}");
            ApiResponse::from(error)
        }
    }
}
