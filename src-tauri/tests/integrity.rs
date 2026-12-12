mod common;

use common::{create_admin, operator, setup_db};
use rusqlite::params;
use salon_manager_lib::models::customer::CreateCustomerInput;
use salon_manager_lib::models::enums::PayMethod;
use salon_manager_lib::models::transaction::RechargeInput;
use salon_manager_lib::services::{customer, integrity, transaction};

#[test]
fn integrity_reports_balance_mismatches_and_guard_blocks_writes() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let customer = customer::create(
        &mut conn,
        &admin_op,
        CreateCustomerInput {
            name: "张三".to_string(),
            phone: "13800138000".to_string(),
            gender: None,
            note: None,
        },
    )
    .unwrap();

    transaction::recharge(
        &mut conn,
        &admin_op,
        RechargeInput {
            customer_id: customer.customer.id,
            amount_cents: 10000,
            gift_cents: 0,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: "recharge-1".to_string(),
        },
    )
    .unwrap();
    assert!(integrity::check(&conn).unwrap().is_empty());
    assert!(integrity::ensure_integrity(true).is_ok());

    conn.execute(
        "UPDATE cards SET balance_cents = balance_cents + 1 WHERE customer_id = ?1",
        params![customer.customer.id],
    )
    .unwrap();
    let mismatches = integrity::check(&conn).unwrap();
    assert_eq!(mismatches.len(), 1);
    assert_eq!(mismatches[0].customer_id, customer.customer.id);
    assert_eq!(mismatches[0].balance_cents, 10001);
    assert_eq!(mismatches[0].ledger_balance_cents, 10000);
    assert_eq!(mismatches[0].card_no, customer.card.card_no);

    let guard = integrity::ensure_integrity(false).unwrap_err();
    assert_eq!(guard.code(), "DATA_INTEGRITY");

    // 安全模式不允许在应用内调账修复；直接改库模拟“恢复备份/维护人员处理”后的外部修复。
    // check_integrity 只负责重新校验，不能作为修复手段。
    conn.execute(
        "UPDATE cards SET balance_cents = ?1 WHERE customer_id = ?2",
        params![mismatches[0].ledger_balance_cents, customer.customer.id],
    )
    .unwrap();
    assert!(integrity::check(&conn).unwrap().is_empty());
}
