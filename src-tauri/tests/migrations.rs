use salon_manager_lib::db::migrations::{Migration, run_migrations, run_migrations_with};
use salon_manager_lib::db::open_database;
use salon_manager_lib::errors::AppError;

fn temp_db_path(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("salon.db")
}

fn table_exists(conn: &rusqlite::Connection, name: &str) -> bool {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
            [name],
            |row| row.get(0),
        )
        .unwrap();
    count == 1
}

#[test]
fn applies_all_migrations_and_sets_pragmas() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();
    let report = run_migrations(&mut conn).unwrap();

    assert_eq!(report.current_version, 3);
    assert_eq!(report.applied_versions, vec![1, 2, 3]);

    for table in [
        "settings",
        "schema_migrations",
        "staff",
        "customers",
        "cards",
        "transactions",
        "audit_logs",
        "service_items",
        "transaction_items",
    ] {
        assert!(table_exists(&conn, table), "missing table {table}");
    }

    let journal: String = conn
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap();
    assert_eq!(journal.to_lowercase(), "wal");
    let foreign_keys: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .unwrap();
    assert_eq!(foreign_keys, 1);

    let checksum: String = conn
        .query_row(
            "SELECT checksum FROM schema_migrations WHERE version = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(checksum.len(), 64);
}

#[test]
fn migrations_are_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();
    run_migrations(&mut conn).unwrap();
    let second = run_migrations(&mut conn).unwrap();

    assert!(second.applied_versions.is_empty());
    assert_eq!(second.current_version, 3);
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(rows, 3);
}

#[test]
fn upgrades_phase1_database_to_latest() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();

    let bootstrap = Migration {
        version: 1,
        name: "bootstrap",
        sql: include_str!("../src/migrations/0001_bootstrap.sql"),
    };
    let first = run_migrations_with(&mut conn, &[bootstrap]).unwrap();
    assert_eq!(first.current_version, 1);
    assert_eq!(first.applied_versions, vec![1]);

    let report = run_migrations(&mut conn).unwrap();
    assert_eq!(report.applied_versions, vec![2, 3]);
    assert_eq!(report.current_version, 3);
    assert!(table_exists(&conn, "staff"));
    assert!(table_exists(&conn, "transaction_items"));
}

#[test]
fn second_connection_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    {
        let mut conn = open_database(&path).unwrap();
        run_migrations(&mut conn).unwrap();
    }

    let mut conn = open_database(&path).unwrap();
    let second = run_migrations(&mut conn).unwrap();
    assert!(second.applied_versions.is_empty());
    assert_eq!(second.current_version, 3);
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(rows, 3);
}

#[test]
fn failed_migration_rolls_back_schema_and_version_row() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();

    let bad = Migration {
        version: 1,
        name: "bad",
        sql: "CREATE TABLE should_rollback (id INTEGER); THIS IS NOT SQL;",
    };
    let error = run_migrations_with(&mut conn, &[bad]).unwrap_err();
    assert!(matches!(error, AppError::Migration(_)));

    assert!(!table_exists(&conn, "should_rollback"));
    let rows: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rows, 0);
}

#[test]
fn rejects_misordered_migration_list_before_writing() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();

    let version_two = Migration {
        version: 2,
        name: "two",
        sql: "CREATE TABLE two (id INTEGER);",
    };
    let version_one = Migration {
        version: 1,
        name: "one",
        sql: "CREATE TABLE one (id INTEGER);",
    };
    let error = run_migrations_with(&mut conn, &[version_two, version_one]).unwrap_err();
    assert!(matches!(error, AppError::Migration(_)));

    assert!(!table_exists(&conn, "schema_migrations"));
    assert!(!table_exists(&conn, "one"));
    assert!(!table_exists(&conn, "two"));
}

#[test]
fn transaction_check_constraints_reject_wrong_delta() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();
    run_migrations(&mut conn).unwrap();

    conn.execute(
        "INSERT INTO staff (name, phone, username, password_hash, role, status, created_at, updated_at)
         VALUES ('管理员', NULL, 'admin', 'hash', 'admin', 'active', '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO customers (name, phone, gender, note, status, created_at, updated_at)
         VALUES ('张三', '13800138000', NULL, NULL, 'active', '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO cards (customer_id, card_no, balance_cents, total_recharge_cents, total_consume_cents, last_consume_at, status, created_at, updated_at)
         VALUES (1, 'C000001', 0, 0, 0, NULL, 'active', '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z')",
        [],
    )
    .unwrap();

    let result = conn.execute(
        "INSERT INTO transactions
         (card_id, customer_id, type, amount_cents, gift_cents, balance_delta_cents, balance_after_cents, pay_method, operator_id, status, created_at)
         VALUES (1, 1, 'recharge', 1000, 0, 1001, 1001, 'cash', 1, 'completed', '2026-01-01T00:00:00.000Z')",
        [],
    );
    assert!(result.is_err());
}

#[test]
fn rejects_checksum_mismatch_without_applying_new_sql() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();

    let original = Migration {
        version: 1,
        name: "test_one",
        sql: "CREATE TABLE test_one (id INTEGER PRIMARY KEY);",
    };
    run_migrations_with(&mut conn, &[original]).unwrap();

    let changed = Migration {
        version: 1,
        name: "test_one",
        sql: "CREATE TABLE test_one (id INTEGER PRIMARY KEY, extra TEXT); CREATE TABLE should_not_exist (id INTEGER);",
    };
    let error = run_migrations_with(&mut conn, &[changed]).unwrap_err();
    assert!(matches!(error, AppError::Migration(_)));

    assert!(!table_exists(&conn, "should_not_exist"));
}

#[test]
fn rejects_database_newer_than_app() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();
    run_migrations(&mut conn).unwrap();
    conn.execute(
        "INSERT INTO schema_migrations (version, name, checksum, applied_at) VALUES (99, 'future', 'deadbeef', '2026-01-01T00:00:00.000Z')",
        [],
    )
    .unwrap();

    let error = run_migrations(&mut conn).unwrap_err();
    assert!(matches!(error, AppError::Migration(_)));
}

#[test]
fn works_when_db_path_contains_chinese_and_spaces() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("理发店 测试");
    std::fs::create_dir_all(&nested).unwrap();
    let path = nested.join("会员 数据库.db");
    let mut conn = open_database(&path).unwrap();
    run_migrations(&mut conn).unwrap();

    assert!(table_exists(&conn, "settings"));
    assert!(table_exists(&conn, "staff"));
}
