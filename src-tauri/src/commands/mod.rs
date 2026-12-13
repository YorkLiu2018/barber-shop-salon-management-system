pub mod auth;
pub mod backup;
pub mod customer;
pub mod health;
pub mod integrity;
pub mod service_item;
pub mod staff;
pub mod stats;
pub mod system;
pub mod transaction;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use rusqlite::Connection;
use tauri::Manager;

use crate::errors::AppError;
use crate::models::response::ApiResponse;
use crate::models::staff::Session;
use crate::services::integrity as integrity_service;
use crate::state::AppState;

pub(crate) struct StateSnapshot {
    pub db: Arc<Mutex<Connection>>,
    pub session: Option<Session>,
    pub session_arc: Arc<RwLock<Option<Session>>>,
    pub integrity_ok: bool,
    pub integrity_flag: Arc<AtomicBool>,
}

pub(crate) fn snapshot(app: &tauri::AppHandle) -> StateSnapshot {
    let state = app.state::<AppState>();
    StateSnapshot {
        db: Arc::clone(&state.db),
        session: state.session(),
        session_arc: Arc::clone(&state.session),
        integrity_ok: state.data_integrity_ok(),
        integrity_flag: Arc::clone(&state.data_integrity_ok),
    }
}

pub(crate) async fn run_db<T, F>(db: Arc<Mutex<Connection>>, operation: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> Result<T, AppError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || {
        let mut conn = db
            .lock()
            .map_err(|_| AppError::Internal("数据库连接锁已损坏".to_string()))?;
        operation(&mut conn)
    })
    .await
    .map_err(|error| AppError::Internal(format!("后台任务失败：{error}")))?
}

pub(crate) fn finish<T>(result: Result<T, AppError>) -> ApiResponse<T> {
    match result {
        Ok(data) => ApiResponse::ok(data),
        Err(error) => {
            log::error!("command failed: {}", error.log_summary());
            ApiResponse::from(error)
        }
    }
}

pub(crate) fn ensure_data_integrity(ok: bool) -> Result<(), AppError> {
    integrity_service::ensure_integrity(ok)
}
