pub const MAX_TRANSACTION_CENTS: i64 = 100_000_000;

pub fn format_cents(cents: i64) -> String {
    let negative = cents < 0;
    let abs = cents.unsigned_abs();
    let yuan = abs / 100;
    let fen = abs % 100;
    let sign = if negative { "-" } else { "" };
    format!("{sign}¥{}.{:02}", group_thousands(yuan), fen)
}

/// 导出 CSV 用的纯数字金额：不带货币符号和千分位，保留两位小数。
pub fn format_cents_plain(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::{MAX_TRANSACTION_CENTS, format_cents, format_cents_plain};

    #[test]
    fn formats_cents_with_yuan_and_thousands() {
        assert_eq!(format_cents(123456), "¥1,234.56");
        assert_eq!(format_cents(-50), "-¥0.50");
        assert_eq!(format_cents(0), "¥0.00");
        assert_eq!(format_cents(999), "¥9.99");
        assert_eq!(format_cents(100), "¥1.00");
        assert_eq!(format_cents(MAX_TRANSACTION_CENTS), "¥1,000,000.00");
    }

    #[test]
    fn max_transaction_is_one_million_yuan() {
        assert_eq!(MAX_TRANSACTION_CENTS, 100_000_000);
    }

    #[test]
    fn plain_format_has_no_symbol_or_grouping() {
        assert_eq!(format_cents_plain(123456), "1234.56");
        assert_eq!(format_cents_plain(-50), "-0.50");
        assert_eq!(format_cents_plain(0), "0.00");
    }
}
