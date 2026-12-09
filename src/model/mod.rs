//! Kiểu dùng chung giữa các dạng file và công cụ: trang, khối, vùng, dòng mục lục.

/// Thông tin tổng quan của một tài liệu, mọi dạng file đều điền được.
pub struct DocInfo {
    pub format: &'static str,
    pub bytes: u64,
    pub pages: usize,
    pub title: Option<String>,
    /// Khổ giấy (rộng x cao, mm) và số trang có khổ đó, nhiều nhất trước.
    pub sizes: Vec<(String, usize)>,
    pub outline: Vec<OutlineEntry>,
    /// Mục lục dài hơn giới hạn nên đã bị cắt.
    pub outline_cut: bool,
}

pub struct OutlineEntry {
    pub level: usize,
    pub title: String,
    /// Số trang tính từ 1.
    pub page: Option<usize>,
}
