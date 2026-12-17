//! Excel `.xlsx`: mỗi sheet thành các "trang" gồm một khối hàng, mỗi hàng một dòng `số hàng: ô | ô | ô`.
//! Ô công thức đọc giá trị đã tính sẵn trong file. Không đọc biểu đồ, ảnh, ghi chú.
mod parse;

use crate::{formats::parts, model::{DocInfo, PageText}};
use parse::load;
use std::path::Path;

pub fn info(path: &Path, bytes: u64) -> Result<DocInfo, String> {
    let content = load(path)?;
    Ok(DocInfo {
        format: "XLSX",
        bytes,
        pages: content.parts.len(),
        title: None,
        sizes: Vec::new(),
        outline: content.outline,
        outline_cut: false,
        kinds: Vec::new(),
        sheets: Vec::new(),
    })
}

pub fn read(path: &Path, from: usize, to: usize) -> Result<(Vec<PageText>, usize), String> {
    parts::read(&load(path)?.parts, from, to)
}

pub fn search(path: &Path, query: &str, max_hits: usize) -> Result<(Vec<crate::model::Hit>, usize, bool), String> {
    parts::search(&load(path)?.parts, query, max_hits)
}
