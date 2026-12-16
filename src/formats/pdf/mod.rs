//! Dạng PDF: mở file, dựng ảnh (sau: phân loại trang, chữ, bảng).
//! Không biết gì về MCP.
mod classify;
mod layout;
mod library;
mod read;
mod render;
mod search;
mod sheets;
mod view;
mod images;
pub use images::{export as export_images, Report as ImageReport};
mod vni;
pub(crate) use vni::from_symbol;

pub use read::read;
pub use render::render;
pub use search::search;

use crate::model::{kind_runs, DocInfo, OutlineEntry};
use pdfium_render::prelude::*;
use std::{collections::HashMap, path::Path};

const MAX_OUTLINE: usize = 300;
const MAX_DEPTH: usize = 8;

pub fn info(path: &Path, bytes: u64) -> Result<DocInfo, String> {
    let pdfium = library::pdfium()?;
    let document = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| format!("Cannot open PDF (password needed or file damaged): {e}"))?;
    let pages = document.pages();

    let mut sizes: HashMap<String, usize> = HashMap::new();
    for index in 0..pages.len() {
        if let Ok(rect) = pages.page_size(index) {
            let key = format!(
                "{:.0}x{:.0} mm",
                rect.width().to_mm(),
                rect.height().to_mm()
            );
            *sizes.entry(key).or_default() += 1;
        }
    }
    let mut sizes: Vec<_> = sizes.into_iter().collect();
    sizes.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let title = document
        .metadata()
        .get(PdfDocumentMetadataTagType::Title)
        .map(|tag| tag.value().trim().to_owned())
        .filter(|text| !text.is_empty());

    let mut outline = Vec::new();
    let mut cut = false;
    let mut next = document.bookmarks().root();
    while let Some(bookmark) = next {
        cut |= walk(&bookmark, 0, &mut outline);
        next = bookmark.next_sibling();
    }

    // DOCSIFT_TRACE=1 in số đo từng trang ra stderr để chỉnh ngưỡng phân loại (stdout dành cho giao thức).
    let trace = std::env::var_os("DOCSIFT_TRACE").is_some();
    let mut kinds = Vec::new();
    let mut corners = Vec::new();
    for index in 0..pages.len() {
        let Ok(page) = pages.get(index) else {
            kinds.push(crate::model::PageKind::Unreadable);
            continue;
        };
        let features = classify::features(&page);
        let kind = classify::classify(&features);
        if trace {
            eprintln!("trang {} {:?} -> {}", index + 1, features, kind.label());
        }
        if kind == crate::model::PageKind::Drawing {
            let corner = page.text().map(|t| vni::text_in(&t, Some(read::title_block(&page)))).unwrap_or_default();
            corners.push((index as usize + 1, corner));
        }
        kinds.push(kind);
    }

    let mut sheets = sheets::find(&corners);
    sheets::name_from_outline(&mut sheets, &outline);

    Ok(DocInfo {
        format: "PDF",
        bytes,
        pages: pages.len() as usize,
        title,
        sizes,
        outline,
        outline_cut: cut,
        kinds: kind_runs(&kinds),
        sheets,
    })
}

/// Thêm một mục và các mục con; `true` khi chạm giới hạn. Giới hạn chặn cả mục lục lặp vòng của file xấu.
fn walk(bookmark: &PdfBookmark, level: usize, out: &mut Vec<OutlineEntry>) -> bool {
    if out.len() >= MAX_OUTLINE {
        return true;
    }
    let page = bookmark
        .destination()
        .and_then(|d| d.page_index().ok())
        .map(|index| index as usize + 1);
    out.push(OutlineEntry {
        level,
        title: bookmark.title().unwrap_or_default().trim().to_owned(),
        page,
    });
    if level + 1 >= MAX_DEPTH {
        return bookmark.first_child().is_some();
    }
    let mut cut = false;
    let mut child = bookmark.first_child();
    while let Some(item) = child {
        cut |= walk(&item, level + 1, out);
        if out.len() >= MAX_OUTLINE {
            return true;
        }
        child = item.next_sibling();
    }
    cut
}
