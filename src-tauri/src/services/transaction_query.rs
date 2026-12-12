use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::errors::AppError;
use crate::models::enums::StaffRole;
use crate::models::staff::Staff;
use crate::models::transaction::{
    Page, TransactionFilter, TransactionItemPublic, TransactionPublic, TransactionRecord,
};
use crate::services::auth;

const TRANSACTION_SELECT: &str = "
    SELECT t.id, t.card_id, t.customer_id, t.type, t.amount_cents, t.gift_cents,
           t.balance_delta_cents, t.balance_after_cents, t.pay_method, t.operator_id,
           t.related_transaction_id, t.status, t.note, t.idempotency_key, t.created_at,
           s.name,
           COALESCE((SELECT SUM(r.amount_cents)
                     FROM transactions r
                     WHERE r.related_transaction_id = t.id
                       AND r.type = 'refund'
                       AND r.status = 'completed'), 0),
           c.name, c.phone
    FROM transactions t
    JOIN staff s ON s.id = t.operator_id
    JOIN customers c ON c.id = t.customer_id";

fn row_to_public(
    row: &Row<'_>,
    items: Vec<TransactionItemPublic>,
) -> rusqlite::Result<TransactionPublic> {
    let record = TransactionRecord::from_row_at(row, 0)?;
    let operator_name: String = row.get(15)?;
    let refunded_cents: i64 = row.get(16)?;
    let customer_name: String = row.get(17)?;
    let customer_phone: String = row.get(18)?;
    Ok(record.into_public(
        operator_name,
        customer_name,
        customer_phone,
        refunded_cents,
        items,
    ))
}

pub fn load_items(
    conn: &Connection,
    transaction_id: i64,
) -> Result<Vec<TransactionItemPublic>, AppError> {
    let mut statement = conn.prepare(
        "SELECT service_item_id, item_name, unit_price_cents, quantity, amount_cents
         FROM transaction_items WHERE transaction_id = ?1 ORDER BY id",
    )?;
    let rows = statement.query_map([transaction_id], |row| {
        Ok(TransactionItemPublic {
            service_item_id: row.get(0)?,
            item_name: row.get(1)?,
            unit_price_cents: row.get(2)?,
            quantity: row.get(3)?,
            amount_cents: row.get(4)?,
        })
    })?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

pub fn get_by_id(
    conn: &Connection,
    transaction_id: i64,
    include_items: bool,
) -> Result<TransactionPublic, AppError> {
    let sql = format!("{TRANSACTION_SELECT} WHERE t.id = ?1");
    let public = conn
        .query_row(&sql, [transaction_id], |row| row_to_public(row, Vec::new()))
        .optional()?
        .ok_or_else(|| AppError::NotFound("流水不存在。".to_string()))?;
    if include_items {
        Ok(TransactionPublic {
            items: load_items(conn, transaction_id)?,
            ..public
        })
    } else {
        Ok(public)
    }
}

/// 按操作员权限读取流水详情。管理员不受限；员工只能读取客户最近 20 条流水中的记录，
/// 与员工端流水列表的可见范围一致。
pub fn get_detail(
    conn: &Connection,
    operator: &Staff,
    transaction_id: i64,
) -> Result<TransactionPublic, AppError> {
    auth::ensure_active(operator)?;
    let public = get_by_id(conn, transaction_id, true)?;
    if operator.role != StaffRole::Admin {
        let newer: i64 = conn.query_row(
            "SELECT COUNT(*) FROM transactions
             WHERE customer_id = ?1
               AND (created_at > ?2 OR (created_at = ?2 AND id > ?3))",
            params![public.customer_id, &public.created_at, public.id],
            |row| row.get(0),
        )?;
        if newer >= 20 {
            return Err(AppError::Forbidden(
                "员工只能查看客户最近 20 条流水。".to_string(),
            ));
        }
    }
    Ok(public)
}

pub fn find_by_idempotency(
    conn: &Connection,
    key: &str,
) -> Result<Option<TransactionPublic>, AppError> {
    let sql = format!("{TRANSACTION_SELECT} WHERE t.idempotency_key = ?1");
    let public = conn
        .query_row(&sql, [key], |row| row_to_public(row, Vec::new()))
        .optional()?;
    match public {
        Some(mut public) => {
            public.items = load_items(conn, public.id)?;
            Ok(Some(public))
        }
        None => Ok(None),
    }
}

pub fn list_customer(
    conn: &Connection,
    operator: &Staff,
    customer_id: i64,
    limit: i64,
    offset: i64,
) -> Result<Page<TransactionPublic>, AppError> {
    auth::ensure_active(operator)?;
    let (limit, offset) = if operator.role == StaffRole::Admin {
        (limit.clamp(1, 100), offset.max(0))
    } else {
        (limit.clamp(1, 20), 0)
    };

    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM transactions WHERE customer_id = ?1",
        [customer_id],
        |row| row.get(0),
    )?;
    let sql = format!(
        "{TRANSACTION_SELECT}
         WHERE t.customer_id = ?1
         ORDER BY t.created_at DESC, t.id DESC
         LIMIT ?2 OFFSET ?3"
    );
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map(params![customer_id, limit, offset], |row| {
        row_to_public(row, Vec::new())
    })?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(Page {
        items,
        total,
        limit,
        offset,
    })
}

pub fn list_all(
    conn: &Connection,
    operator: &Staff,
    filter: TransactionFilter,
) -> Result<Page<TransactionPublic>, AppError> {
    auth::ensure_active(operator)?;
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden(
            "只有管理员可以查询全量流水。".to_string(),
        ));
    }
    let limit = filter.limit.clamp(1, 100);
    let offset = filter.offset.max(0);
    let transaction_type = filter.transaction_type.map(|value| value.as_str());
    let from = filter.from.as_deref();
    let to = filter.to.as_deref();

    let where_clause = "
        WHERE (?1 IS NULL OR t.customer_id = ?1)
          AND (?2 IS NULL OR t.type = ?2)
          AND (?3 IS NULL OR t.operator_id = ?3)
          AND (?4 IS NULL OR t.created_at >= ?4)
          AND (?5 IS NULL OR t.created_at <= ?5)";
    let count_sql = format!("SELECT COUNT(*) FROM transactions t {where_clause}");
    let total: i64 = conn.query_row(
        &count_sql,
        params![
            filter.customer_id,
            transaction_type,
            filter.operator_id,
            from,
            to
        ],
        |row| row.get(0),
    )?;

    let sql = format!(
        "{TRANSACTION_SELECT} {where_clause}
         ORDER BY t.created_at DESC, t.id DESC
         LIMIT ?6 OFFSET ?7"
    );
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map(
        params![
            filter.customer_id,
            transaction_type,
            filter.operator_id,
            from,
            to,
            limit,
            offset
        ],
        |row| row_to_public(row, Vec::new()),
    )?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(Page {
        items,
        total,
        limit,
        offset,
    })
}
