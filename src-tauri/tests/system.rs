mod common;

use common::{create_admin, operator, setup_db};
use salon_manager_lib::models::audit::AuditFilter;
use salon_manager_lib::models::customer::CreateCustomerInput;
use salon_manager_lib::models::enums::{PayMethod, StaffRole};
use salon_manager_lib::models::staff::CreateStaffInput;
use salon_manager_lib::models::transaction::{
    AdjustInput, ConsumeInput, RechargeInput, RefundInput, TransactionFilter,
};
use salon_manager_lib::services::{
    audit_query, customer, export, reports, service_item, settings, staff, transaction,
};

#[test]
fn setup_status_reflects_initialization_and_backup_time() {
    let (_dir, mut conn) = setup_db();
    let before = settings::setup_status(&conn).unwrap();
    assert!(!before.initialized);
    assert!(before.backup_due);

    let admin = create_admin(&mut conn);
    let status = settings::setup_status(&conn).unwrap();
    assert!(status.initialized);
    assert_eq!(status.shop_name.as_deref(), Some("测试理发店"));
    assert!(status.last_backup_at.is_none());
    assert!(status.backup_due);

    let admin_op = operator(&conn, admin.id);
    assert_eq!(
        settings::update_shop_name(&mut conn, &admin_op, "新店名").unwrap(),
        "新店名"
    );
    settings::mark_backup_now(&conn).unwrap();
    let status = settings::setup_status(&conn).unwrap();
    assert_eq!(status.shop_name.as_deref(), Some("新店名"));
    assert!(status.last_backup_at.is_some());
    assert!(!status.backup_due);
}

#[test]
fn audit_query_filters_and_requires_admin() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let clerk = staff::create(
        &mut conn,
        &admin_op,
        CreateStaffInput {
            name: "店员".to_string(),
            phone: None,
            username: "clerk".to_string(),
            password: "clerk123".to_string(),
            role: StaffRole::Staff,
        },
    )
    .unwrap();
    let clerk_op = operator(&conn, clerk.id);
    customer::create(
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

    let page = audit_query::list(
        &conn,
        &admin_op,
        AuditFilter {
            action: Some("customer_create".to_string()),
            result: None,
            operator_id: None,
            from: None,
            to: None,
            limit: 20,
            offset: 0,
        },
    )
    .unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.items[0].action, "customer_create");
    assert_eq!(page.items[0].operator_name.as_deref(), Some("管理员"));

    let denied = audit_query::list(
        &conn,
        &clerk_op,
        AuditFilter {
            action: None,
            result: None,
            operator_id: None,
            from: None,
            to: None,
            limit: 20,
            offset: 0,
        },
    )
    .unwrap_err();
    assert_eq!(denied.code(), "FORBIDDEN");
}

#[test]
fn reports_aggregate_today_and_serve_admin_only() {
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
    let item = service_item::create(
        &mut conn,
        &admin_op,
        salon_manager_lib::models::service_item::ServiceItemInput {
            name: "剪发".to_string(),
            price_cents: 3000,
            sort_order: 1,
        },
    )
    .unwrap();
    transaction::recharge(
        &mut conn,
        &admin_op,
        RechargeInput {
            customer_id: customer.customer.id,
            amount_cents: 10000,
            gift_cents: 2000,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: "recharge-1".to_string(),
        },
    )
    .unwrap();
    let consumed = transaction::consume(
        &mut conn,
        &admin_op,
        ConsumeInput {
            customer_id: customer.customer.id,
            items: vec![salon_manager_lib::models::transaction::ConsumeItemInput {
                service_item_id: item.id,
                quantity: 2,
            }],
            manual_amount_cents: None,
            note: None,
            reason: None,
            overdraft: None,
            idempotency_key: "consume-1".to_string(),
        },
    )
    .unwrap();
    transaction::refund(
        &mut conn,
        &admin_op,
        RefundInput {
            transaction_id: consumed.id,
            amount_cents: 1000,
            reason: "部分退款".to_string(),
            idempotency_key: "refund-1".to_string(),
        },
    )
    .unwrap();
    transaction::adjust(
        &mut conn,
        &admin_op,
        AdjustInput {
            customer_id: customer.customer.id,
            delta_cents: 500,
            reason: "补录".to_string(),
            related_transaction_id: None,
            idempotency_key: "adjust-1".to_string(),
        },
    )
    .unwrap();

    let overview = reports::overview(&conn, &admin_op, 7).unwrap();
    assert_eq!(overview.days, 7);
    assert_eq!(overview.today.recharge_cents, 10000);
    assert_eq!(overview.today.gift_cents, 2000);
    assert_eq!(overview.today.consume_cents, 6000);
    assert_eq!(overview.today.refund_cents, 1000);
    assert_eq!(overview.today.adjust_positive_cents, 500);
    assert_eq!(overview.today.transaction_count, 4);
    assert_eq!(overview.today.new_customers, 1);
    assert_eq!(overview.trend.len(), 7);
    assert_eq!(
        overview.trend.last().unwrap().recharge_cents,
        overview.today.recharge_cents
    );
    assert_eq!(
        overview.trend.last().unwrap().consume_cents,
        overview.today.consume_cents
    );
    assert_eq!(overview.balance_ranking[0].name, "张三");
    assert_eq!(overview.staff_ops[0].recharge_count, 1);
    assert_eq!(overview.service_sales[0].item_name, "剪发");
    assert_eq!(overview.service_sales[0].quantity, 2);
    assert_eq!(overview.service_sales[0].amount_cents, 6000);

    let clerk = staff::create(
        &mut conn,
        &admin_op,
        CreateStaffInput {
            name: "店员".to_string(),
            phone: None,
            username: "clerk".to_string(),
            password: "clerk123".to_string(),
            role: StaffRole::Staff,
        },
    )
    .unwrap();
    let clerk_op = operator(&conn, clerk.id);
    let denied = reports::overview(&conn, &clerk_op, 7).unwrap_err();
    assert_eq!(denied.code(), "FORBIDDEN");
}

#[test]
fn csv_export_quotes_special_characters_and_honors_filters() {
    let (dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let first = customer::create(
        &mut conn,
        &admin_op,
        CreateCustomerInput {
            name: "张三".to_string(),
            phone: "13800138000".to_string(),
            gender: None,
            note: Some("含逗号,引号\"和换行\n的备注".to_string()),
        },
    )
    .unwrap();
    let second = customer::create(
        &mut conn,
        &admin_op,
        CreateCustomerInput {
            name: "李四".to_string(),
            phone: "13900139000".to_string(),
            gender: None,
            note: None,
        },
    )
    .unwrap();
    transaction::recharge(
        &mut conn,
        &admin_op,
        RechargeInput {
            customer_id: first.customer.id,
            amount_cents: 10000,
            gift_cents: 0,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: "recharge-1".to_string(),
        },
    )
    .unwrap();
    transaction::recharge(
        &mut conn,
        &admin_op,
        RechargeInput {
            customer_id: second.customer.id,
            amount_cents: 5000,
            gift_cents: 0,
            pay_method: PayMethod::Cash,
            note: None,
            idempotency_key: "recharge-2".to_string(),
        },
    )
    .unwrap();

    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let customers = export::export_customers(&conn, &admin_op, &out).unwrap();
    assert_eq!(customers.rows, 2);
    let mut reader = csv::Reader::from_path(&customers.path).unwrap();
    let record = reader.records().next().unwrap().unwrap();
    assert_eq!(record.get(11), Some("含逗号,引号\"和换行\n的备注"));

    let filtered = export::export_transactions(
        &conn,
        &admin_op,
        &out,
        TransactionFilter {
            customer_id: Some(first.customer.id),
            transaction_type: None,
            operator_id: None,
            from: None,
            to: None,
            limit: 20,
            offset: 0,
        },
    )
    .unwrap();
    assert_eq!(filtered.rows, 1);
}

#[test]
fn backup_and_export_are_admin_only() {
    let (dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let clerk = staff::create(
        &mut conn,
        &admin_op,
        CreateStaffInput {
            name: "店员".to_string(),
            phone: None,
            username: "clerk".to_string(),
            password: "clerk123".to_string(),
            role: StaffRole::Staff,
        },
    )
    .unwrap();
    let clerk_op = operator(&conn, clerk.id);
    let backup_dir = dir.path().join("backups");
    std::fs::create_dir_all(&backup_dir).unwrap();

    let backup = salon_manager_lib::services::backup::create_backup(&conn, &clerk_op, &backup_dir)
        .unwrap_err();
    assert_eq!(backup.code(), "FORBIDDEN");
    let export = export::export_customers(&conn, &clerk_op, &backup_dir).unwrap_err();
    assert_eq!(export.code(), "FORBIDDEN");
}

#[test]
fn csv_export_writes_bom_and_rows_and_audits() {
    let (dir, mut conn) = setup_db();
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

    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let customers = export::export_customers(&conn, &admin_op, &out).unwrap();
    assert_eq!(customers.rows, 1);
    let bytes = std::fs::read(&customers.path).unwrap();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("姓名"));
    assert!(text.contains("张三"));
    assert!(text.contains("100.00"));

    let transactions = export::export_transactions(
        &conn,
        &admin_op,
        &out,
        TransactionFilter {
            customer_id: None,
            transaction_type: None,
            operator_id: None,
            from: None,
            to: None,
            limit: 20,
            offset: 0,
        },
    )
    .unwrap();
    assert_eq!(transactions.rows, 1);
    let text = std::fs::read_to_string(&transactions.path).unwrap();
    assert!(text.contains("流水号"));
    assert!(text.contains("充值"));

    let action_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM audit_logs WHERE action IN ('customers_export', 'transactions_export')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(action_count, 2);
}
