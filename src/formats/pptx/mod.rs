//! PowerPoint `.pptx`: mỗi slide là một "trang" thật, theo thứ tự trình chiếu. Chữ, bảng, ghi chú của người nói
//! và công thức lấy thẳng từ XML; ảnh để lại dấu `[image N]`; biểu đồ và sơ đồ chỉ để lại dấu.
mod parse;

use crate::{formats::{parts, pictures, ImageReport}, model::{DocInfo, Hit, PageText, Rendered}};
use parse::load;
use std::path::Path;

pub fn info(path: &Path, bytes: u64) -> Result<DocInfo, String> {
    let content = load(path)?;
    Ok(DocInfo {
        format: "PPTX",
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

pub fn search(path: &Path, query: &str, max_hits: usize) -> Result<(Vec<Hit>, usize, bool), String> {
    parts::search(&load(path)?.parts, query, max_hits)
}

pub fn view(path: &Path, number: usize, target: u32) -> Result<Rendered, String> {
    pictures::view(path, &load(path)?.images, number, target)
}

pub fn export(path: &Path, ranges: &[(usize, usize)], dir: &Path) -> Result<ImageReport, String> {
    let content = load(path)?;
    pictures::export(path, &content.images, content.parts.len(), ranges, dir)
}
