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

/// Một vùng trên trang, tính theo tỷ lệ 0..1 từ góc trên bên trái.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Region {
    pub const WHOLE: Region = Region { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0 };
}

/// Ảnh PNG đã dựng.
pub struct Rendered {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub pages: usize,
}

pub struct OutlineEntry {
    pub level: usize,
    pub title: String,
    /// Số trang tính từ 1.
    pub page: Option<usize>,
}
