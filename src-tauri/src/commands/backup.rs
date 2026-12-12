use std::path::PathBuf;
use std::sync::atomic::Ordering;

use tauri::Manager;

use crate::commands::{StateSnapshot, finish, run_db, snapshot};
use crate::errors::AppError;
use crate::models::backup::{BackupInfo, ExportResult, RestoreInput, RestoreResult};
use crate::models::enums::StaffRole;
use crate::models::response::ApiResponse;
use crate::models::transaction::TransactionFilter;
use crate::services::{auth, backup, export};

#[tauri::command]
pub async fn create_backup(app: tauri::AppHandle, target_dir: String) -> ApiResponse<BackupInfo> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        backup::create_backup(conn, &operator, &PathBuf::from(target_dir))
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn restore_backup(
    app: tauri::AppHandle,
    input: RestoreInput,
) -> ApiResponse<RestoreResult> {
    let StateSnapshot {
        db,
        session,
        session_arc,
        integrity_flag,
        ..
    } = snapshot(&app);
    let safety_dir = match app.path().app_data_dir() {
        Ok(dir) => dir.join("backups"),
        Err(error) => {
            return finish(Err(AppError::Internal(format!(
                "无法确定应用数据目录：{error}"
            ))));
        }
    };
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        backup::restore_backup(conn, &operator, &safety_dir, input)
    })
    .await;
    match &result {
        Ok(restored) => {
            integrity_flag.store(restored.integrity_ok, Ordering::SeqCst);
            if let Ok(mut guard) = session_arc.write() {
                *guard = None;
            }
        }
        Err(AppError::RestoreFailed(_)) => {
            // 恢复可能已经写入部分/全部页面，保守地强制重新登录并阻断资金操作。
            integrity_flag.store(false, Ordering::SeqCst);
            if let Ok(mut guard) = session_arc.write() {
                *guard = None;
            }
        }
        Err(_) => {}
    }
    finish(result)
}

#[tauri::command]
pub async fn export_customers_csv(
    app: tauri::AppHandle,
    target_dir: String,
) -> ApiResponse<ExportResult> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        export::export_customers(conn, &operator, &PathBuf::from(target_dir))
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn export_transactions_csv(
    app: tauri::AppHandle,
    target_dir: String,
    filter: TransactionFilter,
) -> ApiResponse<ExportResult> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        export::export_transactions(conn, &operator, &PathBuf::from(target_dir), filter)
    })
    .await;
    finish(result)
}
