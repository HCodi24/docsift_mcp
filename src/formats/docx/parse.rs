//! XML của Word -> các phần chữ và mục lục.
use super::{numbering::Numbering, omml};
use crate::{formats::pdf::from_symbol, model::OutlineEntry};
use roxmltree::{Document, Node};
use std::collections::{HashMap, HashSet};

/// Phần đã dài chừng này thì tiêu đề kế tiếp mở phần mới (tiêu đề liền nhau không tạo ra phần tí hon).
const MIN_PART: usize = 1_500;
/// Dài quá mức này thì cắt dù chưa gặp tiêu đề.
const MAX_PART: usize = 4_000;
const MAX_OUTLINE: usize = 300;

/// Các tệp XML cần để dựng nội dung (tệp nào không có thì để trống).
#[derive(Default)]
pub(super) struct Source {
    pub document: String,
    pub styles: String,
    pub numbering: String,
    pub relations: String,
    /// Chú thích cuối trang và cuối tài liệu.
    pub notes: [String; 2],
    /// Đầu trang và chân trang.
    pub frames: Vec<String>,
}
#[derive(Default)]
pub(super) struct Content {
    pub parts: Vec<String>,
    pub outline: Vec<OutlineEntry>,
    pub outline_cut: bool,
    /// Ảnh theo số thứ tự (ảnh 1 là phần tử đầu): (phần chứa nó, tên tệp trong file nén).
    pub images: Vec<(usize, String)>,
    /// Số ký tự của phần cuối.
    len: usize,
}

impl Content {
    fn add(&mut self, block: &str, heading: Option<usize>) {
        let size = block.chars().count() + 1;
        let new_part = self.parts.is_empty()
            || (heading.is_some() && self.len >= MIN_PART)
            || (self.len > 0 && self.len + size > MAX_PART);
        if new_part {
            self.parts.push(String::new());
            self.len = 0;
        }
        if let Some(level) = heading {
            if self.outline.len() < MAX_OUTLINE {
                self.outline.push(OutlineEntry {
                    level,
                    title: block.trim().to_owned(),
                    page: Some(self.parts.len()),
                });
            } else {
                self.outline_cut = true;
            }
        }
        let part = self.parts.last_mut().expect("vừa thêm ở trên");
        if let Some(level) = heading {
            part.push_str(&"#".repeat(level + 1));
            part.push(' ');
        }
        part.push_str(block);
        part.push('\n');
        self.len += size;
    }
}

/// Trạng thái đi theo suốt thân văn bản.
#[derive(Default)]
struct Walk {
    /// Mã kiểu -> cấp tiêu đề.
    headings: HashMap<String, usize>,
    /// Mã kiểu -> (danh sách, cấp) mà kiểu đó gắn sẵn.
    lists: HashMap<String, (String, usize)>,
    numbering: Numbering,
    /// "f3" / "e3" -> chữ chú thích cuối trang / cuối tài liệu số 3.
    notes: HashMap<String, String>,
    /// Mã quan hệ -> tên tệp ảnh.
    media: HashMap<String, String>,
    /// Ảnh vừa gặp, chờ biết nó rơi vào phần nào.
    pending: Vec<String>,
    images: usize,
    out: Content,
}

impl Walk {
    fn add(&mut self, block: &str, heading: Option<usize>) {
        self.out.add(block, heading);
        let part = self.out.parts.len();
        self.out.images.extend(self.pending.drain(..).map(|name| (part, name)));
    }

    /// Chữ một đoạn kèm số thứ tự tự động, và cấp tiêu đề nếu là tiêu đề. Đoạn trống vẫn được đếm, như Word.
    fn paragraph(&mut self, item: Node) -> (String, Option<usize>) {
        let properties = child(item, "pPr");
        let style = properties.and_then(|p| val(p, "pStyle"));
        let heading = properties
            .and_then(level_of)
            .or_else(|| style.and_then(|s| self.headings.get(s).copied()));
        let text = self.text_of(item);
        let own = properties.and_then(|p| child(p, "numPr")).map(|n| {
            (val(n, "numId").map(str::to_owned), val(n, "ilvl").and_then(|v| v.parse::<usize>().ok()))
        });
        let styled = style.and_then(|s| self.lists.get(s).cloned());
        let list = match (own, styled) {
            (Some((num, level)), styled) => {
                let level = level.or(styled.as_ref().map(|s| s.1)).unwrap_or(0);
                num.or(styled.map(|s| s.0)).map(|num| (num, level))
            }
            (None, styled) => styled,
        };
        let label = list.and_then(|(num, level)| self.numbering.label(&num, level));
        let text = text.trim();
        match label {
            // gạch đầu dòng ở tiêu đề không thêm gì
            Some(label) if !text.is_empty() && !label.is_empty() && !(label == "-" && heading.is_some()) => {
                (format!("{label} {text}"), heading)
            }
            _ => (text.to_owned(), heading),
        }
    }

    fn blocks(&mut self, node: Node) {
        for item in node.children().filter(Node::is_element) {
            match item.tag_name().name() {
                "p" => {
                    let style = child(item, "pPr").and_then(|p| val(p, "pStyle"));
                    // Mục lục tự động lặp lại các tiêu đề: bỏ cho đỡ tốn token.
                    if style.is_some_and(|s| s.to_ascii_lowercase().starts_with("toc")) {
                        continue;
                    }
                    let (text, heading) = self.paragraph(item);
                    if !text.is_empty() {
                        self.add(&text, heading);
                    }
                }
                "tbl" => {
                    for row in item.descendants().filter(|n| is(n, "tr")) {
                        let mut cells = Vec::new();
                        for cell in row.children().filter(|n| is(n, "tc")) {
                            let lines: Vec<String> = cell
                                .descendants()
                                .filter(|n| is(n, "p"))
                                .map(|p| self.paragraph(p).0)
                                .filter(|t| !t.is_empty())
                                .collect();
                            cells.push(lines.join(" "));
                        }
                        if cells.iter().any(|c| !c.is_empty()) {
                            self.add(&cells.join(" | "), None);
                        }
                    }
                }
                // khung nội dung, thay đổi được chèn...: đi vào trong
                _ => self.blocks(item),
            }
        }
    }

    /// Chữ của một đoạn; ảnh để lại dấu `[image N]`, chú thích được chèn tại chỗ.
    /// Chữ đã xóa (`delText`) và mã trường không lấy.
    fn text_of(&mut self, node: Node) -> String {
        let mut out = String::new();
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            let name = n.tag_name().name();
            match name {
                "t" => out.push_str(n.text().unwrap_or_default()),
                "tab" if n.parent().is_some_and(|p| is(&p, "r")) => out.push(' '),
                "br" => out.push(' '),
                "oMath" => out.push_str(&omml::text(n)),
                "sym" => out.extend(symbol(n)),
                "footnoteReference" | "endnoteReference" => {
                    let id = n.attributes().find(|a| a.name() == "id").map_or("", |a| a.value());
                    if let Some(note) = self.notes.get(&format!("{}{id}", &name[..1])) {
                        out.push_str(&format!(" [note: {note}]"));
                    }
                }
                // bản dự phòng cho Word cũ lặp lại cùng nội dung
                "Fallback" => {}
                _ => {
                    // ảnh: DrawingML dùng <blip embed>, kiểu cũ dùng <imagedata id>
                    let reference = match name {
                        "blip" => n.attributes().find(|a| a.name() == "embed"),
                        "imagedata" => n.attributes().find(|a| a.name() == "id"),
                        _ => None,
                    };
                    if let Some(file) = reference.and_then(|a| self.media.get(a.value())) {
                        self.images += 1;
                        self.pending.push(file.clone());
                        out.push_str(&format!("[image {}]", self.images));
                    }
                    stack.extend(n.children().filter(Node::is_element).collect::<Vec<_>>().into_iter().rev());
                }
            }
        }
        out
    }
}

pub(super) fn parse(source: &Source) -> Result<Content, roxmltree::Error> {
    let mut walk = Walk {
        numbering: Numbering::parse(&source.numbering)?,
        ..Walk::default()
    };
    if !source.styles.is_empty() {
        let styles = Document::parse(&source.styles)?;
        walk.headings = heading_styles(&styles);
        walk.lists = list_styles(&styles);
    }
    if !source.relations.is_empty() {
        walk.media = media(&Document::parse(&source.relations)?);
    }
    for (xml, (kind, prefix)) in source.notes.iter().zip([("footnote", "f"), ("endnote", "e")]) {
        if xml.is_empty() {
            continue;
        }
        let document = Document::parse(xml)?;
        // bỏ các đường kẻ phân cách (có thuộc tính type)
        for note in document.descendants().filter(|n| is(n, kind) && !n.attributes().any(|a| a.name() == "type")) {
            let text: Vec<String> = note.descendants().filter(|n| is(n, "p")).map(|p| walk.text_of(p).trim().to_owned()).collect();
            if let Some(id) = note.attributes().find(|a| a.name() == "id") {
                walk.notes.insert(format!("{prefix}{}", id.value()), text.join(" ").trim().to_owned());
            }
        }
    }
    let mut seen = HashSet::new();
    for xml in &source.frames {
        let document = Document::parse(xml)?;
        for paragraph in document.descendants().filter(|n| is(n, "p") && !n.ancestors().skip(1).any(|a| is(&a, "p"))) {
            let text = walk.text_of(paragraph).split_whitespace().collect::<Vec<_>>().join(" ");
            // số trang khác nhau giữa các chân trang: coi là một
            let key: String = text.chars().filter(|c| !c.is_ascii_digit() && !c.is_whitespace()).collect();
            if !key.is_empty() && seen.insert(key) {
                // ảnh ở đầu trang (logo) thuộc quan hệ khác, không đánh số
                walk.add(&format!("[header/footer] {text}"), None);
            }
        }
    }
    let document = Document::parse(&source.document)?;
    if let Some(body) = document.descendants().find(|n| is(n, "body")) {
        walk.blocks(body);
    }
    Ok(walk.out)
}

/// Mã quan hệ -> tên tệp trong file nén, chỉ lấy quan hệ ảnh nằm trong file.
fn media(relations: &Document) -> HashMap<String, String> {
    relations
        .descendants()
        .filter_map(|r| {
            let get = |name| r.attributes().find(|a| a.name() == name).map(|a| a.value());
            if !get("Type")?.ends_with("/image") || get("TargetMode") == Some("External") {
                return None;
            }
            let target = get("Target")?;
            let file = target.strip_prefix('/').map_or_else(|| format!("word/{target}"), str::to_owned);
            Some((get("Id")?.to_owned(), file))
        })
        .collect()
}

/// Mã kiểu -> (danh sách, cấp) khai ngay trong kiểu.
fn list_styles(styles: &Document) -> HashMap<String, (String, usize)> {
    styles
        .descendants()
        .filter(|n| is(n, "style"))
        .filter_map(|s| {
            let id = s.attributes().find(|a| a.name() == "styleId")?.value();
            let list = child(child(s, "pPr")?, "numPr")?;
            let level = val(list, "ilvl").and_then(|v| v.parse().ok()).unwrap_or(0);
            Some((id.to_owned(), (val(list, "numId")?.to_owned(), level)))
        })
        .collect()
}

/// Ký hiệu chèn bằng Insert > Symbol: `<w:sym w:font="Symbol" w:char="F0B3"/>`. Font khác Symbol thì bỏ qua.
fn symbol(node: Node) -> Option<char> {
    let get = |name| node.attributes().find(|a| a.name() == name).map(|a| a.value());
    if !get("font")?.eq_ignore_ascii_case("symbol") {
        return None;
    }
    let code = u32::from_str_radix(get("char")?, 16).ok()?;
    char::from_u32(code | 0xf000).map(from_symbol)
}

fn is(node: &Node, name: &str) -> bool {
    node.tag_name().name() == name
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| is(n, name))
}

fn val<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    child(node, name)?.attributes().find(|a| a.name() == "val").map(|a| a.value())
}

/// Cấp tiêu đề khai trong đoạn hoặc kiểu (0 là cao nhất; 9 là chữ thường).
fn level_of(properties: Node) -> Option<usize> {
    val(properties, "outlineLvl")?.parse().ok().filter(|l| *l < 9)
}

/// Mã kiểu -> cấp tiêu đề, kể cả kế thừa qua `basedOn`.
fn heading_styles(styles: &Document) -> HashMap<String, usize> {
    let all: HashMap<&str, (Option<usize>, Option<&str>)> = styles
        .descendants()
        .filter(|n| is(n, "style"))
        .filter_map(|s| {
            let id = s.attributes().find(|a| a.name() == "styleId")?.value();
            Some((id, (child(s, "pPr").and_then(level_of), val(s, "basedOn"))))
        })
        .collect();
    all.keys()
        .filter_map(|id| {
            let mut at = *id;
            // giới hạn số bước: file xấu có thể khai kế thừa vòng
            for _ in 0..10 {
                let (level, parent) = all.get(at)?;
                if let Some(level) = level {
                    return Some(((*id).to_owned(), *level));
                }
                at = (*parent)?;
            }
            None
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NS: &str = r#"xmlns:w="w""#;

    fn p(style: &str, text: &str) -> String {
        format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
    }

    #[test]
    fn headings_tables_and_parts_come_out_of_the_xml() {
        let styles = format!(r#"<w:styles {NS}><w:style w:styleId="H"><w:pPr><w:outlineLvl w:val="0"/></w:pPr></w:style><w:style w:styleId="H2"><w:basedOn w:val="H"/></w:style></w:styles>"#);
        let long = "a".repeat(MIN_PART);
        let body = format!(
            r#"<w:document {NS}><w:body>{}{}{}<w:tbl><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr></w:tbl>{}<w:p><w:r><w:delText>xóa</w:delText><w:instrText>PAGE</w:instrText></w:r></w:p></w:body></w:document>"#,
            p("TOC1", "Mục lục lặp"),
            p("H2", "Chương 1"),
            p("", &long),
            p("", "Thép"),
            p("", "CB400"),
            p("H", "Chương 2"),
        );
        let c = parse(&Source { document: body, styles, ..Source::default() }).unwrap();
        assert_eq!(c.parts.len(), 2);
        assert!(c.parts[0].starts_with("# Chương 1\n") && c.parts[0].contains("Thép | CB400\n"));
        assert_eq!(c.parts[1], "# Chương 2\n");
        assert!(!c.parts.concat().contains("Mục lục") && !c.parts.concat().contains("xóa"));
        assert_eq!(c.outline.iter().map(|e| e.page).collect::<Vec<_>>(), vec![Some(1), Some(2)]);
    }

    #[test]
    fn equations_and_inserted_symbols_are_read() {
        let document = format!(r#"<w:document {NS} xmlns:m="m"><w:body><w:p><w:r><w:t>x </w:t><w:sym w:font="Symbol" w:char="F0B3"/><w:t> </w:t></w:r><m:oMath><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f></m:oMath></w:p></w:body></w:document>"#);
        let c = parse(&Source { document, ..Source::default() }).unwrap();
        assert_eq!(c.parts, ["x ≥ 1/2\n"]);
    }

    #[test]
    fn pictures_notes_headers_and_numbers_are_kept() {
        let source = Source {
            document: format!(r#"<w:document {NS}><w:body><w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Thép</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r><w:r><w:drawing><blip embed="rId5"/></w:drawing></w:r></w:p></w:body></w:document>"#),
            numbering: format!(r#"<w:numbering {NS}><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#),
            relations: r#"<Relationships><Relationship Id="rId5" Type="x/image" Target="media/a.png"/></Relationships>"#.into(),
            notes: [format!(r#"<w:footnotes {NS}><w:footnote w:id="2"><w:p><w:r><w:t>xem TCVN</w:t></w:r></w:p></w:footnote></w:footnotes>"#), String::new()],
            frames: ["Trang 4", "Trang 5"].iter().map(|t| format!(r#"<w:ftr {NS}>{}</w:ftr>"#, p("", t))).collect(),
            ..Source::default()
        };
        let c = parse(&source).unwrap();
        assert_eq!(c.parts, ["[header/footer] Trang 4\n1. Thép [note: xem TCVN][image 1]\n"]);
        assert_eq!(c.images, [(1, "word/media/a.png".to_owned())]);
    }
}
