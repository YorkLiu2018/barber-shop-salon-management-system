use rusqlite::Connection;
use serde_json::Value;

use crate::errors::AppError;
use crate::utils::time::now_utc_iso;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditResult {
    Success,
    Failure,
}

impl AuditResult {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failure => "failure",
        }
    }
}

pub fn record(
    conn: &Connection,
    operator_id: Option<i64>,
    action: &str,
    target_type: Option<&str>,
    target_id: Option<i64>,
    detail: &Value,
    result: AuditResult,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO audit_logs
         (operator_id, action, target_type, target_id, detail_json, result, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            operator_id,
            action,
            target_type,
            target_id,
            detail.to_string(),
            result.as_str(),
            now_utc_iso()
        ],
    )?;
    Ok(())
}
