//! Đổi tọa độ giữa hệ gốc của trang (pdfium trả cho chữ) và trang đang hiện (đã xoay, đã cắt theo CropBox,
//! đúng như `render` vẽ). Trang không xoay, không cắt thì hai hệ trùng nhau.
use pdfium_render::prelude::*;

/// Hộp (trái, dưới, phải, trên), trục y hướng lên.
pub type Bounds = (f32, f32, f32, f32);

pub struct View {
    /// Phần trang nhìn thấy, trong hệ gốc.
    crop: Bounds,
    /// Số lần xoay 90° theo chiều kim đồng hồ khi hiển thị.
    turns: u8,
}

impl View {
    pub fn of(page: &PdfPage) -> View {
        let turns = match page.rotation() {
            Ok(PdfPageRenderRotation::Degrees90) => 1,
            Ok(PdfPageRenderRotation::Degrees180) => 2,
            Ok(PdfPageRenderRotation::Degrees270) => 3,
            _ => 0,
        };
        let crop = page.boundaries().bounding().map_or_else(
            |_| {
                let (w, h) = (page.width().value, page.height().value);
                let (w, h) = if turns % 2 == 1 { (h, w) } else { (w, h) };
                (0.0, 0.0, w, h)
            },
            |b| {
                let r = b.bounds;
                (r.left().value, r.bottom().value, r.right().value, r.top().value)
            },
        );
        View { crop, turns }
    }

    /// Kích thước trang đang hiện (điểm).
    pub fn size(&self) -> (f32, f32) {
        let (w, h) = ((self.crop.2 - self.crop.0).max(1.0), (self.crop.3 - self.crop.1).max(1.0));
        if self.turns % 2 == 1 {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// Hộp trong hệ gốc -> hộp trên trang đang hiện (gốc dưới trái).
    pub fn shown(&self, b: Bounds) -> Bounds {
        let (w, h) = self.size();
        let point = |x: f32, y: f32| {
            let u = (x - self.crop.0) / (self.crop.2 - self.crop.0).max(1.0);
            let v = (y - self.crop.1) / (self.crop.3 - self.crop.1).max(1.0);
            // (ngang, dọc) tính từ góc trên bên trái, tỷ lệ 0..1
            let (fx, fy) = match self.turns {
                1 => (v, u),
                2 => (1.0 - u, v),
                3 => (1.0 - v, 1.0 - u),
                _ => (u, 1.0 - v),
            };
            (fx * w, (1.0 - fy) * h)
        };
        span(point(b.0, b.1), point(b.2, b.3))
    }

    /// Vùng trên trang đang hiện (tỷ lệ 0..1 từ góc trên trái) -> hộp trong hệ gốc.
    pub fn user(&self, left: f32, top: f32, right: f32, bottom: f32) -> Bounds {
        let point = |fx: f32, fy: f32| {
            let (u, v) = match self.turns {
                1 => (fy, fx),
                2 => (1.0 - fx, fy),
                3 => (1.0 - fy, 1.0 - fx),
                _ => (fx, 1.0 - fy),
            };
            (
                self.crop.0 + u * (self.crop.2 - self.crop.0),
                self.crop.1 + v * (self.crop.3 - self.crop.1),
            )
        };
        span(point(left, top), point(right, bottom))
    }
}

fn span(a: (f32, f32), b: (f32, f32)) -> Bounds {
    (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Bounds, b: Bounds) -> bool {
        [a.0 - b.0, a.1 - b.1, a.2 - b.2, a.3 - b.3].iter().all(|d| d.abs() < 0.01)
    }

    #[test]
    fn boxes_follow_the_page_rotation_and_crop() {
        // trang gốc 100x200, cắt từ (10, 20); ô chữ sát góc dưới trái của hệ gốc
        let at = |turns| View { crop: (10.0, 20.0, 110.0, 220.0), turns };
        let glyph = (10.0, 20.0, 20.0, 40.0);
        assert!(close(at(0).shown(glyph), (0.0, 0.0, 10.0, 20.0)));
        assert!(close(at(1).shown(glyph), (0.0, 90.0, 20.0, 100.0)));
        assert!(close(at(2).shown(glyph), (90.0, 180.0, 100.0, 200.0)));
        assert!(close(at(3).shown(glyph), (180.0, 0.0, 200.0, 10.0)));
        for turns in 0..4 {
            let view = at(turns);
            let (w, h) = view.size();
            let s = view.shown(glyph);
            let back = view.user(s.0 / w, 1.0 - s.3 / h, s.2 / w, 1.0 - s.1 / h);
            assert!(close(back, glyph), "{turns}: {back:?}");
        }
    }
}
