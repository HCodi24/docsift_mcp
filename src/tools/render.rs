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
            description: "Xem ảnh một trang hoặc một vùng của trang. Dùng khi chữ không đủ rõ (bản vẽ, sơ đồ, số liệu đáng ngờ). Ảnh tốn token, nên cắt đúng vùng cần xem thay vì lấy cả trang.",
            schema: json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Đường dẫn đầy đủ tới file"},
                    "page": {"type": "integer", "minimum": 1, "description": "Số trang, tính từ 1"},
                    "region": {
                        "type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4,
                        "description": "Vùng cần xem [trái, trên, phải, dưới], mỗi số từ 0 đến 1 tính từ góc trên bên trái của trang. Bỏ trống để lấy cả trang."
                    },
                    "max_side": {"type": "integer", "minimum": MIN_SIDE, "maximum": MAX_SIDE, "description": format!("Cạnh dài của ảnh, điểm ảnh (mặc định {DEFAULT_SIDE}). Càng lớn càng rõ và càng tốn token.")}
                },
                "required": ["path", "page"],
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
    let path = args["path"].as_str().ok_or("Thiếu tham số path")?;
    let page = args["page"].as_u64().filter(|p| *p >= 1).ok_or("Thiếu tham số page (số nguyên từ 1)")? as usize;
    let region = parse_region(&args["region"])?;
    let side = args["max_side"].as_u64().map_or(DEFAULT_SIDE, |s| s.clamp(MIN_SIDE as u64, MAX_SIDE as u64) as u32);
    let (file, _) = security::readable_file(path)?;
    let image = formats::render(&file, page, region, side)?;
    let area = if region == Region::WHOLE {
        "cả trang".to_owned()
    } else {
        format!("vùng trái {} trên {} phải {} dưới {}", region.left, region.top, region.right, region.bottom)
    };
    Ok(ToolOutput {
        content: vec![
            Content::Text(format!("trang {page}/{}, {area}, ảnh {}x{} px", image.pages, image.width, image.height)),
            Content::Image { bytes: image.png, mime: "image/png" },
        ],
        is_error: false,
    })
}

fn parse_region(value: &Value) -> Result<Region, String> {
    if value.is_null() {
        return Ok(Region::WHOLE);
    }
    let bad = || "region phải là 4 số [trái, trên, phải, dưới], mỗi số từ 0 đến 1, trái < phải và trên < dưới".to_owned();
    let numbers: Vec<f32> = value.as_array().ok_or_else(bad)?.iter().filter_map(|v| v.as_f64().map(|n| n as f32)).collect();
    let [left, top, right, bottom] = numbers[..] else { return Err(bad()) };
    let in_range = |n: f32| (0.0..=1.0).contains(&n);
    if ![left, top, right, bottom].into_iter().all(in_range) || left >= right || top >= bottom {
        return Err(bad());
    }
    Ok(Region { left, top, right, bottom })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_defaults_to_the_whole_page_and_rejects_bad_boxes() {
        assert_eq!(parse_region(&Value::Null), Ok(Region::WHOLE));
        assert_eq!(parse_region(&json!([0.1, 0.2, 0.5, 0.9])), Ok(Region { left: 0.1, top: 0.2, right: 0.5, bottom: 0.9 }));
        for bad in [json!([0.5, 0.2, 0.1, 0.9]), json!([0, 0, 1]), json!([0, 0, 1, 1.5]), json!("x"), json!([0, 0, "a", 1])] {
            assert!(parse_region(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn needs_path_and_a_positive_page() {
        assert!(Render.call(&json!({"page": 1})).is_error);
        assert!(Render.call(&json!({"path": "C:\\a.pdf"})).is_error);
        assert!(Render.call(&json!({"path": "C:\\a.pdf", "page": 0})).is_error);
    }
}
