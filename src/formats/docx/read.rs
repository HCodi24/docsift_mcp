//! Lấy chữ của các phần.
use super::load;
use crate::{formats::parts, model::PageText};
use std::path::Path;

pub fn read(path: &Path, from: usize, to: usize) -> Result<(Vec<PageText>, usize), String> {
    parts::read(&load(path)?.parts, from, to)
}
