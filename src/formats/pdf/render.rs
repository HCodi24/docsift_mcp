//! Dựng ảnh một trang hoặc một vùng. Chỉ vẽ đúng vùng cần, không dựng whole page khổng lồ.
use super::library;
use crate::model::{Region, Rendered};
use image::{DynamicImage, ImageFormat};
use pdfium_render::prelude::*;
use std::{io::Cursor, path::Path};

/// Cạnh dài nhất (điểm ảnh) mà whole page được phép phóng tới khi phóng to một vùng nhỏ.
const MAX_FULL_PX: f32 = 32_000.0;

pub fn render(path: &Path, page: usize, region: Region, target: u32) -> Result<Rendered, String> {
    let pdfium = library::pdfium()?;
    let document = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| format!("Cannot open PDF (password needed or file damaged): {e}"))?;
    let pages = document.pages();
    let total = pages.len() as usize;
    if page == 0 || page > total {
        return Err(format!("Page {page} does not exist, file has {total} pages"));
    }
    let page = pages
        .get((page - 1) as PdfPageIndex)
        .map_err(|e| format!("Cannot open page: {e}"))?;
    let frame = frame(page.width().value, page.height().value, region, target);

    let mut bitmap = PdfBitmap::empty(frame.out_w, frame.out_h, PdfBitmapFormat::BGRA)
        .map_err(|e| format!("Cannot create image {}x{}: {e}", frame.out_w, frame.out_h))?;
    let config = PdfRenderConfig::new()
        .set_target_size(frame.full_w, frame.full_h)
        .set_origin(-frame.left, -frame.top)
        .set_clear_color(PdfColor::WHITE);
    page.render_into_bitmap_with_config(&mut bitmap, &config)
        .map_err(|e| format!("Render failed: {e}"))?;

    let rgb = bitmap
        .as_image()
        .map_err(|e| format!("Image read failed: {e}"))?
        .to_rgb8();
    let mut png = Vec::new();
    DynamicImage::ImageRgb8(rgb)
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|e| format!("PNG encoding failed: {e}"))?;
    Ok(Rendered {
        png,
        width: frame.out_w as u32,
        height: frame.out_h as u32,
        pages: total,
    })
}

/// Kích thước (điểm ảnh) khi whole page được vẽ, ảnh kết quả, và vị trí vùng trong trang.
#[derive(Debug, PartialEq)]
struct Frame {
    full_w: i32,
    full_h: i32,
    out_w: i32,
    out_h: i32,
    left: i32,
    top: i32,
}

fn frame(width_pts: f32, height_pts: f32, region: Region, target: u32) -> Frame {
    let region_w = (region.right - region.left) * width_pts;
    let region_h = (region.bottom - region.top) * height_pts;
    let scale =
        (target as f32 / region_w.max(region_h)).min(MAX_FULL_PX / width_pts.max(height_pts));
    let full_w = (width_pts * scale).round().max(1.0);
    let full_h = (height_pts * scale).round().max(1.0);
    Frame {
        full_w: full_w as i32,
        full_h: full_h as i32,
        out_w: (((region.right - region.left) * full_w).round() as i32).max(1),
        out_h: (((region.bottom - region.top) * full_h).round() as i32).max(1),
        left: (region.left * full_w).round() as i32,
        top: (region.top * full_h).round() as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_page_fits_the_target_on_its_long_side() {
        let f = frame(2384.0, 1684.0, Region::WHOLE, 1400);
        assert_eq!((f.out_w, f.left, f.top), (1400, 0, 0));
        assert!((f.out_h - 989).abs() <= 1);
    }

    #[test]
    fn a_region_is_zoomed_so_its_long_side_fits_the_target() {
        let region = Region {
            left: 0.4,
            top: 0.5,
            right: 0.6,
            bottom: 0.7,
        };
        let f = frame(2000.0, 1000.0, region, 1000);
        assert_eq!(f.out_w, 1000);
        assert_eq!((f.full_w, f.left), (5000, 2000));
        assert_eq!((f.full_h, f.top, f.out_h), (2500, 1250, 500));
    }

    #[test]
    fn zooming_is_capped_so_the_virtual_page_stays_bounded() {
        let region = Region {
            left: 0.0,
            top: 0.0,
            right: 0.001,
            bottom: 0.001,
        };
        let f = frame(2000.0, 1000.0, region, 1400);
        assert_eq!(f.full_w, 32_000);
        assert!(f.out_w < 1400 && f.out_w >= 1);
    }
}
