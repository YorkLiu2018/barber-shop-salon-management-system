use crate::errors::AppError;
use crate::utils::money::{MAX_TRANSACTION_CENTS, format_cents};

pub fn validate_name(value: &str) -> Result<(), AppError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(AppError::Validation("姓名不能为空。".to_string()));
    }
    if value.chars().count() > 50 {
        return Err(AppError::Validation("姓名不能超过 50 个字符。".to_string()));
    }
    Ok(())
}

pub fn validate_phone(value: &str) -> Result<(), AppError> {
    let bytes = value.as_bytes();
    if bytes.len() == 11
        && bytes[0] == b'1'
        && (b'3'..=b'9').contains(&bytes[1])
        && bytes.iter().all(u8::is_ascii_digit)
    {
        return Ok(());
    }
    Err(AppError::Validation(
        "请输入 11 位中国大陆手机号。".to_string(),
    ))
}

pub fn validate_username(value: &str) -> Result<(), AppError> {
    let count = value.chars().count();
    let valid_chars = value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    if !(3..=32).contains(&count) || !valid_chars {
        return Err(AppError::Validation(
            "用户名需为 3-32 位字母、数字或下划线。".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_password(value: &str) -> Result<(), AppError> {
    let count = value.chars().count();
    if !(8..=128).contains(&count) {
        return Err(AppError::Validation(
            "密码至少 8 位，最多 128 位。".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_note(value: Option<&str>) -> Result<(), AppError> {
    if let Some(note) = value
        && note.chars().count() > 500
    {
        return Err(AppError::Validation(
            "备注不能超过 500 个字符。".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_reason(value: &str) -> Result<(), AppError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(AppError::Validation("请填写原因。".to_string()));
    }
    if value.chars().count() > 500 {
        return Err(AppError::Validation(
            "原因不能超过 500 个字符。".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_amount(value: i64) -> Result<(), AppError> {
    if value <= 0 {
        return Err(AppError::Validation("金额必须大于 0。".to_string()));
    }
    if value > MAX_TRANSACTION_CENTS {
        return Err(AppError::Validation(format!(
            "单笔金额不能超过 {}。",
            format_cents(MAX_TRANSACTION_CENTS)
        )));
    }
    Ok(())
}

pub fn validate_idempotency_key(value: &str) -> Result<(), AppError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(AppError::Validation("缺少请求标识，请重试。".to_string()));
    }
    if value.chars().count() > 100 {
        return Err(AppError::Validation("请求标识过长。".to_string()));
    }
    Ok(())
}

pub fn validate_shop_name(value: &str) -> Result<(), AppError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(AppError::Validation("店名不能为空。".to_string()));
    }
    if value.chars().count() > 100 {
        return Err(AppError::Validation(
            "店名不能超过 100 个字符。".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_phone_shape() {
        assert!(validate_phone("13800138000").is_ok());
        assert!(validate_phone("1380013800").is_err());
        assert!(validate_phone("138001380000").is_err());
        assert!(validate_phone("12800138000").is_err());
        assert!(validate_phone("1380013800a").is_err());
    }

    #[test]
    fn validates_name_username_password_and_shop_name() {
        assert!(validate_name("张三").is_ok());
        assert!(validate_name("  ").is_err());
        assert!(validate_name(&"张".repeat(51)).is_err());
        assert!(validate_username("admin_1").is_ok());
        assert!(validate_username("ab").is_err());
        assert!(validate_username("a b").is_err());
        assert!(validate_username(&"a".repeat(33)).is_err());
        assert!(validate_password("12345678").is_ok());
        assert!(validate_password("1234567").is_err());
        assert!(validate_password(&"a".repeat(129)).is_err());
        assert!(validate_shop_name("理发店").is_ok());
        assert!(validate_shop_name("").is_err());
    }

    #[test]
    fn validates_amounts_keys_notes_and_reasons() {
        assert!(validate_amount(1).is_ok());
        assert!(validate_amount(0).is_err());
        assert!(validate_amount(-1).is_err());
        assert!(validate_amount(MAX_TRANSACTION_CENTS).is_ok());
        assert!(validate_amount(MAX_TRANSACTION_CENTS + 1).is_err());
        assert!(validate_idempotency_key("abc").is_ok());
        assert!(validate_idempotency_key("").is_err());
        assert!(validate_idempotency_key(&"a".repeat(101)).is_err());
        assert!(validate_note(None).is_ok());
        assert!(validate_note(Some("备注")).is_ok());
        assert!(validate_note(Some(&"备".repeat(501))).is_err());
        assert!(validate_reason("客户忘带钱").is_ok());
        assert!(validate_reason("").is_err());
        assert!(validate_reason(&"因".repeat(501)).is_err());
    }
}
