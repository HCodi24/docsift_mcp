//! Giao thức MCP: vòng đọc/ghi stdio, JSON-RPC, đăng ký công cụ.
//! Không biết gì về PDF hay dạng file cụ thể.
mod server;
#[cfg(test)]
mod tests;

pub use server::serve;

use base64::Engine;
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
    /// Ảnh thô; giao thức tự mã hóa base64 khi gửi.
    Image {
        bytes: Vec<u8>,
        mime: &'static str,
    },
}

impl Content {
    fn to_json(&self) -> Value {
        match self {
            Content::Text(text) => json!({"type": "text", "text": text}),
            Content::Image { bytes, mime } => {
                json!({"type": "image", "data": base64::engine::general_purpose::STANDARD.encode(bytes), "mimeType": mime})
            }
        }
    }
}

/// App gọi cắt kết quả chữ ở 20.000 ký tự mà AI không hay biết; tự cắt trước và nói rõ.
const MAX_TEXT_CHARS: usize = 19_800;

fn capped(mut text: String) -> String {
    if let Some((at, _)) = text.char_indices().nth(MAX_TEXT_CHARS) {
        text.truncate(at);
        text.push_str("\n[cut: output too long; ask for less (fewer pages or hits, or use search)]");
    }
    text
}

pub struct ToolOutput {
    pub content: Vec<Content>,
    pub is_error: bool,
}

impl ToolOutput {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            content: vec![Content::Text(capped(text.into()))],
            is_error: false,
        }
    }

    /// Lỗi của công cụ: AI đọc được và tự xử lý, khác với lỗi giao thức.
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            content: vec![Content::Text(text.into())],
            is_error: true,
        }
    }
}

pub trait Tool {
    fn spec(&self) -> ToolSpec;
    fn call(&self, args: &Value) -> ToolOutput;
}
