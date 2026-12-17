//! Công thức của Word (OMML) -> một dòng chữ giữ đúng cấu trúc: `(ma+ab)/(n+ab)`, `x^2`, `√(x+1)`.
//! File lưu sẵn đâu là tử, mẫu, số mũ nên không phải đoán.
use roxmltree::Node;

pub(crate) fn text(node: Node) -> String {
    let name = node.tag_name().name();
    let part = |tag: &str| child(node, tag).map(text).unwrap_or_default();
    // thiết lập nằm trong <xxxPr>: <chr val="∑"/>, <begChr val="["/>...
    let setting = |tag: &str| {
        let properties = child(node, &format!("{name}Pr"))?;
        child(properties, tag)?.attributes().find(|a| a.name() == "val").map(|a| a.value())
    };
    let all = |tag: &str| node.children().filter(|n| n.tag_name().name() == tag).map(text).collect::<Vec<_>>();
    match name {
        "t" => node.text().unwrap_or_default().to_owned(),
        "f" => {
            let fraction = format!("{}/{}", group(&part("num")), group(&part("den")));
            // đứng cạnh phần khác thì bọc lại, kẻo "1/2" rồi "x" đọc thành 1/(2x)
            let alone = node.parent().is_none_or(|p| p.children().filter(|n| n.is_element() && !n.tag_name().name().ends_with("Pr")).count() == 1);
            if alone { fraction } else { format!("({fraction})") }
        }
        "sSup" => format!("{}^{}", group(&part("e")), group(&part("sup"))),
        "sSub" => format!("{}_{}", group(&part("e")), group(&part("sub"))),
        "sSubSup" => format!("{}_{}^{}", group(&part("e")), group(&part("sub")), group(&part("sup"))),
        "sPre" => format!("_{}^{} {}", group(&part("sub")), group(&part("sup")), part("e")),
        "rad" => match part("deg") {
            degree if degree.is_empty() => format!("√({})", part("e")),
            degree => format!("√[{degree}]({})", part("e")),
        },
        "d" => format!(
            "{}{}{}",
            setting("begChr").unwrap_or("("),
            all("e").join(setting("sepChr").unwrap_or("|")),
            setting("endChr").unwrap_or(")")
        ),
        "nary" => {
            let mut out = setting("chr").unwrap_or("∫").to_owned();
            for (mark, tag) in [('_', "sub"), ('^', "sup")] {
                let limit = part(tag);
                if !limit.is_empty() {
                    out.push(mark);
                    out.push_str(&group(&limit));
                }
            }
            format!("{out} {}", part("e"))
        }
        "func" => format!("{} {}", part("fName"), part("e")),
        "limLow" => format!("{}_{}", part("e"), group(&part("lim"))),
        "limUpp" => format!("{}^{}", part("e"), group(&part("lim"))),
        "m" => {
            let rows: Vec<String> = node
                .children()
                .filter(|n| n.tag_name().name() == "mr")
                .map(|row| row.children().filter(|n| n.tag_name().name() == "e").map(text).collect::<Vec<_>>().join(", "))
                .collect();
            format!("[{}]", rows.join("; "))
        }
        "eqArr" => all("e").join("; "),
        "acc" => format!("{}{}", group(&part("e")), setting("chr").unwrap_or("\u{302}")),
        "bar" => format!("bar({})", part("e")),
        _ if name.ends_with("Pr") => String::new(),
        _ => sequence(node),
    }
}

/// Nối các phần cạnh nhau. Sau chỉ số, số mũ thì cách ra, kẻo "log_24" rồi "15" thành "log_2415".
fn sequence(node: Node) -> String {
    let mut out = String::new();
    let mut after_script = false;
    for item in node.children().filter(Node::is_element) {
        let piece = text(item);
        if piece.is_empty() {
            continue;
        }
        if after_script && piece.starts_with(char::is_alphanumeric) {
            out.push(' ');
        }
        out.push_str(&piece);
        after_script = matches!(item.tag_name().name(), "sSup" | "sSub" | "sSubSup" | "nary" | "limLow" | "limUpp");
    }
    out
}

/// Bọc ngoặc khi để trần sẽ hiểu sai: một ký tự, một số, hay cụm đã nằm trọn trong ngoặc thì thôi.
fn group(s: &str) -> String {
    let atom = s.chars().count() <= 1 || s.chars().all(|c| c.is_ascii_digit()) || bracketed(s) || matches!(s, "log" | "lim" | "max" | "min");
    if atom { s.to_owned() } else { format!("({s})") }
}

/// Dấu "(" đầu chỉ đóng ở ký tự cuối cùng.
fn bracketed(s: &str) -> bool {
    let mut depth = 0;
    s.starts_with('(')
        && s.char_indices().all(|(i, c)| {
            depth += match c {
                '(' => 1,
                ')' => -1,
                _ => 0,
            };
            depth > 0 || i + 1 == s.len()
        })
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.tag_name().name() == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use roxmltree::Document;

    fn render(body: &str) -> String {
        let xml = format!(r#"<m:oMath xmlns:m="m">{body}</m:oMath>"#);
        text(Document::parse(&xml).unwrap().root_element())
    }

    fn r(s: &str) -> String {
        format!("<m:r><m:t>{s}</m:t></m:r>")
    }

    #[test]
    fn fractions_powers_roots_and_sums_keep_their_structure() {
        let fraction = format!("<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>", r("ma+ab"), r("n+ab"));
        assert_eq!(render(&fraction), "(ma+ab)/(n+ab)");
        let half = format!("<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>", r("1"), r("2"));
        assert_eq!(render(&format!("{half}{}", r("x"))), "(1/2)x");
        let square = format!("<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>", r("x"), r("2"));
        assert_eq!(render(&format!("<m:rad><m:deg/><m:e>{square}{}</m:e></m:rad>", r("+1"))), "√(x^2+1)");
        let sum = format!(r#"<m:nary><m:naryPr><m:chr m:val="∑"/></m:naryPr><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>"#, r("i=1"), r("n"), r("i"));
        assert_eq!(render(&sum), "∑_(i=1)^n i");
        assert_eq!(render(&format!("<m:d><m:e>{}</m:e></m:d>", r("a+b"))), "(a+b)");
        assert_eq!(group("(a)+(b)"), "((a)+(b))");
        let log = format!("<m:sSub><m:e>{}</m:e><m:sub>{}</m:sub></m:sSub>{}", r("log"), r("24"), r("15"));
        assert_eq!(render(&log), "log_24 15");
    }
}
