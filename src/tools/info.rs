//! `info`: tổng quan một tài liệu và mục lục, để AI biết nên đọc trang nào.
use crate::{
    formats,
    mcp::{Tool, ToolOutput, ToolSpec},
    model::{DocInfo, OutlineEntry},
    security,
};
use serde_json::{json, Value};
use std::fmt::Write;

const SHOWN_SIZES: usize = 3;
const MAX_TITLE_CHARS: usize = 120;
const MAX_KIND_RUNS: usize = 20;

pub struct Info;

impl Tool for Info {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "info",
            description: "Overview of a PDF, Word .docx, Excel .xlsx or PowerPoint .pptx file (page count, paper size, title, bookmark outline, page kinds, and for drawing sets a table of page | code | name of every sheet). Call first: for \"which page is drawing X\" or \"what is on page N\" the table answers without reading pages.",
            schema: json!({
                "type": "object",
                "properties": {"path": {"type": "string", "description": "Full path to the file, e.g. C:\\Users\\a\\report.pdf"}},
                "required": ["path"],
            }),
            read_only: true,
        }
    }

    fn call(&self, args: &Value) -> ToolOutput {
        let Some(path) = args["path"].as_str() else {
            return ToolOutput::error("Missing parameter: path");
        };
        let result =
            security::readable_file(path).and_then(|(file, bytes)| formats::info(&file, bytes));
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
        "file: {name} | {} | {} {} | {:.1} MB\n",
        info.format,
        info.pages,
        // Word không có trang cố định
        match info.format {
            "DOCX" => "sections (use as pages)",
            "PPTX" => "slides",
            "XLSX" => "blocks of rows (use as pages; the outline lists the sheets)",
            _ => "pages",
        },
        info.bytes as f64 / 1_048_576.0
    );
    if !info.sizes.is_empty() {
        let shown: Vec<String> = info
            .sizes
            .iter()
            .take(SHOWN_SIZES)
            .map(|(size, n)| format!("{n} pages {size}"))
            .collect();
        let more = info.sizes.len().saturating_sub(SHOWN_SIZES);
        let _ = writeln!(
            text,
            "paper: {}{}",
            shown.join(", "),
            if more > 0 {
                format!(", {more} more sizes")
            } else {
                String::new()
            }
        );
    }
    if !info.kinds.is_empty() {
        let runs: Vec<String> = info
            .kinds
            .iter()
            .take(MAX_KIND_RUNS)
            .map(|run| {
                if run.from == run.to {
                    format!("{} {}", run.from, run.kind.label())
                } else {
                    format!("{}-{} {}", run.from, run.to, run.kind.label())
                }
            })
            .collect();
        let more = info.kinds.len().saturating_sub(MAX_KIND_RUNS);
        let _ = writeln!(
            text,
            "page kinds: {}{}",
            runs.join(", "),
            if more > 0 {
                format!(", {more} more runs")
            } else {
                String::new()
            }
        );
    }
    if let Some(title) = &info.title {
        let _ = writeln!(
            text,
            "title: {}",
            title.chars().take(MAX_TITLE_CHARS).collect::<String>()
        );
    }
    if info.outline.is_empty() {
        text.push_str("outline: none (no bookmarks)\n");
    } else {
        // Mục đã có nguyên trong bảng bản vẽ bên dưới thì không in lại.
        let in_sheets = |e: &OutlineEntry| {
            info.sheets.iter().any(|s| {
                e.page == Some(s.page)
                    && e.title.strip_prefix(&s.code).is_some_and(|rest| rest.trim() == s.name)
            })
        };
        let repeated = info.outline.iter().filter(|e| in_sheets(e)).count();
        let note = if repeated > 0 {
            format!(", {repeated} listed only under sheets")
        } else {
            String::new()
        };
        let _ = writeln!(
            text,
            "outline ({} entries{}{note}):",
            info.outline.len(),
            if info.outline_cut {
                ", truncated"
            } else {
                ""
            }
        );
        for entry in info.outline.iter().filter(|e| !in_sheets(e)) {
            let page = entry
                .page
                .map(|p| format!(" (page {p})"))
                .unwrap_or_default();
            let _ = writeln!(
                text,
                "{}- {}{page}",
                "  ".repeat(entry.level),
                entry
                    .title
                    .chars()
                    .take(MAX_TITLE_CHARS)
                    .collect::<String>()
            );
        }
    }
    if !info.sheets.is_empty() {
        let _ = writeln!(text, "sheets ({}), page | code | name:", info.sheets.len());
        for sheet in &info.sheets {
            let _ = writeln!(text, "{} | {} | {}", sheet.page, sheet.code, sheet.name);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{kind_runs, PageKind, Sheet};

    fn entry(level: usize, title: &str, page: Option<usize>) -> OutlineEntry {
        OutlineEntry {
            level,
            title: title.into(),
            page,
        }
    }

    #[test]
    fn describes_size_title_and_nested_outline() {
        let info = DocInfo {
            format: "PDF",
            bytes: 3 * 1_048_576,
            pages: 12,
            title: Some("Báo cáo".into()),
            sizes: vec![("210x297 mm".into(), 10), ("297x420 mm".into(), 2)],
            outline: vec![
                entry(0, "Mở đầu", Some(1)),
                entry(1, "Mục tiêu", Some(2)),
                entry(0, "Phụ lục", None),
            ],
            outline_cut: false,
            kinds: kind_runs(&[PageKind::Text, PageKind::Text, PageKind::Scan]),
            sheets: vec![],
        };
        let text = describe("a.pdf", &info);
        assert!(text.contains(
            "page kinds: 1-2 text, 3 scan
"
        ));
        assert!(text.starts_with("file: a.pdf | PDF | 12 pages | 3.0 MB\n"));
        assert!(text.contains("paper: 10 pages 210x297 mm, 2 pages 297x420 mm\n"));
        assert!(text.contains("title: Báo cáo\n"));
        assert!(text.contains("- Mở đầu (page 1)\n  - Mục tiêu (page 2)\n- Phụ lục\n"));
    }

    #[test]
    fn an_outline_entry_that_the_sheet_table_repeats_is_printed_once() {
        let info = DocInfo {
            format: "PDF",
            bytes: 0,
            pages: 5,
            title: None,
            sizes: vec![],
            outline: vec![entry(0, "Phần A", Some(1)), entry(1, "KT01-01 MẶT BẰNG", Some(4))],
            outline_cut: false,
            kinds: vec![],
            sheets: vec![Sheet {
                page: 4,
                code: "KT01-01".into(),
                name: "MẶT BẰNG".into(),
            }],
        };
        let text = describe("a.pdf", &info);
        assert!(text.contains("- Phần A (page 1)"));
        assert!(text.contains("1 listed only under sheets"));
        assert_eq!(text.matches("MẶT BẰNG").count(), 1);
    }

    #[test]
    fn says_so_when_there_is_no_outline() {
        let info = DocInfo {
            format: "PDF",
            bytes: 0,
            pages: 1,
            title: None,
            sizes: vec![],
            outline: vec![],
            outline_cut: false,
            kinds: vec![],
            sheets: vec![],
        };
        assert!(describe("a.pdf", &info).contains("no bookmarks"));
    }

    #[test]
    fn rejects_missing_path_and_unreadable_file() {
        assert!(Info.call(&json!({})).is_error);
        assert!(Info.call(&json!({"path": "relative.pdf"})).is_error);
    }
}
