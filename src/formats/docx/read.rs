//! Lấy chữ của các phần.
use super::load;
use crate::model::{PageKind, PageText};
use std::path::Path;

pub fn read(path: &Path, from: usize, to: usize) -> Result<(Vec<PageText>, usize), String> {
    let parts = load(path)?.parts;
    let total = parts.len();
    if from == 0 || from > total {
        return Err(format!("Part {from} does not exist, file has {total} parts"));
    }
    let pages = (from..=to.min(total))
        .map(|n| PageText {
            page: n,
            kind: PageKind::Text,
            text: parts[n - 1].clone(),
            corner: String::new(),
            images: Vec::new(),
            formulas: false,
        })
        .collect();
    Ok((pages, total))
}
