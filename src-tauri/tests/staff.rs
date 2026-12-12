mod common;

use common::{create_admin, operator, setup_db};
use salon_manager_lib::models::enums::{StaffRole, StaffStatus};
use salon_manager_lib::models::staff::{CreateStaffInput, UpdateStaffInput};
use salon_manager_lib::services::staff;

fn create_clerk(
    conn: &mut rusqlite::Connection,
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
fn admin_can_create_list_and_update_staff_without_exposing_hashes() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_operator = operator(&conn, admin.id);
    let clerk = create_clerk(&mut conn, admin.id);

    let listed = staff::list(&conn, &admin_operator).unwrap();
    assert_eq!(listed.len(), 2);
    let serialized = serde_json::to_value(&clerk).unwrap();
    assert!(serialized.get("passwordHash").is_none());
    assert!(serialized.get("password_hash").is_none());

    let updated = staff::update(
        &mut conn,
        &admin_operator,
        clerk.id,
        UpdateStaffInput {
            name: "李四".to_string(),
            phone: Some("13900139000".to_string()),
            role: StaffRole::Staff,
        },
    )
    .unwrap();
    assert_eq!(updated.name, "李四");
    assert_eq!(updated.phone.as_deref(), Some("13900139000"));

    let duplicate = staff::create(
        &mut conn,
        &admin_operator,
        CreateStaffInput {
            name: "重复".to_string(),
            phone: None,
            username: "clerk".to_string(),
            password: "clerk123".to_string(),
            role: StaffRole::Staff,
        },
    )
    .unwrap_err();
    assert_eq!(duplicate.code(), "CONFLICT");
}

#[test]
fn staff_cannot_manage_staff() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let clerk = create_clerk(&mut conn, admin.id);
    let clerk_operator = operator(&conn, clerk.id);

    let create_error = staff::create(
        &mut conn,
        &clerk_operator,
        CreateStaffInput {
            name: "另一个".to_string(),
            phone: None,
            username: "other".to_string(),
            password: "other123".to_string(),
            role: StaffRole::Staff,
        },
    )
    .unwrap_err();
    assert_eq!(create_error.code(), "FORBIDDEN");

    let list_error = staff::list(&conn, &clerk_operator).unwrap_err();
    assert_eq!(list_error.code(), "FORBIDDEN");

    let update_error = staff::update(
        &mut conn,
        &clerk_operator,
        admin.id,
        UpdateStaffInput {
            name: "改管理员".to_string(),
            phone: None,
            role: StaffRole::Staff,
        },
    )
    .unwrap_err();
    assert_eq!(update_error.code(), "FORBIDDEN");

    let status_error =
        staff::set_status(&mut conn, &clerk_operator, admin.id, StaffStatus::Disabled).unwrap_err();
    assert_eq!(status_error.code(), "FORBIDDEN");
}

#[test]
fn last_admin_cannot_be_disabled_or_demoted() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_operator = operator(&conn, admin.id);

    let demote = staff::update(
        &mut conn,
        &admin_operator,
        admin.id,
        UpdateStaffInput {
            name: admin.name.clone(),
            phone: None,
            role: StaffRole::Staff,
        },
    )
    .unwrap_err();
    assert_eq!(demote.code(), "CONFLICT");

    let disable =
        staff::set_status(&mut conn, &admin_operator, admin.id, StaffStatus::Disabled).unwrap_err();
    assert_eq!(disable.code(), "VALIDATION");

    let second = staff::create(
        &mut conn,
        &admin_operator,
        CreateStaffInput {
            name: "第二管理员".to_string(),
            phone: None,
            username: "admin2".to_string(),
            password: "admin2123".to_string(),
            role: StaffRole::Admin,
        },
    )
    .unwrap();
    let second_operator = operator(&conn, second.id);

    let demoted = staff::update(
        &mut conn,
        &second_operator,
        admin.id,
        UpdateStaffInput {
            name: admin.name.clone(),
            phone: None,
            role: StaffRole::Staff,
        },
    )
    .unwrap();
    assert_eq!(demoted.role, StaffRole::Staff);

    let last_demote = staff::update(
        &mut conn,
        &second_operator,
        second.id,
        UpdateStaffInput {
            name: second.name.clone(),
            phone: None,
            role: StaffRole::Staff,
        },
    )
    .unwrap_err();
    assert_eq!(last_demote.code(), "CONFLICT");

    let last_disable = staff::set_status(
        &mut conn,
        &second_operator,
        second.id,
        StaffStatus::Disabled,
    )
    .unwrap_err();
    assert_eq!(last_disable.code(), "VALIDATION");
}

#[test]
fn staff_status_can_be_disabled_and_reenabled() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_operator = operator(&conn, admin.id);
    let clerk = create_clerk(&mut conn, admin.id);

    let disabled =
        staff::set_status(&mut conn, &admin_operator, clerk.id, StaffStatus::Disabled).unwrap();
    assert_eq!(disabled.status, StaffStatus::Disabled);
    assert!(salon_manager_lib::services::auth::login(&mut conn, "clerk", "clerk123").is_err());

    let enabled =
        staff::set_status(&mut conn, &admin_operator, clerk.id, StaffStatus::Active).unwrap();
    assert_eq!(enabled.status, StaffStatus::Active);
    assert!(salon_manager_lib::services::auth::login(&mut conn, "clerk", "clerk123").is_ok());
}
