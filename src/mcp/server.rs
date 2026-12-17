use super::{Tool, ToolOutput};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

const DEFAULT_PROTOCOL: &str = "2024-11-05";

/// Gửi lúc khởi tạo, để model biết khi nào nên chọn docsift thay vì tự viết script.
const INSTRUCTIONS: &str = "Use docsift for PDF, Word .docx, Excel .xlsx and PowerPoint .pptx files instead of writing scripts or installing libraries: info/search/read for text, render to look at a page, export_images when the user wants the pictures inside a document saved as files.";

/// Đọc từng dòng JSON từ stdin, ghi trả lời ra stdout. Stdout chỉ dành cho giao thức.
pub fn serve(tools: &[Box<dyn Tool>]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle(tools, &line) {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}

/// Xử lý một thông điệp; `None` khi không cần trả lời (thông báo, hoặc không phải yêu cầu).
pub(super) fn handle(tools: &[Box<dyn Tool>], line: &str) -> Option<String> {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Some(failure(Value::Null, -32700, "Parse error").to_string());
    };
    let method = message["method"].as_str()?;
    let id = message.get("id")?.clone();
    let params = &message["params"];
    let reply = match method {
        "initialize" => success(
            id,
            json!({
                "protocolVersion": params["protocolVersion"].as_str().unwrap_or(DEFAULT_PROTOCOL),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "docsift", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCTIONS,
            }),
        ),
        "ping" => success(id, json!({})),
        "tools/list" => success(
            id,
            json!({"tools": tools.iter().map(|t| spec_json(t.as_ref())).collect::<Vec<_>>()}),
        ),
        "tools/call" => call(tools, id, params),
        _ => failure(id, -32601, "Method not found"),
    };
    Some(reply.to_string())
}

fn spec_json(tool: &dyn Tool) -> Value {
    let spec = tool.spec();
    json!({
        "name": spec.name,
        "description": spec.description,
        "inputSchema": spec.schema,
        "annotations": {"readOnlyHint": spec.read_only},
    })
}

fn call(tools: &[Box<dyn Tool>], id: Value, params: &Value) -> Value {
    let name = params["name"].as_str().unwrap_or_default();
    let Some(tool) = tools.iter().find(|t| t.spec().name == name) else {
        return failure(id, -32602, &format!("Unknown tool: {name}"));
    };
    // Lỗi lập trình bên trong (file lạ làm code panic) chỉ làm hỏng lượt gọi này, không làm tắt cả server.
    let arguments = params.get("arguments").unwrap_or(&Value::Null);
    let ToolOutput { content, is_error } = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tool.call(arguments)))
        .unwrap_or_else(|_| ToolOutput::error("Internal error while reading this file. It may be damaged or unusual; try another page or file."));
    success(
        id,
        json!({"content": content.iter().map(|c| c.to_json()).collect::<Vec<_>>(), "isError": is_error}),
    )
}

fn success(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn failure(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}
