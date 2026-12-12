use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};
use serde_json::json;

use crate::errors::AppError;
use crate::models::backup::{BackupInfo, RestoreInput, RestoreResult};
use crate::models::enums::StaffRole;
use crate::models::staff::Staff;
use crate::services::audit::{self, AuditResult};
use crate::services::{auth, integrity, settings};
use crate::utils::password::verify_password;

const LATEST_SCHEMA_VERSION: i64 = 3;

fn timestamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn unique_path(dir: &Path, prefix: &str) -> PathBuf {
    let base = format!("{prefix}-{}.db", timestamp());
    let mut path = dir.join(base);
    let mut suffix = 1;
    while path.exists() {
        path = dir.join(format!("{prefix}-{}-{suffix}.db", timestamp()));
        suffix += 1;
    }
    path
}

fn ensure_dir(dir: &Path) -> Result<(), AppError> {
    if !dir.is_dir() {
        return Err(AppError::Validation("请选择一个有效的文件夹。".to_string()));
    }
    Ok(())
}

fn copy_database(source: &Connection, dest_path: &Path) -> Result<(), AppError> {
    if dest_path.exists() {
        return Err(AppError::Conflict("备份文件已存在，请重试。".to_string()));
    }
    let mut dest = Connection::open(dest_path)?;
    let backup = Backup::new(source, &mut dest)?;
    backup.run_to_completion(256, Duration::from_millis(5), None)?;
    drop(backup);
    dest.pragma_update(None, "journal_mode", "DELETE")?;
    Ok(())
}

fn record_failure(conn: &Connection, operator: &Staff, action: &str, error: &AppError) {
    if let Err(audit_error) = audit::record(
        conn,
        Some(operator.id),
        action,
        Some("backup"),
        None,
        &json!({
            "errorCode": error.code(),
            "errorMessage": error.user_message(),
        }),
        AuditResult::Failure,
    ) {
        log::error!("failed to record {action} failure audit: {audit_error:?}");
    }
}

pub fn create_backup(
    conn: &Connection,
    operator: &Staff,
    target_dir: &Path,
) -> Result<BackupInfo, AppError> {
    let result = create_backup_inner(conn, operator, target_dir);
    if let Err(error) = &result {
        record_failure(conn, operator, "backup_create", error);
    }
    result
}

fn create_backup_inner(
    conn: &Connection,
    operator: &Staff,
    target_dir: &Path,
) -> Result<BackupInfo, AppError> {
    auth::ensure_active(operator)?;
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden("只有管理员可以备份数据。".to_string()));
    }
    ensure_dir(target_dir)?;
    let path = unique_path(target_dir, "salon-backup");
    copy_database(conn, &path)?;
    if let Err(error) = validate_backup(&path) {
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    let created_at = settings::mark_backup_now(conn)?;
    audit::record(
        conn,
        Some(operator.id),
        "backup_create",
        Some("backup"),
        None,
        &json!({ "path": path.to_string_lossy(), "createdAt": created_at }),
        AuditResult::Success,
    )?;
    let size_bytes = fs::metadata(&path)?.len();
    Ok(BackupInfo {
        path: path.to_string_lossy().to_string(),
        created_at,
        size_bytes,
    })
}

fn validate_backup(path: &Path) -> Result<(), AppError> {
    if !path.is_file() {
        return Err(AppError::Validation("备份文件不存在。".to_string()));
    }
    let source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| AppError::Validation("所选文件不是本系统的数据库备份。".to_string()))?;
    let integrity_check: String = source
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|_| AppError::Validation("所选文件不是本系统的数据库备份。".to_string()))?;
    if !integrity_check.eq_ignore_ascii_case("ok") {
        return Err(AppError::Validation(
            "备份文件未通过完整性检查，无法恢复。".to_string(),
        ));
    }
    let version: i64 = source
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|_| AppError::Validation("所选文件不是本系统的数据库备份。".to_string()))?;
    if version != LATEST_SCHEMA_VERSION {
        return Err(AppError::Validation(format!(
            "备份的数据库版本为 {version}，当前应用需要版本 {LATEST_SCHEMA_VERSION}。请使用同版本应用恢复。"
        )));
    }
    if !integrity::check(&source)?.is_empty() {
        return Err(AppError::Validation(
            "备份内会员卡余额与流水不一致，无法恢复。".to_string(),
        ));
    }
    let active_admins: i64 = source
        .query_row(
            "SELECT COUNT(*) FROM staff WHERE role = 'admin' AND status = 'active'",
            [],
            |row| row.get(0),
        )
        .map_err(|_| AppError::Validation("所选文件不是本系统的数据库备份。".to_string()))?;
    if active_admins == 0 {
        return Err(AppError::Validation(
            "备份中没有启用状态的管理员，恢复后将无法登录，已拒绝。".to_string(),
        ));
    }
    Ok(())
}

pub fn restore_backup(
    conn: &mut Connection,
    operator: &Staff,
    safety_dir: &Path,
    input: RestoreInput,
) -> Result<RestoreResult, AppError> {
    let result = restore_backup_inner(conn, operator, safety_dir, input);
    if let Err(error) = &result {
        record_failure(conn, operator, "backup_restore", error);
    }
    result
}

fn restore_backup_inner(
    conn: &mut Connection,
    operator: &Staff,
    safety_dir: &Path,
    input: RestoreInput,
) -> Result<RestoreResult, AppError> {
    auth::ensure_active(operator)?;
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden("只有管理员可以恢复备份。".to_string()));
    }
    let staff = auth::load_staff(conn, operator.id)?;
    if !verify_password(&staff.password_hash, &input.admin_password).unwrap_or(false) {
        return Err(AppError::Unauthorized(
            "管理员密码不正确，未执行恢复。".to_string(),
        ));
    }
    let backup_path = PathBuf::from(&input.backup_path);
    validate_backup(&backup_path)?;

    fs::create_dir_all(safety_dir)?;
    let safety_path = unique_path(safety_dir, "pre-restore");
    copy_database(conn, &safety_path)?;

    let source = Connection::open_with_flags(&backup_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    match Backup::new(&source, conn) {
        Ok(backup) => {
            if let Err(error) = backup.run_to_completion(256, Duration::from_millis(5), None) {
                return Err(AppError::RestoreFailed(format!(
                    "SQLite 已回滚本次写入。恢复前备份位于：{}。错误：{error}",
                    safety_path.display()
                )));
            }
        }
        Err(error) => {
            return Err(AppError::RestoreFailed(format!(
                "无法开始恢复，原数据库应未改变。恢复前备份位于：{}。错误：{error}",
                safety_path.display()
            )));
        }
    }

    // 备份复制已经完成，后续状态维护失败不能把成功恢复报告为失败。
    if let Err(error) = settings::mark_backup_now(conn) {
        log::error!("restore succeeded but last_backup_at update failed: {error:?}");
    }
    let integrity_ok = integrity::check(conn)
        .map(|items| items.is_empty())
        .unwrap_or(false);
    let audit_result = if integrity_ok {
        AuditResult::Success
    } else {
        AuditResult::Failure
    };
    if let Err(error) = audit::record(
        conn,
        None,
        "backup_restore",
        Some("backup"),
        None,
        &json!({
            "operatorId": operator.id,
            "operatorName": operator.name,
            "from": backup_path.to_string_lossy(),
            "safetyBackup": safety_path.to_string_lossy(),
            "integrityOk": integrity_ok,
        }),
        audit_result,
    ) {
        log::error!("restore succeeded but audit failed: {error:?}");
    }
    Ok(RestoreResult {
        restored_from: backup_path.to_string_lossy().to_string(),
        safety_backup_path: safety_path.to_string_lossy().to_string(),
        integrity_ok,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations::run_migrations;
    use crate::db::open_database;
    use crate::models::staff::{SetupAdminInput, Staff};
    use crate::services::auth;
    use tempfile::TempDir;

    fn setup() -> (TempDir, Connection, Staff) {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open_database(&dir.path().join("salon.db")).unwrap();
        run_migrations(&mut conn).unwrap();
        let admin = auth::setup_admin(
            &mut conn,
            SetupAdminInput {
                name: "管理员".to_string(),
                username: "admin".to_string(),
                password: "admin123".to_string(),
                shop_name: "测试店".to_string(),
            },
        )
        .unwrap();
        let staff = auth::load_staff(&conn, admin.id).unwrap();
        (dir, conn, staff)
    }

    #[test]
    fn backup_creates_a_readable_copy_and_marks_time() {
        let (dir, conn, admin) = setup();
        let backup_dir = dir.path().join("backups");
        fs::create_dir_all(&backup_dir).unwrap();
        let info = create_backup(&conn, &admin, &backup_dir).unwrap();
        assert!(Path::new(&info.path).is_file());
        assert!(info.size_bytes > 0);
        let copy = Connection::open(&info.path).unwrap();
        let version: i64 = copy
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(version, LATEST_SCHEMA_VERSION);
        assert!(settings::last_backup_at(&conn).unwrap().is_some());
    }

    #[test]
    fn restore_replaces_data_and_keeps_a_safety_copy() {
        use crate::models::customer::CreateCustomerInput;
        use crate::models::enums::PayMethod;
        use crate::models::transaction::RechargeInput;
        use crate::services::{customer, transaction};

        let (dir, mut conn, admin) = setup();
        let first = customer::create(
            &mut conn,
            &admin,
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
            &admin,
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
        let backup_dir = dir.path().join("backups");
        fs::create_dir_all(&backup_dir).unwrap();
        let info = create_backup(&conn, &admin, &backup_dir).unwrap();

        customer::create(
            &mut conn,
            &admin,
            CreateCustomerInput {
                name: "李四".to_string(),
                phone: "13900139000".to_string(),
                gender: None,
                note: None,
            },
        )
        .unwrap();
        let count_before: i64 = conn
            .query_row("SELECT COUNT(*) FROM customers", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count_before, 2);

        let result = restore_backup(
            &mut conn,
            &admin,
            &dir.path().join("safety"),
            RestoreInput {
                backup_path: info.path,
                admin_password: "admin123".to_string(),
            },
        )
        .unwrap();
        assert!(result.integrity_ok);
        assert!(Path::new(&result.safety_backup_path).is_file());
        let count_after: i64 = conn
            .query_row("SELECT COUNT(*) FROM customers", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count_after, 1);
        let name: String = conn
            .query_row("SELECT name FROM customers", [], |row| row.get(0))
            .unwrap();
        assert_eq!(name, "张三");
        let balance: i64 = conn
            .query_row("SELECT balance_cents FROM cards", [], |row| row.get(0))
            .unwrap();
        assert_eq!(balance, 10000);
        let restore_audits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM audit_logs WHERE action = 'backup_restore'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(restore_audits, 1);
    }

    #[test]
    fn restore_rejects_a_backup_without_an_active_admin() {
        let (dir, mut conn, admin) = setup();
        let backup_dir = dir.path().join("backups");
        fs::create_dir_all(&backup_dir).unwrap();
        let info = create_backup(&conn, &admin, &backup_dir).unwrap();
        let copy = Connection::open(&info.path).unwrap();
        copy.execute("UPDATE staff SET status = 'disabled'", [])
            .unwrap();
        drop(copy);

        let error = restore_backup(
            &mut conn,
            &admin,
            &dir.path().join("safety"),
            RestoreInput {
                backup_path: info.path,
                admin_password: "admin123".to_string(),
            },
        )
        .unwrap_err();
        assert_eq!(error.code(), "VALIDATION");
        let staff_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM staff WHERE status = 'active'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(staff_count, 1);
    }

    #[test]
    fn restore_rejects_a_non_backup_file_and_wrong_password() {
        let (dir, mut conn, admin) = setup();
        let bad = dir.path().join("bad.db");
        fs::write(&bad, b"not a database").unwrap();
        let error = restore_backup(
            &mut conn,
            &admin,
            &dir.path().join("safety"),
            RestoreInput {
                backup_path: bad.to_string_lossy().to_string(),
                admin_password: "admin123".to_string(),
            },
        )
        .unwrap_err();
        assert_eq!(error.code(), "VALIDATION");

        let backup_dir = dir.path().join("backups");
        fs::create_dir_all(&backup_dir).unwrap();
        let info = create_backup(&conn, &admin, &backup_dir).unwrap();
        let wrong = restore_backup(
            &mut conn,
            &admin,
            &dir.path().join("safety"),
            RestoreInput {
                backup_path: info.path,
                admin_password: "wrong".to_string(),
            },
        )
        .unwrap_err();
        assert_eq!(wrong.code(), "UNAUTHORIZED");
        let failed_audits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM audit_logs
                 WHERE action = 'backup_restore' AND result = 'failure'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(failed_audits, 2);
    }
}
