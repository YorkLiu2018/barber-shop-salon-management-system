use std::sync::atomic::Ordering;

use serde_json::json;

use crate::commands::{StateSnapshot, finish, run_db, snapshot};
use crate::models::enums::StaffRole;
use crate::models::response::ApiResponse;
use crate::services::audit::{self, AuditResult};
use crate::services::auth;
use crate::services::integrity::{self, IntegrityReport};

#[tauri::command]
pub async fn check_integrity(app: tauri::AppHandle) -> ApiResponse<IntegrityReport> {
    let StateSnapshot {
        db,
        session,
        integrity_flag,
        ..
    } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        let mismatches = integrity::check(conn)?;
        let report = IntegrityReport {
            ok: mismatches.is_empty(),
            mismatches,
        };
        let audit_result = if report.ok {
            AuditResult::Success
        } else {
            AuditResult::Failure
        };
        audit::record(
            conn,
            Some(operator.id),
            "data_integrity_check",
            None,
            None,
            &json!({ "ok": report.ok, "mismatches": &report.mismatches }),
            audit_result,
        )?;
        Ok(report)
    })
    .await;
    if let Ok(report) = &result {
        integrity_flag.store(report.ok, Ordering::SeqCst);
    }
    finish(result)
}
