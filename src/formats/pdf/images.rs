//! Lưu ảnh gốc nhúng trong PDF ra đĩa để dùng lại: đúng độ phân giải trong file, không dính chữ hay nét đè.
// shortcut: không áp mặt nạ trong suốt, không lật gương, chỉ xoay theo bội 90°; một hình bị cắt dải thì ra từng dải.
use super::library;
use pdfium_render::prelude::*;
use std::{
    collections::hash_map::DefaultHasher, collections::HashSet, fs::OpenOptions, hash::Hash,
    hash::Hasher, io::Write, path::Path,
};

/// Ảnh có cạnh nhỏ hơn ngần này (điểm ảnh) là icon, gạch nền: bỏ.
const MIN_SIDE: u32 = 64;
const MAX_FILES: usize = 200;

#[derive(Default)]
pub struct Report {
    /// Một dòng cho mỗi file đã ghi.
    pub saved: Vec<String>,
    pub small: usize,
    pub repeated: usize,
    pub existing: usize,
    pub failed: usize,
    pub full: bool,
}

pub fn export(path: &Path, ranges: &[(usize, usize)], dir: &Path) -> Result<Report, String> {
    let pdfium = library::pdfium()?;
    let document = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| format!("Cannot open PDF (password needed or file damaged): {e}"))?;
    let pages = document.pages();
    let total = pages.len() as usize;
    let mut job = Job { dir, page_turn: 0, seen: HashSet::new(), report: Report::default() };
    for &(from, to) in ranges {
        if from > total {
            return Err(format!("Page {from} does not exist, file has {total} pages"));
        }
        for number in from..=to.min(total) {
            let page = pages
                .get((number - 1) as PdfPageIndex)
                .map_err(|e| format!("Cannot open page {number}: {e}"))?;
            let mut index = 0;
            job.page_turn = match page.rotation() {
                Ok(PdfPageRenderRotation::Degrees90) => 1,
                Ok(PdfPageRenderRotation::Degrees180) => 2,
                Ok(PdfPageRenderRotation::Degrees270) => 3,
                _ => 0,
            };
            for object in page.objects().iter() {
                job.visit(&object, number, &mut index, 0)?;
            }
        }
    }
    Ok(job.report)
}

struct Job<'a> {
    dir: &'a Path,
    /// Số lần 90° (theo chiều kim đồng hồ) mà trang được xoay khi hiển thị.
    page_turn: u8,
    seen: HashSet<u64>,
    report: Report,
}

impl Job<'_> {
    fn visit(&mut self, object: &PdfPageObject, page: usize, index: &mut usize, depth: usize) -> Result<(), String> {
        // Ảnh có thể nằm trong nhóm (form XObject) lồng nhau.
        if let Some(form) = object.as_x_object_form_object() {
            if depth < 5 {
                for i in 0..form.len() {
                    if let Ok(child) = form.get(i) {
                        self.visit(&child, page, index, depth + 1)?;
                    }
                }
            }
            return Ok(());
        }
        let Some(image) = object.as_image_object() else { return Ok(()) };
        let (Ok(width), Ok(height), Ok(raw)) = (image.width(), image.height(), image.get_raw_image_data()) else {
            self.report.failed += 1;
            return Ok(());
        };
        let (width, height) = (width as u32, height as u32);
        if width.min(height) < MIN_SIDE {
            self.report.small += 1;
            return Ok(());
        }
        let mut hasher = DefaultHasher::new();
        (width, height, &raw).hash(&mut hasher);
        if !self.seen.insert(hasher.finish()) {
            self.report.repeated += 1;
            return Ok(());
        }
        if self.report.saved.len() >= MAX_FILES {
            self.report.full = true;
            return Ok(());
        }
        let turn = object.matrix().map_or(0, |m| quarter_turns(m.a(), m.b(), self.page_turn));
        let mut note = String::new();
        let (mut width, mut height) = (width, height);
        let filters: Vec<String> = image.filters().iter().map(|f| f.name().to_owned()).collect();
        // JPEG và JPEG 2000 chép nguyên từng byte; loại khác giải nén rồi ghi PNG (không mất nét).
        let (extension, data) = match filters.as_slice() {
            // chép nguyên byte thì không xoay được (nén lại sẽ giảm chất lượng): chỉ ghi chú
            [f] if f == "DCTDecode" || f == "JPXDecode" => {
                if turn != 0 {
                    note = format!(" (shown on the page turned {}° clockwise)", u16::from(turn) * 90);
                }
                (if f == "DCTDecode" { "jpg" } else { "jp2" }, raw)
            }
            _ => {
                let mut png = Vec::new();
                let decoded = image.get_raw_image().ok().map(|i| match turn {
                    1 => i.rotate90(),
                    2 => i.rotate180(),
                    3 => i.rotate270(),
                    _ => i,
                });
                if let Some(i) = &decoded {
                    (width, height) = (i.width(), i.height());
                }
                let decoded = decoded.filter(|i| {
                    i.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).is_ok()
                });
                if decoded.is_none() {
                    self.report.failed += 1;
                    return Ok(());
                }
                ("png", png)
            }
        };
        *index += 1;
        let name = format!("p{page:03}-{index}.{extension}");
        // create_new: không bao giờ ghi đè file đã có.
        match OpenOptions::new().write(true).create_new(true).open(self.dir.join(&name)) {
            Ok(mut file) => {
                file.write_all(&data).map_err(|e| format!("Cannot write {name}: {e}"))?;
                self.report.saved.push(format!("{name} {width}x{height} {} KB{note}", data.len().div_ceil(1024)));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => self.report.existing += 1,
            Err(e) => return Err(format!("Cannot write {name}: {e}")),
        }
        Ok(())
    }
}

/// Số lần 90° theo chiều kim đồng hồ cần xoay ảnh để giống trên trang. `(a, b)`: hướng cạnh ngang của ảnh
/// trong hệ tọa độ PDF (y hướng lên).
fn quarter_turns(a: f32, b: f32, page_turn: u8) -> u8 {
    let counter_clockwise = (b.atan2(a).to_degrees() / 90.0).round() as i32;
    (i32::from(page_turn) - counter_clockwise).rem_euclid(4) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_turned_like_the_page_shows_them() {
        assert_eq!(quarter_turns(100.0, 0.0, 0), 0);
        // đặt quay ngược chiều kim đồng hồ 90°: phải xoay file 270° theo chiều kim đồng hồ
        assert_eq!(quarter_turns(0.0, 100.0, 0), 3);
        assert_eq!(quarter_turns(0.0, -100.0, 0), 1);
        // trang xoay 90° bù đúng cho ảnh đặt quay 90°
        assert_eq!(quarter_turns(0.0, 100.0, 1), 0);
    }
}
