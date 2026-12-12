use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportSummary {
    pub from: String,
    pub to: String,
    pub recharge_cents: i64,
    pub gift_cents: i64,
    pub consume_cents: i64,
    pub refund_cents: i64,
    pub adjust_positive_cents: i64,
    pub adjust_negative_cents: i64,
    pub transaction_count: i64,
    pub new_customers: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    pub date: String,
    pub recharge_cents: i64,
    pub consume_cents: i64,
    pub refund_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceRankingItem {
    pub customer_id: i64,
    pub name: String,
    pub phone: String,
    pub card_no: String,
    pub balance_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffOpsItem {
    pub operator_id: i64,
    pub name: String,
    pub recharge_count: i64,
    pub consume_count: i64,
    pub refund_count: i64,
    pub adjust_count: i64,
    pub recharge_cents: i64,
    pub consume_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceSalesItem {
    pub item_name: String,
    pub quantity: i64,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportOverview {
    pub days: i64,
    pub today: ReportSummary,
    pub month: ReportSummary,
    pub trend: Vec<TrendPoint>,
    pub balance_ranking: Vec<BalanceRankingItem>,
    pub staff_ops: Vec<StaffOpsItem>,
    pub service_sales: Vec<ServiceSalesItem>,
}
