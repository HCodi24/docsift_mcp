//! Bảng tra bản vẽ: trang nào là bản vẽ có mã gì, tên gì, lấy từ khung tên.
//! Không dựa vào mẫu mã cụ thể: mã là dòng giống mã (chữ+số, nối bằng - . /) mà gần như chỉ có ở một trang,
//! có dạng chung cho đa số trang; tên là các dòng riêng liền trước hoặc liền sau mã (đoạn dài hơn), dừng ở dòng in sẵn (dòng có ở nửa số trang trở lên).
use crate::model::Sheet;
use std::collections::{HashMap, HashSet};

/// Ít hơn số này thì không phân biệt được dòng in sẵn với dòng riêng của trang.
const MIN_PAGES: usize = 3;
/// Dòng có ở nhiều hơn số trang này thì không còn là mã riêng của một bản vẽ.
const MAX_CODE_PAGES: usize = 2;

pub fn find(corners: &[(usize, String)]) -> Vec<Sheet> {
    if corners.len() < MIN_PAGES {
        return Vec::new();
    }
    let pages: Vec<(usize, Vec<String>)> =
        corners.iter().map(|(n, text)| (*n, lines(text))).collect();
    let count = pages.len();
    let mut seen_on: HashMap<&str, usize> = HashMap::new();
    for (_, page) in &pages {
        for line in page {
            *seen_on.entry(line).or_default() += 1;
        }
    }
    let printed = |line: &String| seen_on[line.as_str()] * 2 >= count;
    let own_code = |line: &String| code_like(line) && seen_on[line.as_str()] <= MAX_CODE_PAGES;
    let mut shapes: HashMap<String, usize> = HashMap::new();
    for (_, page) in &pages {
        let here: HashSet<String> = page
            .iter()
            .filter(|l| own_code(l))
            .map(|l| shape(l))
            .collect();
        for s in here {
            *shapes.entry(s).or_default() += 1;
        }
    }
    let common = |line: &String| shapes.get(&shape(line)).is_some_and(|n| n * 2 >= count);
    // Mỗi trang: vị trí mã, các dòng riêng liền trước mã và liền sau mã (dừng ở dòng in sẵn).
    let found: Vec<_> = pages
        .iter()
        .filter_map(|(number, page)| {
            let at = page.iter().position(|l| own_code(l) && common(l))?;
            let start = page[..at].iter().rposition(printed).map_or(0, |i| i + 1);
            let end = page[at + 1..]
                .iter()
                .position(printed)
                .map_or(page.len(), |i| at + 1 + i);
            Some((*number, page, at, start..at, at + 1..end))
        })
        .collect();
    // Thứ tự chữ trong khung tên đổi theo từng trang: tên là đoạn riêng liền trước hoặc liền sau mã, lấy đoạn dài hơn.
    found
        .into_iter()
        .map(|(number, page, at, b, a)| {
            let len =
                |r: &std::ops::Range<usize>| page[r.clone()].iter().map(|l| l.len()).sum::<usize>();
            let name = if len(&a) > len(&b) { a } else { b };
            Sheet {
                page: number,
                code: page[at].clone(),
                name: page[name].join(" "),
            }
        })
        .collect()
}

/// Dòng có chữ (từ 4 chữ cái) hoặc là một mã ngắn như KT02-02, gọn khoảng trắng, không lặp, theo thứ tự trong trang.
fn lines(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    text.lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| {
            (l.chars().filter(|c| c.is_alphabetic()).count() >= 4 || code_like(l))
                && seen.insert(l.clone())
        })
        .collect()
}

/// Một khối không khoảng trắng, có cả chữ và số, nối ít nhất hai phần bằng - . /
fn code_like(line: &str) -> bool {
    let parts = line.split(['-', '.', '/']).count();
    !line.contains(' ')
        && parts >= 2
        && line
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-./".contains(c))
        && line.chars().any(|c| c.is_ascii_digit())
        && line.chars().any(|c| c.is_ascii_alphabetic())
        && line.split(['-', '.', '/']).all(|p| !p.is_empty())
}

/// Dạng của mã: mỗi cụm chữ thành A, mỗi cụm số thành 9, giữ dấu nối.
fn shape(line: &str) -> String {
    let mut out = String::new();
    let mut last = ' ';
    for c in line.chars() {
        let class = if c.is_ascii_digit() {
            '9'
        } else if c.is_ascii_alphabetic() {
            'A'
        } else {
            c
        };
        if class != last || !matches!(class, 'A' | '9') {
            out.push(class);
        }
        last = class;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corner(name: &str, code: &str, extra: &str) -> String {
        format!("LOẠI BẢN VẼ:\nTHIẾT KẾ\n{name}\n{code}\nQUẢN LÝ KỸ THUẬT\n{extra}")
    }

    #[test]
    fn finds_code_and_name_per_page_and_skips_printed_lines() {
        let pages = vec![
            (3, corner("MẶT BẰNG DẦM SÀN - TẦNG 2", "KC-TC-03.01", "")),
            (4, corner("MẶT BẰNG DẦM SÀN - TẦNG 3", "KC-TC-03.02", "")),
            (
                5,
                corner("CHI TIẾT VÁCH\nTHANG MÁY (P2)", "KC-TC-05.07", ""),
            ),
            (
                6,
                corner("MẶT BẰNG DẦM SÀN - TẦNG 4", "KC-TC-03.03", "D4.2-DKT\n"),
            ),
        ];
        let sheets = find(&pages);
        let got: Vec<_> = sheets
            .iter()
            .map(|s| (s.page, s.code.as_str(), s.name.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                (3, "KC-TC-03.01", "MẶT BẰNG DẦM SÀN - TẦNG 2"),
                (4, "KC-TC-03.02", "MẶT BẰNG DẦM SÀN - TẦNG 3"),
                (5, "KC-TC-05.07", "CHI TIẾT VÁCH THANG MÁY (P2)"),
                (6, "KC-TC-03.03", "MẶT BẰNG DẦM SÀN - TẦNG 4"),
            ]
        );
    }

    #[test]
    fn a_stray_label_is_not_taken_for_the_sheet_code_and_a_page_without_code_is_left_out() {
        let mut pages = vec![
            (1, corner("A TẦNG 1", "KC-TC-01.01", "")),
            (2, corner("A TẦNG 2", "KC-TC-01.02", "")),
            (3, corner("A TẦNG 3", "KC-TC-01.03", "")),
        ];
        pages.push((
            4,
            format!("D4.2-DKT\n{}", corner("A TẦNG 4", "KC-TC-01.04", "")),
        ));
        pages.push((5, "CÔNG TY CỔ PHẦN\nĐỊA CHỈ".to_owned()));
        let sheets = find(&pages);
        assert_eq!(
            sheets.iter().map(|s| s.page).collect::<Vec<_>>(),
            vec![1, 2, 3, 4]
        );
        assert_eq!(sheets[3].code, "KC-TC-01.04");
    }

    #[test]
    fn name_after_the_code_and_short_codes_work_too() {
        let page = |name: &str, code: &str| {
            format!(
                "THỂ HIỆN
KTS. TRẦN THANH HẢI
{code}
{name}
1 : 1 0 0"
            )
        };
        let pages = vec![
            (3, page("MẶT BẰNG TẦNG 1", "KT01-01")),
            (
                4,
                page(
                    "MẶT CẮT 2-2,
MẶT CẮT 3-3",
                    "KT02-02",
                ),
            ),
            (5, page("MẶT ĐỨNG TRỤC 1-8", "KT03-01")),
        ];
        let got: Vec<_> = find(&pages)
            .into_iter()
            .map(|s| (s.page, s.code, s.name))
            .collect();
        assert_eq!(
            got,
            vec![
                (3, "KT01-01".to_owned(), "MẶT BẰNG TẦNG 1".to_owned()),
                (
                    4,
                    "KT02-02".to_owned(),
                    "MẶT CẮT 2-2, MẶT CẮT 3-3".to_owned()
                ),
                (5, "KT03-01".to_owned(), "MẶT ĐỨNG TRỤC 1-8".to_owned()),
            ]
        );
    }

    #[test]
    fn too_few_pages_give_no_table() {
        assert!(find(&[
            (1, corner("A", "KC-TC-01.01", "")),
            (2, corner("B", "KC-TC-01.02", ""))
        ])
        .is_empty());
    }
}
