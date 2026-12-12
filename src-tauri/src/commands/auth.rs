use serde_json::json;

use crate::commands::{StateSnapshot, finish, run_db, snapshot};
use crate::errors::AppError;
use crate::models::response::ApiResponse;
use crate::models::staff::{Session, SetupAdminInput, StaffPublic};
use crate::services::audit::{self, AuditResult};
use crate::services::auth;

#[tauri::command]
pub async fn setup_admin(
    app: tauri::AppHandle,
    input: SetupAdminInput,
) -> ApiResponse<StaffPublic> {
    let StateSnapshot {
        db, session_arc, ..
    } = snapshot(&app);
    let result = run_db(db, move |conn| auth::setup_admin(conn, input)).await;
    if let Ok(staff) = &result
        && let Ok(mut guard) = session_arc.write()
    {
        *guard = Some(Session::from(staff));
    }
    finish(result)
}

#[tauri::command]
pub async fn login(
    app: tauri::AppHandle,
    username: String,
    password: String,
) -> ApiResponse<StaffPublic> {
    let StateSnapshot {
        db, session_arc, ..
    } = snapshot(&app);
    let result = run_db(db, move |conn| auth::login(conn, &username, &password)).await;
    if let Ok(staff) = &result
        && let Ok(mut guard) = session_arc.write()
    {
        *guard = Some(Session::from(staff));
    }
    finish(result)
}

#[tauri::command]
pub async fn logout(app: tauri::AppHandle) -> ApiResponse<bool> {
    let StateSnapshot {
        db,
        session,
        session_arc,
        ..
    } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        audit::record(
            conn,
            Some(operator.id),
            "logout",
            Some("staff"),
            Some(operator.id),
            &json!({ "username": &operator.username }),
            AuditResult::Success,
        )?;
        Ok(true)
    })
    .await;
    // 无论审计是否成功，退出登录都必须清除内存会话。
    if let Ok(mut guard) = session_arc.write() {
        *guard = None;
    }
    finish(result)
}

#[tauri::command]
pub async fn get_session(app: tauri::AppHandle) -> ApiResponse<Option<StaffPublic>> {
    let StateSnapshot {
        db,
        session,
        session_arc,
        ..
    } = snapshot(&app);
    let result = run_db(db, move |conn| match session.as_ref() {
        None => Ok(None),
        Some(session) => match auth::require_operator(conn, Some(session), None) {
            Ok(staff) => Ok(Some(StaffPublic::from(&staff))),
            Err(AppError::Unauthorized(_)) | Err(AppError::Forbidden(_)) => Ok(None),
            Err(error) => Err(error),
        },
    })
    .await;
    if let Ok(None) = &result
        && let Ok(mut guard) = session_arc.write()
    {
        *guard = None;
    }
    finish(result)
}

#[tauri::command]
pub async fn change_password(
    app: tauri::AppHandle,
    old_password: String,
    new_password: String,
) -> ApiResponse<bool> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        auth::change_password(conn, &operator, &old_password, &new_password)?;
        Ok(true)
    })
    .await;
    finish(result)
}
