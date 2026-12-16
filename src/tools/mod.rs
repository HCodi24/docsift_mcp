//! Các công cụ MCP, mỗi công cụ một file: `info`, `read`, `render`, `search`, `export_images`.
//! Công cụ làm việc qua giao diện chung của `formats`, không gọi thẳng PDF.
mod export_images;
mod info;
mod read;
mod render;
mod search;

use crate::mcp::Tool;

/// Mọi công cụ server cung cấp. Thêm công cụ mới: tạo file rồi thêm vào đây.
pub fn all() -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(info::Info),
        Box::new(read::Read),
        Box::new(render::Render),
        Box::new(search::Search),
        Box::new(export_images::ExportImages),
    ]
}
