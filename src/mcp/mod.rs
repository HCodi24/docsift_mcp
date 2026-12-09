//! Giao thức MCP: vòng đọc/ghi stdio, JSON-RPC, đăng ký công cụ.
//! Không biết gì về PDF hay dạng file cụ thể.
mod server;
#[cfg(test)]
mod tests;

pub use server::serve;

use serde_json::{json, Value};

/// Mô tả một công cụ như AI nhìn thấy.
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// JSON Schema của tham số.
    pub schema: Value,
    /// App chỉ cho dùng ở chế độ chỉ đọc khi công cụ khai `readOnlyHint`.
    pub read_only: bool,
}

pub enum Content {
    Text(String),
}

impl Content {
    fn to_json(&self) -> Value {
        match self {
            Content::Text(text) => json!({"type": "text", "text": text}),
        }
    }
}

pub struct ToolOutput {
    pub content: Vec<Content>,
    pub is_error: bool,
}

impl ToolOutput {
    pub fn text(text: impl Into<String>) -> Self {
        Self { content: vec![Content::Text(text.into())], is_error: false }
    }

    /// Lỗi của công cụ: AI đọc được và tự xử lý, khác với lỗi giao thức.
    pub fn error(text: impl Into<String>) -> Self {
        Self { content: vec![Content::Text(text.into())], is_error: true }
    }
}

pub trait Tool {
    fn spec(&self) -> ToolSpec;
    fn call(&self, args: &Value) -> ToolOutput;
}
