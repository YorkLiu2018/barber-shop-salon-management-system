use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::json;

use crate::errors::AppError;
use crate::models::card::Card;
use crate::models::customer::Customer;
use crate::models::enums::{
    CardStatus, CustomerStatus, StaffRole, StaffStatus, TransactionStatus, TransactionType,
};
use crate::models::service_item::ServiceItem;
use crate::models::staff::Staff;
use crate::models::transaction::{
    AdjustInput, ConsumeInput, RechargeInput, RefundInput, TransactionPublic, TransactionRecord,
};
use crate::services::audit::{self, AuditResult};
use crate::services::{auth, customer, transaction_query};
use crate::utils::password::verify_password;
use crate::utils::time::now_utc_iso;
use crate::utils::validation::{validate_amount, validate_idempotency_key, validate_reason};

struct ResolvedItem {
    service_item_id: i64,
    item_name: String,
    unit_price_cents: i64,
    quantity: i64,
    amount_cents: i64,
}

fn ensure_active_customer_card(customer: &Customer, card: &Card) -> Result<(), AppError> {
    if customer.status != CustomerStatus::Active {
        return Err(AppError::Validation(
            "客户已停用，不能进行金额操作。".to_string(),
        ));
    }
    if card.status != CardStatus::Active {
        return Err(AppError::CardInactive);
    }
    Ok(())
}

fn is_auditable_failure(error: &AppError) -> bool {
    matches!(
        error,
        AppError::InsufficientBalance { .. }
            | AppError::RefundExceeded { .. }
            | AppError::Unauthorized(_)
            | AppError::Forbidden(_)
            | AppError::CardInactive
            | AppError::DataIntegrity(_)
    )
}

fn with_failure_audit<T>(
    conn: &mut Connection,
    operator_id: Option<i64>,
    action: &str,
    target_type: Option<&str>,
    target_id: Option<i64>,
    request_detail: serde_json::Value,
    operation: impl FnOnce(&mut Connection) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let result = operation(conn);
    if let Err(error) = &result
        && is_auditable_failure(error)
    {
        let detail = json!({
            "errorCode": error.code(),
            "errorMessage": error.user_message(),
            "request": request_detail,
        });
        if let Err(audit_error) = audit::record(
            conn,
            operator_id,
            action,
            target_type,
            target_id,
            &detail,
            AuditResult::Failure,
        ) {
            log::error!("failed to record {action} failure audit: {audit_error:?}");
        }
    }
    result
}

fn load_active_service_item(conn: &Connection, id: i64) -> Result<ServiceItem, AppError> {
    conn.query_row(
        "SELECT id, name, price_cents, sort_order, status, created_at, updated_at
         FROM service_items WHERE id = ?1 AND status = 'active'",
        [id],
        ServiceItem::from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::Validation("服务项目不存在或已停用。".to_string()))
}

fn resolve_items(
    conn: &Connection,
    input: &ConsumeInput,
) -> Result<(i64, Vec<ResolvedItem>), AppError> {
    match (input.items.is_empty(), input.manual_amount_cents) {
        (false, Some(_)) => Err(AppError::Validation(
            "消费项目与手动金额只能二选一。".to_string(),
        )),
        (true, None) => Err(AppError::Validation(
            "请选择消费项目或输入金额。".to_string(),
        )),
        (true, Some(amount)) => {
            validate_amount(amount)?;
            Ok((amount, Vec::new()))
        }
        (false, None) => {
            let mut total: i64 = 0;
            let mut resolved = Vec::with_capacity(input.items.len());
            for item in &input.items {
                if !(1..=999).contains(&item.quantity) {
                    return Err(AppError::Validation(
                        "消费数量必须在 1-999 之间。".to_string(),
                    ));
                }
                let service = load_active_service_item(conn, item.service_item_id)?;
                let amount = service
                    .price_cents
                    .checked_mul(item.quantity)
                    .ok_or_else(|| AppError::Validation("金额过大。".to_string()))?;
                total = total
                    .checked_add(amount)
                    .ok_or_else(|| AppError::Validation("金额过大。".to_string()))?;
                resolved.push(ResolvedItem {
                    service_item_id: service.id,
                    item_name: service.name,
                    unit_price_cents: service.price_cents,
                    quantity: item.quantity,
                    amount_cents: amount,
                });
            }
            validate_amount(total)?;
            Ok((total, resolved))
        }
    }
}

fn authorization_error() -> AppError {
    AppError::Unauthorized(
        "管理员授权失败：用户名或密码不正确，或账号已停用。请重新输入，或先为会员充值。"
            .to_string(),
    )
}

fn verify_authorizing_admin(
    conn: &Connection,
    username: &str,
    password: &str,
) -> Result<Staff, AppError> {
    let sql = format!("{} WHERE username = ?1", auth::STAFF_SELECT);
    let admin = conn
        .query_row(&sql, [username.trim()], Staff::from_row)
        .optional()?;
    let Some(admin) = admin else {
        return Err(authorization_error());
    };
    if admin.role != StaffRole::Admin
        || admin.status != StaffStatus::Active
        || !verify_password(&admin.password_hash, password).unwrap_or(false)
    {
        return Err(authorization_error());
    }
    Ok(admin)
}

pub fn recharge(
    conn: &mut Connection,
    operator: &Staff,
    input: RechargeInput,
) -> Result<TransactionPublic, AppError> {
    let request_detail = json!({
        "customerId": input.customer_id,
        "amountCents": input.amount_cents,
        "giftCents": input.gift_cents,
    });

    with_failure_audit(
        conn,
        Some(operator.id),
        "recharge",
        Some("customer"),
        Some(input.customer_id),
        request_detail,
        |conn| {
            auth::ensure_active(operator)?;
            validate_amount(input.amount_cents)?;
            if input.gift_cents < 0 {
                return Err(AppError::Validation("赠送金额不能为负。".to_string()));
            }
            let total = input
                .amount_cents
                .checked_add(input.gift_cents)
                .ok_or_else(|| AppError::Validation("金额过大。".to_string()))?;
            validate_amount(total)?;
            validate_idempotency_key(&input.idempotency_key)?;

            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if let Some(existing) =
                transaction_query::find_by_idempotency(&tx, &input.idempotency_key)?
            {
                tx.commit()?;
                return Ok(existing);
            }

            let (customer, card) = customer::load_account(&tx, input.customer_id)?;
            ensure_active_customer_card(&customer, &card)?;

            let balance_after = card
                .balance_cents
                .checked_add(total)
                .ok_or_else(|| AppError::Validation("余额过大。".to_string()))?;
            let now = now_utc_iso();
            let note = input
                .note
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty());

            tx.execute(
                "UPDATE cards
                 SET balance_cents = ?1,
                     total_recharge_cents = total_recharge_cents + ?2,
                     updated_at = ?3
                 WHERE id = ?4",
                params![balance_after, input.amount_cents, now, card.id],
            )?;
            tx.execute(
                "INSERT INTO transactions
                 (card_id, customer_id, type, amount_cents, gift_cents, balance_delta_cents,
                  balance_after_cents, pay_method, operator_id, related_transaction_id,
                  status, note, idempotency_key, created_at)
                 VALUES (?1, ?2, 'recharge', ?3, ?4, ?5, ?6, ?7, ?8, NULL, 'completed', ?9, ?10, ?11)",
                params![
                    card.id,
                    input.customer_id,
                    input.amount_cents,
                    input.gift_cents,
                    total,
                    balance_after,
                    input.pay_method.as_str(),
                    operator.id,
                    note,
                    input.idempotency_key,
                    now
                ],
            )?;
            let transaction_id = tx.last_insert_rowid();

            audit::record(
                &tx,
                Some(operator.id),
                "recharge",
                Some("transaction"),
                Some(transaction_id),
                &json!({
                    "customerId": input.customer_id,
                    "cardId": card.id,
                    "amountCents": input.amount_cents,
                    "giftCents": input.gift_cents,
                    "balanceBeforeCents": card.balance_cents,
                    "balanceAfterCents": balance_after,
                }),
                AuditResult::Success,
            )?;

            let public = transaction_query::get_by_id(&tx, transaction_id, true)?;
            tx.commit()?;
            Ok(public)
        },
    )
}

pub fn consume(
    conn: &mut Connection,
    operator: &Staff,
    input: ConsumeInput,
) -> Result<TransactionPublic, AppError> {
    let request_detail = json!({
        "customerId": input.customer_id,
        "itemCount": input.items.len(),
        "manualAmountCents": input.manual_amount_cents,
    });

    with_failure_audit(
        conn,
        Some(operator.id),
        "consume",
        Some("customer"),
        Some(input.customer_id),
        request_detail,
        |conn| {
            auth::ensure_active(operator)?;
            validate_idempotency_key(&input.idempotency_key)?;

            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if let Some(existing) =
                transaction_query::find_by_idempotency(&tx, &input.idempotency_key)?
            {
                tx.commit()?;
                return Ok(existing);
            }

            let (customer, card) = customer::load_account(&tx, input.customer_id)?;
            ensure_active_customer_card(&customer, &card)?;
            let (total, resolved_items) = resolve_items(&tx, &input)?;

            let balance_before = card.balance_cents;
            let balance_after = balance_before
                .checked_sub(total)
                .ok_or_else(|| AppError::Validation("金额过大。".to_string()))?;

            let mut authorized_by = None;
            let mut overdraft_reason = None;
            if balance_after < 0 {
                if operator.role == StaffRole::Admin {
                    let reason = input.reason.as_deref().map(str::trim).unwrap_or("");
                    if reason.is_empty() {
                        return Err(AppError::Validation(
                            "管理员授权透支必须填写原因。".to_string(),
                        ));
                    }
                    authorized_by = Some(operator.id);
                    overdraft_reason = Some(reason.to_string());
                } else {
                    let Some(authorization) = &input.overdraft else {
                        return Err(AppError::InsufficientBalance {
                            balance_cents: balance_before,
                            amount_cents: total,
                            shortfall_cents: -balance_after,
                        });
                    };
                    let reason = authorization.reason.trim();
                    if reason.is_empty() {
                        return Err(AppError::Validation(
                            "管理员授权透支必须填写原因。".to_string(),
                        ));
                    }
                    let admin = verify_authorizing_admin(
                        &tx,
                        &authorization.admin_username,
                        &authorization.admin_password,
                    )?;
                    authorized_by = Some(admin.id);
                    overdraft_reason = Some(reason.to_string());
                }
            }

            let now = now_utc_iso();
            let note_value = input
                .note
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .or_else(|| overdraft_reason.clone());
            let note = note_value.as_deref();

            tx.execute(
                "UPDATE cards
                 SET balance_cents = ?1,
                     total_consume_cents = total_consume_cents + ?2,
                     last_consume_at = ?3,
                     updated_at = ?3
                 WHERE id = ?4",
                params![balance_after, total, now, card.id],
            )?;
            tx.execute(
                "INSERT INTO transactions
                 (card_id, customer_id, type, amount_cents, gift_cents, balance_delta_cents,
                  balance_after_cents, pay_method, operator_id, related_transaction_id,
                  status, note, idempotency_key, created_at)
                 VALUES (?1, ?2, 'consume', ?3, 0, ?4, ?5, NULL, ?6, NULL, 'completed', ?7, ?8, ?9)",
                params![
                    card.id,
                    input.customer_id,
                    total,
                    -total,
                    balance_after,
                    operator.id,
                    note,
                    input.idempotency_key,
                    now
                ],
            )?;
            let transaction_id = tx.last_insert_rowid();

            for item in &resolved_items {
                tx.execute(
                    "INSERT INTO transaction_items
                     (transaction_id, service_item_id, item_name, unit_price_cents, quantity, amount_cents)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        transaction_id,
                        item.service_item_id,
                        item.item_name,
                        item.unit_price_cents,
                        item.quantity,
                        item.amount_cents
                    ],
                )?;
            }

            let mut audit_detail = json!({
                "customerId": input.customer_id,
                "cardId": card.id,
                "amountCents": total,
                "itemCount": resolved_items.len(),
                "balanceBeforeCents": balance_before,
                "balanceAfterCents": balance_after,
            });
            if let Some(admin_id) = authorized_by {
                audit_detail["authorizedById"] = json!(admin_id);
            }
            if let Some(reason) = &overdraft_reason {
                audit_detail["reason"] = json!(reason);
            }
            audit::record(
                &tx,
                Some(operator.id),
                "consume",
                Some("transaction"),
                Some(transaction_id),
                &audit_detail,
                AuditResult::Success,
            )?;

            let public = transaction_query::get_by_id(&tx, transaction_id, true)?;
            tx.commit()?;
            Ok(public)
        },
    )
}

fn load_transaction_record(conn: &Connection, id: i64) -> Result<TransactionRecord, AppError> {
    conn.query_row(
        "SELECT id, card_id, customer_id, type, amount_cents, gift_cents,
                balance_delta_cents, balance_after_cents, pay_method, operator_id,
                related_transaction_id, status, note, idempotency_key, created_at
         FROM transactions WHERE id = ?1",
        [id],
        |row| TransactionRecord::from_row_at(row, 0),
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("原流水不存在。".to_string()))
}

pub fn refund(
    conn: &mut Connection,
    operator: &Staff,
    input: RefundInput,
) -> Result<TransactionPublic, AppError> {
    let request_detail = json!({
        "transactionId": input.transaction_id,
        "amountCents": input.amount_cents,
    });

    with_failure_audit(
        conn,
        Some(operator.id),
        "refund",
        Some("transaction"),
        Some(input.transaction_id),
        request_detail,
        |conn| {
            if operator.role != StaffRole::Admin {
                return Err(AppError::Forbidden("只有管理员可以退款。".to_string()));
            }
            auth::ensure_active(operator)?;
            validate_amount(input.amount_cents)?;
            validate_reason(&input.reason)?;
            validate_idempotency_key(&input.idempotency_key)?;

            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if let Some(existing) =
                transaction_query::find_by_idempotency(&tx, &input.idempotency_key)?
            {
                tx.commit()?;
                return Ok(existing);
            }

            let original = load_transaction_record(&tx, input.transaction_id)?;
            if original.transaction_type != TransactionType::Consume {
                return Err(AppError::Validation("只能对消费流水退款。".to_string()));
            }
            if original.status != TransactionStatus::Completed {
                return Err(AppError::Validation("原流水状态不可退款。".to_string()));
            }

            let (customer, card) = customer::load_account(&tx, original.customer_id)?;
            ensure_active_customer_card(&customer, &card)?;
            if original.card_id != card.id {
                return Err(AppError::Internal("原流水与会员卡不一致。".to_string()));
            }

            let refunded: i64 = tx.query_row(
                "SELECT COALESCE(SUM(amount_cents), 0)
                 FROM transactions
                 WHERE related_transaction_id = ?1 AND type = 'refund' AND status = 'completed'",
                [original.id],
                |row| row.get(0),
            )?;
            let remaining = (original.amount_cents - refunded).max(0);
            if input.amount_cents > remaining {
                return Err(AppError::RefundExceeded {
                    original_cents: original.amount_cents,
                    refunded_cents: refunded,
                    requested_cents: input.amount_cents,
                    remaining_cents: remaining,
                });
            }

            let balance_after = card
                .balance_cents
                .checked_add(input.amount_cents)
                .ok_or_else(|| AppError::Validation("余额过大。".to_string()))?;
            let total_consume_after = card
                .total_consume_cents
                .checked_sub(input.amount_cents)
                .ok_or_else(|| AppError::Internal("累计消费金额异常。".to_string()))?;
            if total_consume_after < 0 {
                return Err(AppError::Internal("累计消费金额异常。".to_string()));
            }

            let now = now_utc_iso();
            let note = input.reason.trim();
            tx.execute(
                "UPDATE cards
                 SET balance_cents = ?1, total_consume_cents = ?2, updated_at = ?3
                 WHERE id = ?4",
                params![balance_after, total_consume_after, now, card.id],
            )?;
            tx.execute(
                "INSERT INTO transactions
                 (card_id, customer_id, type, amount_cents, gift_cents, balance_delta_cents,
                  balance_after_cents, pay_method, operator_id, related_transaction_id,
                  status, note, idempotency_key, created_at)
                 VALUES (?1, ?2, 'refund', ?3, 0, ?4, ?5, NULL, ?6, ?7, 'completed', ?8, ?9, ?10)",
                params![
                    card.id,
                    original.customer_id,
                    input.amount_cents,
                    input.amount_cents,
                    balance_after,
                    operator.id,
                    original.id,
                    note,
                    input.idempotency_key,
                    now
                ],
            )?;
            let transaction_id = tx.last_insert_rowid();

            audit::record(
                &tx,
                Some(operator.id),
                "refund",
                Some("transaction"),
                Some(transaction_id),
                &json!({
                    "originalTransactionId": original.id,
                    "amountCents": input.amount_cents,
                    "refundedBeforeCents": refunded,
                    "refundedAfterCents": refunded + input.amount_cents,
                    "balanceBeforeCents": card.balance_cents,
                    "balanceAfterCents": balance_after,
                }),
                AuditResult::Success,
            )?;

            let public = transaction_query::get_by_id(&tx, transaction_id, true)?;
            tx.commit()?;
            Ok(public)
        },
    )
}

pub fn adjust(
    conn: &mut Connection,
    operator: &Staff,
    input: AdjustInput,
) -> Result<TransactionPublic, AppError> {
    let request_detail = json!({
        "customerId": input.customer_id,
        "deltaCents": input.delta_cents,
    });

    with_failure_audit(
        conn,
        Some(operator.id),
        "adjust",
        Some("customer"),
        Some(input.customer_id),
        request_detail,
        |conn| {
            if operator.role != StaffRole::Admin {
                return Err(AppError::Forbidden("只有管理员可以调账。".to_string()));
            }
            auth::ensure_active(operator)?;
            if input.delta_cents == 0 {
                return Err(AppError::Validation("调账金额不能为 0。".to_string()));
            }
            let amount = input
                .delta_cents
                .checked_abs()
                .ok_or_else(|| AppError::Validation("金额过大。".to_string()))?;
            validate_amount(amount)?;
            validate_reason(&input.reason)?;
            validate_idempotency_key(&input.idempotency_key)?;

            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if let Some(existing) =
                transaction_query::find_by_idempotency(&tx, &input.idempotency_key)?
            {
                tx.commit()?;
                return Ok(existing);
            }

            let (customer, card) = customer::load_account(&tx, input.customer_id)?;
            ensure_active_customer_card(&customer, &card)?;
            if let Some(related_id) = input.related_transaction_id {
                let related = load_transaction_record(&tx, related_id)?;
                if related.customer_id != input.customer_id || related.card_id != card.id {
                    return Err(AppError::Validation("关联流水不属于该客户。".to_string()));
                }
            }

            let balance_after = card
                .balance_cents
                .checked_add(input.delta_cents)
                .ok_or_else(|| AppError::Validation("余额过大。".to_string()))?;
            let now = now_utc_iso();
            let note = input.reason.trim();

            tx.execute(
                "UPDATE cards SET balance_cents = ?1, updated_at = ?2 WHERE id = ?3",
                params![balance_after, now, card.id],
            )?;
            tx.execute(
                "INSERT INTO transactions
                 (card_id, customer_id, type, amount_cents, gift_cents, balance_delta_cents,
                  balance_after_cents, pay_method, operator_id, related_transaction_id,
                  status, note, idempotency_key, created_at)
                 VALUES (?1, ?2, 'adjust', ?3, 0, ?4, ?5, NULL, ?6, ?7, 'completed', ?8, ?9, ?10)",
                params![
                    card.id,
                    input.customer_id,
                    amount,
                    input.delta_cents,
                    balance_after,
                    operator.id,
                    input.related_transaction_id,
                    note,
                    input.idempotency_key,
                    now
                ],
            )?;
            let transaction_id = tx.last_insert_rowid();

            audit::record(
                &tx,
                Some(operator.id),
                "adjust",
                Some("transaction"),
                Some(transaction_id),
                &json!({
                    "customerId": input.customer_id,
                    "cardId": card.id,
                    "deltaCents": input.delta_cents,
                    "balanceBeforeCents": card.balance_cents,
                    "balanceAfterCents": balance_after,
                    "relatedTransactionId": input.related_transaction_id,
                }),
                AuditResult::Success,
            )?;

            let public = transaction_query::get_by_id(&tx, transaction_id, true)?;
            tx.commit()?;
            Ok(public)
        },
    )
}
