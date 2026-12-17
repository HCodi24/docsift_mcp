//! Ảnh nhúng trong Word: xem (`render`) và lưu ra file (`export_images`).
use super::load;
use crate::{formats::{pictures, ImageReport}, model::Rendered};
use std::path::Path;

/// Ảnh số `number` (đánh số như `[image N]` trong `read`) thành PNG, cạnh dài tối đa `target`.
pub fn view(path: &Path, number: usize, target: u32) -> Result<Rendered, String> {
    pictures::view(path, &load(path)?.images, number, target)
}

pub fn export(path: &Path, ranges: &[(usize, usize)], dir: &Path) -> Result<ImageReport, String> {
    let content = load(path)?;
    pictures::export(path, &content.images, content.parts.len(), ranges, dir)
}
