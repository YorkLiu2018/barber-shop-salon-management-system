use rusqlite::Row;
use serde::{Deserialize, Serialize};

use crate::db::{enum_column, optional_enum_column};
use crate::models::card::CardPublic;
use crate::models::enums::{CustomerStatus, Gender};
use crate::models::transaction::TransactionPublic;

#[derive(Debug, Clone)]
pub struct Customer {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub gender: Option<Gender>,
    pub note: Option<String>,
    pub status: CustomerStatus,
    pub created_at: String,
    pub updated_at: String,
}

impl Customer {
    pub(crate) fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Self::from_row_at(row, 0)
    }

    pub(crate) fn from_row_at(row: &Row<'_>, offset: usize) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(offset)?,
            name: row.get(offset + 1)?,
            phone: row.get(offset + 2)?,
            gender: optional_enum_column(row, offset + 3, Gender::from_db)?,
            note: row.get(offset + 4)?,
            status: enum_column(row, offset + 5, CustomerStatus::from_db)?,
            created_at: row.get(offset + 6)?,
            updated_at: row.get(offset + 7)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerPublic {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub gender: Option<Gender>,
    pub note: Option<String>,
    pub status: CustomerStatus,
    pub created_at: String,
    pub updated_at: String,
}

impl From<&Customer> for CustomerPublic {
    fn from(customer: &Customer) -> Self {
        Self {
            id: customer.id,
            name: customer.name.clone(),
            phone: customer.phone.clone(),
            gender: customer.gender,
            note: customer.note.clone(),
            status: customer.status,
            created_at: customer.created_at.clone(),
            updated_at: customer.updated_at.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerSummary {
    pub customer: CustomerPublic,
    pub card: CardPublic,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerDetail {
    pub customer: CustomerPublic,
    pub card: CardPublic,
    pub recent_transactions: Vec<TransactionPublic>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCustomerInput {
    pub name: String,
    pub phone: String,
    pub gender: Option<Gender>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCustomerInput {
    pub name: String,
    pub phone: String,
    pub gender: Option<Gender>,
    pub note: Option<String>,
}
