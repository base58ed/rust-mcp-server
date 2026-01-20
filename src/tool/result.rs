use rmcp::model::{CallToolResult, Content};
use serde::Serialize;

use crate::common::ToolResult;

pub struct ToolCallResult;

impl ToolCallResult {
    pub fn success<T: Serialize>(data: T) -> CallToolResult {
        let result = ToolResult::ok(data);
        let json = result.to_json();
        CallToolResult::success(vec![Content::text(json)])
    }

    pub fn error(code: &str, message: &str) -> CallToolResult {
        let result = ToolResult::<()>::error(code, message);
        let json = result.to_json();
        CallToolResult::success(vec![Content::text(json)])
    }

    pub fn from_anyhow(err: anyhow::Error) -> CallToolResult {
        let result = ToolResult::<()>::from_anyhow(err);
        let json = result.to_json();
        CallToolResult::success(vec![Content::text(json)])
    }
}
