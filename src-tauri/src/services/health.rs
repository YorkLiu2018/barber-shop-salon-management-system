use std::path::Path;

use rusqlite::Connection;

use crate::errors::AppError;
use crate::models::health::HealthInfo;

pub fn collect_health(
    conn: &Connection,
    db_path: &Path,
    app_version: &str,
) -> Result<HealthInfo, AppError> {
    let schema_version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    let journal_mode: String = conn.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
    let foreign_keys: i64 = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
    let wal_ok = journal_mode.eq_ignore_ascii_case("wal");

    Ok(HealthInfo {
        ok: foreign_keys == 1 && wal_ok && schema_version > 0,
        app_version: app_version.to_string(),
        db_path: db_path.to_string_lossy().to_string(),
        schema_version,
        journal_mode,
        foreign_keys: foreign_keys == 1,
    })
}
