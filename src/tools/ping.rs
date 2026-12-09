//! Công cụ thử để kiểm tra đường ống MCP; bỏ đi khi đã có công cụ thật.
use crate::mcp::{Tool, ToolOutput, ToolSpec};
use serde_json::{json, Value};

pub struct Ping;

impl Tool for Ping {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "ping",
            description: "Kiểm tra docsift đang chạy. Trả về \"pong\".",
            schema: json!({"type": "object", "properties": {}}),
            read_only: true,
        }
    }

    fn call(&self, _args: &Value) -> ToolOutput {
        ToolOutput::text("pong")
    }
}
