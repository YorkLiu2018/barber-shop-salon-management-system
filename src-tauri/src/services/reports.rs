use chrono::{DateTime, Datelike, Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use rusqlite::{Connection, params};

use crate::errors::AppError;
use crate::models::enums::StaffRole;
use crate::models::reports::{
    BalanceRankingItem, ReportOverview, ReportSummary, ServiceSalesItem, StaffOpsItem, TrendPoint,
};
use crate::models::staff::Staff;
use crate::services::auth;

struct Period {
    from: DateTime<Utc>,
    to: DateTime<Utc>,
}

fn iso(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn local_midnight_utc(date: NaiveDate) -> Result<DateTime<Utc>, AppError> {
    let naive = date
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| AppError::Internal("无法计算本地日界。".to_string()))?;
    let local = Local
        .from_local_datetime(&naive)
        .single()
        .ok_or_else(|| AppError::Internal("本地时区日界不明确。".to_string()))?;
    Ok(local.with_timezone(&Utc))
}

fn summary(conn: &Connection, period: &Period) -> Result<ReportSummary, AppError> {
    let (
        recharge_cents,
        gift_cents,
        consume_cents,
        refund_cents,
        adjust_positive_cents,
        adjust_negative_cents,
        transaction_count,
    ): (i64, i64, i64, i64, i64, i64, i64) = conn.query_row(
        "SELECT
               COALESCE(SUM(CASE WHEN type = 'recharge' THEN amount_cents ELSE 0 END), 0),
               COALESCE(SUM(CASE WHEN type = 'recharge' THEN gift_cents ELSE 0 END), 0),
               COALESCE(SUM(CASE WHEN type = 'consume' THEN amount_cents ELSE 0 END), 0),
               COALESCE(SUM(CASE WHEN type = 'refund' THEN amount_cents ELSE 0 END), 0),
               COALESCE(SUM(CASE WHEN type = 'adjust' AND balance_delta_cents > 0
                                 THEN balance_delta_cents ELSE 0 END), 0),
               COALESCE(SUM(CASE WHEN type = 'adjust' AND balance_delta_cents < 0
                                 THEN -balance_delta_cents ELSE 0 END), 0),
               COUNT(*)
             FROM transactions
             WHERE status = 'completed' AND created_at >= ?1 AND created_at < ?2",
        params![iso(period.from), iso(period.to)],
        |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        },
    )?;
    let new_customers: i64 = conn.query_row(
        "SELECT COUNT(*) FROM customers WHERE created_at >= ?1 AND created_at < ?2",
        params![iso(period.from), iso(period.to)],
        |row| row.get(0),
    )?;
    Ok(ReportSummary {
        from: iso(period.from),
        to: iso(period.to),
        recharge_cents,
        gift_cents,
        consume_cents,
        refund_cents,
        adjust_positive_cents,
        adjust_negative_cents,
        transaction_count,
        new_customers,
    })
}

fn trend(conn: &Connection, days: i64) -> Result<Vec<TrendPoint>, AppError> {
    let today = Local::now().date_naive();
    let mut points = Vec::with_capacity(days as usize);
    for offset in (0..days).rev() {
        let date = today - chrono::Duration::days(offset);
        let start = local_midnight_utc(date)?;
        let end = local_midnight_utc(date + chrono::Duration::days(1))?;
        let period = Period {
            from: start,
            to: end,
        };
        let value = summary(conn, &period)?;
        points.push(TrendPoint {
            date: date.format("%Y-%m-%d").to_string(),
            recharge_cents: value.recharge_cents,
            consume_cents: value.consume_cents,
            refund_cents: value.refund_cents,
        });
    }
    Ok(points)
}

fn balance_ranking(conn: &Connection) -> Result<Vec<BalanceRankingItem>, AppError> {
    let mut statement = conn.prepare(
        "SELECT c.id, c.name, c.phone, k.card_no, k.balance_cents
         FROM cards k JOIN customers c ON c.id = k.customer_id
         ORDER BY k.balance_cents DESC, c.id ASC
         LIMIT 20",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(BalanceRankingItem {
            customer_id: row.get(0)?,
            name: row.get(1)?,
            phone: row.get(2)?,
            card_no: row.get(3)?,
            balance_cents: row.get(4)?,
        })
    })?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

fn staff_ops(conn: &Connection, period: &Period) -> Result<Vec<StaffOpsItem>, AppError> {
    let mut statement = conn.prepare(
        "SELECT s.id, s.name,
                SUM(CASE WHEN t.type = 'recharge' THEN 1 ELSE 0 END),
                SUM(CASE WHEN t.type = 'consume' THEN 1 ELSE 0 END),
                SUM(CASE WHEN t.type = 'refund' THEN 1 ELSE 0 END),
                SUM(CASE WHEN t.type = 'adjust' THEN 1 ELSE 0 END),
                COALESCE(SUM(CASE WHEN t.type = 'recharge' THEN t.amount_cents ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN t.type = 'consume' THEN t.amount_cents ELSE 0 END), 0)
         FROM transactions t
         JOIN staff s ON s.id = t.operator_id
         WHERE t.status = 'completed' AND t.created_at >= ?1 AND t.created_at < ?2
         GROUP BY s.id, s.name
         ORDER BY s.id",
    )?;
    let rows = statement.query_map(params![iso(period.from), iso(period.to)], |row| {
        Ok(StaffOpsItem {
            operator_id: row.get(0)?,
            name: row.get(1)?,
            recharge_count: row.get(2)?,
            consume_count: row.get(3)?,
            refund_count: row.get(4)?,
            adjust_count: row.get(5)?,
            recharge_cents: row.get(6)?,
            consume_cents: row.get(7)?,
        })
    })?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

fn service_sales(conn: &Connection, period: &Period) -> Result<Vec<ServiceSalesItem>, AppError> {
    let mut statement = conn.prepare(
        "SELECT ti.item_name, SUM(ti.quantity), SUM(ti.amount_cents)
         FROM transaction_items ti
         JOIN transactions t ON t.id = ti.transaction_id
         WHERE t.type = 'consume' AND t.status = 'completed'
           AND t.created_at >= ?1 AND t.created_at < ?2
         GROUP BY ti.item_name
         ORDER BY SUM(ti.amount_cents) DESC, ti.item_name
         LIMIT 20",
    )?;
    let rows = statement.query_map(params![iso(period.from), iso(period.to)], |row| {
        Ok(ServiceSalesItem {
            item_name: row.get(0)?,
            quantity: row.get(1)?,
            amount_cents: row.get(2)?,
        })
    })?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

pub fn overview(
    conn: &Connection,
    operator: &Staff,
    days: i64,
) -> Result<ReportOverview, AppError> {
    auth::ensure_active(operator)?;
    if operator.role != StaffRole::Admin {
        return Err(AppError::Forbidden("只有管理员可以查看报表。".to_string()));
    }
    let days = if days == 30 { 30 } else { 7 };
    let now = Utc::now();
    let today = Local::now().date_naive();
    let today_start = local_midnight_utc(today)?;
    let month_start = local_midnight_utc(
        NaiveDate::from_ymd_opt(today.year(), today.month(), 1)
            .ok_or_else(|| AppError::Internal("无法计算本月起始日。".to_string()))?,
    )?;
    let today_period = Period {
        from: today_start,
        to: now,
    };
    let month_period = Period {
        from: month_start,
        to: now,
    };
    Ok(ReportOverview {
        days,
        today: summary(conn, &today_period)?,
        month: summary(conn, &month_period)?,
        trend: trend(conn, days)?,
        balance_ranking: balance_ranking(conn)?,
        staff_ops: staff_ops(conn, &month_period)?,
        service_sales: service_sales(conn, &month_period)?,
    })
}
