//! `info`: tổng quan một tài liệu và mục lục, để AI biết nên đọc trang nào.
use crate::{
    formats,
    mcp::{Tool, ToolOutput, ToolSpec},
    model::DocInfo,
    security,
};
use serde_json::{json, Value};
use std::fmt::Write;

const SHOWN_SIZES: usize = 3;
const MAX_TITLE_CHARS: usize = 120;

pub struct Info;

impl Tool for Info {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "info",
            description: "Xem tổng quan một tài liệu (số trang, khổ giấy, tiêu đề, mục lục bookmark). Gọi đầu tiên, trước khi đọc nội dung.",
            schema: json!({
                "type": "object",
                "properties": {"path": {"type": "string", "description": "Đường dẫn đầy đủ tới file, ví dụ C:\\Users\\a\\bao-cao.pdf"}},
                "required": ["path"],
            }),
            read_only: true,
        }
    }

    fn call(&self, args: &Value) -> ToolOutput {
        let Some(path) = args["path"].as_str() else {
            return ToolOutput::error("Thiếu tham số path");
        };
        let result = security::readable_file(path).and_then(|(file, bytes)| formats::info(&file, bytes));
        match result {
            Ok(info) => ToolOutput::text(describe(&file_name(path), &info)),
            Err(message) => ToolOutput::error(message),
        }
    }
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_owned()
}

fn describe(name: &str, info: &DocInfo) -> String {
    let mut text = format!(
        "file: {name} | {} | {} trang | {:.1} MB\n",
        info.format,
        info.pages,
        info.bytes as f64 / 1_048_576.0
    );
    if !info.sizes.is_empty() {
        let shown: Vec<String> = info.sizes.iter().take(SHOWN_SIZES).map(|(size, n)| format!("{n} trang {size}")).collect();
        let more = info.sizes.len().saturating_sub(SHOWN_SIZES);
        let _ = writeln!(text, "khổ giấy: {}{}", shown.join(", "), if more > 0 { format!(", còn {more} khổ khác") } else { String::new() });
    }
    if let Some(title) = &info.title {
        let _ = writeln!(text, "tiêu đề: {}", title.chars().take(MAX_TITLE_CHARS).collect::<String>());
    }
    if info.outline.is_empty() {
        text.push_str("mục lục: file không có bookmark\n");
    } else {
        let _ = writeln!(text, "mục lục ({} mục{}):", info.outline.len(), if info.outline_cut { ", đã cắt bớt" } else { "" });
        for entry in &info.outline {
            let page = entry.page.map(|p| format!(" (trang {p})")).unwrap_or_default();
            let _ = writeln!(text, "{}- {}{page}", "  ".repeat(entry.level), entry.title.chars().take(MAX_TITLE_CHARS).collect::<String>());
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::OutlineEntry;

    fn entry(level: usize, title: &str, page: Option<usize>) -> OutlineEntry {
        OutlineEntry { level, title: title.into(), page }
    }

    #[test]
    fn describes_size_title_and_nested_outline() {
        let info = DocInfo {
            format: "PDF",
            bytes: 3 * 1_048_576,
            pages: 12,
            title: Some("Báo cáo".into()),
            sizes: vec![("210x297 mm".into(), 10), ("297x420 mm".into(), 2)],
            outline: vec![entry(0, "Mở đầu", Some(1)), entry(1, "Mục tiêu", Some(2)), entry(0, "Phụ lục", None)],
            outline_cut: false,
        };
        let text = describe("a.pdf", &info);
        assert!(text.starts_with("file: a.pdf | PDF | 12 trang | 3.0 MB\n"));
        assert!(text.contains("khổ giấy: 10 trang 210x297 mm, 2 trang 297x420 mm\n"));
        assert!(text.contains("tiêu đề: Báo cáo\n"));
        assert!(text.contains("- Mở đầu (trang 1)\n  - Mục tiêu (trang 2)\n- Phụ lục\n"));
    }

    #[test]
    fn says_so_when_there_is_no_outline() {
        let info = DocInfo { format: "PDF", bytes: 0, pages: 1, title: None, sizes: vec![], outline: vec![], outline_cut: false };
        assert!(describe("a.pdf", &info).contains("không có bookmark"));
    }

    #[test]
    fn rejects_missing_path_and_unreadable_file() {
        assert!(Info.call(&json!({})).is_error);
        assert!(Info.call(&json!({"path": "relative.pdf"})).is_error);
    }
}
