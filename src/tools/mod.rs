//! Các công cụ MCP, mỗi công cụ một file: `info`, `render` (sau: `search`, `read`).
//! Công cụ làm việc qua giao diện chung của `formats`, không gọi thẳng PDF.
mod info;
mod ping;
mod render;

use crate::mcp::Tool;

/// Mọi công cụ server cung cấp. Thêm công cụ mới: tạo file rồi thêm vào đây.
pub fn all() -> Vec<Box<dyn Tool>> {
    vec![Box::new(ping::Ping), Box::new(info::Info), Box::new(render::Render)]
}
