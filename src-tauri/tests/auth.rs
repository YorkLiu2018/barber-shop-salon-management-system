mod common;

use common::{create_admin, operator, setup_db};
use rusqlite::{Connection, params};
use salon_manager_lib::models::enums::{StaffRole, StaffStatus};
use salon_manager_lib::models::staff::{CreateStaffInput, Session, SetupAdminInput, StaffPublic};
use salon_manager_lib::services::{auth, staff};
use salon_manager_lib::utils::password::{hash_password, verify_password};

fn audit_count(conn: &Connection, action: &str, result: &str) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM audit_logs WHERE action = ?1 AND result = ?2",
        params![action, result],
        |row| row.get(0),
    )
    .unwrap()
}

fn create_clerk(conn: &mut Connection, admin_id: i64) -> StaffPublic {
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
fn setup_admin_creates_admin_and_shop_name() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);

    assert_eq!(admin.role, StaffRole::Admin);
    assert_eq!(admin.username, "admin");
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM staff", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1);
    let shop_name: String = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'shop_name'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(shop_name, "测试理发店");
    assert_eq!(audit_count(&conn, "setup", "success"), 1);
}

#[test]
fn setup_admin_twice_conflicts() {
    let (_dir, mut conn) = setup_db();
    create_admin(&mut conn);

    let error = auth::setup_admin(
        &mut conn,
        SetupAdminInput {
            name: "另一个管理员".to_string(),
            username: "another".to_string(),
            password: "another123".to_string(),
            shop_name: "另一家店".to_string(),
        },
    )
    .unwrap_err();
    assert_eq!(error.code(), "CONFLICT");
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM staff", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn login_success_and_failure_are_audited_without_passwords() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);

    let logged_in = auth::login(&mut conn, "admin", "admin123").unwrap();
    assert_eq!(logged_in.id, admin.id);

    let wrong = auth::login(&mut conn, "admin", "wrong-password").unwrap_err();
    assert_eq!(wrong.code(), "UNAUTHORIZED");
    assert!(wrong.user_message().contains("用户名或密码不正确"));

    let unknown = auth::login(&mut conn, "missing", "whatever").unwrap_err();
    assert_eq!(unknown.code(), "UNAUTHORIZED");

    assert_eq!(audit_count(&conn, "login", "success"), 1);
    assert_eq!(audit_count(&conn, "login", "failure"), 2);

    let details: Vec<String> = conn
        .prepare("SELECT detail_json FROM audit_logs WHERE action = 'login' AND result = 'failure'")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(details.iter().any(|detail| detail.contains("admin")));
    assert!(details.iter().all(|detail| !detail.contains("admin123")));
    assert!(
        details
            .iter()
            .all(|detail| !detail.contains("wrong-password"))
    );
    assert!(details.iter().all(|detail| !detail.contains("password")));
}

#[test]
fn disabled_staff_cannot_login() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let clerk = create_clerk(&mut conn, admin.id);
    let admin_operator = operator(&conn, admin.id);
    staff::set_status(&mut conn, &admin_operator, clerk.id, StaffStatus::Disabled).unwrap();

    let error = auth::login(&mut conn, "clerk", "clerk123").unwrap_err();
    assert_eq!(error.code(), "UNAUTHORIZED");
}

#[test]
fn password_hash_is_salted_and_verified() {
    let first = hash_password("secret123").unwrap();
    let second = hash_password("secret123").unwrap();

    assert!(first.starts_with("$argon2id$"));
    assert_ne!(first, second);
    assert!(verify_password(&first, "secret123").unwrap());
    assert!(!verify_password(&first, "wrong").unwrap());
}

#[test]
fn change_password_requires_old_password_and_updates_login() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let admin_operator = operator(&conn, admin.id);

    let wrong = auth::change_password(&mut conn, &admin_operator, "wrong", "newpass1").unwrap_err();
    assert_eq!(wrong.code(), "UNAUTHORIZED");
    assert!(auth::login(&mut conn, "admin", "admin123").is_ok());

    auth::change_password(&mut conn, &admin_operator, "admin123", "newpass1").unwrap();
    assert!(auth::login(&mut conn, "admin", "admin123").is_err());
    assert!(auth::login(&mut conn, "admin", "newpass1").is_ok());
    assert_eq!(audit_count(&conn, "change_password", "success"), 1);
}

#[test]
fn admin_resets_staff_password_but_staff_cannot_reset_others() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let clerk = create_clerk(&mut conn, admin.id);
    let admin_operator = operator(&conn, admin.id);

    auth::reset_staff_password(&mut conn, &admin_operator, clerk.id, "reset123").unwrap();
    assert!(auth::login(&mut conn, "clerk", "clerk123").is_err());
    assert!(auth::login(&mut conn, "clerk", "reset123").is_ok());

    let clerk_operator = operator(&conn, clerk.id);
    let error =
        auth::reset_staff_password(&mut conn, &clerk_operator, admin.id, "badpass1").unwrap_err();
    assert_eq!(error.code(), "FORBIDDEN");
}

#[test]
fn cli_reset_and_create_admin_if_none() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let clerk = create_clerk(&mut conn, admin.id);

    auth::reset_admin_password_cli(&mut conn, admin.id, "cli12345").unwrap();
    assert!(auth::login(&mut conn, "admin", "admin123").is_err());
    assert!(auth::login(&mut conn, "admin", "cli12345").is_ok());
    assert_eq!(audit_count(&conn, "admin_password_reset_cli", "success"), 1);

    let not_admin = auth::reset_admin_password_cli(&mut conn, clerk.id, "whatever1").unwrap_err();
    assert_eq!(not_admin.code(), "NOT_FOUND");

    let (_dir2, mut empty_conn) = setup_db();
    let created =
        auth::create_admin_if_none(&mut empty_conn, "恢复管理员", "recovery", "recovery123")
            .unwrap();
    assert_eq!(created.role, StaffRole::Admin);
    assert!(auth::login(&mut empty_conn, "recovery", "recovery123").is_ok());
    let conflict =
        auth::create_admin_if_none(&mut empty_conn, "再来一个", "recovery2", "recovery123")
            .unwrap_err();
    assert_eq!(conflict.code(), "CONFLICT");
}

#[test]
fn require_operator_enforces_login_status_and_role() {
    let (_dir, mut conn) = setup_db();
    let admin = create_admin(&mut conn);
    let clerk = create_clerk(&mut conn, admin.id);

    let missing = auth::require_operator(&conn, None, None).unwrap_err();
    assert_eq!(missing.code(), "UNAUTHORIZED");

    let admin_session = Session {
        staff_id: admin.id,
        name: admin.name.clone(),
        role: StaffRole::Admin,
    };
    assert!(auth::require_operator(&conn, Some(&admin_session), Some(StaffRole::Admin)).is_ok());

    let clerk_session = Session {
        staff_id: clerk.id,
        name: clerk.name.clone(),
        role: StaffRole::Staff,
    };
    let forbidden =
        auth::require_operator(&conn, Some(&clerk_session), Some(StaffRole::Admin)).unwrap_err();
    assert_eq!(forbidden.code(), "FORBIDDEN");

    let admin_operator = operator(&conn, admin.id);
    staff::set_status(&mut conn, &admin_operator, clerk.id, StaffStatus::Disabled).unwrap();
    let disabled = auth::require_operator(&conn, Some(&clerk_session), None).unwrap_err();
    assert_eq!(disabled.code(), "UNAUTHORIZED");
}
