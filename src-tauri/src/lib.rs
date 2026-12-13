pub mod commands;
pub mod db;
pub mod errors;
pub mod models;
pub mod services;
pub mod state;
pub mod utils;

use serde_json::json;
use tauri::Manager;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use crate::errors::{AppError, startup_failure_message};
use crate::services::audit::{self, AuditResult};
use crate::services::integrity;
use crate::state::AppState;

fn show_startup_failure(app: &tauri::AppHandle, message: String) {
    log::error!("{message}");
    log::logger().flush();
    let _ = app
        .dialog()
        .message(message)
        .title("启动失败")
        .kind(MessageDialogKind::Error)
        .blocking_show();
    log::logger().flush();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::LogDir {
                        file_name: Some("salon".into()),
                    },
                ))
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_data_dir = match app.path().app_data_dir() {
                Ok(path) => path,
                Err(error) => {
                    show_startup_failure(
                        app.handle(),
                        format!(
                            "无法确定应用数据目录：{error}\n\n请检查 Windows 用户目录权限后重试。"
                        ),
                    );
                    std::process::exit(1);
                }
            };

            let db_path = app_data_dir.join("salon.db");
            let initialized: Result<_, AppError> = (|| {
                std::fs::create_dir_all(&app_data_dir)?;
                let mut conn = db::open_database(&db_path)?;
                let report = db::migrations::run_migrations(&mut conn)?;
                let mismatches = integrity::check(&conn)?;
                Ok((conn, report, mismatches))
            })();

            match initialized {
                Ok((conn, report, mismatches)) => {
                    log::info!(
                        "database ready: path={:?}, schema_version={}",
                        db_path,
                        report.current_version
                    );
                    let integrity_ok = mismatches.is_empty();
                    if !integrity_ok {
                        log::error!(
                            "data integrity check failed: {} mismatched card(s)",
                            mismatches.len()
                        );
                        if let Err(error) = audit::record(
                            &conn,
                            None,
                            "data_integrity_check",
                            None,
                            None,
                            &json!({ "ok": false, "mismatches": &mismatches }),
                            AuditResult::Failure,
                        ) {
                            log::error!("failed to record integrity audit: {error:?}");
                        }
                    }
                    app.manage(AppState::new(conn, db_path, integrity_ok));
                    Ok(())
                }
                Err(error) => {
                    let message = startup_failure_message(&error, &db_path);
                    show_startup_failure(app.handle(), message);
                    std::process::exit(1);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::health::health_check,
            commands::auth::setup_admin,
            commands::auth::login,
            commands::auth::logout,
            commands::auth::get_session,
            commands::auth::change_password,
            commands::staff::list_staff,
            commands::staff::create_staff,
            commands::staff::update_staff,
            commands::staff::reset_staff_password,
            commands::staff::set_staff_status,
            commands::customer::create_customer,
            commands::customer::update_customer,
            commands::customer::search_customers,
            commands::customer::get_customer,
            commands::customer::set_customer_status,
            commands::customer::list_customer_transactions,
            commands::service_item::list_service_items,
            commands::service_item::create_service_item,
            commands::service_item::update_service_item,
            commands::service_item::set_service_item_status,
            commands::transaction::recharge,
            commands::transaction::consume,
            commands::transaction::refund,
            commands::transaction::adjust,
            commands::transaction::list_transactions,
            commands::transaction::get_transaction_detail,
            commands::integrity::check_integrity,
            commands::stats::get_customer_consumption_stats,
            commands::system::get_setup_status,
            commands::system::update_shop_name,
            commands::system::list_audit_logs,
            commands::system::get_report_overview,
            commands::backup::create_backup,
            commands::backup::restore_backup,
            commands::backup::export_customers_csv,
            commands::backup::export_transactions_csv,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
