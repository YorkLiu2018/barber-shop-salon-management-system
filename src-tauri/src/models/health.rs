use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthInfo {
    pub ok: bool,
    pub app_version: String,
    pub db_path: String,
    pub schema_version: i64,
    pub journal_mode: String,
    pub foreign_keys: bool,
}
