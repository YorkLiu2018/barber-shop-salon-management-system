use rusqlite::params;
use serde_json::Value;

use crate::errors::AppError;
use crate::models::audit::{AuditFilter, AuditLogPublic};
use crate::models::enums::StaffRole;
use crate::models::staff::Staff;
use crate::models::transaction::Page;
use crate::services::auth;

pub fn list(
    conn: &rusqlite::Connection,
    operator: &Staff,
    filter: AuditFilter,
) -> Result<Page<AuditLogPublic>, AppError> {
    auth::ensure_active(operator)?;
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden(
            "只有管理员可以查看审计日志。".to_string(),
        ));
    }
    let result = filter.result.as_deref();
    if let Some(value) = result
        && value != "success"
        && value != "failure"
    {
        return Err(AppError::Validation(
            "审计结果只能是 success 或 failure。".to_string(),
        ));
    }
    let action = filter
        .action
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let limit = filter.limit.clamp(1, 100);
    let offset = filter.offset.max(0);
    let from = filter.from.as_deref();
    let to = filter.to.as_deref();

    let where_clause = "
        WHERE (?1 IS NULL OR a.action = ?1)
          AND (?2 IS NULL OR a.result = ?2)
          AND (?3 IS NULL OR a.operator_id = ?3)
          AND (?4 IS NULL OR a.created_at >= ?4)
          AND (?5 IS NULL OR a.created_at <= ?5)";
    let total: i64 = conn.query_row(
        &format!("SELECT COUNT(*) FROM audit_logs a {where_clause}"),
        params![action, result, filter.operator_id, from, to],
        |row| row.get(0),
    )?;

    let sql = format!(
        "SELECT a.id, a.operator_id, s.name, a.action, a.target_type, a.target_id,
                a.detail_json, a.result, a.created_at
         FROM audit_logs a
         LEFT JOIN staff s ON s.id = a.operator_id
         {where_clause}
         ORDER BY a.created_at DESC, a.id DESC
         LIMIT ?6 OFFSET ?7"
    );
    let mut statement = conn.prepare(&sql)?;
    let rows = statement.query_map(
        params![action, result, filter.operator_id, from, to, limit, offset],
        |row| {
            let detail_json: Option<String> = row.get(6)?;
            Ok(AuditLogPublic {
                id: row.get(0)?,
                operator_id: row.get(1)?,
                operator_name: row.get(2)?,
                action: row.get(3)?,
                target_type: row.get(4)?,
                target_id: row.get(5)?,
                detail: detail_json
                    .as_deref()
                    .and_then(|value| serde_json::from_str::<Value>(value).ok()),
                result: row.get(7)?,
                created_at: row.get(8)?,
            })
        },
    )?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(Page {
        items,
        total,
        limit,
        offset,
    })
}
