//! Chữ theo hàng: ký tự cùng hàng ghép thành từ, ô cách nhau bằng " | ". Dùng cho bảng.
use super::view::View;
use pdfium_render::prelude::*;

/// Một ký tự và hộp của nó (gốc dưới trái của PDF).
pub struct Glyph {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub top: f32,
    pub ch: char,
}

/// Khoảng hở ngang (theo chiều cao chữ) từ đó coi là cách từ.
const WORD_GAP: f32 = 0.15;
/// Khoảng hở ngang (theo chiều cao chữ) từ đó coi là sang ô khác.
const COLUMN_GAP: f32 = 1.2;
/// Hai ký tự giống nhau lệch ngang dưới ngần này (theo bề rộng ký tự) là một chữ vẽ hai lần (in đậm giả);
/// chữ lặp thật (tt, //) cách nhau cả bề rộng.
const DOUBLE_STRIKE: f32 = 0.5;

pub fn page_rows(page: &PdfPage) -> String {
    let Ok(text) = page.text() else {
        return String::new();
    };
    let view = View::of(page);
    let glyphs = text
        .chars()
        .iter()
        .filter_map(|c| {
            let ch = c.unicode_char()?;
            let b = c.loose_bounds().ok()?;
            let (left, bottom, right, top) = view.shown((
                b.left().value,
                b.bottom().value,
                b.right().value,
                b.top().value,
            ));
            Some(Glyph {
                left,
                right,
                bottom,
                top,
                ch,
            })
        })
        .collect();
    rows(glyphs)
}

/// Gộp theo hàng (trên xuống dưới), trong hàng từ trái sang phải.
pub fn rows(mut glyphs: Vec<Glyph>) -> String {
    glyphs.retain(|g| !g.ch.is_whitespace() && !g.ch.is_control());
    glyphs.sort_by(|a, b| (b.top + b.bottom).total_cmp(&(a.top + a.bottom)));
    let mut lines: Vec<Vec<Glyph>> = Vec::new();
    for glyph in glyphs {
        let mid = (glyph.top + glyph.bottom) / 2.0;
        match lines.last_mut() {
            Some(line)
                if (line[0].top + line[0].bottom) / 2.0 - mid
                    <= (glyph.top - glyph.bottom).max(1.0) / 2.0 =>
            {
                line.push(glyph)
            }
            _ => lines.push(vec![glyph]),
        }
    }
    let mut out = Vec::new();
    for mut line in lines {
        line.sort_by(|a, b| a.left.total_cmp(&b.left));
        let mut text = String::new();
        let mut prev: Option<&Glyph> = None;
        for glyph in &line {
            let height = (glyph.top - glyph.bottom).max(1.0);
            if let Some(p) = prev {
                if p.ch == glyph.ch
                    && (glyph.left - p.left).abs() < DOUBLE_STRIKE * (glyph.right - glyph.left)
                {
                    continue;
                }
                let gap = glyph.left - p.right;
                text.push_str(if gap > COLUMN_GAP * height {
                    " | "
                } else if gap > WORD_GAP * height {
                    " "
                } else {
                    ""
                });
            }
            text.push(glyph.ch);
            prev = Some(glyph);
        }
        out.push(text);
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(left: f32, top: f32, text: &str) -> Vec<Glyph> {
        text.chars()
            .enumerate()
            .map(|(i, ch)| Glyph {
                left: left + i as f32 * 6.0,
                right: left + (i + 1) as f32 * 6.0,
                bottom: top - 10.0,
                top,
                ch,
            })
            .collect()
    }

    #[test]
    fn glyphs_become_words_rows_and_cells() {
        let mut g = word(200.0, 700.0, "21"); // đến trước để thử sắp xếp
        g.extend(word(10.0, 701.0, "CT1")); // lệch nhẹ vẫn cùng hàng
        g.extend(word(10.0, 680.0, "Cột"));
        g.extend(word(34.0, 680.0, "CT1")); // hở 4/10 chiều cao: cách từ, chưa sang ô
        assert_eq!(rows(g), "CT1 | 21\nCột CT1");
    }

    #[test]
    fn real_double_letters_survive() {
        let mut g = word(10.0, 700.0, "t");
        g.extend(word(16.0, 700.0, "t"));
        assert_eq!(rows(g), "tt");
    }

    #[test]
    fn a_letter_drawn_twice_counts_once() {
        let mut g = word(10.0, 700.0, "Tin");
        g.extend(word(11.0, 700.0, "Tin"));
        assert_eq!(rows(g), "Tin");
    }
}
