//! Ảnh nhúng trong Word: xem (`render`) và lưu ra file (`export_images`), đúng byte đã lưu trong file.
use super::{load, open, read_entry};
use crate::{formats::ImageReport, model::Rendered};
use std::{collections::HashSet, fs::OpenOptions, io::Cursor, io::Write, path::Path};

/// Ảnh số `number` (đánh số như `[image N]` trong `read`) thành PNG, cạnh dài tối đa `target`.
pub fn view(path: &Path, number: usize, target: u32) -> Result<Rendered, String> {
    let content = load(path)?;
    let total = content.images.len();
    let (_, name) = number
        .checked_sub(1)
        .and_then(|i| content.images.get(i))
        .ok_or(format!("Image {number} does not exist, file has {total} images"))?;
    let data = read_entry(&mut open(path)?, name)?;
    let picture = image::load_from_memory(&data).map_err(|_| {
        format!("Image {number} ({}) cannot be shown (vector or unknown format); export_images saves it as a file", extension(name))
    })?;
    let picture = if picture.width().max(picture.height()) > target {
        picture.thumbnail(target, target)
    } else {
        picture
    };
    let mut png = Vec::new();
    picture
        .to_rgba8()
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("PNG encoding failed: {e}"))?;
    Ok(Rendered { png, width: picture.width(), height: picture.height(), pages: total })
}

pub fn export(path: &Path, ranges: &[(usize, usize)], dir: &Path) -> Result<ImageReport, String> {
    let content = load(path)?;
    let total = content.parts.len();
    if let Some((from, _)) = ranges.iter().find(|r| r.0 > total) {
        return Err(format!("Part {from} does not exist, file has {total} parts"));
    }
    let mut zip = open(path)?;
    let mut report = ImageReport::default();
    let mut seen = HashSet::new();
    let mut last = (0, 0);
    for (part, name) in &content.images {
        if !ranges.iter().any(|r| (r.0..=r.1).contains(part)) {
            continue;
        }
        if !seen.insert(name) {
            report.repeated += 1;
            continue;
        }
        let Ok(data) = read_entry(&mut zip, name) else {
            report.failed += 1;
            continue;
        };
        last = (*part, if last.0 == *part { last.1 + 1 } else { 1 });
        let file = format!("p{part:03}-{}.{}", last.1, extension(name));
        // create_new: không bao giờ ghi đè file đã có.
        match OpenOptions::new().write(true).create_new(true).open(dir.join(&file)) {
            Ok(mut out) => {
                out.write_all(&data).map_err(|e| format!("Cannot write {file}: {e}"))?;
                report.saved.push(format!("{file} {} KB", data.len().div_ceil(1024)));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => report.existing += 1,
            Err(e) => return Err(format!("Cannot write {file}: {e}")),
        }
    }
    Ok(report)
}

/// Đuôi file lấy từ tên trong file nén, chỉ giữ chữ và số (tên đó không đáng tin).
fn extension(name: &str) -> String {
    let ext: String = name.rsplit('.').next().unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).take(5).collect();
    if ext.is_empty() { "bin".to_owned() } else { ext.to_ascii_lowercase() }
}
