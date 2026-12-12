use rusqlite::Connection;
use serde::Serialize;

use crate::errors::AppError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceMismatch {
    pub card_id: i64,
    pub card_no: String,
    pub customer_id: i64,
    pub balance_cents: i64,
    pub ledger_balance_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityReport {
    pub ok: bool,
    pub mismatches: Vec<BalanceMismatch>,
}

pub fn check(conn: &Connection) -> Result<Vec<BalanceMismatch>, AppError> {
    let mut statement = conn.prepare(
        "SELECT c.id, c.card_no, c.customer_id, c.balance_cents,
                COALESCE(SUM(t.balance_delta_cents), 0) AS ledger_balance
         FROM cards c
         LEFT JOIN transactions t
           ON t.card_id = c.id AND t.status = 'completed'
         GROUP BY c.id, c.card_no, c.customer_id, c.balance_cents
         HAVING c.balance_cents <> COALESCE(SUM(t.balance_delta_cents), 0)
         ORDER BY c.id",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(BalanceMismatch {
            card_id: row.get(0)?,
            card_no: row.get(1)?,
            customer_id: row.get(2)?,
            balance_cents: row.get(3)?,
            ledger_balance_cents: row.get(4)?,
        })
    })?;
    let mut mismatches = Vec::new();
    for row in rows {
        mismatches.push(row?);
    }
    Ok(mismatches)
}

pub fn ensure_integrity(ok: bool) -> Result<(), AppError> {
    if ok {
        Ok(())
    } else {
        Err(AppError::DataIntegrity(
            "数据校验未通过，金额操作已暂停。请恢复通过校验的备份，或联系维护人员。".to_string(),
        ))
    }
}
