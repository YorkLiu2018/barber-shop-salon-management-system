use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde_json::json;

use crate::errors::AppError;
use crate::models::card::Card;
use crate::models::customer::{
    CreateCustomerInput, Customer, CustomerSummary, UpdateCustomerInput,
};
use crate::models::enums::{CustomerStatus, StaffRole};
use crate::models::staff::Staff;
use crate::services::audit::{self, AuditResult};
use crate::services::auth::ensure_active;
use crate::utils::time::now_utc_iso;
use crate::utils::validation::{validate_name, validate_note, validate_phone};

pub fn load_customer(conn: &Connection, id: i64) -> Result<Customer, AppError> {
    conn.query_row(
        "SELECT id, name, phone, gender, note, status, created_at, updated_at
         FROM customers WHERE id = ?1",
        [id],
        Customer::from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("客户不存在。".to_string()))
}

pub fn load_card_for_customer(conn: &Connection, customer_id: i64) -> Result<Card, AppError> {
    conn.query_row(
        "SELECT id, customer_id, card_no, balance_cents, total_recharge_cents,
                total_consume_cents, last_consume_at, status, created_at, updated_at
         FROM cards WHERE customer_id = ?1",
        [customer_id],
        Card::from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("会员卡不存在。".to_string()))
}

pub fn load_account(conn: &Connection, customer_id: i64) -> Result<(Customer, Card), AppError> {
    Ok((
        load_customer(conn, customer_id)?,
        load_card_for_customer(conn, customer_id)?,
    ))
}

fn summary_from_row(row: &Row<'_>) -> rusqlite::Result<CustomerSummary> {
    let customer = Customer::from_row_at(row, 0)?;
    let card = Card::from_row_at(row, 8)?;
    Ok(CustomerSummary {
        customer: (&customer).into(),
        card: (&card).into(),
    })
}

fn summary_for(conn: &Connection, customer_id: i64) -> Result<CustomerSummary, AppError> {
    let customer = load_customer(conn, customer_id)?;
    let card = load_card_for_customer(conn, customer_id)?;
    Ok(CustomerSummary {
        customer: (&customer).into(),
        card: (&card).into(),
    })
}

pub fn create(
    conn: &mut Connection,
    operator: &Staff,
    input: CreateCustomerInput,
) -> Result<CustomerSummary, AppError> {
    ensure_active(operator)?;
    validate_name(&input.name)?;
    validate_phone(&input.phone)?;
    validate_note(input.note.as_deref())?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing: Option<(i64, String)> = tx
        .query_row(
            "SELECT id, name FROM customers WHERE phone = ?1",
            [input.phone.trim()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((_, existing_name)) = existing {
        return Err(AppError::DuplicatePhone {
            phone: input.phone.trim().to_string(),
            existing_name,
        });
    }

    let now = now_utc_iso();
    let note = input
        .note
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    tx.execute(
        "INSERT INTO customers (name, phone, gender, note, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?5)",
        params![
            input.name.trim(),
            input.phone.trim(),
            input.gender.map(|gender| gender.as_str()),
            note,
            now
        ],
    )?;
    let customer_id = tx.last_insert_rowid();

    let temp_card_no = format!("PENDING-{customer_id}");
    tx.execute(
        "INSERT INTO cards
         (customer_id, card_no, balance_cents, total_recharge_cents, total_consume_cents,
          last_consume_at, status, created_at, updated_at)
         VALUES (?1, ?2, 0, 0, 0, NULL, 'active', ?3, ?3)",
        params![customer_id, temp_card_no, now],
    )?;
    let card_id = tx.last_insert_rowid();
    let card_no = format!("C{card_id:06}");
    tx.execute(
        "UPDATE cards SET card_no = ?1 WHERE id = ?2",
        params![card_no, card_id],
    )?;

    audit::record(
        &tx,
        Some(operator.id),
        "customer_create",
        Some("customer"),
        Some(customer_id),
        &json!({
            "name": input.name.trim(),
            "phone": input.phone.trim(),
            "cardNo": &card_no,
        }),
        AuditResult::Success,
    )?;
    audit::record(
        &tx,
        Some(operator.id),
        "card_open",
        Some("card"),
        Some(card_id),
        &json!({
            "customerId": customer_id,
            "cardNo": &card_no,
        }),
        AuditResult::Success,
    )?;

    let summary = summary_for(&tx, customer_id)?;
    tx.commit()?;
    Ok(summary)
}

pub fn update(
    conn: &mut Connection,
    operator: &Staff,
    customer_id: i64,
    input: UpdateCustomerInput,
) -> Result<CustomerSummary, AppError> {
    ensure_active(operator)?;
    validate_name(&input.name)?;
    validate_phone(&input.phone)?;
    validate_note(input.note.as_deref())?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    load_customer(&tx, customer_id)?;

    let existing: Option<(i64, String)> = tx
        .query_row(
            "SELECT id, name FROM customers WHERE phone = ?1 AND id <> ?2",
            params![input.phone.trim(), customer_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((_, existing_name)) = existing {
        return Err(AppError::DuplicatePhone {
            phone: input.phone.trim().to_string(),
            existing_name,
        });
    }

    let now = now_utc_iso();
    let note = input
        .note
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    tx.execute(
        "UPDATE customers
         SET name = ?1, phone = ?2, gender = ?3, note = ?4, updated_at = ?5
         WHERE id = ?6",
        params![
            input.name.trim(),
            input.phone.trim(),
            input.gender.map(|gender| gender.as_str()),
            note,
            now,
            customer_id
        ],
    )?;
    audit::record(
        &tx,
        Some(operator.id),
        "customer_update",
        Some("customer"),
        Some(customer_id),
        &json!({
            "name": input.name.trim(),
            "phone": input.phone.trim(),
        }),
        AuditResult::Success,
    )?;

    let summary = summary_for(&tx, customer_id)?;
    tx.commit()?;
    Ok(summary)
}

pub fn set_status(
    conn: &mut Connection,
    operator: &Staff,
    customer_id: i64,
    status: CustomerStatus,
) -> Result<CustomerSummary, AppError> {
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden(
            "只有管理员可以停用或启用客户。".to_string(),
        ));
    }
    ensure_active(operator)?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    load_customer(&tx, customer_id)?;
    let card = load_card_for_customer(&tx, customer_id)?;
    let now = now_utc_iso();
    tx.execute(
        "UPDATE customers SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![status.as_str(), now, customer_id],
    )?;
    audit::record(
        &tx,
        Some(operator.id),
        "customer_status",
        Some("customer"),
        Some(customer_id),
        &json!({
            "status": status.as_str(),
            "balanceCents": card.balance_cents,
        }),
        AuditResult::Success,
    )?;

    let customer = load_customer(&tx, customer_id)?;
    tx.commit()?;
    Ok(CustomerSummary {
        customer: (&customer).into(),
        card: (&card).into(),
    })
}

pub fn search(
    conn: &Connection,
    operator: &Staff,
    query: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<CustomerSummary>, AppError> {
    ensure_active(operator)?;
    let query = query.trim();
    let limit = limit.clamp(1, 50);
    let offset = offset.max(0);

    let mut statement = conn.prepare(
        "SELECT c.id, c.name, c.phone, c.gender, c.note, c.status, c.created_at, c.updated_at,
                cards.id, cards.customer_id, cards.card_no, cards.balance_cents,
                cards.total_recharge_cents, cards.total_consume_cents, cards.last_consume_at,
                cards.status, cards.created_at, cards.updated_at
         FROM customers c
         JOIN cards ON cards.customer_id = c.id
         WHERE (?1 = '' OR c.name LIKE '%' || ?1 || '%' OR c.phone LIKE '%' || ?1 || '%')
         ORDER BY CASE WHEN c.status = 'active' THEN 0 ELSE 1 END,
                  c.updated_at DESC, c.id DESC
         LIMIT ?2 OFFSET ?3",
    )?;
    let rows = statement.query_map(params![query, limit, offset], summary_from_row)?;
    let mut results = Vec::new();
    for row in rows {
        results.push(row?);
    }
    Ok(results)
}
