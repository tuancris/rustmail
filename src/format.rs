//! RichEdit owns editing and undo. Persist only text and explicit styles.
//! Never pass RTF, HTML, objects or links from the clipboard to a mail server.
use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
const GET_RANGE: u32 = WM_USER + 52;
const SET_RANGE: u32 = WM_USER + 55;
const GET_STYLE: u32 = WM_USER + 58;
const SET_STYLE: u32 = WM_USER + 68;
const STYLE: u32 = 7;
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Run {
    start: i32,
    end: i32,
    bits: u32,
}
#[repr(C)]
struct CharFormat {
    size: u32,
    mask: u32,
    effects: u32,
    height: i32,
    offset: i32,
    color: u32,
    charset: u8,
    pitch: u8,
    face: [u16; 32],
}
fn format() -> CharFormat {
    CharFormat {
        size: std::mem::size_of::<CharFormat>() as u32,
        ..unsafe { std::mem::zeroed() }
    }
}
fn range(h: HWND, a: i32, b: i32) {
    let r = [a, b];
    send(h, SET_RANGE, 0, r.as_ptr() as _);
}
fn status(h: HWND) -> CharFormat {
    let mut f = format();
    send(h, GET_STYLE, 1, &mut f as *mut _ as _);
    f
}
fn apply(h: HWND, mask: u32, bits: u32) {
    let f = CharFormat {
        mask,
        effects: bits,
        ..format()
    };
    send(h, SET_STYLE, 1, &f as *const _ as _);
}
pub fn toggle(h: HWND, bit: u32) {
    let f = status(h);
    apply(
        h,
        bit,
        if f.mask & f.effects & bit != 0 {
            0
        } else {
            bit
        },
    );
    if !cfg!(test) {
        unsafe {
            SetFocus(h);
        }
    }
}
fn normalized(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}
pub fn put(h: HWND, text: &str, runs: &[Run]) {
    range(h, 0, -1);
    apply(h, STYLE, 0);
    send(h, 0xc2, 0, w(text).as_ptr() as _);
    range(h, 0, -1);
    apply(h, STYLE, 0);
    for r in runs {
        range(h, r.start, r.end);
        apply(h, STYLE, r.bits & STYLE)
    }
    range(h, 0, 0);
    send(h, 0xcd, 0, 0);
    send(h, WM_USER + 69, 0, (send(h, WM_USER + 59, 0, 0) | 1) as _);
}
fn uniform(h: HWND, start: i32, end: i32) -> Option<u32> {
    range(h, start, end);
    let f = status(h);
    (f.mask & STYLE == STYLE).then_some(f.effects & STYLE)
}
pub fn styles(h: HWND, text: &str) -> R<Vec<Run>> {
    let normalized = normalized(text);
    let mut boundaries = vec![0i32];
    let mut n = 0;
    for c in normalized.chars() {
        n += c.len_utf16() as i32;
        boundaries.push(n)
    }
    if n == 0 {
        return Ok(vec![]);
    }
    let mut sel = [0i32; 2];
    let mut pos = POINT::default();
    send(h, GET_RANGE, 0, sel.as_mut_ptr() as _);
    send(h, WM_USER + 221, 0, &mut pos as *mut _ as _);
    let visible = unsafe { GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE != 0 };
    if visible {
        send(h, WM_SETREDRAW, 0, 0);
    }
    let mut runs = Vec::new();
    let mut cursor = 0;
    let last = boundaries.len() - 1;
    // Binary search for the longest uniformly formatted prefix, in UTF-16 offsets.
    while cursor < last && runs.len() <= 512 {
        let start = boundaries[cursor];
        let mut hi = last;
        let mut lo = cursor + 1;
        let mut bits = uniform(h, start, boundaries[lo]).unwrap_or(0);
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if let Some(f) = uniform(h, start, boundaries[mid]) {
                bits = f;
                lo = mid
            } else {
                hi = mid - 1
            }
        }
        if bits != 0 {
            runs.push(Run {
                start,
                end: boundaries[lo],
                bits,
            })
        }
        cursor = lo;
    }
    range(h, sel[0], sel[1]);
    send(h, WM_USER + 222, 0, &pos as *const _ as _);
    if visible {
        send(h, WM_SETREDRAW, 1, 0);
        unsafe {
            InvalidateRect(h, null(), 0);
        }
    }
    if runs.len() > 512 {
        return Err("Too many formatting changes. Simplify the message.".into());
    }
    Ok(runs)
}
pub fn html(text: &str, runs: &[Run]) -> Option<String> {
    if runs.is_empty() {
        return None;
    }
    let mut s =
        String::from("<div style=\"font-family:Segoe UI,Arial,sans-serif;font-size:14px\">");
    let mut index = 0;
    let mut pos = 0;
    let mut prev = 0;
    for c in normalized(text).chars().chain(['\0']) {
        while index < runs.len() && runs[index].end <= pos {
            index += 1
        }
        let bits = if c == '\0' {
            0
        } else {
            runs.get(index)
                .filter(|r| r.start <= pos)
                .map_or(0, |r| r.bits)
        };
        if prev != bits {
            for (b, t) in [(4, "</u>"), (2, "</em>"), (1, "</strong>")] {
                if prev & b != 0 {
                    s += t
                }
            }
            for (b, t) in [(1, "<strong>"), (2, "<em>"), (4, "<u>")] {
                if bits & b != 0 {
                    s += t
                }
            }
            prev = bits
        }
        match c {
            '\0' => break,
            '\n' => s += "<br>",
            '&' => s += "&amp;",
            '<' => s += "&lt;",
            '>' => s += "&gt;",
            _ => s.push(c),
        }
        pos += c.len_utf16() as i32;
    }
    Some(s + "</div>")
}
#[cfg(test)]
pub fn verify(h: HWND) {
    put(h, "Hi 🌱\r\nViệt <&>", &[]);
    range(h, 0, 2);
    toggle(h, 1);
    range(h, 6, 10);
    toggle(h, 2);
    let text = txt(h);
    let spans = styles(h, &text).unwrap();
    let markup = html(&text, &spans).unwrap();
    assert!(
        markup.contains("<strong>Hi</strong>")
            && markup.contains("<em>Việt</em>")
            && markup.contains("&lt;&amp;&gt;"),
        "{markup}"
    );
    put(h, &text, &spans);
    assert_eq!(styles(h, &txt(h)).unwrap(), spans);
    put(h, "plain", &[]);
    assert!(styles(h, &txt(h)).unwrap().is_empty());
}
