//! `search`: tìm chữ trong cả file, trả trang + vùng để `render` đúng chỗ.
use crate::{
    formats,
    mcp::{Tool, ToolOutput, ToolSpec},
    model::{Hit, Region},
    security,
};
use serde_json::{json, Value};
use std::fmt::Write;

const DEFAULT_HITS: usize = 20;
const MAX_HITS: usize = 100;
const MAX_SNIPPET_CHARS: usize = 160;

pub struct Search;

impl Tool for Search {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "search",
            description: "Find a phrase in the whole file (case-insensitive). Each hit has the page, a region [left,top,right,bottom] to pass straight to `render`, and the text around it. Only finds text on pages that have a text layer. For Word .docx, Excel .xlsx and PowerPoint .pptx a \"page\" is a section, block of rows or slide and there is no region.",
            schema: json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Full path to the file"},
                    "query": {"type": "string", "description": "Phrase to find"},
                    "max_hits": {"type": "integer", "minimum": 1, "maximum": MAX_HITS, "description": format!("Max hits (default {DEFAULT_HITS})")}
                },
                "required": ["path", "query"],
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
    let query = args["query"]
        .as_str()
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .ok_or("Missing parameter: query")?;
    let max_hits = args["max_hits"]
        .as_u64()
        .map_or(DEFAULT_HITS, |n| (n as usize).clamp(1, MAX_HITS));
    let (file, _) = security::readable_file(path)?;
    let (hits, total, more) = formats::search(&file, query, max_hits)?;
    Ok(describe(query, &hits, total, more))
}

fn describe(query: &str, hits: &[Hit], total: usize, more: bool) -> String {
    if hits.is_empty() {
        return format!("\"{query}\" not found in {total} pages. If the document is scanned or a drawing, the text may be inside images: check page kinds with `info`, then `render`.");
    }
    let mut out = format!(
        "\"{query}\": {} hits{} in {total} pages\n",
        hits.len(),
        if more {
            " (more exist, raise max_hits or search a more specific phrase)"
        } else {
            ""
        }
    );
    for hit in hits {
        let r = hit.region;
        // Dạng file không có vị trí trên trang (Word) thì bỏ phần vùng.
        let region = if r == Region::WHOLE {
            String::new()
        } else {
            format!(
                " region [{:.2}, {:.2}, {:.2}, {:.2}]",
                r.left, r.top, r.right, r.bottom
            )
        };
        let _ = writeln!(out, "- page {}{region}: {}", hit.page, snippet(&hit.snippet));
    }
    out
}

/// Một dòng ngắn: gộp khoảng trắng, cắt theo ký tự.
fn snippet(raw: &str) -> String {
    let flat = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= MAX_SNIPPET_CHARS {
        return flat;
    }
    format!(
        "{}…",
        flat.chars().take(MAX_SNIPPET_CHARS).collect::<String>()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_show_page_region_and_a_short_one_line_snippet() {
        let hit = Hit {
            page: 3,
            region: Region {
                left: 0.1,
                top: 0.25,
                right: 0.4,
                bottom: 0.3,
            },
            snippet: format!("a\n  b {}", "x".repeat(300)),
        };
        let text = describe("b", &[hit], 10, true);
        assert!(
            text.contains("1 hits (more exist")
                && text.contains("- page 3 region [0.10, 0.25, 0.40, 0.30]: a b x")
        );
        assert!(text.lines().nth(1).unwrap().chars().count() < 230);
    }

    #[test]
    fn no_hit_explains_why_text_search_may_miss() {
        assert!(describe("zzz", &[], 5, false).contains("inside images"));
    }

    #[test]
    fn needs_a_non_empty_query() {
        assert!(run(&json!({"path": "C:/x.pdf", "query": "  "})).is_err());
    }
}
