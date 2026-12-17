//! Đọc và tìm trên danh sách "phần" chữ, dùng chung cho các dạng file không có trang cố định (Word, Excel).
use crate::model::{Hit, PageKind, PageText, Region};

pub fn read(parts: &[String], from: usize, to: usize) -> Result<(Vec<PageText>, usize), String> {
    let total = parts.len();
    if from == 0 || from > total {
        return Err(format!("Part {from} does not exist, file has {total} parts"));
    }
    let pages = (from..=to.min(total))
        .map(|n| PageText {
            page: n,
            kind: PageKind::Text,
            text: parts[n - 1].clone(),
            corner: String::new(),
            images: Vec::new(),
            formulas: false,
        })
        .collect();
    Ok((pages, total))
}

/// Phần chứa dòng khớp và chính dòng đó (không phân biệt hoa thường, bỏ khoảng trắng).
pub fn search(parts: &[String], query: &str, max_hits: usize) -> Result<(Vec<Hit>, usize, bool), String> {
    let needle = squash(query);
    if needle.is_empty() {
        return Err("query has no searchable characters".into());
    }
    let mut hits = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        for line in part.lines().filter(|l| squash(l).contains(&needle)) {
            if hits.len() >= max_hits {
                return Ok((hits, parts.len(), true));
            }
            hits.push(Hit { page: index + 1, region: Region::WHOLE, snippet: line.to_owned() });
        }
    }
    Ok((hits, parts.len(), false))
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}
