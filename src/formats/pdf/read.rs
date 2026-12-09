//! Lấy chữ của các trang và loại từng trang.
use super::{classify, layout, library};
use crate::model::PageText;
use pdfium_render::prelude::*;
use std::path::Path;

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
            page.text().map(|t| t.all()).unwrap_or_default()
        };
        let corner = page
            .text()
            .map(|t| t.inside_rect(title_block(&page)))
            .unwrap_or_default();
        out.push(PageText {
            page: number,
            kind,
            text,
            corner,
        });
    }
    Ok((out, total))
}

/// Góc dưới bên phải: phần tư phải nhất, một phần ba dưới cùng của trang.
// shortcut: theo quy ước khung tên đặt góc dưới phải; bản vẽ đặt chỗ khác thì phải use render.
pub(super) fn title_block(page: &PdfPage) -> PdfRect {
    let (w, h) = (page.width().value, page.height().value);
    PdfRect::new_from_values(0.0, w * 0.78, h * 0.35, w)
}
