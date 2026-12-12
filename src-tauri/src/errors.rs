use std::path::Path;

use serde_json::json;
use thiserror::Error;

use crate::utils::money::format_cents;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("数据库错误：{0}")]
    Database(#[from] rusqlite::Error),
    #[error("文件系统错误：{0}")]
    Io(#[from] std::io::Error),
    #[error("CSV 错误：{0}")]
    Csv(#[from] csv::Error),
    #[error("数据库迁移错误：{0}")]
    Migration(String),
    #[error("内部错误：{0}")]
    Internal(String),
    #[error("{0}")]
    Validation(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("手机号已被客户 {existing_name} 使用")]
    DuplicatePhone {
        phone: String,
        existing_name: String,
    },
    #[error("余额不足")]
    InsufficientBalance {
        balance_cents: i64,
        amount_cents: i64,
        shortfall_cents: i64,
    },
    #[error("退款超过可退金额")]
    RefundExceeded {
        original_cents: i64,
        refunded_cents: i64,
        requested_cents: i64,
        remaining_cents: i64,
    },
    #[error("会员卡不可用")]
    CardInactive,
    #[error("恢复备份未完成：{0}")]
    RestoreFailed(String),
    #[error("数据安全模式：{0}")]
    DataIntegrity(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) => "DB_ERROR",
            Self::Io(_) => "IO_ERROR",
            Self::Csv(_) => "CSV_ERROR",
            Self::Migration(_) => "MIGRATION_ERROR",
            Self::Internal(_) => "INTERNAL",
            Self::Validation(_) => "VALIDATION",
            Self::Unauthorized(_) => "UNAUTHORIZED",
            Self::Forbidden(_) => "FORBIDDEN",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Conflict(_) => "CONFLICT",
            Self::DuplicatePhone { .. } => "DUPLICATE_PHONE",
            Self::InsufficientBalance { .. } => "INSUFFICIENT_BALANCE",
            Self::RefundExceeded { .. } => "REFUND_EXCEEDED",
            Self::CardInactive => "CARD_INACTIVE",
            Self::RestoreFailed(_) => "RESTORE_FAILED",
            Self::DataIntegrity(_) => "DATA_INTEGRITY",
        }
    }

    pub fn user_message(&self) -> String {
        match self {
            Self::Migration(detail) => {
                format!("数据库迁移失败：{detail}。请先备份数据库文件，再联系维护人员。")
            }
            Self::Database(_) | Self::Io(_) | Self::Csv(_) => {
                "本地数据操作失败，请查看日志或联系维护人员。".to_string()
            }
            Self::Internal(detail) => format!("内部错误：{detail}。请重启应用后重试。"),
            Self::Validation(detail)
            | Self::Unauthorized(detail)
            | Self::Forbidden(detail)
            | Self::NotFound(detail)
            | Self::Conflict(detail) => detail.clone(),
            Self::DuplicatePhone { existing_name, .. } => {
                format!("该手机号已登记给客户「{existing_name}」，请直接搜索该客户，或核对手机号。")
            }
            Self::InsufficientBalance {
                balance_cents,
                amount_cents,
                shortfall_cents,
            } => format!(
                "会员卡余额不足：当前余额 {}，本次消费 {}，还差 {}。请先充值，或请管理员输入密码授权透支。",
                format_cents(*balance_cents),
                format_cents(*amount_cents),
                format_cents(*shortfall_cents)
            ),
            Self::RefundExceeded {
                original_cents,
                refunded_cents,
                requested_cents,
                remaining_cents,
            } => format!(
                "退款金额超过可退金额：原消费 {}，已退 {}，本次申请 {}，最多还能退 {}。",
                format_cents(*original_cents),
                format_cents(*refunded_cents),
                format_cents(*requested_cents),
                format_cents(*remaining_cents)
            ),
            Self::CardInactive => {
                "会员卡当前不可用（可能已冻结或停用）。请先确认卡状态，或联系管理员。".to_string()
            }
            Self::RestoreFailed(detail) => format!(
                "恢复备份未完成：{detail}。请关闭应用后使用恢复前自动备份核对数据，再联系维护人员。"
            ),
            Self::DataIntegrity(detail) => {
                format!("数据安全模式已开启：{detail}。请恢复通过校验的备份，或联系维护人员。")
            }
        }
    }

    /// 日志摘要只包含错误码和面向用户的消息，避免把手机号等敏感字段写入日志。
    pub fn log_summary(&self) -> String {
        format!("{}: {}", self.code(), self.user_message())
    }

    pub fn details(&self) -> Option<serde_json::Value> {
        match self {
            Self::DuplicatePhone {
                phone,
                existing_name,
            } => Some(json!({
                "phone": phone,
                "existingName": existing_name,
            })),
            Self::InsufficientBalance {
                balance_cents,
                amount_cents,
                shortfall_cents,
            } => Some(json!({
                "balanceCents": balance_cents,
                "amountCents": amount_cents,
                "shortfallCents": shortfall_cents,
            })),
            Self::RefundExceeded {
                original_cents,
                refunded_cents,
                requested_cents,
                remaining_cents,
            } => Some(json!({
                "originalCents": original_cents,
                "refundedCents": refunded_cents,
                "requestedCents": requested_cents,
                "remainingCents": remaining_cents,
            })),
            _ => None,
        }
    }
}

pub fn startup_failure_message(error: &AppError, db_path: &Path) -> String {
    format!(
        "{}\n\n数据库路径：{}\n\n下一步：请先关闭应用并备份该数据库文件，再联系维护人员。",
        error.user_message(),
        db_path.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn startup_failure_message_includes_path_and_next_step() {
        let message = startup_failure_message(
            &AppError::Migration("迁移 1（bootstrap）的校验和与数据库记录不一致".to_string()),
            Path::new(r"C:\Users\test\AppData\Roaming\com.salon.manager\salon.db"),
        );
        assert!(message.contains("salon.db"));
        assert!(message.contains("备份"));
        assert!(message.contains("联系维护人员"));
    }

    #[test]
    fn log_summary_does_not_contain_sensitive_phone() {
        let error = AppError::DuplicatePhone {
            phone: "13800138000".to_string(),
            existing_name: "张三".to_string(),
        };
        let summary = error.log_summary();
        assert!(summary.contains("DUPLICATE_PHONE"));
        assert!(summary.contains("张三"));
        assert!(!summary.contains("13800138000"));
    }

    #[test]
    fn domain_errors_have_actionable_codes_messages_and_details() {
        let insufficient = AppError::InsufficientBalance {
            balance_cents: 3000,
            amount_cents: 5000,
            shortfall_cents: 2000,
        };
        assert_eq!(insufficient.code(), "INSUFFICIENT_BALANCE");
        let message = insufficient.user_message();
        assert!(message.contains("¥30.00"));
        assert!(message.contains("¥50.00"));
        assert!(message.contains("¥20.00"));
        let details = insufficient.details().unwrap();
        assert_eq!(details["balanceCents"].as_i64(), Some(3000));
        assert_eq!(details["amountCents"].as_i64(), Some(5000));
        assert_eq!(details["shortfallCents"].as_i64(), Some(2000));

        let duplicate = AppError::DuplicatePhone {
            phone: "13800138000".to_string(),
            existing_name: "张三".to_string(),
        };
        assert_eq!(duplicate.code(), "DUPLICATE_PHONE");
        assert!(duplicate.user_message().contains("张三"));

        let refund = AppError::RefundExceeded {
            original_cents: 5000,
            refunded_cents: 2000,
            requested_cents: 4000,
            remaining_cents: 3000,
        };
        assert_eq!(refund.code(), "REFUND_EXCEEDED");
        let message = refund.user_message();
        assert!(message.contains("¥50.00"));
        assert!(message.contains("¥20.00"));
        assert!(message.contains("¥30.00"));

        assert_eq!(AppError::Validation("x".to_string()).code(), "VALIDATION");
        assert_eq!(AppError::CardInactive.code(), "CARD_INACTIVE");
        assert_eq!(
            AppError::DataIntegrity("x".to_string()).code(),
            "DATA_INTEGRITY"
        );
    }
}
