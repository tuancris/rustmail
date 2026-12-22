//! RichEdit owns editing and undo. Persist only text and explicit styles.
//! Never pass RTF, HTML, objects or links from the clipboard to a mail server.
use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
const GET_RANGE: u32 = WM_USER + 52;
const SET_RANGE: u32 = WM_USER + 55;
const GET_STYLE: u32 = WM_USER + 58;
const SET_STYLE: u32 = WM_USER + 68;
const SIZE: u32 = 0x80000000;
const COLOR: u32 = 0x40000000;
const LINK: u32 = 32;
// Low bits are native RichEdit effects. The next two nibbles index our portable palette.
const HEIGHTS: [i32; 4] = [210, 160, 280, 420];
const COLORS: [u32; 5] = [0, 0x1a73e8, 0xd93025, 0x188038, 0x9334e6];
fn bgr(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}
pub fn appearance(h: HWND, size: Option<usize>, color: Option<usize>) {
    let mut f = format();
    if let Some(i) = size {
        f.mask |= SIZE;
        f.height = HEIGHTS[i];
    }
    if let Some(i) = color {
        f.mask |= COLOR;
        if i == 0 {
            f.effects |= COLOR;
        } else {
            f.color = bgr(COLORS[i]);
        }
    }
    send(h, SET_STYLE, 1, &f as *const _ as _);
}
const STYLE: u32 = 15 | LINK;

pub fn insert(h: HWND, value: &str, link: bool) {
    let mut sel = [0i32; 2];
    send(h, GET_RANGE, 0, sel.as_mut_ptr() as _);
    send(h, 0xc2, 1, w(value).as_ptr() as _);
    if link {
        let mut end = [0i32; 2];
        send(h, GET_RANGE, 0, end.as_mut_ptr() as _);
        range(h, sel[0], end[1]);
        apply(h, LINK, LINK);
        range(h, end[1], end[1]);
        apply(h, LINK, 0);
    }
}
pub fn clear(h: HWND) {
    appearance(h, Some(0), Some(0));
    apply(h, STYLE, 0);
}
pub fn web_url(value: &str, drive: bool) -> Option<String> {
    if value.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let u = url::Url::parse(value).ok()?;
    if !matches!(u.scheme(), "https" | "http") || !u.username().is_empty() || u.password().is_some()
    {
        return None;
    }
    if drive
        && (u.scheme() != "https"
            || !matches!(u.host_str(), Some("drive.google.com" | "docs.google.com")))
    {
        return None;
    }
    Some(u.into())
}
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
    clear(h);
    send(h, 0xc2, 0, w(text).as_ptr() as _);
    range(h, 0, -1);
    clear(h);
    for r in runs {
        range(h, r.start, r.end);
        let size = ((r.bits >> 8) & 15) as usize;
        let color = ((r.bits >> 12) & 15) as usize;
        if size < HEIGHTS.len() && color < COLORS.len() {
            appearance(h, Some(size), Some(color));
        }
        apply(h, STYLE, r.bits & STYLE)
    }
    range(h, 0, 0);
    send(h, 0xcd, 0, 0);
    send(h, WM_USER + 69, 0, (send(h, WM_USER + 59, 0, 0) | 1) as _);
}
fn uniform(h: HWND, start: i32, end: i32) -> Option<u32> {
    range(h, start, end);
    let f = status(h);
    let mask = STYLE | SIZE | COLOR;
    if f.mask & mask != mask {
        return None;
    }
    let size = HEIGHTS.iter().position(|v| *v == f.height).unwrap_or(0) as u32;
    let color = if f.effects & COLOR != 0 {
        0
    } else {
        COLORS.iter().position(|v| bgr(*v) == f.color).unwrap_or(0) as u32
    };
    Some((f.effects & STYLE) | size << 8 | color << 12)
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
    let mut s =
        String::from("<div style=\"font-family:Segoe UI,Arial,sans-serif;font-size:14px\">");
    let mut index = 0;
    let mut pos = 0;
    let mut prev = 0;
    let normalized = normalized(text);
    let units: Vec<_> = normalized.encode_utf16().collect();
    let mut active_link = None;
    for c in normalized.chars().chain(['\0']) {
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
        let link = (bits & LINK != 0).then_some(index);
        if prev != bits || (link.is_some() && runs[index].start == pos) {
            for (b, t) in [(8, "</s>"), (4, "</u>"), (2, "</em>"), (1, "</strong>")] {
                if prev & b != 0 {
                    s += t
                }
            }
            if prev & 0xff00 != 0 {
                s += "</span>";
            }
            if active_link.take().is_some() {
                s += "</a>";
            }
            if let Some(i) = link {
                let r = &runs[i];
                if let Some(href) = units
                    .get(r.start as usize..r.end as usize)
                    .and_then(|v| web_url(&String::from_utf16_lossy(v), false))
                {
                    s += &format!(
                        "<a href=\"{}\">",
                        href.replace('&', "&amp;")
                            .replace('"', "&quot;")
                            .replace('<', "&lt;")
                            .replace('>', "&gt;")
                    );
                    active_link = Some(i);
                }
            }
            if bits & 0xff00 != 0 {
                let mut css = String::new();
                if let Some(height) = HEIGHTS
                    .get(((bits >> 8) & 15) as usize)
                    .filter(|_| bits & 0xf00 != 0)
                {
                    css += &format!("font-size:{}pt;", height / 20);
                }
                if let Some(rgb) = COLORS
                    .get(((bits >> 12) & 15) as usize)
                    .filter(|_| bits & 0xf000 != 0)
                {
                    css += &format!("color:#{rgb:06x};");
                }
                s += &format!("<span style=\"{css}\">");
            }
            for (b, t) in [(1, "<strong>"), (2, "<em>"), (4, "<u>"), (8, "<s>")] {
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
    put(h, "🌿 ", &[]);
    range(h, 3, 3);
    insert(h, "https://example.org/?a=1&b=2", true);
    let text = txt(h);
    let spans = styles(h, &text).unwrap();
    let markup = html(&text, &spans).unwrap();
    assert!(
        markup.contains("<a href=\"https://example.org/?a=1&amp;b=2\">"),
        "{markup}"
    );
    put(h, &text, &spans);
    assert_eq!(styles(h, &txt(h)).unwrap(), spans);
    assert!(web_url("javascript:alert(1)", false).is_none());
    assert!(web_url("https://drive.google.com.evil.example", true).is_none());
    put(h, "Test", &[]);
    range(h, 0, 4);
    appearance(h, Some(2), Some(1));
    toggle(h, 8);
    let runs = styles(h, "Test").unwrap();
    let markup = html("Test", &runs).unwrap();
    assert!(
        markup.contains("font-size:14pt;color:#1a73e8;") && markup.contains("<s>Test</s>"),
        "{markup}"
    );
    put(h, "Test", &runs);
    assert_eq!(styles(h, "Test").unwrap(), runs);
    put(h, "plain", &[]);
    assert!(styles(h, &txt(h)).unwrap().is_empty());
}
