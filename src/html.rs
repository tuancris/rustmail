//! Native HTML mail renderer: litehtml lays the document out on a worker thread,
//! the UI thread replays the resulting display list with Direct2D.
//! No scripts, no forms, no frames. Remote images are fetched as plain bytes and decoded natively.
use crate::gfx::{Canvas, Rect};
use crate::picture::{self, Picture, Pictures};
use litehtml::*;
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{mpsc::*, Arc},
    thread,
};
use windows::{
    core::PCWSTR,
    Win32::Graphics::DirectWrite::*,
};

pub enum Op {
    Image(Position, Position, Arc<Picture>),
    Text {
        pos: Position,
        color: Color,
        layout: IDWriteTextLayout,
        under: bool,
        strike: bool,
        text: String,
    },
    Fill(Position, Color, f32),
    RoundedBorder(Position, Color, f32, f32),
    Clip(Position),
    Pop,
}
// IDWriteTextLayout objects come from the shared, thread-safe DirectWrite factory.
unsafe impl Send for Op {}
#[derive(Default)]
pub struct Page {
    pub ops: Vec<Op>,
    pub height: f32,
    pub width: f32,
    pub zoom: f32,
    pub links: Vec<(Position, String)>,
    pub wanted: Vec<String>,
    #[cfg(test)]
    pub drawn: String,
}
unsafe impl Send for Page {}
struct Layout {
    images: Pictures,
    wanted: Vec<String>,
    factory: IDWriteFactory,
    fonts: Vec<(IDWriteTextFormat, bool, bool)>,
    view: Position,
    page: Page,
    runs: RefCell<HashMap<(usize, String), (IDWriteTextLayout, f32)>>,
}
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
impl Layout {
    fn run(&self, s: &str, h: FontHandle) -> Option<(IDWriteTextLayout, f32)> {
        let key = (h.0, s.to_owned());
        if let Some(val) = self.runs.borrow().get(&key) {
            return Some(val.clone());
        }
        unsafe {
            let t = self
                .factory
                .CreateTextLayout(
                    &s.encode_utf16().collect::<Vec<_>>(),
                    &self.fonts.get(h.0.checked_sub(1)?)?.0,
                    100000.,
                    10000.,
                )
                .ok()?;
            let mut m = DWRITE_TEXT_METRICS::default();
            t.GetMetrics(&mut m).ok()?;
            let val = (t, m.widthIncludingTrailingWhitespace);
            if self.runs.borrow().len() < 8192 {
                self.runs.borrow_mut().insert(key, val.clone());
            }
            Some(val)
        }
    }
    fn fill(&mut self, x: f32, y: f32, width: f32, height: f32, c: Color) {
        if width > 0. && height > 0. && c.a > 0 {
            self.page.ops.push(Op::Fill(
                Position {
                    x,
                    y,
                    width,
                    height,
                },
                c,
                0.,
            ))
        }
    }
    fn image(&self, src: &str) -> Option<&Arc<Picture>> {
        let s = src.trim();
        self.images
            .get(s)
            .or_else(|| self.images.get(&s.to_lowercase()))
    }
}
fn family(name: &str) -> &str {
    match name
        .split(',')
        .map(|s| s.trim_matches([' ', '\'', '"']))
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "serif" | "times" => "Times New Roman",
        "monospace" | "courier" | "courier new" => "Consolas",
        "sans-serif" | "" | "-apple-system" | "system-ui" | "blinkmacsystemfont"
        | "helvetica" | "helvetica neue" | "roboto" | "google sans" | "inter" => "Segoe UI",
        _ => "",
    }
}
impl DocumentContainer for Layout {
    fn create_font(&mut self, d: &FontDescription) -> (FontHandle, FontMetrics) {
        let size = d.size().clamp(1., 256.);
        let named = d
            .family()
            .split(',')
            .next()
            .unwrap_or("")
            .trim_matches([' ', '\'', '"'])
            .to_string();
        let mapped = family(d.family());
        let name = if !mapped.is_empty() {
            mapped.to_string()
        } else {
            named
        };
        let style = if d.style() == FontStyle::Italic {
            DWRITE_FONT_STYLE_ITALIC
        } else {
            DWRITE_FONT_STYLE_NORMAL
        };
        unsafe {
            let f = self
                .factory
                .CreateTextFormat(
                    PCWSTR(w(&name).as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT(d.weight().clamp(100, 950)),
                    style,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    windows::core::w!("vi-VN"),
                )
                .or_else(|_| {
                    self.factory.CreateTextFormat(
                        windows::core::w!("Segoe UI"),
                        None,
                        DWRITE_FONT_WEIGHT(d.weight().clamp(100, 950)),
                        style,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size,
                        windows::core::w!("vi-VN"),
                    )
                })
                .unwrap();
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            // litehtml skips draw_text for handle 0. Keep indices zero-based only inside this adapter.
            let h = FontHandle(self.fonts.len() + 1);
            let line = d.decoration_line();
            self.fonts.push((
                f,
                line.contains(TextDecorationLine::UNDERLINE),
                line.contains(TextDecorationLine::LINE_THROUGH),
            ));
            let (probe, _) = self.run("x", h).unwrap();
            let mut lines = [DWRITE_LINE_METRICS::default()];
            let mut n = 0;
            let _ = probe.GetLineMetrics(Some(&mut lines), &mut n);
            let ascent = lines[0].baseline;
            let height = lines[0].height.max(size);
            let mut tm = DWRITE_TEXT_METRICS::default();
            let _ = probe.GetMetrics(&mut tm);
            let ch = self.run("0", h).map_or(size * 0.5, |r| r.1);
            (
                h,
                FontMetrics {
                    font_size: size,
                    height,
                    ascent,
                    descent: height - ascent,
                    x_height: size * 0.52,
                    ch_width: ch,
                    draw_spaces: true,
                    sub_shift: size * 0.2,
                    super_shift: size * 0.35,
                },
            )
        }
    }
    fn default_font_name(&self) -> &str {
        "Segoe UI"
    }
    fn default_font_size(&self) -> f32 {
        14.
    }
    fn delete_font(&mut self, _: FontHandle) {}
    fn text_width(&self, s: &str, h: FontHandle) -> f32 {
        self.run(s, h).map_or(0., |r| r.1)
    }
    fn draw_text(&mut self, _: DrawContext, s: &str, h: FontHandle, c: Color, p: Position) {
        if let Some((t, _)) = self.run(s, h) {
            #[cfg(test)]
            self.page.drawn.push_str(s);
            let (_, under, strike) = self.fonts[h.0 - 1];
            self.page.ops.push(Op::Text {
                pos: p,
                color: c,
                layout: t,
                under,
                strike,
                text: s.to_string(),
            })
        }
    }
    fn draw_list_marker(&mut self, _: DrawContext, m: &ListMarker) {
        let p = m.pos();
        let c = m.color();
        match m.marker_type() {
            ListStyleType::None => {}
            ListStyleType::Disc | ListStyleType::Circle | ListStyleType::Square => {
                let s = p.width.min(p.height).max(4.);
                let r = if m.marker_type() == ListStyleType::Square {
                    0.
                } else {
                    s / 2.
                };
                self.page.ops.push(Op::Fill(
                    Position {
                        x: p.x,
                        y: p.y,
                        width: s,
                        height: s,
                    },
                    c,
                    r,
                ));
            }
            t => {
                let i = m.index().max(1);
                let label = match t {
                    ListStyleType::LowerAlpha | ListStyleType::LowerLatin => {
                        format!("{}.", (b'a' + ((i - 1) % 26) as u8) as char)
                    }
                    ListStyleType::UpperAlpha | ListStyleType::UpperLatin => {
                        format!("{}.", (b'A' + ((i - 1) % 26) as u8) as char)
                    }
                    ListStyleType::LowerRoman => format!("{}.", roman(i).to_lowercase()),
                    ListStyleType::UpperRoman => format!("{}.", roman(i)),
                    _ => format!("{i}."),
                };
                if let Some((t, width)) = self.run(&label, m.font()) {
                    let mut lines = [DWRITE_LINE_METRICS::default()];
                    let mut n = 0;
                    unsafe {
                        let _ = t.GetLineMetrics(Some(&mut lines), &mut n);
                    }
                    self.page.ops.push(Op::Text {
                        pos: Position {
                            x: p.x + p.width - width - 4.,
                            y: p.y + p.height - lines[0].baseline,
                            width,
                            height: lines[0].height,
                        },
                        color: c,
                        layout: t,
                        under: false,
                        strike: false,
                        text: label,
                    })
                }
            }
        }
    }
    fn get_viewport(&self) -> Position {
        self.view
    }
    fn get_media_features(&self) -> MediaFeatures {
        MediaFeatures {
            width: self.view.width,
            height: self.view.height,
            device_width: self.view.width,
            device_height: self.view.height,
            resolution: 96.,
            color: 8,
            media_type: MediaType::Screen,
            ..Default::default()
        }
    }
    fn load_image(&mut self, src: &str, _: &str, _: bool) {
        let s = src.trim();
        if (s.starts_with("https://") || s.starts_with("http://"))
            && !self.images.contains_key(s)
            && self.wanted.len() < 80
            && !self.wanted.iter().any(|x| x == s)
        {
            self.wanted.push(s.to_string())
        }
    }
    fn get_image_size(&self, src: &str, _: &str) -> Size {
        self.image(src).map_or(Size::default(), |im| Size {
            width: im.w as _,
            height: im.h as _,
        })
    }
    fn draw_image(&mut self, _: DrawContext, l: &BackgroundLayer, url: &str, _: &str) {
        if let Some(im) = self.image(url).cloned() {
            self.page
                .ops
                .push(Op::Image(l.origin_box(), l.clip_box(), im))
        }
    }
    fn draw_solid_fill(&mut self, _: DrawContext, l: &BackgroundLayer, c: Color) {
        let r = l.border_radius();
        let radius = r.top_left_x.max(r.top_right_x).max(r.bottom_left_x);
        if c.a > 0 {
            self.page.ops.push(Op::Fill(l.clip_box(), c, radius))
        }
    }
    fn draw_linear_gradient(&mut self, _: DrawContext, l: &BackgroundLayer, g: &LinearGradient) {
        if let Some(p) = g.color_points().first() {
            self.page.ops.push(Op::Fill(l.clip_box(), p.color, 0.))
        }
    }
    fn draw_borders(&mut self, _: DrawContext, b: &Borders, p: Position, _: bool) {
        let r = b.radius;
        let radius = r.top_left_x;
        let edge = b.top;
        if edge.style == BorderStyle::Solid
            && edge.width > 0.
            && edge.color.a > 0
            && b.left == edge
            && b.right == edge
            && b.bottom == edge
            && radius > 0.
            && [
                r.top_left_y,
                r.top_right_x,
                r.top_right_y,
                r.bottom_right_x,
                r.bottom_right_y,
                r.bottom_left_x,
                r.bottom_left_y,
            ]
            .iter()
            .all(|&corner| corner == radius)
        {
            self.page
                .ops
                .push(Op::RoundedBorder(p, edge.color, radius, edge.width));
            return;
        }
        let Position {
            x,
            y,
            width: w,
            height: h,
        } = p;
        for (edge, x, y, w, h) in [
            (b.left, x, y, b.left.width, h),
            (b.right, x + w - b.right.width, y, b.right.width, h),
            (b.top, x, y, w, b.top.width),
            (b.bottom, x, y + h - b.bottom.width, w, b.bottom.width),
        ] {
            if !matches!(edge.style, BorderStyle::None | BorderStyle::Hidden) {
                self.fill(x, y, w, h, edge.color)
            }
        }
    }
    fn set_clip(&mut self, p: Position, _: BorderRadiuses) {
        self.page.ops.push(Op::Clip(p))
    }
    fn del_clip(&mut self) {
        self.page.ops.push(Op::Pop)
    }
}
fn roman(mut n: i32) -> String {
    let mut s = String::new();
    for (v, r) in [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while n >= v {
            s.push_str(r);
            n -= v
        }
    }
    s
}
const USER_CSS: &str = "script,iframe,object,embed,form,video,audio,title,meta,link,noscript{display:none!important}";

pub fn layout(source: &str, width: f32, height: f32, images: Pictures) -> Option<Page> {
    let mut l = Layout {
        images,
        wanted: vec![],
        factory: unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()? },
        fonts: vec![],
        view: Position {
            x: 0.,
            y: 0.,
            width,
            height,
        },
        page: Page::default(),
        runs: Default::default(),
    };
    let mut doc = Document::from_html(source, &mut l, None, Some(USER_CSS)).ok()?;
    let _ = doc.render(width);
    let total = doc.height();
    let extent = doc.width().max(width);
    if !extent.is_finite() || extent > width * 3.0 {
        return None;
    }
    if !total.is_finite() || total > 2_000_000. {
        return None;
    }
    doc.draw(
        DrawContext(1),
        0.,
        0.,
        Some(Position {
            x: 0.,
            y: 0.,
            width: extent,
            height: total.max(height),
        }),
    );
    let mut links = vec![];
    if let Some(root) = doc.root() {
        let parsed = scraper::Html::parse_document(source);
        let mut seen = std::collections::HashSet::new();
        if let Ok(sel) = scraper::Selector::parse("a[href]") {
            for node in parsed.select(&sel).take(400) {
                let url = node.attr("href").unwrap_or("").trim();
                if !safe_url(url) || !seen.insert(url.to_string()) {
                    continue;
                }
                let escaped = url.replace('\\', "\\\\").replace('"', "\\\"");
                if let Some(a) = root.select_one(&format!("a[href=\"{escaped}\"]")) {
                    let mut boxes = a.inline_boxes();
                    if boxes.is_empty() {
                        boxes.push(a.placement())
                    }
                    for p in boxes {
                        links.push((p, url.to_owned()))
                    }
                }
            }
        }
    }
    drop(doc);
    l.page.links = links;
    l.page.wanted = std::mem::take(&mut l.wanted);
    l.page.zoom = width / extent;
    l.page.width = extent;
    l.page.height = total;
    Some(l.page)
}
pub fn safe_url(s: &str) -> bool {
    if s.len() >= 4096 || s.bytes().any(|b| b.is_ascii_control() || b == b'"' || b == b'<' || b == b'>' || b == b'\\') {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("mailto:") {
        return !rest.is_empty();
    }
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && url::Url::parse(s).is_ok_and(|u| {
            u.host_str().is_some_and(|h| !h.is_empty())
                && u.username().is_empty()
                && u.password().is_none()
        })
}

/// Convert plain text mail to a small HTML document with clickable links.
pub fn from_text(text: &str) -> String {
    let mut out = String::from(
        "<html><body><div style=\"font-family:Segoe UI;font-size:14px;line-height:1.45;word-wrap:break-word\">",
    );
    for line in text.lines() {
        let quoted = line.trim_start().starts_with('>');
        if quoted {
            out.push_str("<span style=\"color:#5f6368\">");
        }
        let mut first = true;
        for token in line.split(' ') {
            if !first {
                out.push(' ')
            }
            first = false;
            let t = token.trim_end_matches(['.', ',', ')', ';', ':', '!', '?']);
            if (t.starts_with("https://") || t.starts_with("http://")) && safe_url(t) {
                out.push_str("<a href=\"");
                escape(&mut out, t);
                out.push_str("\">");
                escape(&mut out, t);
                out.push_str("</a>");
                escape(&mut out, &token[t.len()..]);
            } else {
                escape(&mut out, token)
            }
        }
        if quoted {
            out.push_str("</span>");
        }
        out.push_str("<br>");
    }
    out.push_str("</div></body></html>");
    out
}
pub fn escape(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&nbsp;&nbsp;&nbsp;&nbsp;"),
            c => out.push(c),
        }
    }
}

/// Plain text rendition of an HTML document for quoting, search and code detection.
pub fn to_text(html: &str) -> String {
    use scraper::{node::Node, Html};
    let doc = Html::parse_document(html);
    let mut out = String::new();
    fn walk(n: ego_tree::NodeRef<Node>, out: &mut String) {
        for c in n.children() {
            match c.value() {
                Node::Text(t) => {
                    let s = t.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !s.is_empty() {
                        if t.starts_with(char::is_whitespace)
                            && !out.ends_with([' ', '\n'])
                            && !out.is_empty()
                        {
                            out.push(' ')
                        }
                        out.push_str(&s);
                        if t.ends_with(char::is_whitespace) {
                            out.push(' ')
                        }
                    }
                }
                Node::Element(e) => {
                    let name = e.name();
                    if matches!(name, "style" | "script" | "head" | "title" | "noscript") {
                        continue;
                    }
                    let block = matches!(
                        name,
                        "p" | "div" | "br" | "tr" | "li" | "h1" | "h2" | "h3" | "h4" | "h5"
                            | "h6" | "table" | "blockquote" | "ul" | "ol" | "hr" | "pre"
                    );
                    if block && !out.ends_with('\n') && !out.is_empty() {
                        while out.ends_with(' ') {
                            out.pop();
                        }
                        out.push('\n')
                    }
                    walk(c, out);
                    if block && name != "br" && !out.ends_with('\n') {
                        while out.ends_with(' ') {
                            out.pop();
                        }
                        out.push('\n')
                    }
                }
                _ => walk(c, out),
            }
        }
    }
    walk(doc.tree.root(), &mut out);
    let mut text = String::new();
    let mut blank = 0;
    for line in out.lines() {
        let l = line.trim();
        if l.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0
        }
        text.push_str(l);
        text.push('\n')
    }
    text.trim().to_string()
}

// ---------------------------------------------------------------------------
// Background layout
// ---------------------------------------------------------------------------
struct Work {
    gen: u64,
    src: Arc<str>,
    width: f32,
    height: f32,
    images: Pictures,
    tx: Sender<(u64, Option<Page>)>,
}
thread_local! {static WORKER:RefCell<Option<Sender<Work>>>=const{RefCell::new(None)};}
pub fn request(gen: u64, src: Arc<str>, width: f32, height: f32, images: Pictures, tx: Sender<(u64, Option<Page>)>) {
    let job = Work {
        gen,
        src,
        width,
        height,
        images,
        tx,
    };
    WORKER.with_borrow_mut(|w| {
        if w.is_none() {
            let (send, recv) = channel::<Work>();
            if thread::Builder::new()
                .name("mail-layout".into())
                .stack_size(16 << 20)
                .spawn(move || {
                    while let Ok(mut job) = recv.recv() {
                        while let Ok(newer) = recv.try_recv() {
                            job = newer
                        }
                        let page = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            layout(&job.src, job.width, job.height, job.images.clone())
                        }))
                        .unwrap_or(None);
                        let _ = job.tx.send((job.gen, page));
                    }
                })
                .is_ok()
            {
                *w = Some(send)
            }
        }
        if let Some(q) = w {
            if let Err(SendError(job)) = q.send(job) {
                *w = None;
                let _ = job.tx.send((job.gen, None));
            }
        }
    })
}

/// Download remote images referenced by a message. Runs on a background thread.
pub fn fetch(urls: Vec<String>) -> Vec<(String, Option<Arc<Picture>>)> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(6))
        .timeout(std::time::Duration::from_secs(12))
        .redirects(4)
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36")
        .build();
    let urls = Arc::new(std::sync::Mutex::new(urls.into_iter().take(60).collect::<Vec<_>>()));
    let out = Arc::new(std::sync::Mutex::new(vec![]));
    let mut handles = vec![];
    for _ in 0..6 {
        let urls = urls.clone();
        let out = out.clone();
        let agent = agent.clone();
        handles.push(thread::spawn(move || loop {
            let Some(u) = urls.lock().unwrap().pop() else {
                return;
            };
            let pic = (|| -> Option<Arc<Picture>> {
                let r = agent.get(&u).call().ok()?;
                let mut bytes = vec![];
                use std::io::Read;
                r.into_reader()
                    .take(8 * 1024 * 1024 + 1)
                    .read_to_end(&mut bytes)
                    .ok()?;
                if bytes.len() > 8 * 1024 * 1024 {
                    return None;
                }
                picture::decode(&bytes, 4_194_304).map(Arc::new)
            })();
            out.lock().unwrap().push((u, pic));
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    let v = std::mem::take(&mut *out.lock().unwrap());
    v
}

// ---------------------------------------------------------------------------
// Drawing, hit testing and selection
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Caret {
    pub op: usize,
    pub ch: u32,
}
fn adapt(c: Color, dark: bool) -> Color {
    if !dark {
        return c;
    }
    let mut c = c;
    let l = (c.r as f32 * 0.299 + c.g as f32 * 0.587 + c.b as f32 * 0.114) / 255.;
    let delta = if l > 0.62 {
        0.15 + (1. - l) * 0.65 - l
    } else if l < 0.52 {
        0.94 - l * 0.76 - l
    } else {
        0.
    };
    let channel = |v: u8, adjust: f32| (v as f32 + 255. * delta + adjust).clamp(0., 255.) as u8;
    c.r = channel(c.r, -5.);
    c.g = channel(c.g, 0.);
    c.b = channel(c.b, 9.);
    c
}
fn col(c: Color) -> crate::gfx::Color {
    crate::gfx::Color(
        ((c.r as u32) << 16) | ((c.g as u32) << 8) | c.b as u32,
        c.a as f32 / 255.,
    )
}
fn rect(p: &Position) -> Rect {
    Rect::new(p.x, p.y, p.width, p.height)
}
impl Page {
    pub fn scale(&self, zoom: f32) -> f32 {
        self.zoom * zoom
    }
    /// Draw with the document origin at (ox, oy). `clip` is in screen DIPs.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        c: &Canvas,
        ox: f32,
        oy: f32,
        scale: f32,
        clip: Rect,
        dark: bool,
        sel: Option<(Caret, Caret)>,
        sel_color: crate::gfx::Color,
    ) {
        c.clip(clip);
        c.transform(scale, ox, oy);
        let top = (clip.y - oy) / scale - 4.;
        let bottom = (clip.b() - oy) / scale + 4.;
        let mut depth = 0;
        for (i, op) in self.ops.iter().enumerate() {
            match op {
                Op::Clip(p) => {
                    c.clip(rect(p));
                    depth += 1;
                }
                Op::Pop => {
                    if depth > 0 {
                        c.unclip();
                        depth -= 1
                    }
                }
                Op::Image(p, cl, im) => {
                    if p.y + p.height >= top && p.y <= bottom {
                        c.clip(rect(cl));
                        c.picture(im, rect(p), 1.);
                        c.unclip();
                    }
                }
                Op::Fill(p, color, radius) => {
                    if p.y + p.height >= top && p.y <= bottom {
                        let color = col(adapt(*color, dark));
                        if *radius > 0. {
                            c.round(rect(p), *radius, color)
                        } else {
                            c.fill(rect(p), color)
                        }
                    }
                }
                Op::RoundedBorder(p, color, radius, width) => {
                    if p.y + p.height >= top && p.y <= bottom {
                        let color = col(adapt(*color, dark));
                        if *width >= p.width.min(p.height) / 2. {
                            c.round(rect(p), *radius, color);
                        } else {
                            // Direct2D draws the stroke centered on its inset path.
                            c.outline(rect(p), (radius - width / 2.).max(0.), color, *width);
                        }
                    }
                }
                Op::Text {
                    pos,
                    color,
                    layout,
                    under,
                    strike,
                    ..
                } => {
                    if pos.y + pos.height < top || pos.y > bottom {
                        continue;
                    }
                    if let Some((a, b)) = sel {
                        if i >= a.op && i <= b.op {
                            let from = if i == a.op { caret_x(layout, a.ch) } else { 0. };
                            let to = if i == b.op {
                                caret_x(layout, b.ch)
                            } else {
                                pos.width
                            };
                            if to > from {
                                c.fill(
                                    Rect::new(pos.x + from, pos.y, to - from, pos.height),
                                    sel_color,
                                )
                            }
                        }
                    }
                    let color = col(adapt(*color, dark));
                    c.layout(layout, pos.x, pos.y, color);
                    if *under {
                        let base = baseline(layout).unwrap_or(pos.height - 2.);
                        c.fill(
                            Rect::new(pos.x, pos.y + base + 1.5, pos.width, 1.),
                            color,
                        )
                    }
                    if *strike {
                        c.fill(
                            Rect::new(pos.x, pos.y + pos.height * 0.55, pos.width, 1.),
                            color,
                        )
                    }
                }
            }
        }
        for _ in 0..depth {
            c.unclip()
        }
        c.identity();
        c.unclip();
    }
    pub fn link_at(&self, x: f32, y: f32) -> Option<&str> {
        self.links
            .iter()
            .find(|(p, _)| x >= p.x && x <= p.x + p.width && y >= p.y && y <= p.y + p.height)
            .map(|(_, s)| s.as_str())
    }
    fn texts(&self) -> impl Iterator<Item = (usize, &Position, &IDWriteTextLayout, &str)> {
        self.ops.iter().enumerate().filter_map(|(i, o)| match o {
            Op::Text {
                pos, layout, text, ..
            } => Some((i, pos, layout, text.as_str())),
            _ => None,
        })
    }
    /// Nearest text position to a document coordinate.
    pub fn caret_at(&self, x: f32, y: f32) -> Option<Caret> {
        let mut best: Option<(f32, usize, &Position, &IDWriteTextLayout)> = None;
        for (i, p, l, _) in self.texts() {
            let dy = if y < p.y {
                p.y - y
            } else if y > p.y + p.height {
                y - p.y - p.height
            } else {
                0.
            };
            let dx = if x < p.x {
                p.x - x
            } else if x > p.x + p.width {
                x - p.x - p.width
            } else {
                0.
            };
            let d = dy * 1000. + dx;
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, i, p, l))
            }
        }
        let (_, op, p, l) = best?;
        let mut trailing = windows::core::BOOL(0);
        let mut inside = windows::core::BOOL(0);
        let mut m = DWRITE_HIT_TEST_METRICS::default();
        unsafe {
            l.HitTestPoint(
                (x - p.x).clamp(0., p.width),
                p.height / 2.,
                &mut trailing,
                &mut inside,
                &mut m,
            )
            .ok()?;
        }
        Some(Caret {
            op,
            ch: m.textPosition + if trailing.as_bool() { m.length } else { 0 },
        })
    }
    pub fn word_at(&self, c: Caret) -> (Caret, Caret) {
        if let Some(Op::Text { text, .. }) = self.ops.get(c.op) {
            let u: Vec<u16> = text.encode_utf16().collect();
            (
                Caret { op: c.op, ch: 0 },
                Caret {
                    op: c.op,
                    ch: u.len() as u32,
                },
            )
        } else {
            (c, c)
        }
    }
    pub fn all(&self) -> Option<(Caret, Caret)> {
        let first = self.texts().next()?.0;
        let (last, _, _, t) = self.texts().last()?;
        Some((
            Caret { op: first, ch: 0 },
            Caret {
                op: last,
                ch: t.encode_utf16().count() as u32,
            },
        ))
    }
    pub fn selected_text(&self, a: Caret, b: Caret) -> String {
        let mut out = String::new();
        let mut prev: Option<&Position> = None;
        for (i, p, _, t) in self.texts() {
            if i < a.op || i > b.op {
                continue;
            }
            let u: Vec<u16> = t.encode_utf16().collect();
            let from = if i == a.op { a.ch as usize } else { 0 }.min(u.len());
            let to = if i == b.op { b.ch as usize } else { u.len() }.min(u.len());
            if let Some(q) = prev {
                if p.y > q.y + q.height * 0.6 {
                    while out.ends_with(' ') {
                        out.pop();
                    }
                    out.push('\n');
                    if p.y > q.y + q.height * 2.2 {
                        out.push('\n')
                    }
                } else if p.x > q.x + q.width + 2. && !out.ends_with(' ') {
                    out.push(' ')
                }
            }
            if to > from {
                out.push_str(&String::from_utf16_lossy(&u[from..to]));
            }
            prev = Some(p);
        }
        out.trim().to_string()
    }
}
fn caret_x(l: &IDWriteTextLayout, ch: u32) -> f32 {
    let mut x = 0.;
    let mut y = 0.;
    let mut m = DWRITE_HIT_TEST_METRICS::default();
    unsafe {
        let _ = l.HitTestTextPosition(ch, false, &mut x, &mut y, &mut m);
    }
    x
}
fn baseline(l: &IDWriteTextLayout) -> Option<f32> {
    let mut lines = [DWRITE_LINE_METRICS::default()];
    let mut n = 0;
    unsafe { l.GetLineMetrics(Some(&mut lines), &mut n).ok()? };
    Some(lines[0].baseline)
}

#[cfg(test)]
pub const CARD: &str = r##"<html><head><style>body{margin:0;background:#f3f4f6;padding:24px;font-family:Arial;font-size:14px} .notice{background:white;max-width:560px;padding:28px;border:1px solid #d8dbe0;margin:0 auto}h2{font-size:22px;border-bottom:1px solid #ddd;padding-bottom:16px;margin:6px 0 22px}a{display:inline-block;background:#bb955d;color:white;text-decoration:none;font-weight:bold;padding:11px 22px;border-radius:6px} .footer{margin-top:24px;border-top:1px solid #ddd;text-align:center;padding-top:16px;color:#64748b;font-size:12px}</style></head><body><div class="notice"><span style="color:#657188">Nhắc hạn nhiệm vụ</span><h2>CÔNG VIỆC SẮP ĐẾN HẠN</h2><p>Công việc sắp đến hạn theo lịch của nhóm</p><ul><li><b>Tiêu đề:</b> Kiểm tra giao diện</li><li><b>Dự án:</b> RustMail</li></ul><ol><li>Một</li><li>Hai</li></ol><a href="https://example.org/task">Xem chi tiết</a><div class="footer">Hệ thống thông báo nội bộ<br>team@example.org</div></div></body></html>"##;

/// Shape of a GitHub issue-comment notification.
#[cfg(test)]
pub const GITHUB: &str = r#"<html><head></head><body><p></p>
<p><img class="avatar" src="cid:avatar" width="20" height="20" style="border-radius:50%;vertical-align:middle" alt="">&nbsp;<b>nthuc</b> left a comment <a href="https://github.com/tuancris/zeplao/issues/1#issuecomment-1">(tuancris/zeplao#1)</a></p>
<p dir="auto">Còn thiếu tính năng block official account.</p>
<p style="font-size:small;-webkit-text-size-adjust:none;color:#666;">&mdash;<br>Reply to this email directly, <a href="https://github.com/tuancris/zeplao/issues/1#issuecomment-1">view it on GitHub</a>, or <a href="https://github.com/notifications/unsubscribe-auth/X">unsubscribe</a>.<br>You are receiving this because you commented on the thread.<img src="https://github.com/notifications/beacon/X.gif" height="1" width="1" alt=""><span style="color: transparent; font-size: 0; display: none; visibility: hidden; overflow: hidden; opacity: 0; width: 0; height: 0; max-width: 0; max-height: 0; mso-hide: all">Message ID: <tuancris/zeplao/issues/1/1@github.com></span></p>
<p>Triage notifications on the go with GitHub Mobile for <a href="https://apps.apple.com/app/apple-store/id1477376905?ct=notification-email">iOS</a> or <a href="https://play.google.com/store/apps/details?id=com.github.android">Android</a>.</p>
</body></html>"#;

#[test]
fn card_layout() {
    let page = layout(CARD, 800., 420., Default::default()).unwrap();
    let gold = page
        .ops
        .iter()
        .find_map(|op| match op {
            Op::Fill(p, c, _) if c.r == 187 && c.g == 149 && c.b == 93 => Some(p),
            _ => None,
        })
        .expect("button missing");
    assert!(gold.width > 80. && gold.height > 20.);
    assert!(page
        .links
        .iter()
        .any(|(p, _)| (p.x - gold.x).abs() < 30. && (p.y - gold.y).abs() < 20.));
    for url in [
        "file:///a",
        "javascript:alert(1)",
        "https://trusted@other",
        "https://bad\\foo",
        "data:hello",
        "//example.com",
    ] {
        assert!(!safe_url(url), "{url}")
    }
    assert!(safe_url("https://medium.com/@someone/post"));
    assert!(safe_url("mailto:a@example.org"));
    let bullets = page
        .ops
        .iter()
        .filter(|o| matches!(o, Op::Fill(_, _, r) if *r > 0. && *r < 6.))
        .count();
    assert!(bullets >= 2, "list bullets missing");
    assert!(page.drawn.contains("1.") && page.drawn.contains("2."));
}
#[cfg(test)]
pub const EMAIL_BUTTONS: &str = r#"<a href="https://example.org/job" style="display:inline-block;padding:16px 30px;background:#0a66c2;color:white;border:1px solid #0a66c2;border-radius:9999px;text-decoration:none">Xem việc làm</a>
    <a href="https://example.org/premium" style="display:inline-block;padding:8px 20px;border:1px solid #555;text-decoration:none">Dùng thử Premium</a>"#;

#[test]
fn email_button_borders_follow_css_radius() {
    let page = layout(EMAIL_BUTTONS, 600., 400., Default::default()).unwrap();
    let blue = Color { r: 10, g: 102, b: 194, a: 255 };
    let button = page
        .ops
        .iter()
        .find_map(|op| match op {
            Op::RoundedBorder(p, c, radius, width) if *c == blue => {
                assert_eq!(*width, 1.);
                assert!((*radius - p.height / 2.).abs() < 0.01);
                Some(p)
            }
            _ => None,
        })
        .expect("rounded stroke for the job button");
    assert!(page.ops.iter().any(
        |op| matches!(op, Op::Fill(_, c, radius) if *c == blue && *radius > 0.)
    ));
    assert!(!page.ops.iter().any(|op| matches!(op, Op::Fill(_, c, 0.) if *c == blue)));
    let square_edges = page.ops.iter().filter(
        |op| matches!(op, Op::Fill(_, c, 0.) if c.r == 85 && c.g == 85 && c.b == 85)
    );
    assert_eq!(square_edges.count(), 4);
    assert_eq!(
        page.link_at(button.x + button.width / 2., button.y + button.height / 2.),
        Some("https://example.org/job")
    );
}

#[test]
fn github_comment_spacing() {
    let mut images = Pictures::new();
    images.insert(
        "cid:avatar".into(),
        Arc::new(picture::decode(picture::GOOGLE, 1_000_000).unwrap()),
    );
    let page = layout(GITHUB, 800., 500., images).unwrap();
    let words: Vec<(&str, f32, f32)> = page
        .ops
        .iter()
        .filter_map(|o| match o {
            Op::Text { text, pos, .. } => Some((text.as_str(), pos.x, pos.width)),
            _ => None,
        })
        .collect();
    let comment = words.iter().find(|w| w.0 == "comment").unwrap();
    let link = words.iter().find(|w| w.0.starts_with("(tuancris")).unwrap();
    assert!(
        link.1 - (comment.1 + comment.2) > 2.,
        "missing space before link: {words:?}"
    );
    assert!(page.ops.iter().any(|o| matches!(o, Op::Image(..))));
    assert!(page
        .wanted
        .iter()
        .any(|u| u.contains("notifications/beacon")));
    let all = page.all().unwrap();
    let text = page.selected_text(all.0, all.1);
    assert!(text.contains("left a comment (tuancris/zeplao#1)"), "{text}");
    assert!(text.contains("Còn thiếu tính năng block official account."));
    assert!(text.contains("You are receiving this because you commented on the thread."), "{text}\n{words:?}");
    assert!(!text.contains("Message ID"), "{text}");
}
#[test]
fn plain_text_and_conversion() {
    let html = from_text("Hi <Alex>\nSee https://example.org/x.\n> quoted");
    assert!(html.contains("&lt;Alex&gt;") && html.contains("href=\"https://example.org/x\""));
    let page = layout(&html, 600., 400., Default::default()).unwrap();
    assert_eq!(page.links.len(), 1);
    let t = to_text("<html><head><style>p{}</style></head><body><p>One <b>two</b></p><div>Three<br>Four</div></body></html>");
    assert_eq!(t, "One two\nThree\nFour");
}

#[test]
fn centered_mail_buttons() {
    for (outer, inner) in [("align=center", ""), ("", "align=center"), ("", "style='margin:0 auto'")] {
        for width in [360., 720.] {
            let html = format!("<table width=100% cellspacing=0 cellpadding=0><tr><td {outer}><table {inner} cellspacing=0 cellpadding=0><tr><td style='background:#123456;padding:12px 32px'><a href='https://example.org/test'>Sign in</a></td></tr></table></td></tr></table>");
            let page = layout(&html, width, 400., Default::default()).unwrap();
            let b = page.ops.iter().find_map(|op| match op {
                Op::Fill(p,c,_) if c.r == 18 && c.g == 52 && c.b == 86 => Some(p),
                _ => None,
            }).unwrap();
            let center = b.x + b.width / 2.;
            assert!((center - width / 2.).abs() <= 1., "{outer} {inner} {width} {center}");
        }
    }
}
