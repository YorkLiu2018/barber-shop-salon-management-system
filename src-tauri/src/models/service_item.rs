use rusqlite::Row;
use serde::{Deserialize, Serialize};

use crate::db::enum_column;
use crate::models::enums::ServiceItemStatus;

#[derive(Debug, Clone)]
pub struct ServiceItem {
    pub id: i64,
    pub name: String,
    pub price_cents: i64,
    pub sort_order: i64,
    pub status: ServiceItemStatus,
    pub created_at: String,
    pub updated_at: String,
}

impl ServiceItem {
    pub(crate) fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            price_cents: row.get(2)?,
            sort_order: row.get(3)?,
            status: enum_column(row, 4, ServiceItemStatus::from_db)?,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceItemPublic {
    pub id: i64,
    pub name: String,
    pub price_cents: i64,
    pub sort_order: i64,
    pub status: ServiceItemStatus,
    pub created_at: String,
    pub updated_at: String,
}

impl From<&ServiceItem> for ServiceItemPublic {
    fn from(item: &ServiceItem) -> Self {
        Self {
            id: item.id,
            name: item.name.clone(),
            price_cents: item.price_cents,
            sort_order: item.sort_order,
            status: item.status,
            created_at: item.created_at.clone(),
            updated_at: item.updated_at.clone(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceItemInput {
    pub name: String,
    pub price_cents: i64,
    pub sort_order: i64,
}
