use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::json;

use crate::errors::AppError;
use crate::models::enums::{ServiceItemStatus, StaffRole};
use crate::models::service_item::{ServiceItem, ServiceItemInput, ServiceItemPublic};
use crate::models::staff::Staff;
use crate::services::audit::{self, AuditResult};
use crate::services::auth::ensure_active;
use crate::utils::money::MAX_TRANSACTION_CENTS;
use crate::utils::time::now_utc_iso;

const ITEM_SELECT: &str =
    "SELECT id, name, price_cents, sort_order, status, created_at, updated_at FROM service_items";

fn ensure_admin(operator: &Staff) -> Result<(), AppError> {
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden(
            "只有管理员可以维护服务项目。".to_string(),
        ));
    }
    Ok(())
}

fn validate_item_name(value: &str) -> Result<(), AppError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(AppError::Validation("服务项目名称不能为空。".to_string()));
    }
    if value.chars().count() > 50 {
        return Err(AppError::Validation(
            "服务项目名称不能超过 50 个字符。".to_string(),
        ));
    }
    Ok(())
}

fn validate_price(value: i64) -> Result<(), AppError> {
    if !(0..=MAX_TRANSACTION_CENTS).contains(&value) {
        return Err(AppError::Validation(format!(
            "服务项目价格必须在 0 到 {} 之间。",
            crate::utils::money::format_cents(MAX_TRANSACTION_CENTS)
        )));
    }
    Ok(())
}

fn load_item(conn: &Connection, id: i64) -> Result<ServiceItem, AppError> {
    conn.query_row(
        &format!("{ITEM_SELECT} WHERE id = ?1"),
        [id],
        ServiceItem::from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("服务项目不存在。".to_string()))
}

pub fn list(
    conn: &Connection,
    operator: &Staff,
    include_inactive: bool,
) -> Result<Vec<ServiceItemPublic>, AppError> {
    ensure_active(operator)?;
    if include_inactive && operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden(
            "只有管理员可以查看已停用的服务项目。".to_string(),
        ));
    }

    let sql = if include_inactive {
        format!("{ITEM_SELECT} ORDER BY sort_order, id")
    } else {
        format!("{ITEM_SELECT} WHERE status = 'active' ORDER BY sort_order, id")
    };
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map([], ServiceItem::from_row)?;
    let mut items = Vec::new();
    for row in rows {
        items.push(ServiceItemPublic::from(&row?));
    }
    Ok(items)
}

pub fn create(
    conn: &mut Connection,
    operator: &Staff,
    input: ServiceItemInput,
) -> Result<ServiceItemPublic, AppError> {
    ensure_admin(operator)?;
    validate_item_name(&input.name)?;
    validate_price(input.price_cents)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = now_utc_iso();
    tx.execute(
        "INSERT INTO service_items (name, price_cents, sort_order, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'active', ?4, ?4)",
        params![input.name.trim(), input.price_cents, input.sort_order, now],
    )?;
    let item_id = tx.last_insert_rowid();
    audit::record(
        &tx,
        Some(operator.id),
        "service_item_create",
        Some("service_item"),
        Some(item_id),
        &json!({
            "name": input.name.trim(),
            "priceCents": input.price_cents,
        }),
        AuditResult::Success,
    )?;
    let item = load_item(&tx, item_id)?;
    tx.commit()?;
    Ok((&item).into())
}

pub fn update(
    conn: &mut Connection,
    operator: &Staff,
    item_id: i64,
    input: ServiceItemInput,
) -> Result<ServiceItemPublic, AppError> {
    ensure_admin(operator)?;
    validate_item_name(&input.name)?;
    validate_price(input.price_cents)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    load_item(&tx, item_id)?;
    let now = now_utc_iso();
    tx.execute(
        "UPDATE service_items
         SET name = ?1, price_cents = ?2, sort_order = ?3, updated_at = ?4
         WHERE id = ?5",
        params![
            input.name.trim(),
            input.price_cents,
            input.sort_order,
            now,
            item_id
        ],
    )?;
    audit::record(
        &tx,
        Some(operator.id),
        "service_item_update",
        Some("service_item"),
        Some(item_id),
        &json!({
            "name": input.name.trim(),
            "priceCents": input.price_cents,
        }),
        AuditResult::Success,
    )?;
    let item = load_item(&tx, item_id)?;
    tx.commit()?;
    Ok((&item).into())
}

pub fn set_status(
    conn: &mut Connection,
    operator: &Staff,
    item_id: i64,
    status: ServiceItemStatus,
) -> Result<ServiceItemPublic, AppError> {
    ensure_admin(operator)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    load_item(&tx, item_id)?;
    let now = now_utc_iso();
    tx.execute(
        "UPDATE service_items SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![status.as_str(), now, item_id],
    )?;
    audit::record(
        &tx,
        Some(operator.id),
        "service_item_status",
        Some("service_item"),
        Some(item_id),
        &json!({ "status": status.as_str() }),
        AuditResult::Success,
    )?;
    let item = load_item(&tx, item_id)?;
    tx.commit()?;
    Ok((&item).into())
}
