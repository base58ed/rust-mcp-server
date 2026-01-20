use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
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
        Self::new("VALIDATION_ERROR", message)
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
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for Failure {}

#[derive(Debug, Clone, Serialize)]
pub struct ErrorInfo {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
}

impl From<Failure> for ErrorInfo {
    fn from(f: Failure) -> Self {
        Self {
            code: f.code,
            message: f.message,
            cause: f.cause,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolResult<T> {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorInfo>,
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
            error: Some(ErrorInfo {
                code: code.to_string(),
                message: message.to_string(),
                cause: None,
            }),
        }
    }

    pub fn from_failure(failure: Failure) -> ToolResult<()> {
        ToolResult {
            success: false,
            data: None,
            error: Some(failure.into()),
        }
    }

    pub fn from_anyhow(err: anyhow::Error) -> ToolResult<()> {
        let message = err.to_string();
        let cause = err.source().map(|e| e.to_string());
        ToolResult {
            success: false,
            data: None,
            error: Some(ErrorInfo {
                code: "ERROR".to_string(),
                message,
                cause,
            }),
        }
    }
}

impl<T: Serialize> ToolResult<T> {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| r#"{"success":false,"error":{"code":"SERIALIZATION_ERROR","message":"Failed to serialize result"}}"#.to_string())
    }
}
