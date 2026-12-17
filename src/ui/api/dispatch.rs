//! The response envelope: success/error bodies. Request payload parsing
//! lives in [`super::parse`]; result encoding in [`super::results`].

use serde_json::json;

use crate::ui::operations::{OperationError, OperationOutput};

/// A request rejected before (or instead of) reaching the operation layer,
/// carrying the envelope code and HTTP status it answers with.
#[derive(Debug)]
pub struct ApiRejection {
    status: u16,
    code: &'static str,
    message: String,
}

impl ApiRejection {
    fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }

    pub fn status(&self) -> u16 {
        self.status
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn unauthorized() -> Self {
        Self::new(401, "unauthorized", "missing or invalid bearer token")
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(403, "forbidden", message)
    }

    pub fn unknown_operation(operation: &str) -> Self {
        Self::new(
            404,
            "unknown_operation",
            format!("unknown operation \"{operation}\""),
        )
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(404, "not_found", message)
    }

    pub fn method_not_allowed() -> Self {
        Self::new(405, "method_not_allowed", "only POST is accepted")
    }

    pub fn payload_too_large() -> Self {
        Self::new(
            413,
            "payload_too_large",
            "request body exceeds the 1 MiB (1048576 bytes) cap",
        )
    }

    pub fn headers_too_large() -> Self {
        Self::new(431, "headers_too_large", "request headers exceed 16 KiB")
    }

    pub fn validation_failed(message: impl Into<String>) -> Self {
        Self::new(400, "validation_failed", message)
    }

    pub fn io_error(message: impl Into<String>) -> Self {
        Self::new(500, "io_error", message)
    }

    /// Map a shared-layer failure onto its envelope code and HTTP status.
    pub fn from_operation(error: &OperationError) -> Self {
        let message = match error {
            OperationError::ConfirmationNeeded { message }
            | OperationError::ValidationFailed { message }
            | OperationError::Forbidden { message }
            | OperationError::Io { message }
            | OperationError::BatchEntryFailed { message, .. } => message.clone(),
            OperationError::NotFound { resource } => format!("not found: {resource}"),
        };
        Self::new(status_for(error.code()), error.code(), message)
    }
}

/// The HTTP status for one operation-error code. Kept as the single
/// code→status map so a batch entry's original code keeps its standalone
/// status without a second match.
fn status_for(code: &str) -> u16 {
    match code {
        "confirmation_needed" => 409,
        "not_found" => 404,
        "validation_failed" => 400,
        "forbidden" => 403,
        _ => 500,
    }
}

impl std::fmt::Display for ApiRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ApiRejection {}

/// The success envelope body for one executed operation.
pub fn success_body(output: &OperationOutput) -> String {
    json!({ "ok": true, "result": super::results::result_json(output) }).to_string()
}

/// The structured-error envelope body for one rejection.
pub fn error_body(rejection: &ApiRejection) -> String {
    json!({
        "ok": false,
        "error": { "code": rejection.code(), "message": rejection.message() },
    })
    .to_string()
}
