//! XML của PowerPoint -> chữ từng slide và danh sách slide.
use crate::{formats::docx::omml, model::OutlineEntry};
use roxmltree::{Document, Node};
use std::{collections::HashMap, fs::File, io::Read, path::Path};

/// Trần khi giải nén một tệp XML, chặn file nén độc.
const MAX_XML: u64 = 64 * 1024 * 1024;
const MAX_SLIDES: usize = 2_000;

#[derive(Default)]
pub(super) struct Content {
    /// Mỗi slide một phần.
    pub parts: Vec<String>,
    pub outline: Vec<OutlineEntry>,
    /// Ảnh theo số thứ tự: (slide chứa nó, tên tệp trong file nén).
    pub images: Vec<(usize, String)>,
}

fn bad(e: &dyn std::fmt::Display) -> String {
    format!("Cannot open PPTX (damaged, password-protected, or not a PowerPoint file): {e}")
}

type Zip = zip::ZipArchive<File>;

fn entry(zip: &mut Zip, name: &str) -> Result<String, String> {
    let mut data = Vec::new();
    zip.by_name(name).map_err(|e| bad(&e))?.take(MAX_XML).read_to_end(&mut data).map_err(|e| bad(&e))?;
    Ok(String::from_utf8_lossy(&data).into_owned())
}

pub(super) fn load(path: &Path) -> Result<Content, String> {
    let mut zip = zip::ZipArchive::new(File::open(path).map_err(|e| bad(&e))?).map_err(|e| bad(&e))?;
    let presentation = entry(&mut zip, "ppt/presentation.xml")?;
    let presentation = Document::parse(&presentation).map_err(|e| bad(&e))?;
    let relations = relations(&entry(&mut zip, "ppt/_rels/presentation.xml.rels")?, "ppt/")?;

    let mut out = Content::default();
    let slide_ids = presentation.descendants().filter(|n| n.tag_name().name() == "sldId").filter_map(|n| {
        // <p:sldId id="256" r:id="rId2">: lấy mã quan hệ (có tiền tố), không phải số 256
        n.attributes().find(|a| a.name() == "id" && a.namespace().is_some()).map(|a| a.value())
    });
    for id in slide_ids.take(MAX_SLIDES) {
        let Some((_, file)) = relations.get(id) else { continue };
        let number = out.parts.len() + 1;
        let xml = entry(&mut zip, file)?;
        let own = relations_of(&mut zip, file);
        let notes = own.values().find(|(kind, _)| kind.ends_with("/notesSlide")).and_then(|(_, f)| entry(&mut zip, f).ok());
        let media: HashMap<String, String> = own.iter().filter(|(_, (kind, _))| kind.ends_with("/image")).map(|(id, (_, f))| (id.clone(), f.clone())).collect();
        let slide = slide(&xml, notes.as_deref(), &media, out.images.len()).map_err(|e| bad(&e))?;
        let title = if slide.title.is_empty() { format!("Slide {number}") } else { slide.title.clone() };
        out.outline.push(OutlineEntry { level: 0, title: format!("{title}{}", if slide.hidden { " (hidden)" } else { "" }), page: Some(number) });
        out.images.extend(slide.images.into_iter().map(|f| (number, f)));
        out.parts.push(slide.text);
    }
    if out.parts.is_empty() {
        return Err("Presentation has no slides".into());
    }
    Ok(out)
}

/// Mã quan hệ -> (loại, tên tệp trong file nén). Đích tính từ thư mục `base`.
fn relations(xml: &str, base: &str) -> Result<HashMap<String, (String, String)>, String> {
    let doc = Document::parse(xml).map_err(|e| bad(&e))?;
    Ok(doc
        .descendants()
        .filter_map(|r| {
            if attr(r, "TargetMode") == Some("External") {
                return None;
            }
            Some((attr(r, "Id")?.to_owned(), (attr(r, "Type")?.to_owned(), resolve(base, attr(r, "Target")?))))
        })
        .collect())
}

/// Quan hệ của một tệp trong file nén (rỗng nếu tệp không có).
fn relations_of(zip: &mut Zip, file: &str) -> HashMap<String, (String, String)> {
    let (dir, name) = file.rsplit_once('/').unwrap_or(("", file));
    entry(zip, &format!("{dir}/_rels/{name}.rels")).ok().and_then(|xml| relations(&xml, &format!("{dir}/")).ok()).unwrap_or_default()
}

/// Đường dẫn trong file nén: "/x" tính từ gốc, còn lại tính từ `base`; xử lý "..".
fn resolve(base: &str, target: &str) -> String {
    let joined = target.strip_prefix('/').map_or_else(|| format!("{base}{target}"), str::to_owned);
    let mut parts: Vec<&str> = Vec::new();
    for piece in joined.split('/') {
        match piece {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            p => parts.push(p),
        }
    }
    parts.join("/")
}

pub(super) struct Slide {
    pub title: String,
    pub hidden: bool,
    pub text: String,
    pub images: Vec<String>,
}

/// Chữ của một slide: tiêu đề, nội dung theo thứ tự trong file, ghi chú của người nói.
/// `before`: số ảnh đã gặp ở các slide trước, để đánh số tiếp.
pub(super) fn slide(xml: &str, notes: Option<&str>, media: &HashMap<String, String>, before: usize) -> Result<Slide, roxmltree::Error> {
    let doc = Document::parse(xml)?;
    let mut s = Slide { title: String::new(), hidden: attr(doc.root_element(), "show") == Some("0"), text: String::new(), images: Vec::new() };
    let mut body = Vec::new();
    shapes(doc.root_element(), media, before, &mut s, &mut body);
    s.text = format!("## {}{}\n", if s.title.is_empty() { "Slide".to_owned() } else { s.title.clone() }, if s.hidden { " (hidden)" } else { "" });
    for line in body {
        s.text.push_str(&line);
        s.text.push('\n');
    }
    if let Some(notes) = notes {
        let notes = Document::parse(notes)?;
        let text: Vec<String> = notes
            .descendants()
            .filter(|n| n.tag_name().name() == "sp" && placeholder(*n) == Some("body"))
            .flat_map(paragraphs)
            .collect();
        if !text.is_empty() {
            s.text.push_str(&format!("[notes] {}\n", text.join(" ")));
        }
    }
    Ok(s)
}

fn shapes(node: Node, media: &HashMap<String, String>, before: usize, s: &mut Slide, body: &mut Vec<String>) {
    for item in node.children().filter(Node::is_element) {
        match item.tag_name().name() {
            "sp" => {
                let lines = paragraphs(item);
                if matches!(placeholder(item), Some("title" | "ctrTitle")) && s.title.is_empty() {
                    s.title = lines.join(" ");
                } else {
                    body.extend(lines);
                }
            }
            "graphicFrame" => {
                let any = |name: &str| item.descendants().any(|n| n.tag_name().name() == name);
                if any("tbl") {
                    for row in item.descendants().filter(|n| n.tag_name().name() == "tr") {
                        let cells: Vec<String> = row.children().filter(|n| n.tag_name().name() == "tc").map(|c| paragraphs(c).join(" ")).collect();
                        if cells.iter().any(|c| !c.is_empty()) {
                            body.push(cells.join(" | "));
                        }
                    }
                } else if any("chart") {
                    body.push("[chart: data not read]".into());
                } else if any("relIds") {
                    body.push("[diagram: not read]".into());
                }
            }
            "pic" => {
                let file = item.descendants().find(|n| n.tag_name().name() == "blip").and_then(|n| attr(n, "embed")).and_then(|id| media.get(id));
                match file {
                    Some(file) => {
                        s.images.push(file.clone());
                        body.push(format!("[image {}]", before + s.images.len()));
                    }
                    None => body.push("[image: not embedded]".into()),
                }
            }
            "Fallback" => {}
            // nhóm hình, bản dự phòng kiểu mc:AlternateContent: đi vào trong
            "grpSp" | "spTree" | "cSld" | "sld" | "AlternateContent" | "Choice" => shapes(item, media, before, s, body),
            _ => {}
        }
    }
}

/// Loại ô giữ chỗ của hình (`title`, `body`, `sldNum`...), nếu là ô giữ chỗ.
fn placeholder<'a>(shape: Node<'a, '_>) -> Option<&'a str> {
    let ph = shape.descendants().find(|n| n.tag_name().name() == "ph")?;
    Some(attr(ph, "type").unwrap_or("body"))
}

/// Các đoạn chữ không rỗng của một hình hay một ô bảng; đoạn thụt vào có khoảng trắng đầu dòng.
fn paragraphs(node: Node) -> Vec<String> {
    node.descendants()
        .filter(|n| n.tag_name().name() == "p" && !n.ancestors().skip(1).any(|a| a.tag_name().name() == "p"))
        .filter_map(|p| {
            let text = run_text(p).split_whitespace().collect::<Vec<_>>().join(" ");
            let level: usize = p.children().find(|n| n.tag_name().name() == "pPr").and_then(|n| attr(n, "lvl")).and_then(|v| v.parse().ok()).unwrap_or(0);
            (!text.is_empty()).then(|| format!("{}{text}", "  ".repeat(level.min(4))))
        })
        .collect()
}

fn run_text(node: Node) -> String {
    let mut out = String::new();
    for n in node.children().filter(Node::is_element) {
        match n.tag_name().name() {
            "t" => out.push_str(n.text().unwrap_or_default()),
            "br" => out.push(' '),
            "oMath" => out.push_str(&omml::text(n)),
            "Fallback" | "pPr" | "endParaRPr" => {}
            _ => out.push_str(&run_text(n)),
        }
    }
    out
}

fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes().find(|a| a.name() == name).map(|a| a.value())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_gives_title_text_table_notes_pictures_and_formulas() {
        let xml = r#"<p:sld xmlns:p="p" xmlns:a="a" xmlns:m="m" xmlns:r="r" show="0"><p:cSld><p:spTree>
          <p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Kết quả</a:t></a:r></a:p></p:txBody></p:sp>
          <p:sp><p:nvSpPr><p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Doanh thu tăng</a:t></a:r><a:br/><a:r><a:t>20%</a:t></a:r></a:p><a:p><a:pPr lvl="1"/><a:r><a:t>Quý 3</a:t></a:r></a:p><a:p><a:r><a:t>Công thức: </a:t></a:r><m:oMath><m:sSup><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath></a:p></p:txBody></p:sp>
          <p:grpSp><p:pic><p:blipFill><a:blip r:embed="rId2"/></p:blipFill></p:pic></p:grpSp>
          <p:graphicFrame><a:tbl><a:tr><a:tc><a:txBody><a:p><a:r><a:t>Mã</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:p><a:r><a:t>SL</a:t></a:r></a:p></a:txBody></a:tc></a:tr></a:tbl></p:graphicFrame>
          <p:graphicFrame><c:chart xmlns:c="c"/></p:graphicFrame>
        </p:spTree></p:cSld></p:sld>"#;
        let notes = r#"<p:notes xmlns:p="p" xmlns:a="a"><p:sp><p:nvSpPr><p:nvPr><p:ph type="sldImg"/></p:nvPr></p:nvSpPr></p:sp><p:sp><p:nvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Nhớ nhắc số liệu</a:t></a:r></a:p></p:txBody></p:sp></p:notes>"#;
        let media = HashMap::from([("rId2".to_owned(), "ppt/media/image1.png".to_owned())]);
        let ids = Document::parse(r#"<p:sldId xmlns:p="p" xmlns:r="r" id="256" r:id="rId2"/>"#).unwrap();
        assert_eq!(ids.root_element().attributes().find(|a| a.name() == "id" && a.namespace().is_some()).map(|a| a.value()), Some("rId2"));
        let s = slide(xml, Some(notes), &media, 3).unwrap();
        assert_eq!(s.title, "Kết quả");
        assert!(s.hidden);
        assert_eq!(s.images, ["ppt/media/image1.png"]);
        assert_eq!(
            s.text,
            "## Kết quả (hidden)\nDoanh thu tăng 20%\n  Quý 3\nCông thức: x^2\n[image 4]\nMã | SL\n[chart: data not read]\n[notes] Nhớ nhắc số liệu\n"
        );
        assert_eq!(resolve("ppt/slides/", "../media/a.png"), "ppt/media/a.png");
        assert_eq!(resolve("ppt/", "/ppt/slides/s1.xml"), "ppt/slides/s1.xml");
    }
}
