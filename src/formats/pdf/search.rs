//! Tìm chữ trong file: trang, vị trí (để `render` đúng vùng) và đoạn trích quanh kết quả.
//! Dữ liệu ký tự được nhớ cho file vừa đọc: các lần tìm sau không phải dựng lại.
//! Tự khớp trên chuỗi ký tự đã bỏ khoảng trắng: chữ trong PDF hay có ký tự xen giữa
//! (xuống dòng ẩn, khoảng trắng thừa) làm tìm kiếm có sẵn của pdfium trượt cụm dài như mã bản vẽ.
use super::{
    library,
    view::{Bounds, View},
};
use crate::model::{Hit, Region};
use pdfium_render::prelude::*;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};

/// Đoạn trích lấy các ký tự cùng dải dọc với kết quả, dày thêm chừng này lần chiều cao kết quả ở mỗi phía.
const BAND: f32 = 0.8;
/// Vùng kết quả được nới ra chừng này (phần trang) để ảnh `render` có chút ngữ cảnh.
const PAD: f32 = 0.01;

/// Ký tự của một trang, dựng một lần rồi dùng lại cho các lần tìm sau.
#[derive(Default)]
struct PageGlyphs {
    width: f32,
    height: f32,
    chars: Vec<char>,
    boxes: Vec<Bounds>,
    /// Chuỗi đã chuẩn hóa để khớp, và vị trí của từng ký tự trong `chars`.
    norm: Vec<char>,
    norm_at: Vec<usize>,
}

type Doc = Arc<Vec<PageGlyphs>>;

/// File đọc gần nhất (đường dẫn, ngày sửa, dữ liệu). Chỉ giữ một file để bộ nhớ không phình.
// shortcut: một file trong bộ nhớ đệm; nhiều file xen kẽ sẽ dựng lại mỗi lần, đổi sang LRU khi cần.
static CACHE: Mutex<Option<(PathBuf, SystemTime, Doc)>> = Mutex::new(None);

pub fn search(
    path: &Path,
    query: &str,
    max_hits: usize,
) -> Result<(Vec<Hit>, usize, bool), String> {
    let needle = normalize(query);
    if needle.is_empty() {
        return Err("query has no searchable characters".into());
    }
    let doc = load(path)?;
    let mut hits = Vec::new();
    for (index, page) in doc.iter().enumerate() {
        for start in find_all(&page.norm, &needle) {
            if hits.len() >= max_hits {
                return Ok((hits, doc.len(), true));
            }
            let found = &page.norm_at[start..start + needle.len()];
            let (l, b, r, t) = found
                .iter()
                .map(|&i| page.boxes[i])
                .fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, c| {
                    (a.0.min(c.0), a.1.min(c.1), a.2.max(c.2), a.3.max(c.3))
                });
            hits.push(Hit {
                page: index + 1,
                region: Region {
                    left: (l / page.width - PAD).clamp(0.0, 1.0),
                    top: (1.0 - t / page.height - PAD).clamp(0.0, 1.0),
                    right: (r / page.width + PAD).clamp(0.0, 1.0),
                    bottom: (1.0 - b / page.height + PAD).clamp(0.0, 1.0),
                },
                snippet: line_around(page, b, t),
            });
        }
    }
    Ok((hits, doc.len(), false))
}

/// Chữ cùng dải dọc với kết quả, theo thứ tự trong trang.
fn line_around(page: &PageGlyphs, bottom: f32, top: f32) -> String {
    let band = (top - bottom).max(1.0) * BAND;
    let (lo, hi) = (bottom - band, top + band);
    let mut out = String::new();
    let mut inside = false;
    for (ch, b) in page.chars.iter().zip(&page.boxes) {
        if ch.is_whitespace() || ch.is_control() {
            if inside {
                out.push(' ');
            }
            continue;
        }
        inside = (b.1 + b.3) / 2.0 >= lo && (b.1 + b.3) / 2.0 <= hi;
        if inside {
            out.push(*ch);
        }
    }
    out
}

fn load(path: &Path) -> Result<Doc, String> {
    let modified = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .map_err(|e| format!("Cannot read file: {e}"))?;
    if let Some((p, m, doc)) = CACHE.lock().map_err(|_| "Cache error")?.as_ref() {
        if p == path && *m == modified {
            return Ok(doc.clone());
        }
    }
    let pdfium = library::pdfium()?;
    let document = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| format!("Cannot open PDF (password needed or file damaged): {e}"))?;
    let mut pages = Vec::new();
    for index in 0..document.pages().len() {
        let Ok(page) = document.pages().get(index) else {
            // Trang rỗng giữ chỗ: số trang của kết quả tính theo vị trí trong danh sách.
            pages.push(PageGlyphs::default());
            continue;
        };
        // Hộp ký tự được đổi sang trang đang hiện, để vùng trả về khớp với `render`.
        let view = View::of(&page);
        let (width, height) = view.size();
        let mut g = PageGlyphs {
            width,
            height,
            chars: Vec::new(),
            boxes: Vec::new(),
            norm: Vec::new(),
            norm_at: Vec::new(),
        };
        if let Ok(text) = page.text() {
            for c in text.chars().iter() {
                let Some(ch) = c.unicode_char() else { continue };
                let space = ch.is_whitespace() || ch.is_control();
                let bounds = c.loose_bounds().map(|b| {
                    view.shown((
                        b.left().value,
                        b.bottom().value,
                        b.right().value,
                        b.top().value,
                    ))
                });
                let Ok(b) = bounds else {
                    if space {
                        g.chars.push(ch);
                        g.boxes.push((0.0, 0.0, 0.0, 0.0));
                    }
                    continue;
                };
                if !space {
                    g.norm.push(ch.to_lowercase().next().unwrap_or(ch));
                    g.norm_at.push(g.chars.len());
                }
                g.chars.push(ch);
                g.boxes.push(b);
            }
        }
        pages.push(g);
    }
    let doc = Arc::new(pages);
    *CACHE.lock().map_err(|_| "Cache error")? =
        Some((path.to_path_buf(), modified, doc.clone()));
    Ok(doc)
}

/// Chữ thường, bỏ khoảng trắng và ký tự điều khiển; mỗi ký tự gốc cho đúng một ký tự để chỉ số khớp nhau.
fn normalize(s: &str) -> Vec<char> {
    s.chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

/// Vị trí đầu của mọi lần xuất hiện, không chồng nhau.
fn find_all(haystack: &[char], needle: &[char]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut i = 0;
    while i + needle.len() <= haystack.len() {
        if haystack[i..i + needle.len()] == *needle {
            found.push(i);
            i += needle.len();
        } else {
            i += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_ignores_case_spaces_and_line_breaks() {
        let hay = normalize("Mã: KC-TC-BBD-D-\n05.30  tầng 7");
        assert_eq!(find_all(&hay, &normalize("kc-tc-bbd-d-05.30")), vec![3]);
        assert_eq!(find_all(&normalize("aaaa"), &normalize("aa")), vec![0, 2]);
        assert!(find_all(&hay, &normalize("05.31")).is_empty());
    }
}
