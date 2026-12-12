mod common;

use common::{create_admin, operator, setup_db};
use rusqlite::Connection;
use salon_manager_lib::models::enums::{ServiceItemStatus, StaffRole};
use salon_manager_lib::models::service_item::ServiceItemInput;
use salon_manager_lib::models::staff::CreateStaffInput;
use salon_manager_lib::services::{service_item, staff};

fn audit_count(conn: &Connection, action: &str) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM audit_logs WHERE action = ?1 AND result = 'success'",
        [action],
        |row| row.get(0),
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
fn admin_manages_service_items_and_staff_only_sees_active() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);
    let clerk = create_clerk(&mut conn, admin.id);
    let clerk_op = operator(&conn, clerk.id);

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
    assert_eq!(haircut.name, "剪发");
    assert_eq!(haircut.price_cents, 3000);

    let wash = service_item::create(
        &mut conn,
        &admin_op,
        ServiceItemInput {
            name: "洗剪吹".to_string(),
            price_cents: 4000,
            sort_order: 2,
        },
    )
    .unwrap();

    let active = service_item::list(&conn, &clerk_op, false).unwrap();
    assert_eq!(active.len(), 2);
    let forbidden = service_item::list(&conn, &clerk_op, true).unwrap_err();
    assert_eq!(forbidden.code(), "FORBIDDEN");

    let updated = service_item::update(
        &mut conn,
        &admin_op,
        haircut.id,
        ServiceItemInput {
            name: "剪发".to_string(),
            price_cents: 3500,
            sort_order: 1,
        },
    )
    .unwrap();
    assert_eq!(updated.price_cents, 3500);

    let inactive =
        service_item::set_status(&mut conn, &admin_op, wash.id, ServiceItemStatus::Inactive)
            .unwrap();
    assert_eq!(inactive.status, ServiceItemStatus::Inactive);
    let active = service_item::list(&conn, &clerk_op, false).unwrap();
    assert_eq!(active.len(), 1);
    let all = service_item::list(&conn, &admin_op, true).unwrap();
    assert_eq!(all.len(), 2);

    assert_eq!(audit_count(&conn, "service_item_create"), 2);
    assert_eq!(audit_count(&conn, "service_item_update"), 1);
    assert_eq!(audit_count(&conn, "service_item_status"), 1);
}

#[test]
fn staff_cannot_write_service_items() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let clerk = create_clerk(&mut conn, admin.id);
    let clerk_op = operator(&conn, clerk.id);

    let create_error = service_item::create(
        &mut conn,
        &clerk_op,
        ServiceItemInput {
            name: "染发".to_string(),
            price_cents: 10000,
            sort_order: 3,
        },
    )
    .unwrap_err();
    assert_eq!(create_error.code(), "FORBIDDEN");

    let admin_op = operator(&conn, admin.id);
    let item = service_item::create(
        &mut conn,
        &admin_op,
        ServiceItemInput {
            name: "染发".to_string(),
            price_cents: 10000,
            sort_order: 3,
        },
    )
    .unwrap();

    let update_error = service_item::update(
        &mut conn,
        &clerk_op,
        item.id,
        ServiceItemInput {
            name: "染发".to_string(),
            price_cents: 9000,
            sort_order: 3,
        },
    )
    .unwrap_err();
    assert_eq!(update_error.code(), "FORBIDDEN");

    let status_error =
        service_item::set_status(&mut conn, &clerk_op, item.id, ServiceItemStatus::Inactive)
            .unwrap_err();
    assert_eq!(status_error.code(), "FORBIDDEN");
}

#[test]
fn service_item_validation_rejects_blank_name_and_negative_price() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_op = operator(&conn, admin.id);

    let blank = service_item::create(
        &mut conn,
        &admin_op,
        ServiceItemInput {
            name: "  ".to_string(),
            price_cents: 1000,
            sort_order: 0,
        },
    )
    .unwrap_err();
    assert_eq!(blank.code(), "VALIDATION");

    let negative = service_item::create(
        &mut conn,
        &admin_op,
        ServiceItemInput {
            name: "免费项目".to_string(),
            price_cents: -1,
            sort_order: 0,
        },
    )
    .unwrap_err();
    assert_eq!(negative.code(), "VALIDATION");

    let free = service_item::create(
        &mut conn,
        &admin_op,
        ServiceItemInput {
            name: "免费项目".to_string(),
            price_cents: 0,
            sort_order: 0,
        },
    )
    .unwrap();
    assert_eq!(free.price_cents, 0);
}
