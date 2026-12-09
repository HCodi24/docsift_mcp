//! Mỗi dạng file một thư mục con. Thêm dạng mới = thêm thư mục, không sửa `mcp` hay `tools`.
mod pdf;

use crate::model::{DocInfo, Region, Rendered};
use std::path::Path;

/// Dựng ảnh một trang (số trang tính từ 1) hoặc một vùng của nó; cạnh dài của ảnh khoảng `target` điểm ảnh.
pub fn render(path: &Path, page: usize, region: Region, target: u32) -> Result<Rendered, String> {
    match extension(path).as_deref() {
        Some("pdf") => pdf::render(path, page, region, target),
        Some(other) => Err(format!("Chưa hỗ trợ dạng .{other}")),
        None => Err("File không có đuôi, không biết là dạng nào".into()),
    }
}

fn extension(path: &Path) -> Option<String> {
    path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase)
}

/// Thông tin tổng quan, chọn dạng file theo đuôi.
// shortcut: gọi thẳng từng dạng bằng `match`; đổi sang trait chung khi có dạng thứ hai.
pub fn info(path: &Path, bytes: u64) -> Result<DocInfo, String> {
    match extension(path).as_deref() {
        Some("pdf") => pdf::info(path, bytes),
        Some(other) => Err(format!("Chưa hỗ trợ dạng .{other}")),
        None => Err("File không có đuôi, không biết là dạng nào".into()),
    }
}
