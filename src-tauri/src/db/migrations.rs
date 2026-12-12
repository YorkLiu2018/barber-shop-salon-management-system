use std::collections::HashMap;

use rusqlite::{Connection, TransactionBehavior, params};
use sha2::{Digest, Sha256};

use crate::errors::AppError;

#[derive(Debug)]
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

#[derive(Debug)]
pub struct MigrationReport {
    pub applied_versions: Vec<i64>,
    pub current_version: i64,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "bootstrap",
        sql: include_str!("../migrations/0001_bootstrap.sql"),
    },
    Migration {
        version: 2,
        name: "core_schema",
        sql: include_str!("../migrations/0002_core_schema.sql"),
    },
    Migration {
        version: 3,
        name: "service_catalog",
        sql: include_str!("../migrations/0003_service_catalog.sql"),
    },
];

fn checksum(sql: &str) -> String {
    let normalized = sql.replace("\r\n", "\n").replace('\r', "\n");
    hex::encode(Sha256::digest(normalized.as_bytes()))
}

fn validate_migration_order(migrations: &[Migration]) -> Result<(), AppError> {
    for pair in migrations.windows(2) {
        if pair[0].version >= pair[1].version {
            return Err(AppError::Migration(
                "迁移版本必须严格递增且唯一".to_string(),
            ));
        }
    }
    Ok(())
}

fn ensure_migrations_table(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            checksum TEXT NOT NULL,
            applied_at TEXT NOT NULL
        );",
    )?;
    Ok(())
}

pub fn run_migrations(conn: &mut Connection) -> Result<MigrationReport, AppError> {
    run_migrations_with(conn, MIGRATIONS)
}

pub fn run_migrations_with(
    conn: &mut Connection,
    migrations: &[Migration],
) -> Result<MigrationReport, AppError> {
    validate_migration_order(migrations)?;
    ensure_migrations_table(conn)?;

    let applied: HashMap<i64, (String, String)> = {
        let mut stmt = conn.prepare("SELECT version, name, checksum FROM schema_migrations")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                (row.get::<_, String>(1)?, row.get::<_, String>(2)?),
            ))
        })?;
        let mut map = HashMap::new();
        for row in rows {
            let (version, value) = row?;
            map.insert(version, value);
        }
        map
    };

    let available: std::collections::HashSet<i64> = migrations
        .iter()
        .map(|migration| migration.version)
        .collect();
    if let Some(future_version) = applied.keys().find(|version| !available.contains(version)) {
        return Err(AppError::Migration(format!(
            "数据库版本 {future_version} 高于当前应用支持的版本，请先升级应用"
        )));
    }

    let mut last_version = 0;
    let mut applied_versions = Vec::new();
    for migration in migrations {
        if migration.version <= last_version {
            return Err(AppError::Migration("迁移版本必须严格递增".to_string()));
        }
        last_version = migration.version;

        let expected = checksum(migration.sql);
        if let Some((name, stored_checksum)) = applied.get(&migration.version) {
            if name != migration.name || stored_checksum != &expected {
                return Err(AppError::Migration(format!(
                    "迁移 {}（{}）的校验和与数据库记录不一致，已停止启动",
                    migration.version, migration.name
                )));
            }
            continue;
        }

        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(migration.sql).map_err(|error| {
            AppError::Migration(format!(
                "迁移 {}（{}）执行失败：{error}",
                migration.version, migration.name
            ))
        })?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, checksum, applied_at)
             VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![migration.version, migration.name, expected],
        )?;
        tx.commit()?;
        applied_versions.push(migration.version);
    }

    Ok(MigrationReport {
        applied_versions,
        current_version: last_version,
    })
}

#[cfg(test)]
mod tests {
    use super::checksum;

    #[test]
    fn checksum_is_line_ending_agnostic() {
        let lf = "CREATE TABLE t (id INTEGER);\n";
        let crlf = "CREATE TABLE t (id INTEGER);\r\n";
        assert_eq!(checksum(lf), checksum(crlf));
    }
}
