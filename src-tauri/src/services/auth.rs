use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::json;

use crate::errors::AppError;
use crate::models::enums::{StaffRole, StaffStatus};
use crate::models::staff::{Session, SetupAdminInput, Staff, StaffPublic};
use crate::services::audit::{self, AuditResult};
use crate::utils::password::{hash_password, verify_password};
use crate::utils::time::now_utc_iso;
use crate::utils::validation::{
    validate_name, validate_password, validate_shop_name, validate_username,
};

pub(crate) const STAFF_SELECT: &str = "SELECT id, name, phone, username, password_hash, role, status, created_at, updated_at FROM staff";

pub fn load_staff(conn: &Connection, id: i64) -> Result<Staff, AppError> {
    let sql = format!("{STAFF_SELECT} WHERE id = ?1");
    conn.query_row(&sql, [id], Staff::from_row)
        .optional()?
        .ok_or_else(|| AppError::NotFound("员工不存在。".to_string()))
}

pub fn setup_admin(conn: &mut Connection, input: SetupAdminInput) -> Result<StaffPublic, AppError> {
    validate_name(&input.name)?;
    validate_username(&input.username)?;
    validate_password(&input.password)?;
    validate_shop_name(&input.shop_name)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let count: i64 = tx.query_row("SELECT COUNT(*) FROM staff", [], |row| row.get(0))?;
    if count > 0 {
        return Err(AppError::Conflict("系统已初始化，请直接登录。".to_string()));
    }

    let password_hash = hash_password(&input.password)?;
    let now = now_utc_iso();
    tx.execute(
        "INSERT INTO staff
         (name, phone, username, password_hash, role, status, created_at, updated_at)
         VALUES (?1, NULL, ?2, ?3, 'admin', 'active', ?4, ?4)",
        params![input.name.trim(), input.username.trim(), password_hash, now],
    )?;
    let staff_id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES ('shop_name', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![input.shop_name.trim(), now],
    )?;
    audit::record(
        &tx,
        Some(staff_id),
        "setup",
        Some("staff"),
        Some(staff_id),
        &json!({
            "username": input.username.trim(),
            "shopName": input.shop_name.trim(),
        }),
        AuditResult::Success,
    )?;
    let staff = load_staff(&tx, staff_id)?;
    tx.commit()?;
    Ok((&staff).into())
}

pub fn login(
    conn: &mut Connection,
    username: &str,
    password: &str,
) -> Result<StaffPublic, AppError> {
    let username = username.trim();
    let sql = format!("{STAFF_SELECT} WHERE username = ?1");
    let staff = conn
        .query_row(&sql, [username], Staff::from_row)
        .optional()?;

    let Some(staff) = staff else {
        record_login_failure(conn, username);
        return Err(login_error());
    };
    if staff.status != StaffStatus::Active {
        record_login_failure(conn, username);
        return Err(login_error());
    }
    if !verify_password(&staff.password_hash, password).unwrap_or(false) {
        record_login_failure(conn, username);
        return Err(login_error());
    }

    audit::record(
        conn,
        Some(staff.id),
        "login",
        Some("staff"),
        Some(staff.id),
        &json!({ "username": &staff.username }),
        AuditResult::Success,
    )?;
    Ok((&staff).into())
}

fn login_error() -> AppError {
    AppError::Unauthorized("用户名或密码不正确，或账号已停用。".to_string())
}

fn record_login_failure(conn: &Connection, username: &str) {
    if let Err(error) = audit::record(
        conn,
        None,
        "login",
        Some("staff"),
        None,
        &json!({ "username": username }),
        AuditResult::Failure,
    ) {
        log::error!("failed to record login failure audit: {error:?}");
    }
}

pub fn change_password(
    conn: &mut Connection,
    operator: &Staff,
    old_password: &str,
    new_password: &str,
) -> Result<(), AppError> {
    validate_password(new_password)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let staff = load_staff(&tx, operator.id)?;
    if staff.status != StaffStatus::Active {
        return Err(AppError::Unauthorized(
            "登录已失效，请重新登录。".to_string(),
        ));
    }
    if !verify_password(&staff.password_hash, old_password).unwrap_or(false) {
        drop(tx);
        if let Err(error) = audit::record(
            conn,
            Some(operator.id),
            "change_password",
            Some("staff"),
            Some(operator.id),
            &json!({ "reason": "old_password_mismatch" }),
            AuditResult::Failure,
        ) {
            log::error!("failed to record change-password failure audit: {error:?}");
        }
        return Err(AppError::Unauthorized(
            "原密码不正确，未修改密码。".to_string(),
        ));
    }

    let password_hash = hash_password(new_password)?;
    let now = now_utc_iso();
    tx.execute(
        "UPDATE staff SET password_hash = ?1, updated_at = ?2 WHERE id = ?3",
        params![password_hash, now, operator.id],
    )?;
    audit::record(
        &tx,
        Some(operator.id),
        "change_password",
        Some("staff"),
        Some(operator.id),
        &json!({ "username": &staff.username }),
        AuditResult::Success,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn reset_staff_password(
    conn: &mut Connection,
    operator: &Staff,
    target_id: i64,
    new_password: &str,
) -> Result<(), AppError> {
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden(
            "只有管理员可以重置员工密码。".to_string(),
        ));
    }
    validate_password(new_password)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let target = load_staff(&tx, target_id)?;
    let password_hash = hash_password(new_password)?;
    let now = now_utc_iso();
    tx.execute(
        "UPDATE staff SET password_hash = ?1, updated_at = ?2 WHERE id = ?3",
        params![password_hash, now, target_id],
    )?;
    audit::record(
        &tx,
        Some(operator.id),
        "reset_staff_password",
        Some("staff"),
        Some(target_id),
        &json!({ "targetUsername": &target.username }),
        AuditResult::Success,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn reset_admin_password_cli(
    conn: &mut Connection,
    target_id: i64,
    new_password: &str,
) -> Result<(), AppError> {
    validate_password(new_password)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let target = load_staff(&tx, target_id)?;
    if target.role != StaffRole::Admin || target.status != StaffStatus::Active {
        return Err(AppError::NotFound(
            "只能重置启用状态的管理员密码。".to_string(),
        ));
    }
    let password_hash = hash_password(new_password)?;
    let now = now_utc_iso();
    tx.execute(
        "UPDATE staff SET password_hash = ?1, updated_at = ?2 WHERE id = ?3",
        params![password_hash, now, target_id],
    )?;
    audit::record(
        &tx,
        None,
        "admin_password_reset_cli",
        Some("staff"),
        Some(target_id),
        &json!({ "targetUsername": &target.username }),
        AuditResult::Success,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn create_admin_if_none(
    conn: &mut Connection,
    name: &str,
    username: &str,
    password: &str,
) -> Result<StaffPublic, AppError> {
    validate_name(name)?;
    validate_username(username)?;
    validate_password(password)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let active_admins: i64 = tx.query_row(
        "SELECT COUNT(*) FROM staff WHERE role = 'admin' AND status = 'active'",
        [],
        |row| row.get(0),
    )?;
    if active_admins > 0 {
        return Err(AppError::Conflict(
            "系统已有管理员，不能通过恢复流程创建。".to_string(),
        ));
    }

    let password_hash = hash_password(password)?;
    let now = now_utc_iso();
    tx.execute(
        "INSERT INTO staff
         (name, phone, username, password_hash, role, status, created_at, updated_at)
         VALUES (?1, NULL, ?2, ?3, 'admin', 'active', ?4, ?4)",
        params![name.trim(), username.trim(), password_hash, now],
    )?;
    let staff_id = tx.last_insert_rowid();
    audit::record(
        &tx,
        None,
        "admin_password_reset_cli",
        Some("staff"),
        Some(staff_id),
        &json!({ "created": true, "username": username.trim() }),
        AuditResult::Success,
    )?;
    let staff = load_staff(&tx, staff_id)?;
    tx.commit()?;
    Ok((&staff).into())
}

pub fn list_active_admins(conn: &Connection) -> Result<Vec<StaffPublic>, AppError> {
    let mut statement = conn.prepare(&format!(
        "{STAFF_SELECT} WHERE role = 'admin' AND status = 'active' ORDER BY name, id"
    ))?;
    let rows = statement.query_map([], Staff::from_row)?;
    let mut admins = Vec::new();
    for row in rows {
        admins.push(StaffPublic::from(&row?));
    }
    Ok(admins)
}

pub fn require_operator(
    conn: &Connection,
    session: Option<&Session>,
    required: Option<StaffRole>,
) -> Result<Staff, AppError> {
    let session = session.ok_or_else(|| AppError::Unauthorized("请先登录。".to_string()))?;
    let staff = match load_staff(conn, session.staff_id) {
        Ok(staff) => staff,
        Err(AppError::NotFound(_)) => {
            return Err(AppError::Unauthorized(
                "登录已失效，请重新登录。".to_string(),
            ));
        }
        Err(error) => return Err(error),
    };
    if staff.status != StaffStatus::Active {
        return Err(AppError::Unauthorized(
            "登录已失效，请重新登录。".to_string(),
        ));
    }
    if let Some(required) = required
        && staff.role != required
    {
        return Err(AppError::Forbidden(
            "当前账号没有执行此操作的权限。".to_string(),
        ));
    }
    Ok(staff)
}

pub fn ensure_active(operator: &Staff) -> Result<(), AppError> {
    if operator.status != StaffStatus::Active {
        return Err(AppError::Unauthorized(
            "登录已失效，请重新登录。".to_string(),
        ));
    }
    Ok(())
}
