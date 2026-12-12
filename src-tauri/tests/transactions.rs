mod common;

use common::{create_admin, operator, setup_db};
use rusqlite::{Connection, params};
use salon_manager_lib::models::customer::{CreateCustomerInput, CustomerSummary};
use salon_manager_lib::models::enums::{
    CardStatus, CustomerStatus, PayMethod, StaffRole, TransactionType,
};
use salon_manager_lib::models::service_item::ServiceItemInput;
use salon_manager_lib::models::staff::{CreateStaffInput, StaffPublic};
use salon_manager_lib::models::transaction::{
    AdjustInput, ConsumeInput, ConsumeItemInput, OverdraftAuthorization, RechargeInput,
    RefundInput, TransactionFilter, TransactionPublic,
};
use salon_manager_lib::services::{customer, service_item, transaction, transaction_query};

fn audit_count(conn: &Connection, action: &str, result: &str) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM audit_logs WHERE action = ?1 AND result = ?2",
        params![action, result],
        |row| row.get(0),
    )
    .unwrap()
}

fn create_customer(
    conn: &mut Connection,
    admin_id: i64,
    name: &str,
    phone: &str,
) -> CustomerSummary {
    let admin = operator(conn, admin_id);
    customer::create(
        conn,
        &admin,
        CreateCustomerInput {
            name: name.to_string(),
            phone: phone.to_string(),
            gender: None,
            note: None,
        },
    )
    .unwrap()
}

fn create_clerk(conn: &mut Connection, admin_id: i64) -> StaffPublic {
    let admin = operator(conn, admin_id);
    staff_create(conn, &admin)
}

fn staff_create(
    conn: &mut Connection,
    admin: &salon_manager_lib::models::staff::Staff,
) -> StaffPublic {
    use salon_manager_lib::services::staff;
    staff::create(
        conn,
        admin,
        CreateStaffInput {
            name: "店员".to_string(),
            phone: None,
            username: "clerk".to_string(),
            password: "clerk123".to_string(),
            role: StaffRole::Staff,
        },
    )
    .unwrap()
}

fn recharge(
    conn: &mut Connection,
    admin_id: i64,
    customer_id: i64,
    amount_cents: i64,
    gift_cents: i64,
    key: &str,
) -> TransactionPublic {
    let admin = operator(conn, admin_id);
    transaction::recharge(
        conn,
        &admin,
        RechargeInput {
            customer_id,
            amount_cents,
            gift_cents,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: key.to_string(),
        },
    )
    .unwrap()
}

fn consume_manual(
    conn: &mut Connection,
    operator: &salon_manager_lib::models::staff::Staff,
    customer_id: i64,
    amount_cents: i64,
    key: &str,
) -> Result<TransactionPublic, salon_manager_lib::errors::AppError> {
    transaction::consume(
        conn,
        operator,
        ConsumeInput {
            customer_id,
            items: Vec::new(),
            manual_amount_cents: Some(amount_cents),
            note: None,
            reason: None,
            overdraft: None,
            idempotency_key: key.to_string(),
        },
    )
}

fn card_balance(conn: &Connection, customer_id: i64) -> i64 {
    conn.query_row(
        "SELECT balance_cents FROM cards WHERE customer_id = ?1",
        [customer_id],
        |row| row.get(0),
    )
    .unwrap()
}

fn card_totals(conn: &Connection, customer_id: i64) -> (i64, i64) {
    conn.query_row(
        "SELECT total_recharge_cents, total_consume_cents FROM cards WHERE customer_id = ?1",
        [customer_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .unwrap()
}

fn transaction_count(conn: &Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM transactions", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn recharge_normal_and_gift_update_balance_and_totals() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");

    let first = recharge(&mut conn, admin.id, customer.customer.id, 10000, 0, "k1");
    assert_eq!(first.transaction_type, TransactionType::Recharge);
    assert_eq!(first.amount_cents, 10000);
    assert_eq!(first.gift_cents, 0);
    assert_eq!(first.balance_delta_cents, 10000);
    assert_eq!(first.balance_after_cents, 10000);
    assert_eq!(first.pay_method, Some(PayMethod::Cash));
    assert_eq!(card_balance(&conn, customer.customer.id), 10000);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 0));

    let second = recharge(&mut conn, admin.id, customer.customer.id, 10000, 2000, "k2");
    assert_eq!(second.gift_cents, 2000);
    assert_eq!(second.balance_delta_cents, 12000);
    assert_eq!(second.balance_after_cents, 22000);
    assert_eq!(card_balance(&conn, customer.customer.id), 22000);
    assert_eq!(card_totals(&conn, customer.customer.id), (20000, 0));
    assert_eq!(audit_count(&conn, "recharge", "success"), 2);
}

#[test]
fn duplicate_idempotency_returns_existing_without_double_credit() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");

    let first = recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        10000,
        0,
        "same-key",
    );
    let second = recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        10000,
        0,
        "same-key",
    );

    assert_eq!(second.id, first.id);
    assert_eq!(card_balance(&conn, customer.customer.id), 10000);
    assert_eq!(transaction_count(&conn), 1);
    assert_eq!(audit_count(&conn, "recharge", "success"), 1);
}

#[test]
fn recharge_validation_rejects_bad_amounts_keys_and_gifts() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    let op = operator(&conn, admin.id);

    for amount in [0, -1, 100_000_001] {
        let error = transaction::recharge(
            &mut conn,
            &op,
            RechargeInput {
                customer_id: customer.customer.id,
                amount_cents: amount,
                gift_cents: 0,
                pay_method: PayMethod::Cash,
                note: None,
                idempotency_key: "bad-amount".to_string(),
            },
        )
        .unwrap_err();
        assert_eq!(error.code(), "VALIDATION");
    }

    let negative_gift = transaction::recharge(
        &mut conn,
        &op,
        RechargeInput {
            customer_id: customer.customer.id,
            amount_cents: 1000,
            gift_cents: -1,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: "negative-gift".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(negative_gift.code(), "VALIDATION");

    let empty_key = transaction::recharge(
        &mut conn,
        &op,
        RechargeInput {
            customer_id: customer.customer.id,
            amount_cents: 1000,
            gift_cents: 0,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: "  ".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(empty_key.code(), "VALIDATION");
    assert_eq!(transaction_count(&conn), 0);
    assert_eq!(card_balance(&conn, customer.customer.id), 0);
}

#[test]
fn consume_manual_updates_balance_totals_and_last_consume() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        10000,
        0,
        "recharge-1",
    );
    let op = operator(&conn, admin.id);

    let consumed = consume_manual(&mut conn, &op, customer.customer.id, 3000, "consume-1").unwrap();
    assert_eq!(consumed.transaction_type, TransactionType::Consume);
    assert_eq!(consumed.amount_cents, 3000);
    assert_eq!(consumed.balance_delta_cents, -3000);
    assert_eq!(consumed.balance_after_cents, 7000);
    assert_eq!(consumed.pay_method, None);
    assert_eq!(card_balance(&conn, customer.customer.id), 7000);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 3000));
    let last_consume: Option<String> = conn
        .query_row(
            "SELECT last_consume_at FROM cards WHERE customer_id = ?1",
            [customer.customer.id],
            |row| row.get(0),
        )
        .unwrap();
    assert!(last_consume.is_some());
    assert_eq!(audit_count(&conn, "consume", "success"), 1);
}

#[test]
fn consume_items_snapshots_prices_and_rejects_inactive_or_mixed_input() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        20000,
        0,
        "recharge-1",
    );

    let haircut = service_item::create(
        &mut conn,
        &admin_op,
        ServiceItemInput {
            name: "剪发".to_string(),
            price_cents: 3000,
            sort_order: 1,
        },
    )
    .unwrap();
    let wash = service_item::create(
        &mut conn,
        &admin_op,
        ServiceItemInput {
            name: "洗剪吹".to_string(),
            price_cents: 5000,
            sort_order: 2,
        },
    )
    .unwrap();

    let consumed = transaction::consume(
        &mut conn,
        &admin_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: vec![
                ConsumeItemInput {
                    service_item_id: haircut.id,
                    quantity: 2,
                },
                ConsumeItemInput {
                    service_item_id: wash.id,
                    quantity: 1,
                },
            ],
            manual_amount_cents: None,
            note: None,
            reason: None,
            overdraft: None,
            idempotency_key: "consume-items".to_string(),
        },
    )
    .unwrap();
    assert_eq!(consumed.amount_cents, 11000);
    assert_eq!(consumed.items.len(), 2);
    assert!(consumed.items.iter().any(|item| item.item_name == "剪发"
        && item.unit_price_cents == 3000
        && item.quantity == 2));
    assert_eq!(card_balance(&conn, customer.customer.id), 9000);

    service_item::update(
        &mut conn,
        &admin_op,
        haircut.id,
        ServiceItemInput {
            name: "剪发（新价）".to_string(),
            price_cents: 4000,
            sort_order: 1,
        },
    )
    .unwrap();
    let history = transaction_query::get_by_id(&conn, consumed.id, true).unwrap();
    assert!(history.items.iter().any(|item| item.item_name == "剪发"
        && item.unit_price_cents == 3000
        && item.quantity == 2
        && item.amount_cents == 6000));

    service_item::set_status(
        &mut conn,
        &admin_op,
        wash.id,
        salon_manager_lib::models::enums::ServiceItemStatus::Inactive,
    )
    .unwrap();
    let inactive = transaction::consume(
        &mut conn,
        &admin_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: vec![ConsumeItemInput {
                service_item_id: wash.id,
                quantity: 1,
            }],
            manual_amount_cents: None,
            note: None,
            reason: None,
            overdraft: None,
            idempotency_key: "inactive-item".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(inactive.code(), "VALIDATION");

    let mixed = transaction::consume(
        &mut conn,
        &admin_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: vec![ConsumeItemInput {
                service_item_id: haircut.id,
                quantity: 1,
            }],
            manual_amount_cents: Some(5000),
            note: None,
            reason: None,
            overdraft: None,
            idempotency_key: "mixed".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(mixed.code(), "VALIDATION");

    let empty = transaction::consume(
        &mut conn,
        &admin_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: Vec::new(),
            manual_amount_cents: None,
            note: None,
            reason: None,
            overdraft: None,
            idempotency_key: "empty".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(empty.code(), "VALIDATION");

    assert_eq!(card_balance(&conn, customer.customer.id), 9000);
    assert_eq!(card_totals(&conn, customer.customer.id), (20000, 11000));
    assert_eq!(transaction_count(&conn), 2);
    assert_eq!(audit_count(&conn, "consume", "success"), 1);
    assert_eq!(audit_count(&conn, "consume", "failure"), 0);
}

#[test]
fn insufficient_balance_rejects_and_audits_failure() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let clerk = create_clerk(&mut conn, admin.id);
    let clerk_op = operator(&conn, clerk.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        3000,
        0,
        "recharge-1",
    );

    let error = consume_manual(
        &mut conn,
        &clerk_op,
        customer.customer.id,
        5000,
        "consume-1",
    )
    .unwrap_err();
    assert_eq!(error.code(), "INSUFFICIENT_BALANCE");
    assert!(error.user_message().contains("¥30.00"));
    assert!(error.user_message().contains("¥50.00"));
    assert!(error.user_message().contains("¥20.00"));
    assert_eq!(card_balance(&conn, customer.customer.id), 3000);
    assert_eq!(transaction_count(&conn), 1);
    assert_eq!(audit_count(&conn, "consume", "failure"), 1);
}

#[test]
fn admin_can_overdraw_with_reason_but_reason_is_required() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        3000,
        0,
        "recharge-1",
    );

    let missing_reason = transaction::consume(
        &mut conn,
        &admin_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: Vec::new(),
            manual_amount_cents: Some(5000),
            note: None,
            reason: None,
            overdraft: None,
            idempotency_key: "no-reason".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(missing_reason.code(), "VALIDATION");

    let overdraw = transaction::consume(
        &mut conn,
        &admin_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: Vec::new(),
            manual_amount_cents: Some(5000),
            note: None,
            reason: Some("客户忘带钱".to_string()),
            overdraft: None,
            idempotency_key: "overdraw".to_string(),
        },
    )
    .unwrap();
    assert_eq!(overdraw.balance_after_cents, -2000);
    assert_eq!(card_balance(&conn, customer.customer.id), -2000);
    assert_eq!(audit_count(&conn, "consume", "success"), 1);
}

#[test]
fn staff_overdraft_requires_an_active_admin_password() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let clerk = create_clerk(&mut conn, admin.id);
    let clerk_op = operator(&conn, clerk.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        3000,
        0,
        "recharge-1",
    );

    let no_auth =
        consume_manual(&mut conn, &clerk_op, customer.customer.id, 5000, "no-auth").unwrap_err();
    assert_eq!(no_auth.code(), "INSUFFICIENT_BALANCE");

    let wrong_password = transaction::consume(
        &mut conn,
        &clerk_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: Vec::new(),
            manual_amount_cents: Some(5000),
            note: None,
            reason: None,
            overdraft: Some(OverdraftAuthorization {
                admin_username: "admin".to_string(),
                admin_password: "wrong".to_string(),
                reason: "客户忘带钱".to_string(),
            }),
            idempotency_key: "wrong-auth".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(wrong_password.code(), "UNAUTHORIZED");

    let authorized = transaction::consume(
        &mut conn,
        &clerk_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: Vec::new(),
            manual_amount_cents: Some(5000),
            note: None,
            reason: None,
            overdraft: Some(OverdraftAuthorization {
                admin_username: "admin".to_string(),
                admin_password: "admin123".to_string(),
                reason: "客户忘带钱".to_string(),
            }),
            idempotency_key: "authorized".to_string(),
        },
    )
    .unwrap();
    assert_eq!(authorized.balance_after_cents, -2000);
    assert_eq!(card_balance(&conn, customer.customer.id), -2000);

    let details: Vec<String> = conn
        .prepare(
            "SELECT detail_json FROM audit_logs WHERE action = 'consume' AND result = 'failure'",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(details.iter().all(|detail| !detail.contains("wrong")));
    assert!(details.iter().all(|detail| !detail.contains("admin123")));
}

#[test]
fn disabled_admin_password_cannot_authorize_overdraft() {
    use salon_manager_lib::models::enums::StaffStatus;
    use salon_manager_lib::services::staff;

    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let clerk = create_clerk(&mut conn, admin.id);
    let clerk_op = operator(&conn, clerk.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        3000,
        0,
        "recharge-1",
    );

    let second_admin = staff::create(
        &mut conn,
        &admin_op,
        CreateStaffInput {
            name: "管理员二".to_string(),
            phone: None,
            username: "admin2".to_string(),
            password: "admin2123".to_string(),
            role: StaffRole::Admin,
        },
    )
    .unwrap();
    staff::set_status(&mut conn, &admin_op, second_admin.id, StaffStatus::Disabled).unwrap();

    let failure_audits_before = audit_count(&conn, "consume", "failure");
    let error = transaction::consume(
        &mut conn,
        &clerk_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: Vec::new(),
            manual_amount_cents: Some(5000),
            note: None,
            reason: None,
            overdraft: Some(OverdraftAuthorization {
                admin_username: "admin2".to_string(),
                admin_password: "admin2123".to_string(),
                reason: "客户忘带钱".to_string(),
            }),
            idempotency_key: "disabled-admin-auth".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(error.code(), "UNAUTHORIZED");
    assert_eq!(card_balance(&conn, customer.customer.id), 3000);
    assert_eq!(card_totals(&conn, customer.customer.id), (3000, 0));
    assert_eq!(transaction_count(&conn), 1);
    assert_eq!(
        audit_count(&conn, "consume", "failure"),
        failure_audits_before + 1
    );
}

fn refund(
    conn: &mut Connection,
    operator: &salon_manager_lib::models::staff::Staff,
    transaction_id: i64,
    amount_cents: i64,
    reason: &str,
    key: &str,
) -> Result<TransactionPublic, salon_manager_lib::errors::AppError> {
    transaction::refund(
        conn,
        operator,
        RefundInput {
            transaction_id,
            amount_cents,
            reason: reason.to_string(),
            idempotency_key: key.to_string(),
        },
    )
}

fn adjust(
    conn: &mut Connection,
    operator: &salon_manager_lib::models::staff::Staff,
    customer_id: i64,
    delta_cents: i64,
    reason: &str,
    related_transaction_id: Option<i64>,
    key: &str,
) -> Result<TransactionPublic, salon_manager_lib::errors::AppError> {
    transaction::adjust(
        conn,
        operator,
        AdjustInput {
            customer_id,
            delta_cents,
            reason: reason.to_string(),
            related_transaction_id,
            idempotency_key: key.to_string(),
        },
    )
}

#[test]
fn refund_full_partial_and_limits() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let op = operator(&conn, admin.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        10000,
        0,
        "recharge-1",
    );
    let original = consume_manual(&mut conn, &op, customer.customer.id, 5000, "consume-1").unwrap();

    let partial = refund(&mut conn, &op, original.id, 2000, "部分退款", "refund-1").unwrap();
    assert_eq!(partial.transaction_type, TransactionType::Refund);
    assert_eq!(partial.related_transaction_id, Some(original.id));
    assert_eq!(partial.balance_delta_cents, 2000);
    assert_eq!(partial.balance_after_cents, 7000);
    assert_eq!(card_balance(&conn, customer.customer.id), 7000);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 3000));

    let rest = refund(&mut conn, &op, original.id, 3000, "退完", "refund-2").unwrap();
    assert_eq!(rest.balance_after_cents, 10000);
    assert_eq!(card_balance(&conn, customer.customer.id), 10000);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 0));

    let original_after = transaction_query::get_by_id(&conn, original.id, false).unwrap();
    assert_eq!(original_after.amount_cents, 5000);
    assert_eq!(original_after.refunded_cents, 5000);
    assert_eq!(original_after.refundable_cents, 0);

    let over = refund(&mut conn, &op, original.id, 1, "多退", "refund-3").unwrap_err();
    assert_eq!(over.code(), "REFUND_EXCEEDED");
    assert!(over.user_message().contains("¥50.00"));
    assert_eq!(card_balance(&conn, customer.customer.id), 10000);
    assert_eq!(transaction_count(&conn), 4);
    assert_eq!(audit_count(&conn, "refund", "success"), 2);
    assert_eq!(audit_count(&conn, "refund", "failure"), 1);
}

#[test]
fn duplicate_refund_idempotency_returns_existing_without_double_credit() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let op = operator(&conn, admin.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        10000,
        0,
        "recharge-1",
    );
    let original = consume_manual(&mut conn, &op, customer.customer.id, 5000, "consume-1").unwrap();

    let first = refund(&mut conn, &op, original.id, 2000, "重复退款", "refund-same").unwrap();
    let second = refund(&mut conn, &op, original.id, 2000, "重复退款", "refund-same").unwrap();

    assert_eq!(second.id, first.id);
    assert_eq!(card_balance(&conn, customer.customer.id), 7000);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 3000));
    assert_eq!(transaction_count(&conn), 3);
    let refund_rows: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM transactions WHERE type = 'refund' AND related_transaction_id = ?1",
            [original.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(refund_rows, 1);
    assert_eq!(audit_count(&conn, "refund", "success"), 1);
}

#[test]
fn refund_rejects_staff_refunds_of_refunds_and_recharges() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let clerk = create_clerk(&mut conn, admin.id);
    let clerk_op = operator(&conn, clerk.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    let recharge_tx = recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        10000,
        0,
        "recharge-1",
    );
    let consume_tx = consume_manual(
        &mut conn,
        &admin_op,
        customer.customer.id,
        5000,
        "consume-1",
    )
    .unwrap();

    let staff_refund = refund(
        &mut conn,
        &clerk_op,
        consume_tx.id,
        1000,
        "店员退款",
        "staff-refund",
    )
    .unwrap_err();
    assert_eq!(staff_refund.code(), "FORBIDDEN");
    assert_eq!(audit_count(&conn, "refund", "failure"), 1);
    assert_eq!(card_balance(&conn, customer.customer.id), 5000);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 5000));
    assert_eq!(transaction_count(&conn), 2);

    let first_refund = refund(
        &mut conn,
        &admin_op,
        consume_tx.id,
        1000,
        "正常退款",
        "refund-1",
    )
    .unwrap();
    let refund_of_refund = refund(
        &mut conn,
        &admin_op,
        first_refund.id,
        500,
        "再退",
        "refund-2",
    )
    .unwrap_err();
    assert_eq!(refund_of_refund.code(), "VALIDATION");

    let refund_recharge = refund(
        &mut conn,
        &admin_op,
        recharge_tx.id,
        1000,
        "退充值",
        "refund-3",
    )
    .unwrap_err();
    assert_eq!(refund_recharge.code(), "VALIDATION");

    let zero = refund(&mut conn, &admin_op, consume_tx.id, 0, "为零", "refund-4").unwrap_err();
    assert_eq!(zero.code(), "VALIDATION");
    let blank_reason =
        refund(&mut conn, &admin_op, consume_tx.id, 500, "  ", "refund-5").unwrap_err();
    assert_eq!(blank_reason.code(), "VALIDATION");

    assert_eq!(card_balance(&conn, customer.customer.id), 6000);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 4000));
    assert_eq!(transaction_count(&conn), 3);
    assert_eq!(audit_count(&conn, "refund", "success"), 1);
    assert_eq!(audit_count(&conn, "refund", "failure"), 1);
}

#[test]
fn adjust_moves_balance_without_touching_totals_and_requires_reason() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let clerk = create_clerk(&mut conn, admin.id);
    let clerk_op = operator(&conn, clerk.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");

    let positive = adjust(
        &mut conn,
        &admin_op,
        customer.customer.id,
        10000,
        "补录余额",
        None,
        "adjust-1",
    )
    .unwrap();
    assert_eq!(positive.transaction_type, TransactionType::Adjust);
    assert_eq!(positive.amount_cents, 10000);
    assert_eq!(positive.balance_delta_cents, 10000);
    assert_eq!(card_balance(&conn, customer.customer.id), 10000);
    assert_eq!(card_totals(&conn, customer.customer.id), (0, 0));

    let negative = adjust(
        &mut conn,
        &admin_op,
        customer.customer.id,
        -5000,
        "扣回",
        None,
        "adjust-2",
    )
    .unwrap();
    assert_eq!(negative.amount_cents, 5000);
    assert_eq!(negative.balance_delta_cents, -5000);
    assert_eq!(card_balance(&conn, customer.customer.id), 5000);
    assert_eq!(card_totals(&conn, customer.customer.id), (0, 0));

    let zero = adjust(
        &mut conn,
        &admin_op,
        customer.customer.id,
        0,
        "零",
        None,
        "adjust-3",
    )
    .unwrap_err();
    assert_eq!(zero.code(), "VALIDATION");
    let blank = adjust(
        &mut conn,
        &admin_op,
        customer.customer.id,
        100,
        " ",
        None,
        "adjust-4",
    )
    .unwrap_err();
    assert_eq!(blank.code(), "VALIDATION");
    let staff = adjust(
        &mut conn,
        &clerk_op,
        customer.customer.id,
        100,
        "店员",
        None,
        "adjust-5",
    )
    .unwrap_err();
    assert_eq!(staff.code(), "FORBIDDEN");

    let related = recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        1000,
        0,
        "recharge-1",
    );
    let linked = adjust(
        &mut conn,
        &admin_op,
        customer.customer.id,
        500,
        "关联流水",
        Some(related.id),
        "adjust-6",
    )
    .unwrap();
    assert_eq!(linked.related_transaction_id, Some(related.id));

    let other = create_customer(&mut conn, admin.id, "李四", "13900139000");
    let other_tx = recharge(
        &mut conn,
        admin.id,
        other.customer.id,
        1000,
        0,
        "recharge-2",
    );
    let wrong_customer = adjust(
        &mut conn,
        &admin_op,
        customer.customer.id,
        100,
        "错关联",
        Some(other_tx.id),
        "adjust-7",
    )
    .unwrap_err();
    assert_eq!(wrong_customer.code(), "VALIDATION");

    assert_eq!(card_balance(&conn, customer.customer.id), 6500);
    assert_eq!(card_totals(&conn, customer.customer.id), (1000, 0));
    assert_eq!(transaction_count(&conn), 5);
}

#[test]
fn disabled_customer_and_frozen_card_block_money_ops() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        1000,
        0,
        "recharge-1",
    );
    let original =
        consume_manual(&mut conn, &admin_op, customer.customer.id, 500, "consume-1").unwrap();

    customer::set_status(
        &mut conn,
        &admin_op,
        customer.customer.id,
        CustomerStatus::Disabled,
    )
    .unwrap();
    let recharge_disabled = transaction::recharge(
        &mut conn,
        &admin_op,
        RechargeInput {
            customer_id: customer.customer.id,
            amount_cents: 1000,
            gift_cents: 0,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: "disabled-recharge".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(recharge_disabled.code(), "VALIDATION");
    let consume_disabled = consume_manual(
        &mut conn,
        &admin_op,
        customer.customer.id,
        100,
        "disabled-consume",
    )
    .unwrap_err();
    assert_eq!(consume_disabled.code(), "VALIDATION");
    let refund_disabled = refund(
        &mut conn,
        &admin_op,
        original.id,
        100,
        "停用后退款",
        "disabled-refund",
    )
    .unwrap_err();
    assert_eq!(refund_disabled.code(), "VALIDATION");
    let adjust_disabled = adjust(
        &mut conn,
        &admin_op,
        customer.customer.id,
        100,
        "停用后调账",
        None,
        "disabled-adjust",
    )
    .unwrap_err();
    assert_eq!(adjust_disabled.code(), "VALIDATION");
    assert_eq!(card_balance(&conn, customer.customer.id), 500);
    assert_eq!(card_totals(&conn, customer.customer.id), (1000, 500));
    assert_eq!(transaction_count(&conn), 2);

    customer::set_status(
        &mut conn,
        &admin_op,
        customer.customer.id,
        CustomerStatus::Active,
    )
    .unwrap();
    transaction::recharge(
        &mut conn,
        &admin_op,
        RechargeInput {
            customer_id: customer.customer.id,
            amount_cents: 1000,
            gift_cents: 0,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: "enabled-recharge".to_string(),
        },
    )
    .unwrap();

    conn.execute(
        "UPDATE cards SET status = ?1 WHERE customer_id = ?2",
        params![CardStatus::Frozen.as_str(), customer.customer.id],
    )
    .unwrap();
    let frozen = transaction::recharge(
        &mut conn,
        &admin_op,
        RechargeInput {
            customer_id: customer.customer.id,
            amount_cents: 1000,
            gift_cents: 0,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: "frozen-recharge".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(frozen.code(), "CARD_INACTIVE");
    assert_eq!(audit_count(&conn, "recharge", "failure"), 1);
    conn.execute(
        "UPDATE cards SET status = ?1 WHERE customer_id = ?2",
        params![CardStatus::Active.as_str(), customer.customer.id],
    )
    .unwrap();
    consume_manual(
        &mut conn,
        &admin_op,
        customer.customer.id,
        100,
        "after-unfreeze",
    )
    .unwrap();
}

#[test]
fn customer_transaction_queries_enforce_roles_and_filters() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let clerk = create_clerk(&mut conn, admin.id);
    let clerk_op = operator(&conn, clerk.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    for index in 0..25 {
        recharge(
            &mut conn,
            admin.id,
            customer.customer.id,
            1000,
            0,
            &format!("recharge-{index}"),
        );
    }

    let staff_page =
        transaction_query::list_customer(&conn, &clerk_op, customer.customer.id, 100, 5).unwrap();
    assert_eq!(staff_page.items.len(), 20);
    assert_eq!(staff_page.limit, 20);
    assert_eq!(staff_page.offset, 0);
    assert_eq!(staff_page.total, 25);

    let admin_page =
        transaction_query::list_customer(&conn, &admin_op, customer.customer.id, 100, 0).unwrap();
    assert_eq!(admin_page.items.len(), 25);

    let filter = TransactionFilter {
        customer_id: Some(customer.customer.id),
        transaction_type: Some(TransactionType::Recharge),
        operator_id: Some(admin.id),
        from: None,
        to: None,
        limit: 100,
        offset: 0,
    };
    let admin_all = transaction_query::list_all(&conn, &admin_op, filter.clone()).unwrap();
    assert_eq!(admin_all.total, 25);
    assert_eq!(admin_all.items.len(), 25);
    let staff_all = transaction_query::list_all(&conn, &clerk_op, filter.clone()).unwrap_err();
    assert_eq!(staff_all.code(), "FORBIDDEN");

    let newest_staff_visible = staff_page.items[0].id;
    let oldest_staff_visible = staff_page.items[19].id;
    let first_outside_staff_scope = admin_page.items[20].id;
    assert_eq!(
        transaction_query::get_detail(&conn, &clerk_op, newest_staff_visible)
            .unwrap()
            .id,
        newest_staff_visible
    );
    assert_eq!(
        transaction_query::get_detail(&conn, &clerk_op, oldest_staff_visible)
            .unwrap()
            .id,
        oldest_staff_visible
    );
    let out_of_scope =
        transaction_query::get_detail(&conn, &clerk_op, first_outside_staff_scope).unwrap_err();
    assert_eq!(out_of_scope.code(), "FORBIDDEN");
    assert_eq!(
        transaction_query::get_detail(&conn, &admin_op, first_outside_staff_scope)
            .unwrap()
            .id,
        first_outside_staff_scope
    );

    let no_matches = transaction_query::list_all(
        &conn,
        &admin_op,
        TransactionFilter {
            from: Some("2000-01-01T00:00:00.000Z".to_string()),
            to: Some("2000-01-02T00:00:00.000Z".to_string()),
            ..filter
        },
    )
    .unwrap();
    assert_eq!(no_matches.total, 0);
}

#[test]
fn late_audit_failure_rolls_back_card_ledger_and_items() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");
    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        10000,
        0,
        "recharge-seed",
    );
    let haircut = service_item::create(
        &mut conn,
        &admin_op,
        ServiceItemInput {
            name: "剪发".to_string(),
            price_cents: 3000,
            sort_order: 1,
        },
    )
    .unwrap();

    conn.execute_batch(
        "CREATE TRIGGER abort_consume_audit BEFORE INSERT ON audit_logs
         WHEN NEW.action = 'consume' AND NEW.result = 'success'
         BEGIN SELECT RAISE(ABORT, 'forced consume audit failure'); END;",
    )
    .unwrap();
    let consume_error = transaction::consume(
        &mut conn,
        &admin_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: vec![ConsumeItemInput {
                service_item_id: haircut.id,
                quantity: 1,
            }],
            manual_amount_cents: None,
            note: None,
            reason: None,
            overdraft: None,
            idempotency_key: "trigger-consume".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(consume_error.code(), "DB_ERROR");
    assert_eq!(card_balance(&conn, customer.customer.id), 10000);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 0));
    assert_eq!(transaction_count(&conn), 1);
    let item_rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM transaction_items", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(item_rows, 0);
    let last_consume: Option<String> = conn
        .query_row(
            "SELECT last_consume_at FROM cards WHERE customer_id = ?1",
            [customer.customer.id],
            |row| row.get(0),
        )
        .unwrap();
    assert!(last_consume.is_none());
    assert_eq!(audit_count(&conn, "consume", "success"), 0);
    conn.execute_batch("DROP TRIGGER abort_consume_audit;")
        .unwrap();

    let consumed = consume_manual(
        &mut conn,
        &admin_op,
        customer.customer.id,
        3000,
        "consume-seed",
    )
    .unwrap();
    assert_eq!(card_balance(&conn, customer.customer.id), 7000);
    conn.execute_batch(
        "CREATE TRIGGER abort_refund_audit BEFORE INSERT ON audit_logs
         WHEN NEW.action = 'refund' AND NEW.result = 'success'
         BEGIN SELECT RAISE(ABORT, 'forced refund audit failure'); END;",
    )
    .unwrap();
    let refund_error = refund(
        &mut conn,
        &admin_op,
        consumed.id,
        1000,
        "触发退款",
        "trigger-refund",
    )
    .unwrap_err();
    assert_eq!(refund_error.code(), "DB_ERROR");
    assert_eq!(card_balance(&conn, customer.customer.id), 7000);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 3000));
    assert_eq!(transaction_count(&conn), 2);
    let refund_rows: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM transactions WHERE type = 'refund'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(refund_rows, 0);
    assert_eq!(audit_count(&conn, "refund", "success"), 0);
    conn.execute_batch("DROP TRIGGER abort_refund_audit;")
        .unwrap();

    conn.execute_batch(
        "CREATE TRIGGER abort_recharge_audit BEFORE INSERT ON audit_logs
         WHEN NEW.action = 'recharge' AND NEW.result = 'success'
         BEGIN SELECT RAISE(ABORT, 'forced recharge audit failure'); END;",
    )
    .unwrap();
    let recharge_error = transaction::recharge(
        &mut conn,
        &admin_op,
        RechargeInput {
            customer_id: customer.customer.id,
            amount_cents: 500,
            gift_cents: 0,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: "trigger-recharge".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(recharge_error.code(), "DB_ERROR");
    assert_eq!(card_balance(&conn, customer.customer.id), 7000);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 3000));
    assert_eq!(transaction_count(&conn), 2);
    assert_eq!(audit_count(&conn, "recharge", "success"), 1);
}

#[test]
fn balance_invariant_after_sequence() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let op = operator(&conn, admin.id);
    let customer = create_customer(&mut conn, admin.id, "张三", "13800138000");

    recharge(
        &mut conn,
        admin.id,
        customer.customer.id,
        10000,
        0,
        "recharge-1",
    );
    let consume = consume_manual(&mut conn, &op, customer.customer.id, 3000, "consume-1").unwrap();
    refund(&mut conn, &op, consume.id, 1000, "退一点", "refund-1").unwrap();
    adjust(
        &mut conn,
        &op,
        customer.customer.id,
        500,
        "补一点",
        None,
        "adjust-1",
    )
    .unwrap();
    consume_manual(&mut conn, &op, customer.customer.id, 2000, "consume-2").unwrap();

    let ledger: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(balance_delta_cents), 0)
             FROM transactions WHERE customer_id = ?1 AND status = 'completed'",
            [customer.customer.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(ledger, 6500);
    assert_eq!(card_balance(&conn, customer.customer.id), 6500);
    assert_eq!(card_totals(&conn, customer.customer.id), (10000, 4000));
}
