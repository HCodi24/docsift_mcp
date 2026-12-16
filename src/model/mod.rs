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
    /// Loại của từng đoạn trang liên tiếp, theo thứ tự trang.
    pub kinds: Vec<KindRun>,
    /// Bản vẽ: trang, mã và tên lấy từ khung tên (rỗng nếu không nhận ra).
    pub sheets: Vec<Sheet>,
}

/// Một bản vẽ trong bảng tra.
pub struct Sheet {
    pub page: usize,
    pub code: String,
    pub name: String,
}

/// Một kết quả tìm kiếm: trang, vùng trên trang (phân số 0..1) và đoạn chữ quanh nó.
#[derive(Debug)]
pub struct Hit {
    pub page: usize,
    pub region: Region,
    pub snippet: String,
}

/// Chữ của một trang, thô (chưa dọn).
#[derive(Debug)]
pub struct PageText {
    pub page: usize,
    pub kind: PageKind,
    pub text: String,
    /// Chữ ở góc dưới bên phải trang: nơi quy ước đặt khung tên của bản vẽ kỹ thuật.
    pub corner: String,
    /// Vùng các ảnh đáng kể trên trang: chữ trong đó không nằm trong `text`.
    pub images: Vec<Region>,
    /// Trang PDF có công thức: chữ không giữ được phân số, số mũ, căn.
    pub formulas: bool,
}

/// Một trang thuộc loại nào, quyết định AI nên đọc chữ hay xem ảnh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    /// Có lớp chữ đáng tin: đọc chữ.
    Text,
    /// Ảnh chụp whole page, gần như không có chữ: cần xem ảnh hoặc OCR.
    Scan,
    /// Rất nhiều nét vẽ (bản vẽ kỹ thuật, bảng lớn): chữ rời rạc, nên xem ảnh vùng.
    Drawing,
    /// Ít chữ, có ảnh hoặc hình vẽ: xem ảnh.
    Figure,
    /// Không có gì đáng kể.
    Blank,
    /// PDFium không mở được trang; vẫn giữ chỗ để số trang sau không lệch.
    Unreadable,
}

impl PageKind {
    pub fn label(self) -> &'static str {
        match self {
            PageKind::Text => "text",
            PageKind::Scan => "scan",
            PageKind::Drawing => "drawing",
            PageKind::Figure => "figure",
            PageKind::Blank => "blank",
            PageKind::Unreadable => "unreadable",
        }
    }
}

/// Các trang `from..=to` (tính từ 1) cùng loại.
#[derive(Debug, PartialEq, Eq)]
pub struct KindRun {
    pub kind: PageKind,
    pub from: usize,
    pub to: usize,
}

/// Gộp loại của từng trang thành các đoạn liên tiếp.
pub fn kind_runs(kinds: &[PageKind]) -> Vec<KindRun> {
    let mut runs: Vec<KindRun> = Vec::new();
    for (index, kind) in kinds.iter().enumerate() {
        match runs.last_mut() {
            Some(run) if run.kind == *kind => run.to = index + 1,
            _ => runs.push(KindRun {
                kind: *kind,
                from: index + 1,
                to: index + 1,
            }),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consecutive_pages_of_one_kind_merge_into_runs() {
        use PageKind::*;
        assert_eq!(
            kind_runs(&[Text, Text, Scan, Text]),
            vec![
                KindRun {
                    kind: Text,
                    from: 1,
                    to: 2
                },
                KindRun {
                    kind: Scan,
                    from: 3,
                    to: 3
                },
                KindRun {
                    kind: Text,
                    from: 4,
                    to: 4
                },
            ]
        );
        assert!(kind_runs(&[]).is_empty());
    }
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
    pub const WHOLE: Region = Region {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };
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
