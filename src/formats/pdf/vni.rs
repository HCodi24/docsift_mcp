//! Chữ gõ bằng font VNI: lớp chữ của PDF chứa "TAÀNG" thay vì "TẦNG". Đổi sang Unicode, chỉ với ký tự thuộc
//! font tên "VNI…", nên chữ Unicode đúng (vd "HOÀN") không bị đụng tới.
//! Font Symbol (công thức toán) cũng vậy: ký tự nằm ở vùng riêng U+F0xx, đổi sang ký hiệu Unicode.
// shortcut: chỉ VNI; TCVN3 (font ".Vn…") chưa đổi, thêm bảng riêng khi cần.
use super::view::Bounds;
use pdfium_render::prelude::*;

/// Một ký tự sau khi đổi mã, kèm hộp (hệ gốc của trang) nếu pdfium cho biết.
pub struct Ch {
    pub ch: char,
    pub bounds: Option<Bounds>,
}

/// Ký tự của trang theo thứ tự trong file; trả thêm `true` nếu có ký tự đã đổi mã.
pub fn chars(text: &PdfPageText) -> (Vec<Ch>, bool) {
    let mut out = Vec::new();
    let mut changed = false;
    for c in text.chars().iter() {
        let Some(ch) = c.unicode_char() else { continue };
        let bounds = c.loose_bounds().ok().map(|b| {
            (b.left().value, b.bottom().value, b.right().value, b.top().value)
        });
        // Mọi ký tự cần đổi đều nằm trong U+00C0..U+00FF, nên chỉ hỏi tên font cho chúng.
        let vni = ('\u{c0}'..='\u{ff}').contains(&ch)
            && c.font_name().to_ascii_uppercase().contains("VNI");
        let private = ('\u{f020}'..='\u{f0ff}').contains(&ch);
        let math = if private { from_math_font(&c, ch) } else { ch };
        changed |= vni || math != ch;
        let ch = math;
        push(&mut out, Ch { ch, bounds }, vni);
    }
    (out, changed)
}

/// Phần mềm xuất PDF hay đặt tên chung ("CIDFont+F9"), nên hỏi cả tên họ của font nhúng.
// shortcut: MT Extra mới biết ℤ (đã đối chiếu với ảnh trang); gặp mã khác thì thêm sau khi đối chiếu.
fn from_math_font(c: &PdfPageTextChar, ch: char) -> char {
    let family = c.text_object().map(|o| o.font().family()).unwrap_or_default();
    let names = format!("{} {family}", c.font_name()).to_ascii_uppercase();
    if names.contains("SYMBOL") {
        from_symbol(ch)
    } else if names.contains("MT EXTRA") && ch == '\u{f0a2}' {
        'ℤ'
    } else {
        ch
    }
}

/// Bảng mã font Symbol của Adobe cho 0x20..=0x7F và 0xA0..=0xFF; dấu cách là ô không có ký hiệu.
const SYMBOL_LOW: &str = " !∀#∃%&∋()∗+,−./0123456789:;<=>?≅ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ[∴]⊥_‾αβχδεφγηιϕκλμνοπθρστυϖωξψζ{|}∼ ";
const SYMBOL_HIGH: &str = "€ϒ′≤⁄∞ƒ♣♦♥♠↔←↑→↓°±″≥×∝∂•÷≠≡≈…⏐⎯↵ℵℑℜ℘⊗⊕∅∩∪⊃⊇⊄⊂⊆∈∉∠∇®©™∏√⋅¬∧∨⇔⇐⇑⇒⇓◊〈®©™∑⎛⎜⎝⎡⎢⎣⎧⎨⎩⎪ 〉∫⌠⎮⌡⎞⎟⎠⎤⎥⎦⎫⎬⎭ ";

/// Ký tự U+F0xx của font Symbol -> Unicode; không có trong bảng thì giữ nguyên.
pub(crate) fn from_symbol(ch: char) -> char {
    let code = (ch as usize).wrapping_sub(0xf000);
    let found = match code {
        0x20..=0x7f => SYMBOL_LOW.chars().nth(code - 0x20),
        0xa0..=0xff => SYMBOL_HIGH.chars().nth(code - 0xa0),
        _ => None,
    };
    found.filter(|&c| c != ' ' || code == 0x20).unwrap_or(ch)
}

/// Chữ trong `rect` (cả trang nếu `None`), đã đổi mã.
pub fn text_in(text: &PdfPageText, rect: Option<PdfRect>) -> String {
    let (chars, changed) = chars(text);
    if !changed {
        return match rect {
            Some(rect) => text.inside_rect(rect),
            None => text.all(),
        };
    }
    let inside = |c: &&Ch| {
        let Some(rect) = rect else { return true };
        c.bounds.is_some_and(|(l, b, r, t)| {
            let (x, y) = ((l + r) / 2.0, (b + t) / 2.0);
            x >= rect.left().value && x <= rect.right().value && y >= rect.bottom().value && y <= rect.top().value
        })
    };
    chars.iter().filter(inside).map(|c| c.ch).collect()
}

/// Thêm một ký tự; dấu VNI thì gộp vào nguyên âm đứng ngay trước.
fn push(out: &mut Vec<Ch>, mut next: Ch, vni: bool) {
    if vni {
        if let Some(last) = out.last_mut() {
            if let Some(joined) = compose(last.ch, next.ch) {
                last.ch = joined;
                last.bounds = match (last.bounds, next.bounds) {
                    (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
                    (a, b) => a.or(b),
                };
                return;
            }
        }
        next.ch = single(next.ch);
    }
    out.push(next);
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn keep_case(like: char, c: char) -> char {
    if like.is_uppercase() {
        c.to_uppercase().next().unwrap_or(c)
    } else {
        c
    }
}

/// Chữ đứng một mình trong VNI: đ, ơ, ư và các dạng của i, y.
fn single(c: char) -> char {
    let to = match lower(c) {
        'ñ' => 'đ',
        'ô' => 'ơ',
        'ö' => 'ư',
        'æ' => 'ỉ',
        'ó' => 'ĩ',
        'ò' => 'ị',
        'î' => 'ỵ',
        _ => return c,
    };
    keep_case(c, to)
}

/// Nguyên âm + ký tự dấu của VNI -> chữ Unicode.
fn compose(base: char, mark: char) -> Option<char> {
    let (marks, row) = match (lower(base), lower(mark)) {
        ('a', m @ ('ù' | 'ø' | 'û' | 'õ' | 'ï')) => (("ùøûõï", "áàảãạ"), m),
        ('e', m @ ('ù' | 'ø' | 'û' | 'õ' | 'ï')) => (("ùøûõï", "éèẻẽẹ"), m),
        ('o', m @ ('ù' | 'ø' | 'û' | 'õ' | 'ï')) => (("ùøûõï", "óòỏõọ"), m),
        ('u', m @ ('ù' | 'ø' | 'û' | 'õ' | 'ï')) => (("ùøûõï", "úùủũụ"), m),
        ('y', m @ ('ù' | 'ø' | 'û' | 'õ')) => (("ùøûõ", "ýỳỷỹ"), m),
        ('ơ', m @ ('ù' | 'ø' | 'û' | 'õ' | 'ï')) => (("ùøûõï", "ớờởỡợ"), m),
        ('ư', m @ ('ù' | 'ø' | 'û' | 'õ' | 'ï')) => (("ùøûõï", "ứừửữự"), m),
        ('a', m @ ('â' | 'á' | 'à' | 'å' | 'ã' | 'ä')) => (("âáàåãä", "âấầẩẫậ"), m),
        ('e', m @ ('â' | 'á' | 'à' | 'å' | 'ã' | 'ä')) => (("âáàåãä", "êếềểễệ"), m),
        ('o', m @ ('â' | 'á' | 'à' | 'å' | 'ã' | 'ä')) => (("âáàåãä", "ôốồổỗộ"), m),
        ('a', m @ ('ê' | 'é' | 'è' | 'ú' | 'ü' | 'ë')) => (("êéèúüë", "ăắằẳẵặ"), m),
        _ => return None,
    };
    let at = marks.0.chars().position(|c| c == row)?;
    Some(keep_case(base, marks.1.chars().nth(at)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_font_codes_become_math_signs() {
        assert_eq!((SYMBOL_LOW.chars().count(), SYMBOL_HIGH.chars().count()), (96, 96));
        let got: String = "\u{f02d}\u{f02b}\u{f03d}\u{f070}\u{f0ce}\u{f0a5}\u{f0b3}\u{f0d6}\u{f0f2}\u{f0fe}".chars().map(from_symbol).collect();
        assert_eq!(got, "−+=π∈∞≥√∫⎭");
        assert_eq!(from_symbol('\u{f07f}'), '\u{f07f}');
    }

    fn decode(s: &str, vni: bool) -> String {
        let mut out = Vec::new();
        for ch in s.chars() {
            let hit = vni && ('\u{c0}'..='\u{ff}').contains(&ch);
            push(&mut out, Ch { ch, bounds: None }, hit);
        }
        out.iter().map(|c| c.ch).collect()
    }

    #[test]
    fn vni_becomes_unicode_and_other_fonts_are_left_alone() {
        assert_eq!(decode("TAÀNG 17 LEÂN SAÂN THÖÔÏNG", true), "TẦNG 17 LÊN SÂN THƯỢNG");
        assert_eq!(decode("ÑAËT MAÙY", true), "ĐẶT MÁY");
        assert_eq!(decode("saûn xuaát thöôøng, maët caét", true), "sản xuất thường, mặt cắt");
        assert_eq!(decode("HOÀN TOÀN", false), "HOÀN TOÀN");
    }
}
