//! Lấy chữ của các trang và loại từng trang.
use super::{classify, layout, library, view::View, vni};
use crate::model::{PageText, Region};
use pdfium_render::prelude::*;
use std::path::Path;

/// Ảnh nhỏ hơn phần này của trang coi là logo, dấu: không báo.
const MIN_IMAGE_AREA: f32 = 0.01;

pub fn read(
    path: &Path,
    from: usize,
    to: usize,
    by_rows: bool,
) -> Result<(Vec<PageText>, usize), String> {
    let pdfium = library::pdfium()?;
    let document = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| format!("Cannot open PDF (password needed or file damaged): {e}"))?;
    let pages = document.pages();
    let total = pages.len() as usize;
    if from == 0 || from > total {
        return Err(format!("Page {from} does not exist, file has {total} pages"));
    }
    let mut out = Vec::new();
    for number in from..=to.min(total) {
        let page = pages
            .get((number - 1) as PdfPageIndex)
            .map_err(|e| format!("Cannot open page {number}: {e}"))?;
        let kind = classify::classify(&classify::features(&page));
        let text = if by_rows {
            layout::page_rows(&page)
        } else {
            page.text().map(|t| vni::text_in(&t, None)).unwrap_or_default()
        };
        let corner = page
            .text()
            .map(|t| vni::text_in(&t, Some(title_block(&page))))
            .unwrap_or_default();
        out.push(PageText {
            formulas: has_formulas(&text),
            page: number,
            kind,
            text,
            corner,
            images: images(&page),
        });
    }
    Ok((out, total))
}

/// Có từ vài ký hiệu toán trở lên. Một, hai mũi tên hay dấu ≤ trong văn xuôi không tính.
// shortcut: công thức chỉ gồm chữ và số (phân số trơn) không bị phát hiện; xét thêm vị trí ký tự khi cần.
fn has_formulas(text: &str) -> bool {
    let math = |c: &char| "−=√∫∑∏∞∂∇≤≥≠≈≡∈∉⊂⊆∪∩∅∀∃π→⇒⇔′×÷±".contains(*c) || ('\u{1d400}'..='\u{1d7ff}').contains(c);
    text.chars().filter(math).count() >= 3
}

/// Vùng ảnh trên trang đang hiện.
// shortcut: chỉ ảnh đặt thẳng trên trang; ảnh lồng trong form XObject chưa thấy, duyệt thêm khi gặp file như vậy.
fn images(page: &PdfPage) -> Vec<Region> {
    let view = View::of(page);
    let (w, h) = view.size();
    page.objects()
        .iter()
        .filter(|o| o.object_type() == PdfPageObjectType::Image)
        .filter_map(|o| {
            let b = o.bounds().ok()?;
            let (l, b, r, t) = view.shown((
                b.left().value,
                b.bottom().value,
                b.right().value,
                b.top().value,
            ));
            let region = Region {
                left: (l / w).clamp(0.0, 1.0),
                top: (1.0 - t / h).clamp(0.0, 1.0),
                right: (r / w).clamp(0.0, 1.0),
                bottom: (1.0 - b / h).clamp(0.0, 1.0),
            };
            let area = (region.right - region.left) * (region.bottom - region.top);
            (area >= MIN_IMAGE_AREA).then_some(region)
        })
        .collect()
}

/// Góc dưới bên phải: phần tư phải nhất, một phần ba dưới cùng của trang.
// shortcut: theo quy ước khung tên đặt góc dưới phải; bản vẽ đặt chỗ khác thì phải use render.
pub(super) fn title_block(page: &PdfPage) -> PdfRect {
    let (l, b, r, t) = View::of(page).user(0.78, 0.65, 1.0, 1.0);
    PdfRect::new_from_values(b, l, t, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_flagged_only_with_several_math_signs() {
        assert!(has_formulas("x − 1 = 0, y ≤ 2"));
        assert!(!has_formulas("Xem hình → trang 3, tải ≥ 5 kN"));
    }
}
