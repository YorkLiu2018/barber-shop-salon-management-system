use serde::{Deserialize, Serialize};

use crate::models::enums::ConsumptionGranularity;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumptionPoint {
    pub label: String,
    pub from: String,
    pub to: String,
    pub consume_cents: i64,
    pub refund_cents: i64,
    pub transaction_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerConsumptionStats {
    pub customer_id: i64,
    pub granularity: ConsumptionGranularity,
    pub year: i64,
    pub month: Option<i64>,
    pub quarter: Option<i64>,
    pub total_consume_cents: i64,
    pub total_refund_cents: i64,
    pub transaction_count: i64,
    pub average_cents: i64,
    pub points: Vec<ConsumptionPoint>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerStatsQuery {
    pub customer_id: i64,
    pub granularity: ConsumptionGranularity,
    pub year: i64,
    pub month: Option<i64>,
    pub quarter: Option<i64>,
}
