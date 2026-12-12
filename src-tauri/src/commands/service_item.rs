use crate::commands::{StateSnapshot, finish, run_db, snapshot};
use crate::models::enums::{ServiceItemStatus, StaffRole};
use crate::models::response::ApiResponse;
use crate::models::service_item::{ServiceItemInput, ServiceItemPublic};
use crate::services::{auth, service_item};

#[tauri::command]
pub async fn list_service_items(
    app: tauri::AppHandle,
    include_inactive: Option<bool>,
) -> ApiResponse<Vec<ServiceItemPublic>> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let include_inactive = include_inactive.unwrap_or(false);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        service_item::list(conn, &operator, include_inactive)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn create_service_item(
    app: tauri::AppHandle,
    input: ServiceItemInput,
) -> ApiResponse<ServiceItemPublic> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        service_item::create(conn, &operator, input)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn update_service_item(
    app: tauri::AppHandle,
    item_id: i64,
    input: ServiceItemInput,
) -> ApiResponse<ServiceItemPublic> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        service_item::update(conn, &operator, item_id, input)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn set_service_item_status(
    app: tauri::AppHandle,
    item_id: i64,
    status: ServiceItemStatus,
) -> ApiResponse<ServiceItemPublic> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        service_item::set_status(conn, &operator, item_id, status)
    })
    .await;
    finish(result)
}
