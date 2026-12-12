use rusqlite::Row;
use serde::Serialize;

use crate::db::enum_column;
use crate::models::enums::CardStatus;

#[derive(Debug, Clone)]
pub struct Card {
    pub id: i64,
    pub customer_id: i64,
    pub card_no: String,
    pub balance_cents: i64,
    pub total_recharge_cents: i64,
    pub total_consume_cents: i64,
    pub last_consume_at: Option<String>,
    pub status: CardStatus,
    pub created_at: String,
    pub updated_at: String,
}

impl Card {
    pub(crate) fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Self::from_row_at(row, 0)
    }

    pub(crate) fn from_row_at(row: &Row<'_>, offset: usize) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(offset)?,
            customer_id: row.get(offset + 1)?,
            card_no: row.get(offset + 2)?,
            balance_cents: row.get(offset + 3)?,
            total_recharge_cents: row.get(offset + 4)?,
            total_consume_cents: row.get(offset + 5)?,
            last_consume_at: row.get(offset + 6)?,
            status: enum_column(row, offset + 7, CardStatus::from_db)?,
            created_at: row.get(offset + 8)?,
            updated_at: row.get(offset + 9)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardPublic {
    pub id: i64,
    pub customer_id: i64,
    pub card_no: String,
    pub balance_cents: i64,
    pub total_recharge_cents: i64,
    pub total_consume_cents: i64,
    pub last_consume_at: Option<String>,
    pub status: CardStatus,
    pub created_at: String,
    pub updated_at: String,
}

impl From<&Card> for CardPublic {
    fn from(card: &Card) -> Self {
        Self {
            id: card.id,
            customer_id: card.customer_id,
            card_no: card.card_no.clone(),
            balance_cents: card.balance_cents,
            total_recharge_cents: card.total_recharge_cents,
            total_consume_cents: card.total_consume_cents,
            last_consume_at: card.last_consume_at.clone(),
            status: card.status,
            created_at: card.created_at.clone(),
            updated_at: card.updated_at.clone(),
        }
    }
}
