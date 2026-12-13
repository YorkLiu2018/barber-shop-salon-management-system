use chrono::{DateTime, Datelike, Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use rusqlite::{Connection, params};

use crate::errors::AppError;
use crate::models::customer_stats::{
    ConsumptionPoint, CustomerConsumptionStats, CustomerStatsQuery,
};
use crate::models::enums::ConsumptionGranularity;
use crate::models::staff::Staff;
use crate::services::{auth, customer};

fn iso(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn local_midnight_utc(date: NaiveDate) -> Result<DateTime<Utc>, AppError> {
    let naive = date
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| AppError::Internal("无法计算消费统计日界。".to_string()))?;
    Local
        .from_local_datetime(&naive)
        .single()
        .map(|value| value.with_timezone(&Utc))
        .ok_or_else(|| AppError::Internal("本地时区日界不明确。".to_string()))
}

fn date(year: i64, month: u32, day: u32) -> Result<NaiveDate, AppError> {
    NaiveDate::from_ymd_opt(year as i32, month, day)
        .ok_or_else(|| AppError::Validation("消费统计日期范围无效。".to_string()))
}

fn point_values(
    conn: &Connection,
    customer_id: i64,
    label: String,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<ConsumptionPoint, AppError> {
    let from = local_midnight_utc(start)?;
    let to = local_midnight_utc(end)?;
    let (consume_cents, refund_cents, transaction_count): (i64, i64, i64) = conn.query_row(
        "SELECT
           COALESCE(SUM(CASE WHEN type = 'consume' THEN amount_cents ELSE 0 END), 0),
           COALESCE(SUM(CASE WHEN type = 'refund' THEN amount_cents ELSE 0 END), 0),
           COALESCE(SUM(CASE WHEN type = 'consume' THEN 1 ELSE 0 END), 0)
         FROM transactions
         WHERE customer_id = ?1 AND status = 'completed'
           AND created_at >= ?2 AND created_at < ?3",
        params![customer_id, iso(from), iso(to)],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    Ok(ConsumptionPoint {
        label,
        from: iso(from),
        to: iso(to),
        consume_cents,
        refund_cents,
        transaction_count,
    })
}

fn next_month(year: i64, month: u32) -> (i64, u32) {
    if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

pub fn customer_consumption(
    conn: &Connection,
    operator: &Staff,
    query: CustomerStatsQuery,
) -> Result<CustomerConsumptionStats, AppError> {
    auth::ensure_active(operator)?;
    if !(2000..=2100).contains(&query.year) {
        return Err(AppError::Validation(
            "统计年份必须在 2000 至 2100 之间。".to_string(),
        ));
    }
    // 验证客户存在，避免对任意 ID 返回空统计。
    let _ = customer::load_customer(conn, query.customer_id)?;

    let mut points = Vec::new();
    match query.granularity {
        ConsumptionGranularity::Year => {
            for month in 1..=12u32 {
                let start = date(query.year, month, 1)?;
                let (next_year, next_month_value) = next_month(query.year, month);
                let end = date(next_year, next_month_value, 1)?;
                points.push(point_values(
                    conn,
                    query.customer_id,
                    format!("{month}月"),
                    start,
                    end,
                )?);
            }
        }
        ConsumptionGranularity::Month => {
            let month = query
                .month
                .ok_or_else(|| AppError::Validation("按月度统计时必须指定月份。".to_string()))?;
            if !(1..=12).contains(&month) {
                return Err(AppError::Validation(
                    "月份必须在 1 至 12 之间。".to_string(),
                ));
            }
            let start = date(query.year, month as u32, 1)?;
            let (next_year, next_month_value) = next_month(query.year, month as u32);
            let end = date(next_year, next_month_value, 1)?;
            let mut day = start;
            while day < end {
                let next_day = day + chrono::Duration::days(1);
                points.push(point_values(
                    conn,
                    query.customer_id,
                    format!("{}日", day.day()),
                    day,
                    next_day,
                )?);
                day = next_day;
            }
        }
        ConsumptionGranularity::Quarter => {
            let quarter = query
                .quarter
                .ok_or_else(|| AppError::Validation("按季度统计时必须指定季度。".to_string()))?;
            if !(1..=4).contains(&quarter) {
                return Err(AppError::Validation("季度必须在 1 至 4 之间。".to_string()));
            }
            let first_month = ((quarter - 1) * 3 + 1) as u32;
            for offset in 0..3u32 {
                let start = date(query.year, first_month + offset, 1)?;
                let (next_year, next_month_value) = next_month(query.year, first_month + offset);
                let end = date(next_year, next_month_value, 1)?;
                points.push(point_values(
                    conn,
                    query.customer_id,
                    format!("{}月", first_month + offset),
                    start,
                    end,
                )?);
            }
        }
    }

    let total_consume_cents = points.iter().map(|point| point.consume_cents).sum();
    let total_refund_cents = points.iter().map(|point| point.refund_cents).sum();
    let transaction_count = points.iter().map(|point| point.transaction_count).sum();
    let average_cents = if transaction_count > 0 {
        total_consume_cents / transaction_count
    } else {
        0
    };
    Ok(CustomerConsumptionStats {
        customer_id: query.customer_id,
        granularity: query.granularity,
        year: query.year,
        month: query.month,
        quarter: query.quarter,
        total_consume_cents,
        total_refund_cents,
        transaction_count,
        average_cents,
        points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations::run_migrations;
    use crate::db::open_database;
    use crate::models::customer::CreateCustomerInput;
    use crate::models::enums::{PayMethod, StaffRole};
    use crate::models::staff::{CreateStaffInput, SetupAdminInput};
    use crate::models::transaction::{ConsumeInput, RechargeInput};
    use crate::services::{customer, staff, transaction};
    use tempfile::TempDir;

    fn setup() -> (TempDir, Connection, Staff) {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open_database(&dir.path().join("salon.db")).unwrap();
        run_migrations(&mut conn).unwrap();
        let public = auth::setup_admin(
            &mut conn,
            SetupAdminInput {
                name: "管理员".to_string(),
                username: "admin".to_string(),
                password: "admin123".to_string(),
                shop_name: "测试店".to_string(),
            },
        )
        .unwrap();
        let admin = auth::load_staff(&conn, public.id).unwrap();
        let customer = customer::create(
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
                customer_id: customer.customer.id,
                amount_cents: 100_000,
                gift_cents: 0,
                pay_method: PayMethod::Cash,
                note: None,
                idempotency_key: "recharge-1".to_string(),
            },
        )
        .unwrap();
        (dir, conn, admin)
    }

    fn consume(conn: &mut Connection, operator: &Staff, customer_id: i64, amount: i64, key: &str) {
        transaction::consume(
            conn,
            operator,
            ConsumeInput {
                customer_id,
                items: Vec::new(),
                manual_amount_cents: Some(amount),
                note: None,
                reason: None,
                overdraft: None,
                idempotency_key: key.to_string(),
            },
        )
        .unwrap();
    }

    #[test]
    fn aggregates_current_year_by_month_and_quarter() {
        let (_dir, mut conn, admin) = setup();
        let customer = customer::search(&conn, &admin, "13800138000", 1, 0)
            .unwrap()
            .remove(0);
        consume(&mut conn, &admin, customer.customer.id, 3000, "consume-1");
        consume(&mut conn, &admin, customer.customer.id, 2000, "consume-2");

        let current_year = Local::now().year() as i64;
        let current_month = Local::now().month() as i64;
        let stats = customer_consumption(
            &conn,
            &admin,
            CustomerStatsQuery {
                customer_id: customer.customer.id,
                granularity: ConsumptionGranularity::Year,
                year: current_year,
                month: None,
                quarter: None,
            },
        )
        .unwrap();
        assert_eq!(stats.points.len(), 12);
        assert_eq!(stats.total_consume_cents, 5000);
        assert_eq!(stats.transaction_count, 2);
        assert_eq!(stats.average_cents, 2500);
        assert_eq!(
            stats.points[(current_month - 1) as usize].consume_cents,
            5000
        );

        let quarter = (current_month - 1) / 3 + 1;
        let stats = customer_consumption(
            &conn,
            &admin,
            CustomerStatsQuery {
                customer_id: customer.customer.id,
                granularity: ConsumptionGranularity::Quarter,
                year: current_year,
                month: None,
                quarter: Some(quarter),
            },
        )
        .unwrap();
        assert_eq!(stats.points.len(), 3);
        assert_eq!(stats.total_consume_cents, 5000);

        let stats = customer_consumption(
            &conn,
            &admin,
            CustomerStatsQuery {
                customer_id: customer.customer.id,
                granularity: ConsumptionGranularity::Month,
                year: current_year,
                month: Some(current_month),
                quarter: None,
            },
        )
        .unwrap();
        assert_eq!(stats.total_consume_cents, 5000);
        assert_eq!(
            stats.points[Local::now().day() as usize - 1].consume_cents,
            5000
        );
    }

    #[test]
    fn staff_can_read_customer_stats_but_invalid_ranges_are_rejected() {
        let (_dir, mut conn, admin) = setup();
        let customer = customer::search(&conn, &admin, "13800138000", 1, 0)
            .unwrap()
            .remove(0);
        let clerk = staff::create(
            &mut conn,
            &admin,
            CreateStaffInput {
                name: "店员".to_string(),
                phone: None,
                username: "clerk".to_string(),
                password: "clerk123".to_string(),
                role: StaffRole::Staff,
            },
        )
        .unwrap();
        let clerk_op = auth::load_staff(&conn, clerk.id).unwrap();
        let stats = customer_consumption(
            &conn,
            &clerk_op,
            CustomerStatsQuery {
                customer_id: customer.customer.id,
                granularity: ConsumptionGranularity::Year,
                year: 2026,
                month: None,
                quarter: None,
            },
        )
        .unwrap();
        assert_eq!(stats.total_consume_cents, 0);

        let invalid = customer_consumption(
            &conn,
            &clerk_op,
            CustomerStatsQuery {
                customer_id: customer.customer.id,
                granularity: ConsumptionGranularity::Month,
                year: 2026,
                month: None,
                quarter: None,
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code(), "VALIDATION");
    }
}
