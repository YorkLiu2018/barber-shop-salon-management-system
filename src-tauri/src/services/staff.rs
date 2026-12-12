use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::json;

use crate::errors::AppError;
use crate::models::enums::{StaffRole, StaffStatus};
use crate::models::staff::{CreateStaffInput, Staff, StaffPublic, UpdateStaffInput};
use crate::services::audit::{self, AuditResult};
use crate::services::auth::{self, STAFF_SELECT};
use crate::utils::password::hash_password;
use crate::utils::time::now_utc_iso;
use crate::utils::validation::{
    validate_name, validate_password, validate_phone, validate_username,
};

fn ensure_admin(operator: &Staff) -> Result<(), AppError> {
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden("只有管理员可以管理员工。".to_string()));
    }
    Ok(())
}

fn validate_optional_phone(phone: &Option<String>) -> Result<(), AppError> {
    if let Some(phone) = phone {
        let phone = phone.trim();
        if !phone.is_empty() {
            validate_phone(phone)?;
        }
    }
    Ok(())
}

fn normalized_phone(phone: &Option<String>) -> Option<&str> {
    phone
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn count_other_active_admins(conn: &Connection, excluded_id: i64) -> Result<i64, AppError> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM staff
         WHERE role = 'admin' AND status = 'active' AND id <> ?1",
        [excluded_id],
        |row| row.get(0),
    )?)
}

pub fn list(conn: &Connection, operator: &Staff) -> Result<Vec<StaffPublic>, AppError> {
    ensure_admin(operator)?;
    let mut statement = conn.prepare(&format!(
        "{STAFF_SELECT} ORDER BY CASE role WHEN 'admin' THEN 0 ELSE 1 END, name, id"
    ))?;
    let rows = statement.query_map([], Staff::from_row)?;
    let mut staff = Vec::new();
    for row in rows {
        staff.push(StaffPublic::from(&row?));
    }
    Ok(staff)
}

pub fn create(
    conn: &mut Connection,
    operator: &Staff,
    input: CreateStaffInput,
) -> Result<StaffPublic, AppError> {
    ensure_admin(operator)?;
    validate_name(&input.name)?;
    validate_optional_phone(&input.phone)?;
    validate_username(&input.username)?;
    validate_password(&input.password)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing: Option<i64> = tx
        .query_row(
            "SELECT id FROM staff WHERE username = ?1",
            [input.username.trim()],
            |row| row.get(0),
        )
        .optional()?;
    if existing.is_some() {
        return Err(AppError::Conflict("用户名已存在。".to_string()));
    }

    let password_hash = hash_password(&input.password)?;
    let now = now_utc_iso();
    tx.execute(
        "INSERT INTO staff
         (name, phone, username, password_hash, role, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'active', ?6, ?6)",
        params![
            input.name.trim(),
            normalized_phone(&input.phone),
            input.username.trim(),
            password_hash,
            input.role.as_str(),
            now
        ],
    )?;
    let staff_id = tx.last_insert_rowid();
    audit::record(
        &tx,
        Some(operator.id),
        "staff_create",
        Some("staff"),
        Some(staff_id),
        &json!({
            "username": input.username.trim(),
            "role": input.role.as_str(),
        }),
        AuditResult::Success,
    )?;
    let staff = auth::load_staff(&tx, staff_id)?;
    tx.commit()?;
    Ok((&staff).into())
}

pub fn update(
    conn: &mut Connection,
    operator: &Staff,
    target_id: i64,
    input: UpdateStaffInput,
) -> Result<StaffPublic, AppError> {
    ensure_admin(operator)?;
    validate_name(&input.name)?;
    validate_optional_phone(&input.phone)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let target = auth::load_staff(&tx, target_id)?;
    if input.role != StaffRole::Admin
        && target.role == StaffRole::Admin
        && target.status == StaffStatus::Active
        && count_other_active_admins(&tx, target_id)? == 0
    {
        return Err(AppError::Conflict("不能降级最后一个管理员。".to_string()));
    }

    let now = now_utc_iso();
    tx.execute(
        "UPDATE staff SET name = ?1, phone = ?2, role = ?3, updated_at = ?4 WHERE id = ?5",
        params![
            input.name.trim(),
            normalized_phone(&input.phone),
            input.role.as_str(),
            now,
            target_id
        ],
    )?;
    audit::record(
        &tx,
        Some(operator.id),
        "staff_update",
        Some("staff"),
        Some(target_id),
        &json!({ "role": input.role.as_str() }),
        AuditResult::Success,
    )?;
    let staff = auth::load_staff(&tx, target_id)?;
    tx.commit()?;
    Ok((&staff).into())
}

pub fn set_status(
    conn: &mut Connection,
    operator: &Staff,
    target_id: i64,
    status: StaffStatus,
) -> Result<StaffPublic, AppError> {
    ensure_admin(operator)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let target = auth::load_staff(&tx, target_id)?;
    if status == StaffStatus::Disabled {
        if target.id == operator.id {
            return Err(AppError::Validation("不能停用自己。".to_string()));
        }
        if target.role == StaffRole::Admin
            && target.status == StaffStatus::Active
            && count_other_active_admins(&tx, target_id)? == 0
        {
            return Err(AppError::Conflict("不能停用最后一个管理员。".to_string()));
        }
    }

    let now = now_utc_iso();
    tx.execute(
        "UPDATE staff SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![status.as_str(), now, target_id],
    )?;
    audit::record(
        &tx,
        Some(operator.id),
        "staff_status",
        Some("staff"),
        Some(target_id),
        &json!({ "status": status.as_str() }),
        AuditResult::Success,
    )?;
    let staff = auth::load_staff(&tx, target_id)?;
    tx.commit()?;
    Ok((&staff).into())
}
