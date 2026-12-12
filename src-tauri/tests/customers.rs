mod common;

use common::{create_admin, operator, setup_db};
use rusqlite::{Connection, params};
use salon_manager_lib::models::customer::{
    CreateCustomerInput, CustomerSummary, UpdateCustomerInput,
};
use salon_manager_lib::models::enums::{CardStatus, CustomerStatus, StaffRole};
use salon_manager_lib::models::staff::CreateStaffInput;
use salon_manager_lib::services::{customer, staff};

fn audit_count(conn: &Connection, action: &str) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM audit_logs WHERE action = ?1 AND result = 'success'",
        [action],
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

fn create_clerk(
    conn: &mut Connection,
    admin_id: i64,
) -> salon_manager_lib::models::staff::StaffPublic {
    let admin = operator(conn, admin_id);
    staff::create(
        conn,
        &admin,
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

#[test]
fn create_customer_opens_one_card_and_audits() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let summary = create_customer(&mut conn, admin.id, "张三", "13800138000");

    assert_eq!(summary.customer.name, "张三");
    assert_eq!(summary.customer.status, CustomerStatus::Active);
    assert_eq!(summary.card.card_no, "C000001");
    assert_eq!(summary.card.balance_cents, 0);
    assert_eq!(summary.card.total_recharge_cents, 0);
    assert_eq!(summary.card.total_consume_cents, 0);
    assert_eq!(summary.card.status, CardStatus::Active);

    let cards: i64 = conn
        .query_row("SELECT COUNT(*) FROM cards", [], |row| row.get(0))
        .unwrap();
    assert_eq!(cards, 1);
    assert_eq!(audit_count(&conn, "customer_create"), 1);
    assert_eq!(audit_count(&conn, "card_open"), 1);
}

#[test]
fn duplicate_phone_reports_existing_customer_name() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    create_customer(&mut conn, admin.id, "张三", "13800138000");

    let op = operator(&conn, admin.id);
    let error = customer::create(
        &mut conn,
        &op,
        CreateCustomerInput {
            name: "李四".to_string(),
            phone: "13800138000".to_string(),
            gender: None,
            note: None,
        },
    )
    .unwrap_err();
    assert_eq!(error.code(), "DUPLICATE_PHONE");
    assert!(error.user_message().contains("张三"));
    let customers: i64 = conn
        .query_row("SELECT COUNT(*) FROM customers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(customers, 1);
}

#[test]
fn invalid_customer_input_is_rejected() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let op = operator(&conn, admin.id);

    let bad_phone = customer::create(
        &mut conn,
        &op,
        CreateCustomerInput {
            name: "张三".to_string(),
            phone: "123".to_string(),
            gender: None,
            note: None,
        },
    )
    .unwrap_err();
    assert_eq!(bad_phone.code(), "VALIDATION");

    let blank_name = customer::create(
        &mut conn,
        &op,
        CreateCustomerInput {
            name: "  ".to_string(),
            phone: "13800138000".to_string(),
            gender: None,
            note: None,
        },
    )
    .unwrap_err();
    assert_eq!(blank_name.code(), "VALIDATION");
}

#[test]
fn search_by_name_and_phone_suffix_orders_active_first() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let op = operator(&conn, admin.id);
    let first = create_customer(&mut conn, admin.id, "客户甲", "13800000001");
    let second = create_customer(&mut conn, admin.id, "客户乙", "13900000002");
    customer::set_status(&mut conn, &op, second.customer.id, CustomerStatus::Disabled).unwrap();

    let by_name = customer::search(&conn, &op, "客户", 10, 0).unwrap();
    assert_eq!(by_name.len(), 2);
    assert_eq!(by_name[0].customer.id, first.customer.id);

    let by_suffix = customer::search(&conn, &op, "0001", 10, 0).unwrap();
    assert_eq!(by_suffix.len(), 1);
    assert_eq!(by_suffix[0].customer.phone, "13800000001");

    let limited = customer::search(&conn, &op, "客户", 1, 0).unwrap();
    assert_eq!(limited.len(), 1);
    assert_eq!(limited[0].customer.id, first.customer.id);
}

#[test]
fn update_customer_checks_phone_uniqueness_excluding_self() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let op = operator(&conn, admin.id);
    let first = create_customer(&mut conn, admin.id, "张三", "13800138000");
    let second = create_customer(&mut conn, admin.id, "李四", "13900139000");

    let duplicate = customer::update(
        &mut conn,
        &op,
        second.customer.id,
        UpdateCustomerInput {
            name: second.customer.name.clone(),
            phone: first.customer.phone.clone(),
            gender: None,
            note: None,
        },
    )
    .unwrap_err();
    assert_eq!(duplicate.code(), "DUPLICATE_PHONE");
    assert!(duplicate.user_message().contains("张三"));

    let updated = customer::update(
        &mut conn,
        &op,
        second.customer.id,
        UpdateCustomerInput {
            name: "李四改".to_string(),
            phone: second.customer.phone.clone(),
            gender: None,
            note: Some("老客户".to_string()),
        },
    )
    .unwrap();
    assert_eq!(updated.customer.name, "李四改");
    assert_eq!(updated.customer.note.as_deref(), Some("老客户"));
    assert_eq!(audit_count(&conn, "customer_update"), 1);
}

#[test]
fn staff_can_manage_customers_but_not_disable() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let clerk = create_clerk(&mut conn, admin.id);
    let clerk_op = operator(&conn, clerk.id);

    let created = customer::create(
        &mut conn,
        &clerk_op,
        CreateCustomerInput {
            name: "店员开的客户".to_string(),
            phone: "13700137000".to_string(),
            gender: None,
            note: None,
        },
    )
    .unwrap();
    assert_eq!(created.customer.name, "店员开的客户");

    let updated = customer::update(
        &mut conn,
        &clerk_op,
        created.customer.id,
        UpdateCustomerInput {
            name: "店员改的客户".to_string(),
            phone: created.customer.phone.clone(),
            gender: None,
            note: None,
        },
    )
    .unwrap();
    assert_eq!(updated.customer.name, "店员改的客户");

    let forbidden = customer::set_status(
        &mut conn,
        &clerk_op,
        created.customer.id,
        CustomerStatus::Disabled,
    )
    .unwrap_err();
    assert_eq!(forbidden.code(), "FORBIDDEN");
}

#[test]
fn admin_can_disable_and_reenable_customer_with_balance() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let op = operator(&conn, admin.id);
    let summary = create_customer(&mut conn, admin.id, "有余额客户", "13600136000");
    conn.execute(
        "UPDATE cards SET balance_cents = 1000 WHERE id = ?1",
        params![summary.card.id],
    )
    .unwrap();

    let disabled = customer::set_status(
        &mut conn,
        &op,
        summary.customer.id,
        CustomerStatus::Disabled,
    )
    .unwrap();
    assert_eq!(disabled.customer.status, CustomerStatus::Disabled);
    assert_eq!(disabled.card.balance_cents, 1000);

    let still_searchable = customer::search(&conn, &op, "有余额", 10, 0).unwrap();
    assert_eq!(still_searchable.len(), 1);
    assert_eq!(
        still_searchable[0].customer.status,
        CustomerStatus::Disabled
    );

    let enabled =
        customer::set_status(&mut conn, &op, summary.customer.id, CustomerStatus::Active).unwrap();
    assert_eq!(enabled.customer.status, CustomerStatus::Active);
    assert_eq!(audit_count(&conn, "customer_status"), 2);
}
