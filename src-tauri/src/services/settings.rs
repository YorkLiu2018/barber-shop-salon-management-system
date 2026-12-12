use chrono::{DateTime, Duration, Utc};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::json;

use crate::errors::AppError;
use crate::models::enums::StaffRole;
use crate::models::settings::SetupStatus;
use crate::models::staff::Staff;
use crate::services::audit::{self, AuditResult};
use crate::services::integrity;
use crate::utils::time::now_utc_iso;
use crate::utils::validation::validate_shop_name;

const SHOP_NAME_KEY: &str = "shop_name";
const LAST_BACKUP_KEY: &str = "last_backup_at";

pub fn shop_name(conn: &Connection) -> Result<Option<String>, AppError> {
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [SHOP_NAME_KEY],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn read_setting(conn: &Connection, key: &str) -> Result<Option<String>, AppError> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

pub fn write_setting(conn: &Connection, key: &str, value: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now_utc_iso()],
    )?;
    Ok(())
}

pub fn last_backup_at(conn: &Connection) -> Result<Option<String>, AppError> {
    read_setting(conn, LAST_BACKUP_KEY)
}

pub fn backup_due(conn: &Connection) -> Result<bool, AppError> {
    let Some(value) = last_backup_at(conn)? else {
        return Ok(true);
    };
    let Ok(parsed) = DateTime::parse_from_rfc3339(&value) else {
        return Ok(true);
    };
    Ok(Utc::now().signed_duration_since(parsed.with_timezone(&Utc)) > Duration::days(7))
}

pub fn setup_status(conn: &Connection) -> Result<SetupStatus, AppError> {
    let staff_count: i64 = conn.query_row("SELECT COUNT(*) FROM staff", [], |row| row.get(0))?;
    let mismatches = integrity::check(conn)?;
    Ok(SetupStatus {
        initialized: staff_count > 0,
        shop_name: shop_name(conn)?,
        last_backup_at: last_backup_at(conn)?,
        backup_due: backup_due(conn)?,
        integrity_ok: mismatches.is_empty(),
        integrity_mismatch_count: mismatches.len() as i64,
    })
}

pub fn update_shop_name(
    conn: &mut Connection,
    operator: &Staff,
    shop_name: &str,
) -> Result<String, AppError> {
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden("只有管理员可以修改店名。".to_string()));
    }
    validate_shop_name(shop_name)?;
    let shop_name = shop_name.trim();
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    write_setting(&tx, SHOP_NAME_KEY, shop_name)?;
    audit::record(
        &tx,
        Some(operator.id),
        "shop_name_update",
        Some("settings"),
        None,
        &json!({ "shopName": shop_name }),
        AuditResult::Success,
    )?;
    tx.commit()?;
    Ok(shop_name.to_string())
}

pub fn mark_backup_now(conn: &Connection) -> Result<String, AppError> {
    let now = now_utc_iso();
    write_setting(conn, LAST_BACKUP_KEY, &now)?;
    Ok(now)
}
