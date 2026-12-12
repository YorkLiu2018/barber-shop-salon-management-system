use crate::commands::{StateSnapshot, finish, run_db, snapshot};
use crate::models::audit::{AuditFilter, AuditLogPublic};
use crate::models::enums::StaffRole;
use crate::models::reports::ReportOverview;
use crate::models::response::ApiResponse;
use crate::models::settings::{SetupStatus, UpdateShopNameInput};
use crate::models::transaction::Page;
use crate::services::{audit_query, auth, reports, settings};

#[tauri::command]
pub async fn get_setup_status(app: tauri::AppHandle) -> ApiResponse<SetupStatus> {
    let StateSnapshot { db, .. } = snapshot(&app);
    let result = run_db(db, move |conn| settings::setup_status(conn)).await;
    finish(result)
}

#[tauri::command]
pub async fn update_shop_name(
    app: tauri::AppHandle,
    input: UpdateShopNameInput,
) -> ApiResponse<String> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        settings::update_shop_name(conn, &operator, &input.shop_name)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn list_audit_logs(
    app: tauri::AppHandle,
    filter: AuditFilter,
) -> ApiResponse<Page<AuditLogPublic>> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        audit_query::list(conn, &operator, filter)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn get_report_overview(app: tauri::AppHandle, days: i64) -> ApiResponse<ReportOverview> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        reports::overview(conn, &operator, days)
    })
    .await;
    finish(result)
}
