use serde::Serialize;

use crate::errors::AppError;

#[derive(Debug, Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: Option<T>,
    pub error: Option<ApiError>,
}

impl<T> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            success: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn err(error: ApiError) -> Self {
        Self {
            success: false,
            data: None,
            error: Some(error),
        }
    }
}

impl<T> From<AppError> for ApiResponse<T> {
    fn from(error: AppError) -> Self {
        Self::err(ApiError {
            code: error.code().to_string(),
            message: error.user_message(),
            details: error.details(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn success_serializes_data_and_null_error() {
        let json = serde_json::to_value(ApiResponse::ok(1)).unwrap();
        assert_eq!(json["success"].as_bool(), Some(true));
        assert_eq!(json["data"].as_i64(), Some(1));
        assert!(json["error"].is_null());
    }

    #[test]
    fn error_serializes_code_and_null_data() {
        let json = serde_json::to_value(ApiResponse::<i32>::err(ApiError {
            code: "DB_ERROR".into(),
            message: "数据库不可用".into(),
            details: None,
        }))
        .unwrap();
        assert_eq!(json["success"].as_bool(), Some(false));
        assert!(json["data"].is_null());
        assert_eq!(json["error"]["code"].as_str(), Some("DB_ERROR"));
    }
}
