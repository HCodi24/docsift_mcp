//! Tìm chữ: phần chứa dòng khớp và chính dòng đó.
use super::load;
use crate::model::{Hit, Region};
use std::path::Path;

pub fn search(path: &Path, query: &str, max_hits: usize) -> Result<(Vec<Hit>, usize, bool), String> {
    let needle = squash(query);
    if needle.is_empty() {
        return Err("query has no searchable characters".into());
    }
    let parts = load(path)?.parts;
    let mut hits = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        for line in part.lines().filter(|l| squash(l).contains(&needle)) {
            if hits.len() >= max_hits {
                return Ok((hits, parts.len(), true));
            }
            hits.push(Hit {
                page: index + 1,
                region: Region::WHOLE,
                snippet: line.to_owned(),
            });
        }
    }
    Ok((hits, parts.len(), false))
}

/// Chữ thường, bỏ khoảng trắng: khớp cả khi Word chèn khoảng trắng thừa.
fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}
