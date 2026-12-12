use rusqlite::Row;
use serde::{Deserialize, Serialize};

use crate::db::{enum_column, optional_enum_column};
use crate::models::enums::{PayMethod, TransactionStatus, TransactionType};

#[derive(Debug, Clone)]
pub struct TransactionRecord {
    pub id: i64,
    pub card_id: i64,
    pub customer_id: i64,
    pub transaction_type: TransactionType,
    pub amount_cents: i64,
    pub gift_cents: i64,
    pub balance_delta_cents: i64,
    pub balance_after_cents: i64,
    pub pay_method: Option<PayMethod>,
    pub operator_id: i64,
    pub related_transaction_id: Option<i64>,
    pub status: TransactionStatus,
    pub note: Option<String>,
    pub idempotency_key: Option<String>,
    pub created_at: String,
}

impl TransactionRecord {
    pub(crate) fn from_row_at(row: &Row<'_>, offset: usize) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(offset)?,
            card_id: row.get(offset + 1)?,
            customer_id: row.get(offset + 2)?,
            transaction_type: enum_column(row, offset + 3, TransactionType::from_db)?,
            amount_cents: row.get(offset + 4)?,
            gift_cents: row.get(offset + 5)?,
            balance_delta_cents: row.get(offset + 6)?,
            balance_after_cents: row.get(offset + 7)?,
            pay_method: optional_enum_column(row, offset + 8, PayMethod::from_db)?,
            operator_id: row.get(offset + 9)?,
            related_transaction_id: row.get(offset + 10)?,
            status: enum_column(row, offset + 11, TransactionStatus::from_db)?,
            note: row.get(offset + 12)?,
            idempotency_key: row.get(offset + 13)?,
            created_at: row.get(offset + 14)?,
        })
    }

    pub(crate) fn into_public(
        self,
        operator_name: String,
        customer_name: String,
        customer_phone: String,
        refunded_cents: i64,
        items: Vec<TransactionItemPublic>,
    ) -> TransactionPublic {
        let refundable_cents = if self.transaction_type == TransactionType::Consume {
            (self.amount_cents - refunded_cents).max(0)
        } else {
            0
        };
        TransactionPublic {
            id: self.id,
            card_id: self.card_id,
            customer_id: self.customer_id,
            customer_name,
            customer_phone,
            transaction_type: self.transaction_type,
            amount_cents: self.amount_cents,
            gift_cents: self.gift_cents,
            balance_delta_cents: self.balance_delta_cents,
            balance_after_cents: self.balance_after_cents,
            pay_method: self.pay_method,
            operator_id: self.operator_id,
            operator_name,
            related_transaction_id: self.related_transaction_id,
            status: self.status,
            note: self.note,
            created_at: self.created_at,
            refunded_cents,
            refundable_cents,
            items,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionPublic {
    pub id: i64,
    pub card_id: i64,
    pub customer_id: i64,
    pub customer_name: String,
    pub customer_phone: String,
    #[serde(rename = "type")]
    pub transaction_type: TransactionType,
    pub amount_cents: i64,
    pub gift_cents: i64,
    pub balance_delta_cents: i64,
    pub balance_after_cents: i64,
    pub pay_method: Option<PayMethod>,
    pub operator_id: i64,
    pub operator_name: String,
    pub related_transaction_id: Option<i64>,
    pub status: TransactionStatus,
    pub note: Option<String>,
    pub created_at: String,
    pub refunded_cents: i64,
    pub refundable_cents: i64,
    pub items: Vec<TransactionItemPublic>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionItemPublic {
    pub service_item_id: Option<i64>,
    pub item_name: String,
    pub unit_price_cents: i64,
    pub quantity: i64,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RechargeInput {
    pub customer_id: i64,
    pub amount_cents: i64,
    pub gift_cents: i64,
    pub pay_method: PayMethod,
    pub note: Option<String>,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumeItemInput {
    pub service_item_id: i64,
    pub quantity: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverdraftAuthorization {
    pub admin_username: String,
    pub admin_password: String,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumeInput {
    pub customer_id: i64,
    pub items: Vec<ConsumeItemInput>,
    pub manual_amount_cents: Option<i64>,
    pub note: Option<String>,
    pub reason: Option<String>,
    pub overdraft: Option<OverdraftAuthorization>,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundInput {
    pub transaction_id: i64,
    pub amount_cents: i64,
    pub reason: String,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustInput {
    pub customer_id: i64,
    pub delta_cents: i64,
    pub reason: String,
    pub related_transaction_id: Option<i64>,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionFilter {
    pub customer_id: Option<i64>,
    pub transaction_type: Option<TransactionType>,
    pub operator_id: Option<i64>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub limit: i64,
    pub offset: i64,
}
