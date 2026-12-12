use rusqlite::Row;
use serde::{Deserialize, Serialize};

use crate::db::enum_column;
use crate::models::enums::{StaffRole, StaffStatus};

#[derive(Debug, Clone)]
pub struct Staff {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub username: String,
    pub password_hash: String,
    pub role: StaffRole,
    pub status: StaffStatus,
    pub created_at: String,
    pub updated_at: String,
}

impl Staff {
    pub(crate) fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            phone: row.get(2)?,
            username: row.get(3)?,
            password_hash: row.get(4)?,
            role: enum_column(row, 5, StaffRole::from_db)?,
            status: enum_column(row, 6, StaffStatus::from_db)?,
            created_at: row.get(7)?,
            updated_at: row.get(8)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffPublic {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub username: String,
    pub role: StaffRole,
    pub status: StaffStatus,
    pub created_at: String,
    pub updated_at: String,
}

impl From<&Staff> for StaffPublic {
    fn from(staff: &Staff) -> Self {
        Self {
            id: staff.id,
            name: staff.name.clone(),
            phone: staff.phone.clone(),
            username: staff.username.clone(),
            role: staff.role,
            status: staff.status,
            created_at: staff.created_at.clone(),
            updated_at: staff.updated_at.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub staff_id: i64,
    pub name: String,
    pub role: StaffRole,
}

impl From<&Staff> for Session {
    fn from(staff: &Staff) -> Self {
        Self {
            staff_id: staff.id,
            name: staff.name.clone(),
            role: staff.role,
        }
    }
}

impl From<&StaffPublic> for Session {
    fn from(staff: &StaffPublic) -> Self {
        Self {
            staff_id: staff.id,
            name: staff.name.clone(),
            role: staff.role,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupAdminInput {
    pub name: String,
    pub username: String,
    pub password: String,
    pub shop_name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateStaffInput {
    pub name: String,
    pub phone: Option<String>,
    pub username: String,
    pub password: String,
    pub role: StaffRole,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStaffInput {
    pub name: String,
    pub phone: Option<String>,
    pub role: StaffRole,
}
