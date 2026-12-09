//! docsift: MCP server đọc tài liệu cho AI. Chỉ khởi động; mọi việc nằm trong các module.

mod formats;
mod mcp;
mod model;
mod security;
mod tools;

fn main() -> std::io::Result<()> {
    mcp::serve(&tools::all())
}
