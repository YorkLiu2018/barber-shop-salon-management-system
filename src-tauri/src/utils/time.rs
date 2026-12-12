use chrono::{SecondsFormat, Utc};

pub fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

#[cfg(test)]
mod tests {
    use super::now_utc_iso;

    #[test]
    fn utc_iso_has_millis_and_z() {
        let value = now_utc_iso();
        assert!(value.ends_with('Z'));
        assert!(chrono::DateTime::parse_from_rfc3339(&value).is_ok());
    }
}
