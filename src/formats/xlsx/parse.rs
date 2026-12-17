//! XML của Excel -> các phần chữ và danh sách sheet.
use crate::model::OutlineEntry;
use roxmltree::{Document, Node};
use std::{collections::HashMap, fs::File, io::Read, path::Path};

/// Phần dài quá mức này thì mở phần mới (cùng sheet).
const MAX_PART: usize = 4_000;
/// Trần khi giải nén một tệp XML, chặn file nén độc.
const MAX_XML: u64 = 64 * 1024 * 1024;

#[derive(Default)]
pub(super) struct Content {
    pub parts: Vec<String>,
    pub outline: Vec<OutlineEntry>,
}

fn bad(e: &dyn std::fmt::Display) -> String {
    format!("Cannot open XLSX (damaged, password-protected, or not an Excel file): {e}")
}

type Zip = zip::ZipArchive<File>;

fn entry(zip: &mut Zip, name: &str) -> Result<String, String> {
    let mut data = Vec::new();
    zip.by_name(name).map_err(|e| bad(&e))?.take(MAX_XML).read_to_end(&mut data).map_err(|e| bad(&e))?;
    // shortcut: đọc cả XML vào bộ nhớ nên sheet quá lớn chưa mở được; đổi sang đọc từng phần (quick-xml) khi cần.
    if data.len() as u64 >= MAX_XML {
        return Err(format!("Part {name} is over {} MB of XML (for a sheet, roughly 200,000+ rows): too large to read yet. Split the sheet or export a smaller range.", MAX_XML / 1024 / 1024));
    }
    Ok(String::from_utf8_lossy(&data).into_owned())
}

pub(super) fn load(path: &Path) -> Result<Content, String> {
    let mut zip = zip::ZipArchive::new(File::open(path).map_err(|e| bad(&e))?).map_err(|e| bad(&e))?;
    let workbook = entry(&mut zip, "xl/workbook.xml")?;
    let workbook = Document::parse(&workbook).map_err(|e| bad(&e))?;
    let relations = entry(&mut zip, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let targets: HashMap<String, String> = Document::parse(&relations)
        .map(|d| {
            d.descendants()
                .filter_map(|r| {
                    let target = attr(r, "Target")?;
                    let file = target.strip_prefix('/').map_or_else(|| format!("xl/{target}"), str::to_owned);
                    Some((attr(r, "Id")?.to_owned(), file))
                })
                .collect()
        })
        .unwrap_or_default();
    let strings = shared_strings(&entry(&mut zip, "xl/sharedStrings.xml").unwrap_or_default());
    let dates = date_styles(&entry(&mut zip, "xl/styles.xml").unwrap_or_default());

    // Excel trên Mac cũ đếm ngày từ 1904: cùng số mà ngày khác 1462 ngày.
    let shift = if workbook.descendants().any(|n| n.tag_name().name() == "workbookPr" && matches!(attr(n, "date1904"), Some("1" | "true"))) { 1462.0 } else { 0.0 };
    let mut out = Content::default();
    for sheet in workbook.descendants().filter(|n| n.tag_name().name() == "sheet") {
        let name = attr(sheet, "name").unwrap_or("?");
        let hidden = attr(sheet, "state").is_some_and(|s| s != "visible");
        let Some(file) = attr(sheet, "id").and_then(|id| targets.get(id)) else { continue };
        let xml = entry(&mut zip, file)?;
        let doc = Document::parse(&xml).map_err(|e| bad(&e))?;
        let dimension = doc
            .descendants()
            .find(|n| n.tag_name().name() == "dimension")
            .and_then(|n| attr(n, "ref"))
            .unwrap_or("");
        let label = format!("{name}{}{}", if dimension.is_empty() { String::new() } else { format!(" [{dimension}]") }, if hidden { " (hidden)" } else { "" });
        out.outline.push(OutlineEntry { level: 0, title: label.clone(), page: Some(out.parts.len() + 1) });
        let rows = rows(&doc, &strings, &dates, shift);
        if rows.is_empty() {
            out.parts.push(format!("## {label}\n(empty)\n"));
        }
        let mut part = String::new();
        for line in rows {
            if part.is_empty() {
                part = format!("## {}\n", if out.parts.len() + 1 == out.outline.last().and_then(|o| o.page).unwrap_or(0) { &label } else { name });
            } else if part.len() + line.len() > MAX_PART {
                out.parts.push(std::mem::take(&mut part));
                part = format!("## {name} (continued)\n");
            }
            part.push_str(&line);
            part.push('\n');
        }
        if !part.is_empty() {
            out.parts.push(part);
        }
    }
    if out.parts.is_empty() {
        return Err("Workbook has no sheets".into());
    }
    Ok(out)
}

/// Mỗi hàng có dữ liệu thành một dòng `số hàng: ô | ô`, cột tính từ A.
fn rows(doc: &Document, strings: &[String], dates: &[bool], shift: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for row in doc.descendants().filter(|n| n.tag_name().name() == "row") {
        let mut cells: Vec<String> = Vec::new();
        for cell in row.children().filter(|n| n.tag_name().name() == "c") {
            let col = attr(cell, "r").map_or(cells.len(), column);
            // shortcut: bỏ qua ô ở cột quá xa (file lỗi) thay vì cấp phát hàng triệu ô trống
            if col > 16_384 {
                continue;
            }
            let text = value(cell, strings, dates, shift);
            if cells.len() <= col {
                cells.resize(col + 1, String::new());
            }
            cells[col] = text;
        }
        while cells.last().is_some_and(String::is_empty) {
            cells.pop();
        }
        if !cells.is_empty() {
            let number = attr(row, "r").map_or(lines.len() + 1, |r| r.parse().unwrap_or(0));
            lines.push(format!("{number}: {}", join(&cells)));
        }
    }
    lines
}

/// Nối các ô bằng " | "; một dải ô trống dài thì ghi gọn, kẻo ô ở cột xa làm dòng dài hàng chục nghìn ký tự.
fn join(cells: &[String]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < cells.len() {
        if i > 0 {
            out.push_str(" | ");
        }
        let gap = cells[i..].iter().take_while(|c| c.is_empty()).count();
        if gap >= 4 {
            out.push_str(&format!("(+{gap} empty)"));
            i += gap;
        } else {
            out.push_str(&cells[i]);
            i += 1;
        }
    }
    out
}

fn value(cell: Node, strings: &[String], dates: &[bool], shift: f64) -> String {
    let kind = attr(cell, "t").unwrap_or("n");
    let raw = cell.children().find(|n| n.tag_name().name() == "v").and_then(|n| n.text()).unwrap_or("");
    // Công thức chưa có giá trị đã tính (file chưa từng mở bằng Excel): hiện chính công thức thay vì ô trống.
    if raw.is_empty() {
        if let Some(f) = cell.children().find(|n| n.tag_name().name() == "f") {
            // công thức dùng chung chỉ ghi ở ô đầu, các ô sau để trống
            return match f.text() {
                Some(formula) if !formula.is_empty() => format!("={formula}"),
                _ => "=(shared formula)".to_owned(),
            };
        }
    }
    let text = match kind {
        "s" => raw.parse::<usize>().ok().and_then(|i| strings.get(i)).cloned().unwrap_or_default(),
        "inlineStr" => text_of(cell),
        "b" => if raw == "1" { "TRUE" } else { "FALSE" }.to_owned(),
        "n" => {
            let is_date = attr(cell, "s").and_then(|s| s.parse::<usize>().ok()).is_some_and(|s| dates.get(s) == Some(&true));
            match raw.parse::<f64>() {
                Ok(serial) if is_date => date(serial + shift),
                _ => raw.to_owned(),
            }
        }
        _ => raw.to_owned(), // "str" (kết quả công thức dạng chữ), "e" (lỗi như #DIV/0!)
    };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "B3" -> 1 (cột tính từ 0).
fn column(reference: &str) -> usize {
    reference.bytes().take_while(u8::is_ascii_alphabetic).fold(0, |n, b| n * 26 + (b.to_ascii_uppercase() - b'A' + 1) as usize).saturating_sub(1)
}

/// Mọi chữ trong `<si>` hay `<is>`, trừ phiên âm.
fn text_of(node: Node) -> String {
    node.descendants()
        .filter(|n| n.tag_name().name() == "t" && !n.ancestors().any(|a| a.tag_name().name() == "rPh"))
        .filter_map(|n| n.text())
        .collect()
}

fn shared_strings(xml: &str) -> Vec<String> {
    Document::parse(xml)
        .map(|d| d.descendants().filter(|n| n.tag_name().name() == "si").map(text_of).collect())
        .unwrap_or_default()
}

/// Kiểu ô (theo thứ tự trong `cellXfs`) -> có phải định dạng ngày giờ không.
fn date_styles(xml: &str) -> Vec<bool> {
    let Ok(doc) = Document::parse(xml) else { return Vec::new() };
    let custom: HashMap<&str, &str> = doc
        .descendants()
        .filter(|n| n.tag_name().name() == "numFmt")
        .filter_map(|n| Some((attr(n, "numFmtId")?, attr(n, "formatCode")?)))
        .collect();
    let Some(xfs) = doc.descendants().find(|n| n.tag_name().name() == "cellXfs") else { return Vec::new() };
    xfs.children()
        .filter(Node::is_element)
        .map(|xf| {
            let id = attr(xf, "numFmtId").unwrap_or("0");
            match custom.get(id) {
                Some(code) => is_date_format(code),
                None => matches!(id.parse::<u32>(), Ok(14..=22 | 27..=36 | 45..=47 | 50..=58)),
            }
        })
        .collect()
}

/// Mã định dạng có ký tự ngày giờ (d, m, y, h, s) ngoài phần trong ngoặc kép, ngoặc vuông.
fn is_date_format(code: &str) -> bool {
    let (mut quoted, mut bracket) = (false, false);
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '[' if !quoted => bracket = true,
            ']' if !quoted => bracket = false,
            '\\' | '_' | '*' => {
                chars.next();
            }
            c if !quoted && !bracket && "dmyhsDMYHS".contains(c) => return true,
            _ => {}
        }
    }
    false
}

/// Số thứ tự ngày của Excel -> "2024-03-05" hoặc "2024-03-05 14:30".
// shortcut: ngày trước 1900-03-01 lệch một ngày (lỗi năm nhuận 1900 của Excel); ít gặp.
fn date(serial: f64) -> String {
    let days = serial.floor() as i64;
    let seconds = ((serial - serial.floor()) * 86_400.0).round() as i64;
    let (hh, mm, ss) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    let time = if ss != 0 { format!("{hh:02}:{mm:02}:{ss:02}") } else { format!("{hh:02}:{mm:02}") };
    if serial < 1.0 {
        return time;
    }
    // ngày dân sự từ số ngày kể từ 1970-01-01 (Howard Hinnant)
    let z = days - 25_569 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let date = format!("{year:04}-{month:02}-{day:02}");
    if seconds == 0 { date } else { format!("{date} {time}") }
}

fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes().find(|a| a.name() == name).map(|a| a.value())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_columns_and_cells_are_read() {
        assert_eq!(date(45_000.0), "2023-03-15");
        assert_eq!(date(45_000.5), "2023-03-15 12:00");
        assert_eq!((column("A1"), column("Z9"), column("AA10")), (0, 25, 26));
        assert!(is_date_format("dd/mm/yyyy") && is_date_format("[$-409]h:mm AM/PM") && !is_date_format("#,##0 \"đ\"") && !is_date_format("0.00%"));

        let sheet = r#"<worksheet xmlns="x"><sheetData>
            <row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" s="1"><v>45000</v></c></row>
            <row r="2"></row>
            <row r="5"><c r="B5" t="b"><v>1</v></c><c r="C5"><f>1+1</f><v>2</v></c></row></sheetData></worksheet>"#;
        let doc = Document::parse(sheet).unwrap();
        let lines = rows(&doc, &["Tên".to_owned()], &[false, true], 0.0);
        assert_eq!(lines, ["1: Tên |  | 2023-03-15", "5:  | TRUE | 2"]);
        let uncomputed = Document::parse(r#"<row xmlns="x" r="3"><c r="A3"><f>B1*2</f></c></row>"#).unwrap();
        assert_eq!(join(&["a".into(), "".into(), "".into(), "".into(), "".into(), "b".into()]), "a | (+4 empty) | b");
        assert_eq!(join(&["a".into(), "".into(), "b".into()]), "a |  | b");
        assert_eq!(rows(&uncomputed, &[], &[], 0.0), ["3: =B1*2"]);
    }
}
