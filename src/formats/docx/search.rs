//! Tìm chữ: phần chứa dòng khớp và chính dòng đó.
use super::load;
use crate::{formats::parts, model::Hit};
use std::path::Path;

pub fn search(path: &Path, query: &str, max_hits: usize) -> Result<(Vec<Hit>, usize, bool), String> {
    parts::search(&load(path)?.parts, query, max_hits)
}
