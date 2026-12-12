use crate::commands::{StateSnapshot, finish, run_db, snapshot};
use crate::models::customer::{
    CreateCustomerInput, CustomerDetail, CustomerSummary, UpdateCustomerInput,
};
use crate::models::enums::CustomerStatus;
use crate::models::response::ApiResponse;
use crate::models::transaction::{Page, TransactionPublic};
use crate::services::{auth, customer, transaction_query};

#[tauri::command]
pub async fn create_customer(
    app: tauri::AppHandle,
    input: CreateCustomerInput,
) -> ApiResponse<CustomerSummary> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        customer::create(conn, &operator, input)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn update_customer(
    app: tauri::AppHandle,
    customer_id: i64,
    input: UpdateCustomerInput,
) -> ApiResponse<CustomerSummary> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        customer::update(conn, &operator, customer_id, input)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn search_customers(
    app: tauri::AppHandle,
    query: String,
    limit: Option<i64>,
    offset: Option<i64>,
) -> ApiResponse<Vec<CustomerSummary>> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let limit = limit.unwrap_or(20);
    let offset = offset.unwrap_or(0);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        customer::search(conn, &operator, &query, limit, offset)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn get_customer(app: tauri::AppHandle, customer_id: i64) -> ApiResponse<CustomerDetail> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        let (customer, card) = customer::load_account(conn, customer_id)?;
        let page = transaction_query::list_customer(conn, &operator, customer_id, 20, 0)?;
        Ok(CustomerDetail {
            customer: (&customer).into(),
            card: (&card).into(),
            recent_transactions: page.items,
        })
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn set_customer_status(
    app: tauri::AppHandle,
    customer_id: i64,
    status: CustomerStatus,
) -> ApiResponse<CustomerSummary> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        customer::set_status(conn, &operator, customer_id, status)
    })
    .await;
    finish(result)
}

#[tauri::command]
pub async fn list_customer_transactions(
    app: tauri::AppHandle,
    customer_id: i64,
    limit: Option<i64>,
    offset: Option<i64>,
) -> ApiResponse<Page<TransactionPublic>> {
    let StateSnapshot { db, session, .. } = snapshot(&app);
    let limit = limit.unwrap_or(20);
    let offset = offset.unwrap_or(0);
    let result = run_db(db, move |conn| {
        let operator = auth::require_operator(conn, session.as_ref(), None)?;
        transaction_query::list_customer(conn, &operator, customer_id, limit, offset)
    })
    .await;
    finish(result)
}
