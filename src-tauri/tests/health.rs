use salon_manager_lib::db::migrations::run_migrations;
use salon_manager_lib::db::open_database;
use salon_manager_lib::services::health::collect_health;

#[test]
fn health_reports_schema_pragmas_and_camel_case_json() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("salon.db");
    let mut conn = open_database(&path).unwrap();
    run_migrations(&mut conn).unwrap();

    let info = collect_health(&conn, &path, "0.1.0").unwrap();
    assert!(info.ok);
    assert_eq!(info.schema_version, 3);
    assert_eq!(info.journal_mode.to_lowercase(), "wal");
    assert!(info.foreign_keys);
    assert_eq!(info.db_path, path.to_string_lossy().to_string());

    let expected_db_path = path.to_string_lossy().to_string();
    let json = serde_json::to_value(&info).unwrap();
    assert_eq!(json["appVersion"].as_str(), Some("0.1.0"));
    assert_eq!(json["schemaVersion"].as_i64(), Some(3));
    assert_eq!(json["journalMode"].as_str(), Some("wal"));
    assert_eq!(json["foreignKeys"].as_bool(), Some(true));
    assert_eq!(json["dbPath"].as_str(), Some(expected_db_path.as_str()));
}
