#![allow(dead_code)]

use rusqlite::Connection;
use salon_manager_lib::db::migrations::run_migrations;
use salon_manager_lib::db::open_database;
use salon_manager_lib::models::staff::{SetupAdminInput, Staff, StaffPublic};
use salon_manager_lib::services::auth;
use tempfile::TempDir;

pub fn setup_db() -> (TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("salon.db");
    let mut conn = open_database(&path).unwrap();
    run_migrations(&mut conn).unwrap();
    (dir, conn)
}

pub fn create_admin(conn: &mut Connection) -> StaffPublic {
    auth::setup_admin(
        conn,
        SetupAdminInput {
            name: "管理员".to_string(),
            username: "admin".to_string(),
            password: "admin123".to_string(),
            shop_name: "测试理发店".to_string(),
        },
    )
    .unwrap()
}

pub fn operator(conn: &Connection, id: i64) -> Staff {
    auth::load_staff(conn, id).unwrap()
}
