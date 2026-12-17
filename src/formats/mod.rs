//! Mỗi dạng file một thư mục con. Thêm dạng mới = thêm thư mục, không sửa `mcp` hay `tools`.
mod docx;
mod parts;
mod pdf;
mod pictures;
mod pptx;
mod xlsx;

use crate::model::{DocInfo, Hit, PageText, Region, Rendered};
pub use pdf::ImageReport;
use std::path::Path;

/// Dựng ảnh một trang (số trang tính từ 1) hoặc một vùng của nó; cạnh dài của ảnh khoảng `target` điểm ảnh.
pub fn render(path: &Path, page: usize, region: Region, target: u32) -> Result<Rendered, String> {
    match extension(path).as_deref() {
        Some("pdf") => pdf::render(path, page, region, target),
        Some("docx") => Err("Word files have no page images: use read, and render with image=N for a picture".into()),
        Some("xlsx") => Err("Excel files have no page images: use read".into()),
        Some("pptx") => Err("PowerPoint files have no slide images: use read, and render with image=N for a picture".into()),
        Some(other) => Err(format!("Unsupported format .{other}")),
        None => Err("File has no extension, cannot tell its format".into()),
    }
}

/// Ảnh nhúng số `number` của file Word (PDF thì dùng `render` theo vùng).
pub fn embedded_image(path: &Path, number: usize, target: u32) -> Result<Rendered, String> {
    match extension(path).as_deref() {
        Some("docx") => docx::view(path, number, target),
        Some("pptx") => pptx::view(path, number, target),
        _ => Err("image= is only for Word .docx and PowerPoint .pptx; for PDF use page and region".into()),
    }
}

/// Lưu ảnh gốc nhúng trong các trang vào `dir`.
pub fn export_images(path: &Path, ranges: &[(usize, usize)], dir: &Path) -> Result<ImageReport, String> {
    match extension(path).as_deref() {
        Some("pdf") => pdf::export_images(path, ranges, dir),
        Some("docx") => docx::export(path, ranges, dir),
        Some("pptx") => pptx::export(path, ranges, dir),
        _ => Err("Pictures can only be exported from PDF, .docx or .pptx".into()),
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
        Some("docx") => docx::info(path, bytes),
        Some("xlsx") => xlsx::info(path, bytes),
        Some("pptx") => pptx::info(path, bytes),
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
        // bảng Word đã ra theo hàng sẵn
        Some("docx") => docx::read(path, from, to),
        Some("xlsx") => xlsx::read(path, from, to),
        Some("pptx") => pptx::read(path, from, to),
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
        Some("docx") => docx::search(path, query, max_hits),
        Some("xlsx") => xlsx::search(path, query, max_hits),
        Some("pptx") => pptx::search(path, query, max_hits),
        Some(other) => Err(format!("Unsupported format .{other}")),
        None => Err("File has no extension, cannot tell its format".into()),
    }
}
