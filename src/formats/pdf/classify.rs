//! Phân loại trang bằng các số đo chung, không có quy tắc riêng cho một loại file.
use crate::model::PageKind;
use pdfium_render::prelude::*;

/// Dưới mức này coi như trang không có lớp chữ (ký tự không phải khoảng trắng).
const MIN_TEXT_CHARS: usize = 200;
/// Scan thật gần như không có chữ; ảnh nền lớn kèm chữ (slide) thì không phải scan.
const SCAN_MAX_CHARS: usize = 40;
/// Từ ngần này đối tượng vẽ trở lên là trang nhiều nét (bản vẽ, bảng lớn).
const DENSE_OBJECTS: usize = 3000;
/// Ảnh phủ từ ngần này diện tích trang trở lên coi là ảnh chụp whole page.
const SCAN_COVER: f32 = 0.5;
/// Dưới ngần này đối tượng, không có chữ, coi là trang trống.
const BLANK_OBJECTS: usize = 3;

#[derive(Debug)]
pub struct Features {
    pub chars: usize,
    pub objects: usize,
    /// Phần diện tích trang bị ảnh phủ, 0..1 (các ảnh chồng nhau có thể cộng quá, đã chặn ở 1).
    pub image_cover: f32,
}

pub fn classify(f: &Features) -> PageKind {
    if f.objects >= DENSE_OBJECTS {
        PageKind::Drawing
    } else if f.chars >= MIN_TEXT_CHARS {
        PageKind::Text
    } else if f.chars <= SCAN_MAX_CHARS && f.image_cover >= SCAN_COVER {
        PageKind::Scan
    } else if f.objects < BLANK_OBJECTS && f.chars == 0 {
        PageKind::Blank
    } else {
        PageKind::Figure
    }
}

pub fn features(page: &PdfPage) -> Features {
    let objects = page.objects();
    let total = objects.len();
    // Trang dày nét luôn là "drawing" bất kể chữ hay ảnh, nên bỏ qua phần đếm chữ và quét ảnh tốn thời gian.
    if total >= DENSE_OBJECTS {
        return Features {
            chars: 0,
            objects: total,
            image_cover: 0.0,
        };
    }
    let chars = page.text().map_or(0, |text| {
        text.all().chars().filter(|c| !c.is_whitespace()).count()
    });
    let page_area = (page.width().value * page.height().value).max(1.0);
    let mut cover = 0.0_f32;
    for object in objects.iter() {
        if object.object_type() == PdfPageObjectType::Image {
            if let Ok(bounds) = object.bounds() {
                cover += bounds.width().value.abs() * bounds.height().value.abs() / page_area;
            }
        }
    }
    Features {
        chars,
        objects: total,
        image_cover: cover.min(1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(chars: usize, objects: usize, image_cover: f32) -> PageKind {
        classify(&Features {
            chars,
            objects,
            image_cover,
        })
    }

    #[test]
    fn pages_are_told_apart_by_text_strokes_and_pictures() {
        assert_eq!(kind(1500, 400, 0.0), PageKind::Text);
        assert_eq!(kind(1500, 400, 0.3), PageKind::Text); // chữ kèm ảnh minh họa vẫn đọc chữ
        assert_eq!(kind(0, 1, 0.95), PageKind::Scan);
        assert_eq!(kind(40, 2, 0.9), PageKind::Scan); // scan có vài ký tự rác
        assert_eq!(kind(150, 3, 0.9), PageKind::Figure); // slide: ảnh nền lớn kèm chữ
        assert_eq!(kind(9000, 60_000, 0.0), PageKind::Drawing);
        assert_eq!(kind(0, 0, 0.0), PageKind::Blank);
        assert_eq!(kind(30, 80, 0.2), PageKind::Figure);
    }
}
