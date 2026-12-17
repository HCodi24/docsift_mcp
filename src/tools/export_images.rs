//! `export_images`: lưu ảnh gốc của các trang PDF vào thư mục, để dùng lại (không phải để AI đọc).
use super::read::parse_pages;
use crate::{
    formats::{self, ImageReport},
    mcp::{Tool, ToolOutput, ToolSpec},
    security,
};
use serde_json::{json, Value};
use std::{fmt::Write, path::Path};

pub struct ExportImages;

impl Tool for ExportImages {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "export_images",
            description: "Use when the user asks to get, extract or save images/photos from a PDF, Word .docx or PowerPoint .pptx (no script or extra library needed). Saves the original pictures embedded in PDF pages or Word sections or PowerPoint slides as files, at their stored resolution, for the user to reuse. Not for reading a page (use `render`). Vector drawings and text are not pictures and are not saved. Existing files are never overwritten.",
            schema: json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Full path to the PDF, .docx or .pptx"},
                    "pages": {"type": "string", "description": "Pages to take pictures from: \"3\", \"2-5\" or \"1,5,12-13\" (at most 20 per call)"},
                    "out_dir": {"type": "string", "description": "Full path of the folder to save into (created if missing). Ask the user if you do not know it."}
                },
                "required": ["path", "pages", "out_dir"],
            }),
            read_only: false,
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
    let need = |name: &str| args[name].as_str().ok_or(format!("Missing parameter: {name}"));
    let ranges = parse_pages(need("pages")?)?;
    let (file, _) = security::readable_file(need("path")?)?;
    let dir = security::writable_dir(need("out_dir")?)?;
    let report = formats::export_images(&file, &ranges, &dir)?;
    Ok(describe(&dir, &report))
}

fn describe(dir: &Path, report: &ImageReport) -> String {
    let mut out = format!("{} pictures saved to {}\n", report.saved.len(), dir.display());
    if report.full {
        out.push_str("Stopped at the file limit, call again with fewer pages.\n");
    }
    for (count, why) in [
        (report.existing, "not written: a file with that name already exists"),
        (report.repeated, "repeats of a saved picture skipped"),
        (report.small, "tiny pictures (icons) skipped"),
        (report.failed, "could not be decoded"),
    ] {
        if count > 0 {
            let _ = writeln!(out, "{count} {why}");
        }
    }
    for line in &report.saved {
        let _ = writeln!(out, "- {line}");
    }
    out
}
