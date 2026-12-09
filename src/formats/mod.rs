//! Mỗi dạng file một thư mục con. Thêm dạng mới = thêm thư mục, không sửa `mcp` hay `tools`.
mod pdf;

use crate::model::{DocInfo, Hit, PageText, Region, Rendered};
use std::path::Path;

/// Dựng ảnh một trang (số trang tính từ 1) hoặc một vùng của nó; cạnh dài của ảnh khoảng `target` điểm ảnh.
pub fn render(path: &Path, page: usize, region: Region, target: u32) -> Result<Rendered, String> {
    match extension(path).as_deref() {
        Some("pdf") => pdf::render(path, page, region, target),
        Some(other) => Err(format!("Unsupported format .{other}")),
        None => Err("File has no extension, cannot tell its format".into()),
    }
}

fn extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
}

/// Thông tin tổng quan, chọn dạng file theo đuôi.
// shortcut: gọi thẳng từng dạng bằng `match`; đổi sang trait chung khi có dạng thứ hai.
pub fn info(path: &Path, bytes: u64) -> Result<DocInfo, String> {
    match extension(path).as_deref() {
        Some("pdf") => pdf::info(path, bytes),
        Some(other) => Err(format!("Unsupported format .{other}")),
        None => Err("File has no extension, cannot tell its format".into()),
    }
}

/// Chữ của các trang `from..=to` (tính từ 1), kèm loại từng trang; trả thêm tổng số trang.
/// `by_rows`: ghép theo hàng, cột cách bằng " | " (cho bảng).
pub fn read(
    path: &Path,
    from: usize,
    to: usize,
    by_rows: bool,
) -> Result<(Vec<PageText>, usize), String> {
    match extension(path).as_deref() {
        Some("pdf") => pdf::read(path, from, to, by_rows),
        Some(other) => Err(format!("Unsupported format .{other}")),
        None => Err("File has no extension, cannot tell its format".into()),
    }
}

/// Tìm `query` trong cả file (không phân biệt hoa thường); trả kết quả, tổng số trang, và cờ "còn nữa".
pub fn search(
    path: &Path,
    query: &str,
    max_hits: usize,
) -> Result<(Vec<Hit>, usize, bool), String> {
    match extension(path).as_deref() {
        Some("pdf") => pdf::search(path, query, max_hits),
        Some(other) => Err(format!("Unsupported format .{other}")),
        None => Err("File has no extension, cannot tell its format".into()),
    }
}
