use crate::commands::{StateSnapshot, ensure_data_integrity, finish, run_db, snapshot};
use crate::models::enums::StaffRole;
use crate::models::response::ApiResponse;
use crate::models::transaction::{
    AdjustInput, ConsumeInput, Page, RechargeInput, RefundInput, TransactionFilter,
    TransactionPublic,
};
use crate::services::{auth, transaction, transaction_query};

#[tauri::command]
pub async fn recharge(
    app: tauri::AppHandle,
    input: RechargeInput,
) -> ApiResponse<TransactionPublic> {
    let StateSnapshot {
        db,
        session,
        integrity_ok,
        ..
    } = snapshot(&app);
    if let Err(error) = ensure_data_integrity(integrity_ok) {
        return finish(Err(error));
    }
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        transaction::recharge(conn, &operator, input)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn consume(app: tauri::AppHandle, input: ConsumeInput) -> ApiResponse<TransactionPublic> {
    let StateSnapshot {
        db,
        session,
        integrity_ok,
        ..
    } = snapshot(&app);
    if let Err(error) = ensure_data_integrity(integrity_ok) {
        return finish(Err(error));
    }
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        transaction::consume(conn, &operator, input)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn refund(app: tauri::AppHandle, input: RefundInput) -> ApiResponse<TransactionPublic> {
    let StateSnapshot {
        db,
        session,
        integrity_ok,
        ..
    } = snapshot(&app);
    if let Err(error) = ensure_data_integrity(integrity_ok) {
        return finish(Err(error));
    }
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        transaction::refund(conn, &operator, input)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn adjust(app: tauri::AppHandle, input: AdjustInput) -> ApiResponse<TransactionPublic> {
    let StateSnapshot {
        db,
        session,
        integrity_ok,
        ..
    } = snapshot(&app);
    if let Err(error) = ensure_data_integrity(integrity_ok) {
        return finish(Err(error));
    }
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        transaction::adjust(conn, &operator, input)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn list_transactions(
    app: tauri::AppHandle,
    filter: TransactionFilter,
) -> ApiResponse<Page<TransactionPublic>> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), Some(StaffRole::Admin))?;
        transaction_query::list_all(conn, &operator, filter)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn get_transaction_detail(
    app: tauri::AppHandle,
    transaction_id: i64,
) -> ApiResponse<TransactionPublic> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        transaction_query::get_detail(conn, &operator, transaction_id)
    })
    .await;
    finish(result)
}
