use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::json;

use crate::errors::AppError;
use crate::models::backup::ExportResult;
use crate::models::enums::StaffRole;
use crate::models::staff::Staff;
use crate::models::transaction::TransactionFilter;
use crate::services::audit::{self, AuditResult};
use crate::services::auth;

fn timestamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn unique_path(dir: &Path, prefix: &str) -> PathBuf {
    let base = format!("{prefix}-{}.csv", timestamp());
    let mut path = dir.join(base);
    let mut suffix = 1;
    while path.exists() {
        path = dir.join(format!("{prefix}-{}-{suffix}.csv", timestamp()));
        suffix += 1;
    }
    path
}

fn gender_label(value: &str) -> &str {
    match value {
        "male" => "男",
        "female" => "女",
        "other" => "其他",
        _ => "",
    }
}

fn status_label(value: &str) -> &str {
    match value {
        "active" => "正常",
        "disabled" => "停用",
        "frozen" => "冻结",
        "closed" => "已关闭",
        "completed" => "完成",
        "voided" => "已作废",
        _ => value,
    }
}

fn transaction_type_label(value: &str) -> &str {
    match value {
        "recharge" => "充值",
        "consume" => "消费",
        "refund" => "退款",
        "adjust" => "调账",
        _ => value,
    }
}

fn pay_method_label(value: &str) -> &str {
    match value {
        "cash" => "现金",
        "wechat" => "微信",
        "alipay" => "支付宝",
        "bank_card" => "银行卡",
        "other" => "其他",
        _ => "",
    }
}

fn ensure_admin(operator: &Staff) -> Result<(), AppError> {
    auth::ensure_active(operator)?;
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden("只有管理员可以导出数据。".to_string()));
    }
    Ok(())
}

fn open_writer(dir: &Path, prefix: &str) -> Result<(PathBuf, csv::Writer<File>), AppError> {
    if !dir.is_dir() {
        return Err(AppError::Validation("请选择一个有效的文件夹。".to_string()));
    }
    let path = unique_path(dir, prefix);
    let mut file = File::create(&path)?;
    file.write_all(&[0xEF, 0xBB, 0xBF])?;
    let writer = csv::Writer::from_writer(file);
    Ok((path, writer))
}

fn record_failure(conn: &Connection, operator: &Staff, action: &str, error: &AppError) {
    if let Err(audit_error) = audit::record(
        conn,
        Some(operator.id),
        action,
        Some("export"),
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

pub fn export_customers(
    conn: &Connection,
    operator: &Staff,
    target_dir: &Path,
) -> Result<ExportResult, AppError> {
    let result = export_customers_inner(conn, operator, target_dir);
    if let Err(error) = &result {
        record_failure(conn, operator, "customers_export", error);
    }
    result
}

fn export_customers_inner(
    conn: &Connection,
    operator: &Staff,
    target_dir: &Path,
) -> Result<ExportResult, AppError> {
    ensure_admin(operator)?;
    let (path, mut writer) = open_writer(target_dir, "customers")?;
    writer.write_record([
        "客户ID",
        "姓名",
        "手机号",
        "性别",
        "状态",
        "卡号",
        "余额(元)",
        "累计充值(元)",
        "累计消费(元)",
        "最后消费时间",
        "创建时间",
        "备注",
    ])?;
    let mut statement = conn.prepare(
        "SELECT c.id, c.name, c.phone, COALESCE(c.gender, ''), c.status,
                k.card_no, k.balance_cents, k.total_recharge_cents, k.total_consume_cents,
                COALESCE(k.last_consume_at, ''), c.created_at, COALESCE(c.note, '')
         FROM customers c
         JOIN cards k ON k.customer_id = c.id
         ORDER BY c.id",
    )?;
    let mut rows = statement.query([])?;
    let mut count = 0usize;
    while let Some(row) = rows.next()? {
        let balance: i64 = row.get(6)?;
        let recharge: i64 = row.get(7)?;
        let consume: i64 = row.get(8)?;
        let gender: String = row.get(3)?;
        let customer_status: String = row.get(4)?;
        writer.write_record([
            row.get::<_, i64>(0)?.to_string(),
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            gender_label(&gender).to_string(),
            status_label(&customer_status).to_string(),
            row.get::<_, String>(5)?,
            crate::utils::money::format_cents_plain(balance),
            crate::utils::money::format_cents_plain(recharge),
            crate::utils::money::format_cents_plain(consume),
            row.get::<_, String>(9)?,
            row.get::<_, String>(10)?,
            row.get::<_, String>(11)?,
        ])?;
        count += 1;
    }
    writer.flush()?;
    audit::record(
        conn,
        Some(operator.id),
        "customers_export",
        Some("export"),
        None,
        &json!({ "path": path.to_string_lossy(), "rows": count }),
        AuditResult::Success,
    )?;
    Ok(ExportResult {
        path: path.to_string_lossy().to_string(),
        rows: count,
    })
}

pub fn export_transactions(
    conn: &Connection,
    operator: &Staff,
    target_dir: &Path,
    filter: TransactionFilter,
) -> Result<ExportResult, AppError> {
    let result = export_transactions_inner(conn, operator, target_dir, filter);
    if let Err(error) = &result {
        record_failure(conn, operator, "transactions_export", error);
    }
    result
}

fn export_transactions_inner(
    conn: &Connection,
    operator: &Staff,
    target_dir: &Path,
    filter: TransactionFilter,
) -> Result<ExportResult, AppError> {
    ensure_admin(operator)?;
    let (path, mut writer) = open_writer(target_dir, "transactions")?;
    writer.write_record([
        "流水号",
        "客户ID",
        "姓名",
        "手机号",
        "类型",
        "金额(元)",
        "赠送(元)",
        "余额变动(元)",
        "操作后余额(元)",
        "支付方式",
        "操作员",
        "关联流水",
        "状态",
        "备注",
        "消费项目",
        "时间",
    ])?;
    let transaction_type = filter.transaction_type.map(|value| value.as_str());
    let from = filter.from.as_deref();
    let to = filter.to.as_deref();
    let mut statement = conn.prepare(
        "SELECT t.id, t.customer_id, c.name, c.phone, t.type, t.amount_cents,
                t.gift_cents, t.balance_delta_cents, t.balance_after_cents,
                COALESCE(t.pay_method, ''), s.name,
                COALESCE(CAST(t.related_transaction_id AS TEXT), ''),
                t.status, COALESCE(t.note, ''),
                COALESCE((SELECT GROUP_CONCAT(item_name || '×' || quantity, '；')
                          FROM transaction_items WHERE transaction_id = t.id), ''),
                t.created_at
         FROM transactions t
         JOIN customers c ON c.id = t.customer_id
         JOIN staff s ON s.id = t.operator_id
         WHERE (?1 IS NULL OR t.customer_id = ?1)
           AND (?2 IS NULL OR t.type = ?2)
           AND (?3 IS NULL OR t.operator_id = ?3)
           AND (?4 IS NULL OR t.created_at >= ?4)
           AND (?5 IS NULL OR t.created_at <= ?5)
         ORDER BY t.created_at, t.id",
    )?;
    let mut rows = statement.query(rusqlite::params![
        filter.customer_id,
        transaction_type,
        filter.operator_id,
        from,
        to
    ])?;
    let mut count = 0usize;
    while let Some(row) = rows.next()? {
        let transaction_type: String = row.get(4)?;
        let pay_method: String = row.get(9)?;
        let status: String = row.get(12)?;
        writer.write_record([
            row.get::<_, i64>(0)?.to_string(),
            row.get::<_, i64>(1)?.to_string(),
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            transaction_type_label(&transaction_type).to_string(),
            crate::utils::money::format_cents_plain(row.get(5)?),
            crate::utils::money::format_cents_plain(row.get(6)?),
            crate::utils::money::format_cents_plain(row.get(7)?),
            crate::utils::money::format_cents_plain(row.get(8)?),
            pay_method_label(&pay_method).to_string(),
            row.get::<_, String>(10)?,
            row.get::<_, String>(11)?,
            status_label(&status).to_string(),
            row.get::<_, String>(13)?,
            row.get::<_, String>(14)?,
            row.get::<_, String>(15)?,
        ])?;
        count += 1;
    }
    writer.flush()?;
    audit::record(
        conn,
        Some(operator.id),
        "transactions_export",
        Some("export"),
        None,
        &json!({ "path": path.to_string_lossy(), "rows": count }),
        AuditResult::Success,
    )?;
    Ok(ExportResult {
        path: path.to_string_lossy().to_string(),
        rows: count,
    })
}
