//! Mỗi dạng file một thư mục con. Thêm dạng mới = thêm thư mục, không sửa `mcp` hay `tools`.
mod pdf;

use crate::model::DocInfo;
use std::path::Path;

/// Thông tin tổng quan, chọn dạng file theo đuôi.
// shortcut: gọi thẳng từng dạng bằng `match`; đổi sang trait chung khi có dạng thứ hai.
pub fn info(path: &Path, bytes: u64) -> Result<DocInfo, String> {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("pdf") => pdf::info(path, bytes),
        Some(other) => Err(format!("Chưa hỗ trợ dạng .{other}")),
        None => Err("File không có đuôi, không biết là dạng nào".into()),
    }
}
