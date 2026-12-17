//! Ảnh nhúng trong file nén kiểu Office (Word, PowerPoint): xem (`render`) và lưu ra file (`export_images`),
//! đúng byte đã lưu trong file.
use crate::{formats::ImageReport, model::Rendered};
use std::{collections::HashSet, fs::File, fs::OpenOptions, io::Cursor, io::Read, io::Write, path::Path};

/// Trần khi giải nén một ảnh, chặn file nén độc.
const MAX_PICTURE: u64 = 64 * 1024 * 1024;

/// `images`: theo số thứ tự (ảnh 1 là phần tử đầu), mỗi ảnh là (phần chứa nó, tên tệp trong file nén).
pub fn view(path: &Path, images: &[(usize, String)], number: usize, target: u32) -> Result<Rendered, String> {
    let total = images.len();
    let (_, name) = number
        .checked_sub(1)
        .and_then(|i| images.get(i))
        .ok_or(format!("Image {number} does not exist, file has {total} images"))?;
    let data = entry(&mut open(path)?, name)?;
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

pub fn export(path: &Path, images: &[(usize, String)], parts: usize, ranges: &[(usize, usize)], dir: &Path) -> Result<ImageReport, String> {
    if let Some((from, _)) = ranges.iter().find(|r| r.0 > parts) {
        return Err(format!("Part {from} does not exist, file has {parts} parts"));
    }
    let mut zip = open(path)?;
    let mut report = ImageReport::default();
    let mut seen = HashSet::new();
    let mut last = (0, 0);
    for (part, name) in images {
        if !ranges.iter().any(|r| (r.0..=r.1).contains(part)) {
            continue;
        }
        if !seen.insert(name) {
            report.repeated += 1;
            continue;
        }
        let Ok(data) = entry(&mut zip, name) else {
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

type Zip = zip::ZipArchive<File>;

fn open(path: &Path) -> Result<Zip, String> {
    let bad = |e: &dyn std::fmt::Display| format!("Cannot open file (damaged, password-protected, or not an Office file): {e}");
    zip::ZipArchive::new(File::open(path).map_err(|e| bad(&e))?).map_err(|e| bad(&e))
}

fn entry(zip: &mut Zip, name: &str) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    zip.by_name(name)
        .map_err(|e| e.to_string())?
        .take(MAX_PICTURE)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    Ok(data)
}

/// Đuôi file lấy từ tên trong file nén, chỉ giữ chữ và số (tên đó không đáng tin).
fn extension(name: &str) -> String {
    let ext: String = name.rsplit('.').next().unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).take(5).collect();
    if ext.is_empty() { "bin".to_owned() } else { ext.to_ascii_lowercase() }
}
