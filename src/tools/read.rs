//! `read`: chữ của các trang, dọn gọn để tốn ít token; trang không có chữ tin được thì chỉ báo và gợi ý `render`.
use crate::{
    formats,
    mcp::{Tool, ToolOutput, ToolSpec},
    model::{PageKind, PageText},
    security,
};
use serde_json::{json, Value};
use std::fmt::Write;

const MAX_PAGES: usize = 20;
const MAX_IMAGES: usize = 8;
const DEFAULT_CHARS: usize = 12_000;
// Dưới trần chung của kết quả, để câu "continue from page" không bị cắt mất.
const MAX_CHARS: usize = 19_000;
/// Từ ngần này ký tự lỗi trở lên thì coi chữ của trang là hỏng mã hóa.
const GARBLED_RATIO: f32 = 0.2;
/// Độ dài khung tên được trích cho mỗi trang.
const TITLE_CHARS: usize = 900;
/// Một trang chỉ được ghi "như trang X" khi ít nhất ngần này phần dòng của nó trùng trang X.
const SAME_AS_REFERENCE: f32 = 0.5;

pub struct Read;

impl Tool for Read {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "read",
            description: "Read the text of one or more pages, cleaned. Scanned, drawing and garbled pages are flagged so you can use `render` instead of reading junk text. Word .docx also works: a \"page\" is a section in reading order (see the outline in info). Excel .xlsx too: a \"page\" is a block of rows of one sheet, one row per line as `row: cell | cell` (formula cells show their saved value); info lists the sheets. PowerPoint .pptx too: a \"page\" is a slide (title, text, tables, [notes] of the speaker, [image N]).",
            schema: json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Full path to the file"},
                    "pages": {"type": "string", "description": format!("Pages to read: \"3\", \"2-5\" or \"1,5,12-13\" (at most {MAX_PAGES} per call; ask for all the pages you need in one call). Default \"1\".")},
                    "layout": {"type": "boolean", "description": "true: join text by row, cells separated by \" | \". Use for pages with tables; not for multi-column prose."},
                    "all_text": {"type": "boolean", "description": "true: on drawing pages return all their text (labels, levels, dimensions), not just the title block. Positions are lost and it costs more tokens; use when you cannot view `render` images. Combine with layout=true."},
                    "offset": {"type": "integer", "minimum": 0, "description": "Skip this many characters of the first page. Use the value from the \"cut\" note, with the same layout/all_text."},
                    "max_chars": {"type": "integer", "minimum": 500, "maximum": MAX_CHARS, "description": format!("Output length limit (default {DEFAULT_CHARS}).")}
                },
                "required": ["path"],
            }),
            read_only: true,
        }
    }

    fn call(&self, args: &Value) -> ToolOutput {
        match run(args) {
            Ok(text) => ToolOutput::text(text),
            Err(message) => ToolOutput::error(message),
        }
    }
}

fn run(args: &Value) -> Result<String, String> {
    let path = args["path"].as_str().ok_or("Missing parameter: path")?;
    let ranges = parse_pages(args["pages"].as_str().unwrap_or("1"))?;
    let limit = args["max_chars"]
        .as_u64()
        .map_or(DEFAULT_CHARS, |n| (n as usize).clamp(500, MAX_CHARS));
    let (file, _) = security::readable_file(path)?;
    let by_rows = args["layout"].as_bool().unwrap_or(false);
    // shortcut: mỗi dải mở lại file một lần; cho formats::read nhận danh sách khi file lớn thấy chậm.
    let (mut pages, mut total) = (Vec::new(), 0);
    for (from, to) in ranges {
        let (found, count) = formats::read(&file, from, to, by_rows)?;
        pages.extend(found);
        total = count;
    }
    let all_text = args["all_text"].as_bool().unwrap_or(false);
    let offset = args["offset"].as_u64().unwrap_or(0) as usize;
    Ok(describe(&pages, total, limit, all_text, offset))
}

/// "3" -> [(3,3)]; "5,1-2,6" -> [(1,2),(5,6)]: xếp tăng dần, gộp trang trùng và liền nhau.
pub(super) fn parse_pages(spec: &str) -> Result<Vec<(usize, usize)>, String> {
    let bad = || format!("Cannot parse pages: \"{spec}\" (e.g. \"3\", \"2-5\" or \"1,5,12-13\")");
    let mut wanted = std::collections::BTreeSet::new();
    for part in spec.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let from: usize = a.trim().parse().map_err(|_| bad())?;
        let to: usize = b.trim().parse().map_err(|_| bad())?;
        if from == 0 || to < from {
            return Err(bad());
        }
        // chặn trước khi duyệt, để dải khổng lồ không chiếm bộ nhớ
        if to - from < MAX_PAGES {
            wanted.extend(from..=to);
        }
        if to - from >= MAX_PAGES || wanted.len() > MAX_PAGES {
            return Err(format!("At most {MAX_PAGES} pages per call, read in batches"));
        }
    }
    Ok(ranges(wanted.into_iter()))
}

/// Gộp các trang (đã xếp tăng dần) thành dải liền nhau.
fn ranges(pages: impl Iterator<Item = usize>) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for n in pages {
        match out.last_mut() {
            Some(last) if last.1 + 1 == n => last.1 = n,
            _ => out.push((n, n)),
        }
    }
    out
}

fn describe(pages: &[PageText], total: usize, limit: usize, all_text: bool, offset: usize) -> String {
    let titles = Titles::of(pages);
    let mut out = String::new();
    for (index, page) in pages.iter().enumerate() {
        let body = clean(&page.text);
        let garbled = garbled_ratio(&body) >= GARBLED_RATIO;
        let section = match (page.kind, garbled) {
            (_, true) => format!("== page {}/{total} (garbled text) ==\nText unreadable, use render.\n", page.page),
            (PageKind::Scan | PageKind::Blank, _) => format!("== page {}/{total} ({}) ==\nNo text layer, use render.\n", page.page, page.kind.label()),
            (PageKind::Drawing, _) if !all_text => format!("== page {}/{total} (drawing) ==\nScattered symbols (code and name of each sheet are in info): use search for labels, render for a region, or all_text=true for every label.\nTitle block (bottom right): {}\n", page.page, titles.describe(page)),
            (kind, _) => format!("== page {}/{total} ({}) ==\n{}\n", page.page, kind.label(), body),
        };
        // Ghi ngay sau dòng đầu để không bị cắt mất khi trang dài. Trang scan đã bảo xem cả trang.
        let mut section = section;
        if !garbled && !matches!(page.kind, PageKind::Scan | PageKind::Blank) {
            let at = section.find('\n').map_or(section.len(), |i| i + 1);
            section.insert_str(at, &image_notes(page));
        }
        // Đọc tiếp giữa trang: bỏ phần đã gửi của trang đầu.
        let skip = if index == 0 { offset } else { 0 };
        let mut header = 0;
        if skip > 0 {
            let top = format!("== page {}/{total} (continued) ==\n", page.page);
            header = top.chars().count();
            section = top + &section.chars().skip(skip).collect::<String>();
        }
        if out.chars().count() + section.chars().count() > limit {
            let room = limit.saturating_sub(out.chars().count());
            out.extend(section.chars().take(room));
            let rest: Vec<String> = ranges(pages[index..].iter().map(|p| p.page))
                .into_iter()
                .map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") })
                .collect();
            let _ = write!(
                out,
                "\n[cut at {limit} chars; continue with pages=\"{}\", offset={}]\n",
                rest.join(","),
                skip + room.saturating_sub(header)
            );
            return out;
        }
        out.push_str(&section);
    }
    out
}

/// Mỗi ảnh một dòng: chữ trong ảnh không trích được, phải xem bằng `render`.
fn image_notes(page: &PageText) -> String {
    let mut notes = String::new();
    if page.formulas {
        let _ = writeln!(
            notes,
            "Formulas: fractions, exponents and roots are lost in this text. render page {} before quoting or solving any formula.",
            page.page
        );
    }
    for r in page.images.iter().take(MAX_IMAGES) {
        let _ = writeln!(
            notes,
            "Image (its text is NOT below): render page {} region [{:.2}, {:.2}, {:.2}, {:.2}]",
            page.page, r.left, r.top, r.right, r.bottom
        );
    }
    if page.images.len() > MAX_IMAGES {
        let _ = writeln!(
            notes,
            "{} more images: render the whole page.",
            page.images.len() - MAX_IMAGES
        );
    }
    notes
}

/// Khung tên của các trang bản vẽ trong một lần đọc. Khung có phần in sẵn giống nhau ở mọi trang,
/// nên trang nào giống trang tham chiếu thì chỉ ghi chỗ khác, không lặp lại phần chung.
struct Titles {
    /// Dòng có chữ của từng trang bản vẽ (số trang, các dòng).
    lines: Vec<(usize, Vec<String>)>,
    /// Trang tham chiếu: trang có nhiều dòng trùng với các trang khác nhất (trang đầu nếu hòa).
    reference: Option<usize>,
}

impl Titles {
    fn of(pages: &[PageText]) -> Self {
        let lines: Vec<(usize, Vec<String>)> = pages.iter().filter(|p| p.kind == PageKind::Drawing).map(|p| (p.page, title_lines(&p.corner))).collect();
        let reference = if lines.len() < 2 {
            None
        } else {
            let overlap = |a: &[String], b: &[String]| a.iter().filter(|l| b.contains(l)).count();
            let score = |i: usize| lines.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, (_, b))| overlap(&lines[i].1, b)).sum::<usize>();
            (0..lines.len()).rev().max_by_key(|&i| score(i)).map(|i| lines[i].0)
        };
        Titles { lines, reference }
    }

    fn describe(&self, page: &PageText) -> String {
        let own = self.lines.iter().find(|(n, _)| *n == page.page).map(|(_, l)| l.as_slice()).unwrap_or(&[]);
        let full = || cut(own.join(" / "));
        let Some(reference) = self.reference.filter(|r| *r != page.page) else { return full() };
        let base = self.lines.iter().find(|(n, _)| *n == reference).map(|(_, l)| l.as_slice()).unwrap_or(&[]);
        let different: Vec<&String> = own.iter().filter(|l| !base.contains(l)).collect();
        if (own.len() - different.len()) as f32 >= SAME_AS_REFERENCE * own.len() as f32 && !own.is_empty() {
            let rest = different.iter().map(|l| l.as_str()).collect::<Vec<_>>().join(" / ");
            if rest.is_empty() { format!("⟨same as page {reference}⟩") } else { format!("⟨same as page {reference}, differs⟩ {}", cut(rest)) }
        } else {
            full()
        }
    }
}

fn cut(text: String) -> String {
    text.chars().take(TITLE_CHARS).collect()
}

/// Dòng có chữ (bỏ số kích thước, ký hiệu trục), không lặp, theo thứ tự trong trang.
fn title_lines(corner: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    clean(corner)
        .lines()
        .filter(|l| l.chars().filter(|c| c.is_alphabetic()).count() >= 4 && seen.insert(l.to_string()))
        .map(str::to_owned)
        .collect()
}

/// Bỏ khoảng trắng thừa và dòng trống liên tiếp; giữ xuống dòng vì chúng mang cấu trúc.
fn clean(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.replace('\r', "").lines() {
        let line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() && lines.last().is_none_or(|l| l.is_empty()) {
            continue;
        }
        lines.push(line);
    }
    lines.join("\n").trim().to_owned()
}

/// Tỉ lệ ký tự thay thế (U+FFFD), vùng dùng riêng, ký tự điều khiển.
fn garbled_ratio(text: &str) -> f32 {
    let total = text.chars().filter(|c| !c.is_whitespace()).count();
    if total < 20 {
        return 0.0;
    }
    let bad = text
        .chars()
        .filter(|c| {
            *c == '\u{FFFD}'
                || ('\u{E000}'..='\u{F8FF}').contains(c)
                || (c.is_control() && !c.is_whitespace())
        })
        .count();
    bad as f32 / total as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(n: usize, kind: PageKind, text: &str) -> PageText {
        PageText { page: n, kind, text: text.into(), corner: String::new(), images: vec![], formulas: false }
    }

    fn drawing(n: usize, name: &str, code: &str) -> PageText {
        let corner = format!("LOẠI BẢN VẼ:\nTÊN BẢN VẼ:\nTHIẾT KẾ CƠ SỞ\n{name}\n{code}\nKS. NGUYỄN VĂN A\nD.A\n43200");
        PageText { page: n, kind: PageKind::Drawing, text: "D.1\nD.2".into(), corner, images: vec![], formulas: false }
    }

    #[test]
    fn page_specs_are_parsed_and_bounded() {
        assert_eq!(parse_pages("3"), Ok(vec![(3, 3)]));
        assert_eq!(parse_pages(" 2 - 5 "), Ok(vec![(2, 5)]));
        assert_eq!(parse_pages("12-13, 1,5,13,2"), Ok(vec![(1, 2), (5, 5), (12, 13)]));
        assert!(parse_pages("1-15,30-40").is_err() && parse_pages("1,").is_err() && parse_pages("1-999999999").is_err());
        assert!(parse_pages("0").is_err() && parse_pages("5-2").is_err() && parse_pages("a").is_err());
        assert!(parse_pages("1-21").is_err());
    }

    #[test]
    fn whitespace_is_squeezed_but_lines_survive() {
        assert_eq!(clean("a   b \r\n\n\n  c\t d  \n"), "a b\n\nc d");
    }

    #[test]
    fn pages_without_trustworthy_text_point_to_render() {
        let text = describe(&[page(1, PageKind::Text, "Xin chào"), page(2, PageKind::Scan, ""), page(3, PageKind::Text, &"\u{FFFD}".repeat(40))], 3, 5000, false, 0);
        assert!(text.contains("== page 1/3 (text) ==\nXin chào"));
        assert!(text.contains("page 2/3 (scan)") && text.contains("use render"));
        assert!(text.contains("garbled text"));
    }

    #[test]
    fn the_first_drawing_is_printed_in_full_and_later_ones_only_where_they_differ() {
        let pages = [drawing(9, "MẶT BẰNG DẦM SÀN - TẦNG 2", "KC-TC-03.01"), drawing(10, "MẶT BẰNG DẦM SÀN - TẦNG 3", "KC-TC-03.02"), drawing(11, "MẶT BẰNG DẦM SÀN - TẦNG 4", "KC-TC-03.03")];
        let text = describe(&pages, 171, 20_000, false, 0);
        // trang tham chiếu: in đủ, có cả phần in sẵn
        assert!(text.contains("TÊN BẢN VẼ: / THIẾT KẾ CƠ SỞ / MẶT BẰNG DẦM SÀN - TẦNG 2 / KC-TC-03.01"));
        // trang sau: chỉ chỗ khác, nói rõ giống trang nào, và không lặp phần in sẵn
        assert!(text.contains("⟨same as page 9, differs⟩ MẶT BẰNG DẦM SÀN - TẦNG 3 / KC-TC-03.02\n"));
        assert!(text.contains("⟨same as page 9, differs⟩ MẶT BẰNG DẦM SÀN - TẦNG 4 / KC-TC-03.03\n"));
        assert_eq!(text.matches("THIẾT KẾ CƠ SỞ").count(), 1);
        // số kích thước và nhãn trục không lọt vào, và không còn "Mẫu" chữ rác
        assert!(!text.contains("43200") && !text.contains("Mẫu"));
    }

    #[test]
    fn a_drawing_unlike_the_reference_is_printed_in_full_and_a_lone_one_too() {
        let cover = PageText { page: 1, kind: PageKind::Drawing, text: String::new(), corner: "CÔNG TY CỔ PHẦN\nHỒ SƠ THIẾT KẾ THI CÔNG".into(), images: vec![], formulas: false };
        let pages = [cover, drawing(3, "CỘT TẦNG 1", "KC-TC-02.01"), drawing(4, "CỘT TẦNG 2", "KC-TC-02.02")];
        let text = describe(&pages, 50, 20_000, false, 0);
        assert!(text.contains("Title block (bottom right): CÔNG TY CỔ PHẦN / HỒ SƠ THIẾT KẾ THI CÔNG\n"));
        assert!(text.contains("⟨same as page 3, differs⟩ CỘT TẦNG 2 / KC-TC-02.02"));
        let alone = describe(&[drawing(7, "CỘT TẦNG 7", "KC-TC-02.07")], 50, 20_000, false, 0);
        assert!(alone.contains("LOẠI BẢN VẼ: / TÊN BẢN VẼ:") && !alone.contains("⟨same"));
    }

    #[test]
    fn an_identical_frame_is_just_marked_as_the_same() {
        let text = describe(&[drawing(5, "A TẦNG 1", "KC-TC-1"), drawing(6, "A TẦNG 1", "KC-TC-1")], 9, 20_000, false, 0);
        assert!(text.contains("⟨same as page 5⟩\n"));
    }

    #[test]
    fn images_are_listed_before_the_text_even_when_it_is_cut() {
        let mut p = page(3, PageKind::Text, &"a ".repeat(600));
        p.images = vec![crate::model::Region { left: 0.5, top: 0.04, right: 0.86, bottom: 0.88 }; 10];
        let text = describe(&[p], 9, 900, false, 0);
        assert!(text.contains("== page 3/9 (text) ==\nImage (its text is NOT below): render page 3 region [0.50, 0.04, 0.86, 0.88]\n"));
        assert!(text.contains("2 more images"));
    }

    #[test]
    fn all_text_shows_the_labels_of_a_drawing() {
        let pages = [drawing(20, "MẶT CẮT 1-1", "KT02-01")];
        assert!(!describe(&pages, 100, 5000, false, 0).contains("D.1"));
        assert!(describe(&pages, 100, 5000, true, 0).contains("== page 20/100 (drawing) ==\nD.1\nD.2\n"));
    }

    #[test]
    fn a_page_longer_than_the_limit_is_read_in_pieces_without_loss() {
        let body: String = (0..300).map(|i| format!("w{i} ")).collect();
        let pages = [page(1, PageKind::Text, &body)];
        let (mut offset, mut seen) = (0, String::new());
        loop {
            let text = describe(&pages, 1, 500, false, offset);
            let (part, note) = text.split_once("\n[cut").unwrap_or((&text, ""));
            seen.push_str(if offset == 0 { part } else { part.split_once('\n').unwrap().1 });
            let Some(next) = note.split_once("offset=") else { break };
            offset = next.1.trim_end_matches(['\n', ']']).parse().unwrap();
        }
        assert_eq!(seen, format!("== page 1/1 (text) ==\n{}\n", body.trim_end()));
    }

    #[test]
    fn long_output_is_cut_and_says_where_to_continue() {
        let text = describe(&[page(1, PageKind::Text, &"a ".repeat(400)), page(2, PageKind::Text, "b")], 2, 500, false, 0);
        assert!(text.chars().count() < 700);
        assert!(text.contains("continue with pages=\"1-2\", offset=500]"));
        let gaps = describe(&[page(1, PageKind::Text, &"a ".repeat(400)), page(5, PageKind::Text, "b"), page(6, PageKind::Text, "c")], 9, 500, false, 0);
        assert!(gaps.contains("continue with pages=\"1,5-6\", offset=500]"));
    }
}
