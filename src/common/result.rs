//! Wire-format types for MCP tool responses.
//!
//! `Failure` and `ToolResult<T>` are the public contract between this server
//! and its MCP clients. Fields are private so illegal states (e.g. `success =
//! true` with `data = None`) cannot be constructed; the serialized JSON shape
//! is unchanged.

use serde::Serialize;

/// Structured error carried by `ToolResult` on the failure path.
#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    code: String,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    cause: Option<String>,
}

impl Failure {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            cause: None,
        }
    }

    pub fn with_cause(mut self, cause: impl Into<String>) -> Self {
        self.cause = Some(cause.into());
        self
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new("VALIDATION", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("NOT_FOUND", message)
    }

    pub fn api_error(message: impl Into<String>) -> Self {
        Self::new("API_ERROR", message)
    }

    pub fn timeout(message: impl Into<String>) -> Self {
        Self::new("TIMEOUT", message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("INTERNAL_ERROR", message)
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn cause(&self) -> Option<&str> {
        self.cause.as_deref()
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for Failure {}

/// Wire envelope for a tool call's outcome. The `success` flag and the
/// data/error mutual exclusion invariant are maintained by the constructors
/// (`ok`, `error`, `from_failure`, `from_anyhow`); fields are private so
/// external callers cannot build an illegal combination.
#[derive(Debug, Clone, Serialize)]
pub struct ToolResult<T> {
    success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Failure>,
}

impl<T: Serialize> ToolResult<T> {
    pub fn ok(data: T) -> Self {
        Self {
            success: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn error(code: &str, message: &str) -> ToolResult<()> {
        ToolResult {
            success: false,
            data: None,
            error: Some(Failure::new(code, message)),
        }
    }

    pub fn from_failure(failure: Failure) -> ToolResult<()> {
        ToolResult {
            success: false,
            data: None,
            error: Some(failure),
        }
    }

    pub fn from_anyhow(err: anyhow::Error) -> ToolResult<()> {
        ToolResult {
            success: false,
            data: None,
            error: Some(Failure::internal(err.to_string())),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| {
            r#"{"success":false,"error":{"code":"SERIALIZATION_ERROR","message":"Failed to serialize result"}}"#.to_string()
        })
    }

    pub fn success(&self) -> bool {
        self.success
    }

    pub fn data(&self) -> Option<&T> {
        self.data.as_ref()
    }

    pub fn failure(&self) -> Option<&Failure> {
        self.error.as_ref()
    }
}
