use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub initialized: bool,
    pub shop_name: Option<String>,
    pub last_backup_at: Option<String>,
    pub backup_due: bool,
    pub integrity_ok: bool,
    pub integrity_mismatch_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateShopNameInput {
    pub shop_name: String,
}
