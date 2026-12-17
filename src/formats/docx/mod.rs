//! Word `.docx`: chữ, tiêu đề và bảng lấy thẳng từ XML. Word không lưu số trang, nên "trang" ở đây là một
//! phần theo thứ tự đọc, cắt tại tiêu đề. Không dựng được ảnh trang,
//! chỉ xem được ảnh nhúng.
mod images;
mod numbering;
pub(crate) mod omml;
mod parse;
mod read;
mod search;

pub use images::{export, view};
pub use read::read;
pub use search::search;

use crate::model::DocInfo;
use parse::{parse, Content, Source};
use std::{fs::File, io::Read, path::Path};

/// Trần khi giải nén một tệp XML, chặn file nén độc.
const MAX_XML: u64 = 64 * 1024 * 1024;

pub fn info(path: &Path, bytes: u64) -> Result<DocInfo, String> {
    let content = load(path)?;
    Ok(DocInfo {
        format: "DOCX",
        bytes,
        pages: content.parts.len(),
        title: None,
        sizes: Vec::new(),
        outline: content.outline,
        outline_cut: content.outline_cut,
        kinds: Vec::new(),
        sheets: Vec::new(),
    })
}

type Zip = zip::ZipArchive<File>;

fn bad(e: &dyn std::fmt::Display) -> String {
    format!("Cannot open DOCX (damaged, password-protected, or not a Word file): {e}")
}

fn open(path: &Path) -> Result<Zip, String> {
    let file = File::open(path).map_err(|e| bad(&e))?;
    zip::ZipArchive::new(file).map_err(|e| bad(&e))
}

fn read_entry(zip: &mut Zip, name: &str) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    zip.by_name(name)
        .map_err(|e| bad(&e))?
        .take(MAX_XML)
        .read_to_end(&mut data)
        .map_err(|e| bad(&e))?;
    Ok(data)
}

fn load(path: &Path) -> Result<Content, String> {
    let mut zip = open(path)?;
    let mut text = |name: &str| read_entry(&mut zip, name).map(|d| String::from_utf8_lossy(&d).into_owned());
    let document = text("word/document.xml")?;
    let mut optional = |name: &str| text(name).unwrap_or_default();
    let source = Source {
        document,
        styles: optional("word/styles.xml"),
        numbering: optional("word/numbering.xml"),
        relations: optional("word/_rels/document.xml.rels"),
        notes: [optional("word/footnotes.xml"), optional("word/endnotes.xml")],
        // đầu trang trước, chân trang sau
        frames: ["header", "footer"]
            .iter()
            .flat_map(|kind| (1..=12).map(move |i| format!("word/{kind}{i}.xml")))
            .map(|name| optional(&name))
            .filter(|xml| !xml.is_empty())
            .collect(),
    };
    parse(&source).map_err(|e| bad(&e))
}
