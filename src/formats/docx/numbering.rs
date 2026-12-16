//! Số thứ tự tự động ("1.2", "a)", "II."): Word không lưu chữ số trong đoạn, phải đếm lại theo `numbering.xml`.
use roxmltree::{Document, Node};
use std::collections::{HashMap, HashSet};

const LEVELS: usize = 9;

#[derive(Clone, Default)]
struct Level {
    start: usize,
    format: String,
    /// Mẫu nhãn, vd "%1.%2".
    text: String,
}

#[derive(Default)]
struct Num {
    abstract_id: String,
    /// Cấp bắt đầu lại từ số khác khi danh sách này xuất hiện lần đầu.
    restarts: Vec<(usize, usize)>,
}

#[derive(Default)]
pub(super) struct Numbering {
    levels: HashMap<String, Vec<Level>>,
    nums: HashMap<String, Num>,
    /// Số hiện tại của từng cấp, theo abstractNum.
    counters: HashMap<String, [Option<usize>; LEVELS]>,
    started: HashSet<String>,
}

fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes().find(|a| a.name() == name).map(|a| a.value())
}

fn named<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |n| n.tag_name().name() == name)
}

fn value<'a>(node: Node<'a, '_>, name: &'static str) -> Option<&'a str> {
    named(node, name).next().and_then(|n| attr(n, "val"))
}

impl Numbering {
    pub fn parse(xml: &str) -> Result<Self, roxmltree::Error> {
        let mut out = Self::default();
        if xml.is_empty() {
            return Ok(out);
        }
        let document = Document::parse(xml)?;
        for item in named(document.root_element(), "abstractNum") {
            let mut levels = vec![Level::default(); LEVELS];
            for level in named(item, "lvl") {
                let Some(at) = attr(level, "ilvl").and_then(|v| v.parse::<usize>().ok()).filter(|i| *i < LEVELS) else { continue };
                levels[at] = Level {
                    start: value(level, "start").and_then(|v| v.parse().ok()).unwrap_or(1),
                    format: value(level, "numFmt").unwrap_or("decimal").to_owned(),
                    text: value(level, "lvlText").unwrap_or_default().to_owned(),
                };
            }
            if let Some(id) = attr(item, "abstractNumId") {
                out.levels.insert(id.to_owned(), levels);
            }
        }
        for item in named(document.root_element(), "num") {
            let (Some(id), Some(abstract_id)) = (attr(item, "numId"), value(item, "abstractNumId")) else { continue };
            let restarts = named(item, "lvlOverride")
                .filter_map(|o| Some((attr(o, "ilvl")?.parse().ok()?, value(o, "startOverride")?.parse().ok()?)))
                .collect();
            out.nums.insert(id.to_owned(), Num { abstract_id: abstract_id.to_owned(), restarts });
        }
        Ok(out)
    }

    /// Nhãn của đoạn kế tiếp thuộc danh sách `num`, cấp `level`; đếm luôn. `None` nếu không phải danh sách.
    pub fn label(&mut self, num: &str, level: usize) -> Option<String> {
        let entry = self.nums.get(num)?;
        let levels = self.levels.get(&entry.abstract_id)?;
        let current = levels.get(level)?;
        let counters = self.counters.entry(entry.abstract_id.clone()).or_default();
        if self.started.insert(num.to_owned()) {
            for &(at, start) in entry.restarts.iter().filter(|r| r.0 < LEVELS) {
                counters[at] = start.checked_sub(1);
            }
        }
        counters[level] = Some(counters[level].map_or(current.start, |n| n.saturating_add(1)));
        counters[level + 1..].fill(None);
        // mục con xuất hiện trước thì Word coi cấp trên đã dùng số đầu: mục cấp trên kế tiếp là số sau
        for (at, counter) in counters.iter_mut().enumerate().take(level) {
            counter.get_or_insert(levels[at].start);
        }
        match current.format.as_str() {
            "bullet" => return Some("-".to_owned()),
            "none" => return Some(String::new()),
            _ => {}
        }
        let mut label = current.text.clone();
        for (at, other) in levels.iter().enumerate().take(level + 1) {
            let n = counters[at].unwrap_or(other.start);
            label = label.replace(&format!("%{}", at + 1), &format_number(n, &other.format));
        }
        Some(label)
    }
}

fn format_number(n: usize, format: &str) -> String {
    match format {
        "lowerLetter" => letters(n),
        "upperLetter" => letters(n).to_uppercase(),
        "lowerRoman" => roman(n).to_lowercase(),
        "upperRoman" => roman(n),
        _ => n.to_string(),
    }
}

/// a..z, rồi aa, bb... như Word.
fn letters(n: usize) -> String {
    if n == 0 || n > 26 * 10 {
        return n.to_string();
    }
    let letter = char::from(b'a' + ((n - 1) % 26) as u8);
    std::iter::repeat_n(letter, (n - 1) / 26 + 1).collect()
}

fn roman(mut n: usize) -> String {
    if n == 0 || n >= 4000 {
        return n.to_string();
    }
    let mut out = String::new();
    for (value, text) in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while n >= value {
            out.push_str(text);
            n -= value;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_counted_like_word_does() {
        let lvl = |i: usize, fmt: &str, text: &str| format!(r#"<w:lvl w:ilvl="{i}"><w:start w:val="1"/><w:numFmt w:val="{fmt}"/><w:lvlText w:val="{text}"/></w:lvl>"#);
        let xml = format!(
            r#"<w:numbering xmlns:w="w"><w:abstractNum w:abstractNumId="0">{}{}{}</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="0"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="4"/></w:lvlOverride></w:num></w:numbering>"#,
            lvl(0, "upperRoman", "%1."),
            lvl(1, "decimal", "%1.%2"),
            lvl(2, "lowerLetter", "%3)"),
        );
        let mut n = Numbering::parse(&xml).unwrap();
        let got: Vec<String> = [("1", 0), ("1", 1), ("1", 1), ("1", 2), ("1", 0), ("1", 1), ("2", 0)]
            .iter()
            .filter_map(|(id, level)| n.label(id, *level))
            .collect();
        assert_eq!(got, ["I.", "I.1", "I.2", "a)", "II.", "II.1", "IV."]);
        assert_eq!(n.label("0", 0), None);
        // mục con đi trước
        let mut n = Numbering::parse(&xml).unwrap();
        assert_eq!((n.label("1", 1), n.label("1", 0)), (Some("I.1".to_owned()), Some("II.".to_owned())));
        assert_eq!((letters(27), roman(1949)), ("aa".to_owned(), "MCMXLIX".to_owned()));
    }
}
