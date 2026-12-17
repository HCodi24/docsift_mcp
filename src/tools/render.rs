//! `render`: ảnh một trang hoặc một vùng, khi chữ không đủ (bản vẽ, sơ đồ, chữ đáng ngờ).
use crate::{
    formats,
    mcp::{Content, Tool, ToolOutput, ToolSpec},
    model::Region,
    security,
};
use serde_json::{json, Value};

const DEFAULT_SIDE: u32 = 1400;
const MIN_SIDE: u32 = 200;
const MAX_SIDE: u32 = 2000;

pub struct Render;

impl Tool for Render {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "render",
            description: "View an image of a page or a region of it, or (Word .docx, PowerPoint .pptx) an embedded picture by the number `read` shows as [image N]. Use when text is not enough (drawings, diagrams, doubtful figures). Images cost tokens: crop to the region you need instead of the whole page.",
            schema: json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Full path to the file"},
                    "page": {"type": "integer", "minimum": 1, "description": "Page number, from 1"},
                    "image": {"type": "integer", "minimum": 1, "description": "Word .docx and PowerPoint .pptx only: the picture number from [image N]. Use instead of page."},
                    "region": {
                        "type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4,
                        "description": "Region to view [left, top, right, bottom], each 0 to 1 from the top-left corner of the page. Omit for the whole page."
                    },
                    "max_side": {"type": "integer", "minimum": MIN_SIDE, "maximum": MAX_SIDE, "description": format!("Long side of the image in pixels (default {DEFAULT_SIDE}). Larger is clearer and costs more tokens.")}
                },
                "required": ["path"],
            }),
            read_only: true,
        }
    }

    fn call(&self, args: &Value) -> ToolOutput {
        match run(args) {
            Ok(output) => output,
            Err(message) => ToolOutput::error(message),
        }
    }
}

fn run(args: &Value) -> Result<ToolOutput, String> {
    let path = args["path"].as_str().ok_or("Missing parameter: path")?;
    if let Some(number) = args["image"].as_u64() {
        let side = side_of(args);
        let (file, _) = security::readable_file(path)?;
        let image = formats::embedded_image(&file, number as usize, side)?;
        let caption = format!("image {number}/{}, {}x{} px", image.pages, image.width, image.height);
        return Ok(with_image(caption, image.png));
    }
    let page = args["page"]
        .as_u64()
        .filter(|p| *p >= 1)
        .ok_or("Missing parameter: page (integer from 1)")? as usize;
    let region = parse_region(&args["region"])?;
    let side = side_of(args);
    let (file, _) = security::readable_file(path)?;
    let image = formats::render(&file, page, region, side)?;
    let area = if region == Region::WHOLE {
        "whole page".to_owned()
    } else {
        format!(
            "region left {} top {} right {} bottom {}",
            region.left, region.top, region.right, region.bottom
        )
    };
    let caption = format!("page {page}/{}, {area}, image {}x{} px", image.pages, image.width, image.height);
    Ok(with_image(caption, image.png))
}

fn side_of(args: &Value) -> u32 {
    args["max_side"].as_u64().map_or(DEFAULT_SIDE, |s| {
        s.clamp(MIN_SIDE as u64, MAX_SIDE as u64) as u32
    })
}

fn with_image(caption: String, png: Vec<u8>) -> ToolOutput {
    ToolOutput {
        content: vec![
            Content::Text(caption),
            Content::Image {
                bytes: png,
                mime: "image/png",
            },
        ],
        is_error: false,
    }
}

fn parse_region(value: &Value) -> Result<Region, String> {
    if value.is_null() {
        return Ok(Region::WHOLE);
    }
    let bad = || {
        "region must be 4 numbers [left, top, right, bottom], each 0 to 1, left < right and top < bottom".to_owned()
    };
    let numbers: Vec<f32> = value
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .filter_map(|v| v.as_f64().map(|n| n as f32))
        .collect();
    let [left, top, right, bottom] = numbers[..] else {
        return Err(bad());
    };
    let in_range = |n: f32| (0.0..=1.0).contains(&n);
    if ![left, top, right, bottom].into_iter().all(in_range) || left >= right || top >= bottom {
        return Err(bad());
    }
    Ok(Region {
        left,
        top,
        right,
        bottom,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_defaults_to_the_whole_page_and_rejects_bad_boxes() {
        assert_eq!(parse_region(&Value::Null), Ok(Region::WHOLE));
        assert_eq!(
            parse_region(&json!([0.1, 0.2, 0.5, 0.9])),
            Ok(Region {
                left: 0.1,
                top: 0.2,
                right: 0.5,
                bottom: 0.9
            })
        );
        for bad in [
            json!([0.5, 0.2, 0.1, 0.9]),
            json!([0, 0, 1]),
            json!([0, 0, 1, 1.5]),
            json!("x"),
            json!([0, 0, "a", 1]),
        ] {
            assert!(parse_region(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn needs_path_and_a_positive_page() {
        assert!(Render.call(&json!({"page": 1})).is_error);
        assert!(Render.call(&json!({"path": "C:\\a.pdf"})).is_error);
        assert!(
            Render
                .call(&json!({"path": "C:\\a.pdf", "page": 0}))
                .is_error
        );
    }
}
