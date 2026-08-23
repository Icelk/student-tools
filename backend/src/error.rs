use poem_openapi::payload::Json;
use poem_openapi::{ApiResponse, Object};

pub type ApiResult<T> = Result<T, ApiError>;

#[derive(Debug, Object)]
pub struct ErrorBody {
    pub message: String,
    pub field: Option<String>,
}

#[derive(Debug, ApiResponse)]
#[oai(bad_request_handler = "bad_request")]
pub enum ApiError {
    #[oai(status = 400)]
    BadRequest(Json<ErrorBody>),
    #[oai(status = 401)]
    Unauthorized(Json<ErrorBody>),
    #[oai(status = 403)]
    Forbidden(Json<ErrorBody>),
    #[oai(status = 404)]
    NotFound(Json<ErrorBody>),
    #[oai(status = 409)]
    Conflict(Json<ErrorBody>),
    #[oai(status = 429)]
    TooManyRequests(Json<ErrorBody>),
    #[oai(status = 500)]
    Internal(Json<ErrorBody>),
}

fn body(message: impl Into<String>, field: Option<&str>) -> Json<ErrorBody> {
    Json(ErrorBody {
        message: message.into(),
        field: field.map(str::to_owned),
    })
}

pub fn bad_request(error: poem::Error) -> ApiError {
    ApiError::BadRequest(body(error.to_string(), None))
}

impl ApiError {
    pub fn input(message: impl Into<String>, field: &'static str) -> Self {
        Self::BadRequest(body(message, Some(field)))
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::Forbidden(body(message, None))
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(body(message, None))
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::Conflict(body(message, None))
    }

    pub fn throttled() -> Self {
        Self::TooManyRequests(body(
            "Too many emails requested. Try again in one minute.",
            None,
        ))
    }

    pub fn internal(error: impl std::fmt::Debug) -> Self {
        tracing::error!(?error, "internal API error");
        Self::Internal(body("An internal error occurred.", None))
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::internal(error)
    }
}
