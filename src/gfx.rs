//! Direct2D / DirectWrite drawing primitives. Every coordinate is in DIPs;
//! the render target DPI converts them to device pixels.
use std::{cell::RefCell, collections::HashMap, sync::Arc};
use windows::{
    core::{Interface, PCWSTR},
    Win32::Foundation::HWND as WHWND,
    Win32::Graphics::{
        Direct2D::{Common::*, *},
        DirectWrite::*,
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
    },
};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn r(&self) -> f32 {
        self.x + self.w
    }
    pub fn b(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.r() && y >= self.y && y < self.b()
    }
    pub fn inset(&self, dx: f32, dy: f32) -> Self {
        Self::new(
            self.x + dx,
            self.y + dy,
            (self.w - 2. * dx).max(0.),
            (self.h - 2. * dy).max(0.),
        )
    }
    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.r() && o.x < self.r() && self.y < o.b() && o.y < self.b()
    }
    pub fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.r(),
            bottom: self.b(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub u32, pub f32);
impl Color {
    pub const fn rgb(c: u32) -> Self {
        Self(c, 1.)
    }
    pub fn alpha(self, a: f32) -> Self {
        Self(self.0, self.1 * a)
    }
    pub fn mix(self, o: Color, t: f32) -> Self {
        let ch = |c: u32, s: u32| -> u32 {
            let a = ((self.0 >> c) & 255) as f32;
            let b = ((o.0 >> s) & 255) as f32;
            (a + (b - a) * t).round().clamp(0., 255.) as u32
        };
        Self(
            (ch(16, 16) << 16) | (ch(8, 8) << 8) | ch(0, 0),
            self.1 + (o.1 - self.1) * t,
        )
    }
    pub fn f(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: ((self.0 >> 16) & 255) as f32 / 255.,
            g: ((self.0 >> 8) & 255) as f32 / 255.,
            b: (self.0 & 255) as f32 / 255.,
            a: self.1,
        }
    }
    /// GDI COLORREF (0x00BBGGRR).
    pub fn colorref(self) -> u32 {
        ((self.0 & 255) << 16) | (self.0 & 0xff00) | ((self.0 >> 16) & 255)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Font {
    pub size10: u16,
    pub weight: u16,
    pub italic: bool,
    pub icon: bool,
}
pub const fn font(size: f32, weight: u16) -> Font {
    Font {
        size10: (size * 10.) as u16,
        weight,
        italic: false,
        icon: false,
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FormatKey {
    font: Font,
    align: Align,
    wrap: bool,
    middle: bool,
}
type LayoutKey = (String, FormatKey, i32, i32);

pub struct Fonts {
    pub dw: IDWriteFactory,
    family: Vec<u16>,
    icons: Vec<u16>,
    formats: RefCell<HashMap<FormatKey, IDWriteTextFormat>>,
    layouts: RefCell<HashMap<LayoutKey, IDWriteTextLayout>>,
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
impl Fonts {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = None;
            dw.GetSystemFontCollection(&mut fonts, false)?;
            let has = |name: &str| -> bool {
                let Some(c) = &fonts else { return false };
                let mut index = 0;
                let mut exists = windows::core::BOOL(0);
                c.FindFamilyName(PCWSTR(wide(name).as_ptr()), &mut index, &mut exists)
                    .is_ok()
                    && exists.as_bool()
            };
            let family = if has("Segoe UI Variable Text") {
                "Segoe UI Variable Text"
            } else {
                "Segoe UI"
            };
            let icons = if has("Segoe Fluent Icons") {
                "Segoe Fluent Icons"
            } else {
                "Segoe MDL2 Assets"
            };
            Ok(Self {
                dw,
                family: wide(family),
                icons: wide(icons),
                formats: Default::default(),
                layouts: Default::default(),
            })
        }
    }
    fn format(&self, k: FormatKey) -> Option<IDWriteTextFormat> {
        if let Some(f) = self.formats.borrow().get(&k) {
            return Some(f.clone());
        }
        unsafe {
            let f = self
                .dw
                .CreateTextFormat(
                    PCWSTR(if k.font.icon { &self.icons } else { &self.family }.as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT(k.font.weight as i32),
                    if k.font.italic {
                        DWRITE_FONT_STYLE_ITALIC
                    } else {
                        DWRITE_FONT_STYLE_NORMAL
                    },
                    DWRITE_FONT_STRETCH_NORMAL,
                    k.font.size10 as f32 / 10.,
                    windows::core::w!("vi-VN"),
                )
                .ok()?;
            let _ = f.SetTextAlignment(match k.align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let _ = f.SetParagraphAlignment(if k.middle {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            });
            if !k.wrap {
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                if let Ok(sign) = self.dw.CreateEllipsisTrimmingSign(&f) {
                    let trim = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    let _ = f.SetTrimming(&trim, &sign);
                }
            } else {
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            }
            self.formats.borrow_mut().insert(k, f.clone());
            Some(f)
        }
    }
    fn layout(&self, s: &str, k: FormatKey, w: f32, h: f32) -> Option<IDWriteTextLayout> {
        let key = (s.to_owned(), k, (w * 4.) as i32, (h * 4.) as i32);
        if let Some(l) = self.layouts.borrow().get(&key) {
            return Some(l.clone());
        }
        let f = self.format(k)?;
        let text: Vec<u16> = s.encode_utf16().collect();
        let l = unsafe { self.dw.CreateTextLayout(&text, &f, w.max(1.), h.max(1.)).ok()? };
        let mut cache = self.layouts.borrow_mut();
        if cache.len() > 2500 {
            cache.clear()
        }
        cache.insert(key, l.clone());
        Some(l)
    }
    /// Width and height of a single line of text.
    pub fn measure(&self, s: &str, f: Font) -> (f32, f32) {
        self.measure_wrapped(s, f, 100000.)
    }
    pub fn measure_wrapped(&self, s: &str, f: Font, width: f32) -> (f32, f32) {
        let k = FormatKey {
            font: f,
            align: Align::Left,
            wrap: width < 100000.,
            middle: false,
        };
        let Some(l) = self.layout(s, k, width, 10000.) else {
            return (0., 0.);
        };
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            if l.GetMetrics(&mut m).is_err() {
                return (0., 0.);
            }
        }
        (m.widthIncludingTrailingWhitespace, m.height)
    }
}

pub struct Canvas {
    pub rt: ID2D1RenderTarget,
    hwnd_rt: Option<ID2D1HwndRenderTarget>,
    pub brush: ID2D1SolidColorBrush,
    bitmaps: RefCell<HashMap<usize, (Arc<crate::picture::Picture>, ID2D1Bitmap)>>,
    pub factory: ID2D1Factory,
}
pub fn factory() -> windows::core::Result<ID2D1Factory> {
    thread_local! {static F:RefCell<Option<ID2D1Factory>>=const{RefCell::new(None)};}
    F.with_borrow_mut(|f| {
        if let Some(v) = f {
            return Ok(v.clone());
        }
        let v: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        *f = Some(v.clone());
        Ok(v)
    })
}
fn props() -> D2D1_RENDER_TARGET_PROPERTIES {
    D2D1_RENDER_TARGET_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_IGNORE,
        },
        dpiX: 96.,
        dpiY: 96.,
        ..Default::default()
    }
}
impl Canvas {
    pub fn for_window(h: windows_sys::Win32::Foundation::HWND, w: u32, hgt: u32) -> windows::core::Result<Self> {
        unsafe {
            let factory = factory()?;
            let target = factory.CreateHwndRenderTarget(
                &props(),
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd: WHWND(h as _),
                    pixelSize: D2D_SIZE_U {
                        width: w.max(1),
                        height: hgt.max(1),
                    },
                    presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                },
            )?;
            let rt: ID2D1RenderTarget = target.cast()?;
            let brush = rt.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
            Ok(Self {
                rt,
                hwnd_rt: Some(target),
                brush,
                bitmaps: Default::default(),
                factory,
            })
        }
    }
    pub fn for_dc() -> windows::core::Result<(Self, ID2D1DCRenderTarget)> {
        unsafe {
            let factory = factory()?;
            let target = factory.CreateDCRenderTarget(&props())?;
            let rt: ID2D1RenderTarget = target.cast()?;
            let brush = rt.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
            Ok((
                Self {
                    rt,
                    hwnd_rt: None,
                    brush,
                    bitmaps: Default::default(),
                    factory,
                },
                target,
            ))
        }
    }
    pub fn resize(&self, w: u32, h: u32) -> windows::core::Result<()> {
        if let Some(t) = &self.hwnd_rt {
            unsafe {
                let size = D2D_SIZE_U {
                    width: w.max(1),
                    height: h.max(1),
                };
                let current = t.GetPixelSize();
                if current.width != size.width || current.height != size.height {
                    t.Resize(&size)?;
                }
            }
        }
        Ok(())
    }
    pub fn set_dpi(&self, dpi: f32) {
        unsafe { self.rt.SetDpi(dpi, dpi) }
    }
    fn paint(&self, c: Color) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&c.f()) };
        &self.brush
    }
    pub fn clear(&self, c: Color) {
        unsafe { self.rt.Clear(Some(&c.f())) }
    }
    pub fn fill(&self, r: Rect, c: Color) {
        if r.w > 0. && r.h > 0. && c.1 > 0. {
            unsafe { self.rt.FillRectangle(&r.d2d(), self.paint(c)) }
        }
    }
    pub fn round(&self, r: Rect, radius: f32, c: Color) {
        if r.w > 0. && r.h > 0. && c.1 > 0. {
            unsafe {
                self.rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r.d2d(),
                        radiusX: radius,
                        radiusY: radius,
                    },
                    self.paint(c),
                )
            }
        }
    }
    pub fn outline(&self, r: Rect, radius: f32, c: Color, width: f32) {
        let r = r.inset(width / 2., width / 2.);
        unsafe {
            self.rt.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: r.d2d(),
                    radiusX: radius,
                    radiusY: radius,
                },
                self.paint(c),
                width,
                None,
            )
        }
    }
    /// Soft drop shadow made of stacked translucent rounded rectangles.
    pub fn shadow(&self, r: Rect, radius: f32, strength: f32) {
        for i in 1..=6 {
            let s = i as f32 * 1.6;
            let rr = Rect::new(r.x - s * 0.6, r.y - s * 0.3, r.w + s * 1.2, r.h + s * 1.3);
            self.round(
                rr,
                radius + s,
                Color(0, 0.022 * strength * (7 - i) as f32 / 3.),
            );
        }
    }
    pub fn circle(&self, cx: f32, cy: f32, radius: f32, c: Color) {
        unsafe {
            self.rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: cx, Y: cy },
                    radiusX: radius,
                    radiusY: radius,
                },
                self.paint(c),
            )
        }
    }
    pub fn ring(&self, cx: f32, cy: f32, radius: f32, c: Color, width: f32) {
        unsafe {
            self.rt.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: cx, Y: cy },
                    radiusX: radius,
                    radiusY: radius,
                },
                self.paint(c),
                width,
                None,
            )
        }
    }
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, c: Color, width: f32) {
        unsafe {
            self.rt.DrawLine(
                Vector2 { X: x0, Y: y0 },
                Vector2 { X: x1, Y: y1 },
                self.paint(c),
                width,
                None,
            )
        }
    }
    /// Spinner arc used while syncing.
    pub fn arc(&self, cx: f32, cy: f32, radius: f32, start: f32, sweep: f32, c: Color, width: f32) {
        unsafe {
            let Ok(path) = self.factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = path.Open() else { return };
            let p = |a: f32| Vector2 {
                X: cx + radius * a.cos(),
                Y: cy + radius * a.sin(),
            };
            sink.BeginFigure(p(start), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: p(start + sweep),
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if sweep > std::f32::consts::PI {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
            self.rt.DrawGeometry(&path, self.paint(c), width, None);
        }
    }
    pub fn clip(&self, r: Rect) {
        unsafe {
            self.rt
                .PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE)
        }
    }
    pub fn unclip(&self) {
        unsafe { self.rt.PopAxisAlignedClip() }
    }
    pub fn transform(&self, scale: f32, dx: f32, dy: f32) {
        let m = Matrix3x2 {
            M11: scale,
            M12: 0.,
            M21: 0.,
            M22: scale,
            M31: dx,
            M32: dy,
        };
        unsafe { self.rt.SetTransform(&m) }
    }
    pub fn identity(&self) {
        self.transform(1., 0., 0.)
    }
    /// Text in a box. Single-line text is vertically centred and trimmed with an ellipsis.
    pub fn text(&self, fonts: &Fonts, s: &str, r: Rect, f: Font, c: Color, align: Align) {
        self.text_ex(fonts, s, r, f, c, align, false)
    }
    pub fn wrapped(&self, fonts: &Fonts, s: &str, r: Rect, f: Font, c: Color) {
        self.text_ex(fonts, s, r, f, c, Align::Left, true)
    }
    fn text_ex(&self, fonts: &Fonts, s: &str, r: Rect, f: Font, c: Color, align: Align, wrap: bool) {
        if s.is_empty() || r.w <= 0. {
            return;
        }
        let k = FormatKey {
            font: f,
            align,
            wrap,
            middle: !wrap,
        };
        if let Some(l) = fonts.layout(s, k, r.w, r.h) {
            unsafe {
                self.rt.DrawTextLayout(
                    Vector2 { X: r.x, Y: r.y },
                    &l,
                    self.paint(c),
                    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP,
                )
            }
        }
    }
    pub fn layout(&self, l: &IDWriteTextLayout, x: f32, y: f32, c: Color) {
        unsafe {
            self.rt.DrawTextLayout(
                Vector2 { X: x, Y: y },
                l,
                self.paint(c),
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            )
        }
    }
    pub fn icon(&self, fonts: &Fonts, glyph: char, cx: f32, cy: f32, size: f32, c: Color) {
        match glyph {
            // reply all: two reply arrows
            '\u{E8C2}' => {
                self.icon(fonts, '\u{E97A}', cx + size * 0.16, cy, size * 0.9, c);
                self.icon(fonts, '\u{E97A}', cx - size * 0.22, cy, size * 0.9, c);
                return;
            }
            // indeterminate check box: frame plus dash
            '\u{E73C}' => self.icon(fonts, '\u{E739}', cx, cy, size, c),
            _ => {}
        }
        let mut b = [0u16; 2];
        let s = glyph.encode_utf16(&mut b);
        let s = String::from_utf16_lossy(s);
        let box_ = size * 2.;
        self.text(
            fonts,
            &s,
            Rect::new(cx - box_ / 2., cy - box_ / 2., box_, box_),
            Font {
                size10: (size * 10.) as u16,
                weight: 400,
                italic: false,
                icon: true,
            },
            c,
            Align::Center,
        );
    }
    pub fn picture(&self, p: &Arc<crate::picture::Picture>, dest: Rect, opacity: f32) {
        let key = Arc::as_ptr(p) as usize;
        let bitmap = {
            let cache = self.bitmaps.borrow();
            cache.get(&key).map(|v| v.1.clone())
        };
        let bitmap = match bitmap {
            Some(b) => b,
            None => unsafe {
                let Ok(b) = self.rt.CreateBitmap(
                    D2D_SIZE_U {
                        width: p.w,
                        height: p.h,
                    },
                    Some(p.pixels.as_ptr().cast()),
                    p.w * 4,
                    &D2D1_BITMAP_PROPERTIES {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        dpiX: 96.,
                        dpiY: 96.,
                    },
                ) else {
                    return;
                };
                let mut cache = self.bitmaps.borrow_mut();
                if cache.len() > 96 {
                    cache.clear()
                }
                cache.insert(key, (p.clone(), b.clone()));
                b
            },
        };
        unsafe {
            self.rt.DrawBitmap(
                &bitmap,
                Some(&dest.d2d()),
                opacity,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            )
        }
    }
    pub fn forget_bitmaps(&self) {
        self.bitmaps.borrow_mut().clear()
    }
    pub fn begin(&self) {
        unsafe {
            self.rt.BeginDraw();
            self.rt
                .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE);
        }
    }
    pub fn end(&self) -> windows::core::Result<()> {
        unsafe { self.rt.EndDraw(None, None) }
    }
}
