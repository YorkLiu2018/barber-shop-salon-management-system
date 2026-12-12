use crate::commands::{StateSnapshot, finish, run_db, snapshot};
use crate::models::enums::{StaffRole, StaffStatus};
use crate::models::response::ApiResponse;
use crate::models::staff::{CreateStaffInput, StaffPublic, UpdateStaffInput};
use crate::services::{auth, staff};

#[tauri::command]
pub async fn list_staff(app: tauri::AppHandle) -> ApiResponse<Vec<StaffPublic>> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        staff::list(conn, &operator)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn create_staff(
    app: tauri::AppHandle,
    input: CreateStaffInput,
) -> ApiResponse<StaffPublic> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        staff::create(conn, &operator, input)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn update_staff(
    app: tauri::AppHandle,
    staff_id: i64,
    input: UpdateStaffInput,
) -> ApiResponse<StaffPublic> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        staff::update(conn, &operator, staff_id, input)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn reset_staff_password(
    app: tauri::AppHandle,
    staff_id: i64,
    new_password: String,
) -> ApiResponse<bool> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        auth::reset_staff_password(conn, &operator, staff_id, &new_password)?;
        Ok(true)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn set_staff_status(
    app: tauri::AppHandle,
    staff_id: i64,
    status: StaffStatus,
) -> ApiResponse<StaffPublic> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        staff::set_status(conn, &operator, staff_id, status)
    })
    .await;
    finish(result)
}
