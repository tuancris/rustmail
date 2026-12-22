//! Drawing. Everything visible except text-entry fields is painted here with Direct2D.
use super::settings::{form_labels, provider_help, PROVIDERS, TABS};
use super::*;
use crate::gfx::{font, Align, Color, Font};
use crate::theme::icon;

pub struct P<'a> {
    pub c: &'a Canvas,
    pub f: &'a Fonts,
    pub t: &'static Theme,
    pub lang: language::Language,
    pub hits: Vec<(Rect, Hit)>,
    pub tips: Vec<(Rect, String)>,
    pub hover: Option<Hit>,
    pub pressed: Option<Hit>,
    pub mouse: (f32, f32),
    pub limits: Vec<(Area, f32, f32)>,
    pub page_geo: Option<(Rect, f32)>,
    pub menu_rect: Option<Rect>,
    pub area: Option<Rect>,
}
const F14: Font = font(14., 400);
const F14B: Font = font(14., 700);
const F14M: Font = font(14., 600);
const F12: Font = font(12., 400);
const F12B: Font = font(12., 700);
const F13: Font = font(13., 400);
const F16: Font = font(16., 400);
const F22: Font = font(22., 400);
const HELP_COL: f32 = 340.;
const HELP_ROW: f32 = 30.;
const HELP_HEAD: f32 = 34.;
const HELP_GAP: f32 = 12.;

impl<'a> P<'a> {
    fn tr<'s>(&self, english: &'s str) -> &'s str {
        self.lang.text(english)
    }

    pub fn hit(&mut self, r: Rect, h: Hit) {
        let r = match self.area {
            Some(a) => {
                let x = r.x.max(a.x);
                let y = r.y.max(a.y);
                let rr = Rect::new(x, y, r.r().min(a.r()) - x, r.b().min(a.b()) - y);
                if rr.w <= 0. || rr.h <= 0. {
                    return;
                }
                rr
            }
            None => r,
        };
        self.hits.push((r, h))
    }
    pub fn cmd(&mut self, r: Rect, c: Cmd) {
        self.hit(r, Hit::Cmd(c))
    }
    pub fn is_hover(&self, h: &Hit) -> bool {
        self.hover.as_ref() == Some(h)
    }
    pub fn over(&self, r: Rect) -> bool {
        r.contains(self.mouse.0, self.mouse.1)
    }
    pub fn text(&self, s: &str, r: Rect, f: Font, c: Color) {
        self.c.text(self.f, s, r, f, c, Align::Left)
    }
    pub fn text_r(&self, s: &str, r: Rect, f: Font, c: Color) {
        self.c.text(self.f, s, r, f, c, Align::Right)
    }
    pub fn text_c(&self, s: &str, r: Rect, f: Font, c: Color) {
        self.c.text(self.f, s, r, f, c, Align::Center)
    }
    pub fn width(&self, s: &str, f: Font) -> f32 {
        self.f.measure(s, f).0
    }
    /// Round icon button with hover halo.
    pub fn icon_btn(&mut self, cx: f32, cy: f32, glyph: char, cmd: Cmd, tip: &str) {
        self.icon_btn_ex(cx, cy, glyph, cmd, tip, 40., self.t.text2)
    }
    pub fn icon_btn_ex(&mut self, cx: f32, cy: f32, glyph: char, cmd: Cmd, tip: &str, size: f32, color: Color) {
        let r = Rect::new(cx - size / 2., cy - size / 2., size, size);
        let h = Hit::Cmd(cmd);
        if self.is_hover(&h) {
            self.c.circle(cx, cy, size / 2., self.t.text.alpha(if self.pressed.as_ref() == Some(&h) { 0.14 } else { 0.08 }));
        }
        self.c.icon(self.f, glyph, cx, cy, (size * 0.42).round(), color);
        self.hit(r, h);
        if !tip.is_empty() {
            self.tips.push((r, tip.to_string()))
        }
    }
    /// Pill button. style: 0 filled accent, 1 tonal, 2 outlined, 3 text.
    pub fn button(&mut self, r: Rect, label: &str, glyph: Option<char>, cmd: Cmd, style: u8) {
        let t = self.t;
        let h = Hit::Cmd(cmd);
        let hover = self.is_hover(&h);
        let (bg, fg) = match style {
            0 => (t.accent, t.accent_text),
            1 => (t.nav_active, t.nav_active_text),
            2 => (Color(0, 0.), t.text2),
            _ => (Color(0, 0.), t.accent),
        };
        self.c.round(r, r.h / 2., bg);
        if style == 2 {
            self.c.outline(r, r.h / 2., t.field_line, 1.);
        }
        if hover {
            self.c.round(r, r.h / 2., fg.alpha(0.08));
        }
        let tw = self.width(label, F14M);
        let iw = if glyph.is_some() { 26. } else { 0. };
        let x = r.cx() - (tw + iw) / 2.;
        if let Some(g) = glyph {
            self.c.icon(self.f, g, x + 9., r.cy(), 15., fg);
        }
        self.text(label, Rect::new(x + iw, r.y, tw + 4., r.h), F14M, fg);
        self.hit(r, h);
    }
    pub fn chip(&mut self, x: f32, y: f32, label: &str, on: bool, cmd: Cmd) -> f32 {
        let t = self.t;
        let w = self.width(label, F13) + 28.;
        let r = Rect::new(x, y, w, 32.);
        let h = Hit::Cmd(cmd);
        if on {
            self.c.round(r, 8., t.nav_active);
        } else {
            self.c.outline(r, 8., t.field_line, 1.);
        }
        if self.is_hover(&h) {
            self.c.round(r, 8., t.text.alpha(0.06));
        }
        self.text_c(label, r, F13, if on { t.nav_active_text } else { t.text2 });
        self.hit(r, h);
        w
    }
    pub fn switch(&mut self, x: f32, y: f32, on: bool, cmd: Cmd) {
        let t = self.t;
        let r = Rect::new(x, y, 52., 32.);
        if on {
            self.c.round(r, 16., t.accent);
            self.c.circle(r.r() - 16., r.cy(), 12., t.accent_text);
            self.c.icon(self.f, icon::CHECK, r.r() - 16., r.cy(), 11., t.accent);
        } else {
            self.c.round(r, 16., t.surface2);
            self.c.outline(r, 16., t.field_line, 2.);
            self.c.circle(r.x + 16., r.cy(), 8., t.text3);
        }
        self.hit(r, Hit::Cmd(cmd));
    }
    pub fn avatar(&self, cx: f32, cy: f32, radius: f32, name: &str, seed: &str) {
        self.c.circle(cx, cy, radius, crate::theme::avatar(seed));
        self.text_c(
            &initial(name),
            Rect::new(cx - radius, cy - radius, radius * 2., radius * 2.),
            font((radius * 0.95).round(), 500),
            Color::rgb(0xffffff),
        );
    }
    pub fn scrollbar(&mut self, area: Area, r: Rect, s: &Scroll, content: f32) {
        if content <= r.h + 1. {
            return;
        }
        let t = self.t;
        let hover = self.over(r);
        let th = (r.h * r.h / content).max(32.);
        let y = r.y + (r.h - th) * (s.pos / (content - r.h)).clamp(0., 1.);
        let thumb = Rect::new(r.r() - 10., y, 8., th);
        let h = Hit::Thumb(area);
        let active = self.is_hover(&h) || self.pressed.as_ref() == Some(&h);
        if hover || active {
            self.c.round(
                Rect::new(r.r() - (if active { 10. } else { 8. }), y + 2., if active { 8. } else { 6. }, th - 4.),
                4.,
                t.text3.alpha(if active { 0.7 } else { 0.45 }),
            );
        }
        self.hit(Rect::new(thumb.x - 2., thumb.y, 12., thumb.h), h);
    }
}

thread_local! {static LOGO:std::cell::OnceCell<Option<Arc<picture::Picture>>>=const{std::cell::OnceCell::new()};}
fn logo() -> Option<Arc<picture::Picture>> {
    LOGO.with(|l| l.get_or_init(|| picture::decode(picture::LOGO, 4_000_000).map(Arc::new)).clone())
}

impl App {
    pub fn paint(&mut self) {
        let Some((wpx, hpx)) = self.sync_client_geometry() else { return };
        let focus = self.focused() == Some(self.edits.search);
        if focus != self.search_focus {
            self.search_focus = focus;
            self.publish_colors();
            unsafe { InvalidateRect(self.edits.search, null(), 1) };
        }
        if self.canvas.is_none() {
            self.canvas = Canvas::for_window(self.h, wpx, hpx).ok();
            if let Some(c) = &self.canvas {
                c.set_dpi(96. * self.scale);
            }
        }
        let Some(canvas) = self.canvas.take() else { return };
        canvas.begin();
        self.draw(&canvas);
        if canvas.end().is_ok() {
            self.canvas = Some(canvas);
        } else {
            // device lost: a new target is created on the next frame
            self.invalidate();
        }
    }
    /// Draw a complete frame onto any canvas (window, or a DC for capture).
    pub fn draw(&mut self, c: &Canvas) {
        let t = self.theme();
        let mut p = P {
            c,
            f: &self.fonts,
            t,
            lang: self.lib.language,
            hits: Vec::with_capacity(256),
            tips: vec![],
            hover: self.hover.clone(),
            pressed: self.pressed.clone(),
            mouse: self.mouse,
            limits: vec![],
            page_geo: None,
            menu_rect: None,
            area: None,
        };
        c.clear(t.bg);
        self.paint_top(&mut p);
        self.paint_nav(&mut p);
        match self.screen {
            Screen::Mail => {
                let card = self.content();
                c.round(card, 16., t.surface);
                let (list, reader) = self.panes();
                if let Some(l) = list {
                    self.paint_list(&mut p, l);
                }
                if let Some(r) = reader {
                    if list.is_some() {
                        c.fill(Rect::new(r.x, r.y + 12., 1., r.h - 24.), t.line);
                    }
                    self.paint_reader(&mut p, r);
                }
            }
            Screen::Settings => self.paint_settings(&mut p),
            Screen::Setup => self.paint_setup(&mut p),
        }
        self.paint_compose(&mut p);
        self.paint_snack(&mut p);
        self.paint_adv(&mut p);
        if self.dialog.is_some() {
            self.paint_dialog(&mut p);
        }
        if let Some((r, s)) = &self.tip {
            let w = (p.width(s, F12) + 16.).min((self.w - 8.).max(0.));
            let x = (r.cx() - w / 2.).clamp(4., self.w - w - 4.);
            let y = if r.b() + 34. > self.hgt { r.y - 32. } else { r.b() + 6. };
            let tr = Rect::new(x, y, w, 26.);
            c.round(tr, 4., Color::rgb(0x3c4043).alpha(0.95));
            p.text_c(s, tr, F12, Color::rgb(0xffffff));
        }
        let P { hits, tips, limits, page_geo, .. } = p;
        self.hits = hits;
        self.tips = tips;
        for (a, max, view) in limits {
            let s = match a {
                Area::Nav => &mut self.nav_scroll,
                Area::List => &mut self.list_scroll,
                Area::Reader => &mut self.reader.scroll,
                Area::Page => &mut self.settings_scroll,
                Area::Menu => continue,
            };
            s.limit(max, view);
        }
        if let Some((r, s)) = page_geo {
            self.reader.page_rect = r;
            self.reader.page_scale = s;
        }
    }

    fn paint_top(&self, p: &mut P) {
        let t = p.t;
        p.icon_btn(36., 32., icon::MENU, Cmd::ToggleNav, p.tr("Main menu"));
        if let Some(l) = logo() {
            p.c.picture(&l, Rect::new(64., 17., 30., 30.), 1.);
        }
        if self.w > 760. {
            p.text("RustMail", Rect::new(102., 12., 120., 40.), font(21., 400), t.text2);
        }
        let sr = self.search_rect();
        p.c.round(sr, 24., if self.search_focus { t.search_focus } else { t.search });
        if self.search_focus {
            p.c.shadow(sr, 24., 0.8);
            p.c.round(sr, 24., t.search_focus);
        }
        p.icon_btn(sr.x + 28., sr.cy(), icon::SEARCH, Cmd::FocusSearch, p.tr("Search"));
        if !self.query.is_empty() {
            p.icon_btn(sr.r() - 72., sr.cy(), icon::CLOSE, Cmd::ClearSearch, p.tr("Clear search"));
        }
        if self.adv.is_some() {
            p.c.circle(sr.r() - 28., sr.cy(), 20., t.accent.alpha(0.14));
        }
        p.icon_btn(sr.r() - 28., sr.cy(), icon::FILTER, Cmd::SearchOptions, p.tr("Search options"));
        let mut rx = self.w - 28.;
        // account avatar
        let ar = Rect::new(rx - 18., 14., 36., 36.);
        let acct = self.current().map(|a| a.addr.clone());
        if p.is_hover(&Hit::Cmd(Cmd::AccountMenu)) {
            p.c.circle(ar.cx(), ar.cy(), 22., t.text.alpha(0.08));
        }
        match &acct {
            Some(a) => p.avatar(ar.cx(), ar.cy(), 16., a, a),
            None => {
                p.c.circle(ar.cx(), ar.cy(), 16., t.nav_active);
                p.c.icon(p.f, icon::PEOPLE, ar.cx(), ar.cy(), 15., t.nav_active_text);
            }
        }
        p.cmd(ar, Cmd::AccountMenu);
        p.tips.push((ar, acct.unwrap_or_else(|| p.tr("All accounts").into())));
        rx -= 56.;
        p.icon_btn(rx, 32., icon::SETTINGS, Cmd::Settings, p.tr("Settings"));
        rx -= 44.;
        p.icon_btn(rx, 32., if self.lib.dark { icon::SUN } else { icon::MOON }, Cmd::ToggleTheme, p.tr("Light / dark theme"));
        rx -= 44.;
        if self.syncing() {
            p.c.arc(rx, 32., 9., self.spin, 4.2, t.accent, 2.4);
            p.tips.push((Rect::new(rx - 20., 12., 40., 40.), p.tr("Syncing…").into()));
        } else {
            p.icon_btn(rx, 32., icon::REFRESH, Cmd::Sync, p.tr("Check for new mail (F5)"));
        }
        if !self.status.is_empty() && rx - sr.r() > 60. {
            p.text_r(&self.status, Rect::new(sr.r() + 8., 16., rx - sr.r() - 32., 32.), F12, t.text3);
        }
    }

    fn paint_nav(&self, p: &mut P) {
        let t = p.t;
        let small = self.nav_w() < NAV_W;
        let w = self.nav_w();
        // Compose
        let cr = if small { Rect::new(8., TOP + 4., 56., 56.) } else { Rect::new(8., TOP + 4., 142., 56.) };
        let h = Hit::Cmd(Cmd::Compose);
        if p.is_hover(&h) {
            p.c.shadow(cr, 16., 1.);
        }
        p.c.round(cr, 16., t.compose);
        if p.is_hover(&h) {
            p.c.round(cr, 16., t.compose_text.alpha(0.06));
        }
        p.c.icon(p.f, icon::EDIT, cr.x + 28., cr.cy(), 18., t.compose_text);
        if !small {
            p.text(p.tr("Compose"), Rect::new(cr.x + 56., cr.y, 90., cr.h), F14M, t.compose_text);
        }
        p.hit(cr, h);
        p.tips.push((cr, p.tr("Compose (C)").into()));
        let area = Rect::new(0., TOP + 72., w, self.hgt - TOP - 72.);
        p.c.clip(area);
        p.area = Some(area);
        let mut y = area.y + 4. - self.nav_scroll.pos;
        let start = y;
        let inbox = self.unread(self.current().map(|a| a.addr.as_str()), 0);
        let drafts = self
            .data
            .iter()
            .filter(|((a, f), _)| *f == 2 && self.current().is_none_or(|c| &c.addr == a))
            .map(|(_, v)| v.len())
            .sum::<usize>();
        let mut items: Vec<(char, String, usize, Cmd, bool)> = vec![
            (icon::INBOX, p.tr("Inbox").into(), inbox, Cmd::Folder(0), self.folder == 0 && self.view == 0 && self.lib.active.is_none()),
            (icon::STAR, p.tr("Starred").into(), 0, Cmd::View(1), self.view == 1),
            (icon::CLOCK, p.tr("Snoozed").into(), 0, Cmd::View(2), self.view == 2),
            (icon::SEND, p.tr("Sent").into(), 0, Cmd::Folder(1), self.folder == 1 && self.view == 0 && self.lib.active.is_none()),
            (icon::DRAFT, p.tr("Drafts").into(), drafts, Cmd::Folder(2), self.folder == 2 && self.view == 0 && self.lib.active.is_none()),
            (icon::OUTBOX, p.tr("Outbox").into(), self.outbox.saved.len(), Cmd::Outbox, false),
            (icon::BELL, p.tr("Reminders").into(), 0, Cmd::View(3), self.view == 3),
            (icon::ATTACH, p.tr("Attachments").into(), 0, Cmd::View(5), self.view == 5),
            (icon::SPAM, p.tr("Junk").into(), 0, Cmd::Folder(3), self.folder == 3 && self.view == 0 && self.lib.active.is_none()),
            (icon::DELETE, p.tr("Trash").into(), 0, Cmd::Folder(4), self.folder == 4 && self.view == 0 && self.lib.active.is_none()),
            (icon::ARCHIVE, p.tr("Archive").into(), 0, Cmd::Folder(5), self.folder == 5 && self.view == 0 && self.lib.active.is_none()),
            (icon::BLOCK, p.tr("Blocked").into(), 0, Cmd::View(4), self.view == 4),
        ];
        let mut labels: Vec<_> = self.lib.labels.iter().map(|(k, v)| (k.clone(), v.len())).collect();
        labels.sort();
        let nav_item = |p: &mut P, y: f32, ic: char, label: &str, count: usize, cmd: Cmd, active: bool, bold: bool| {
            let r = if small { Rect::new(12., y, 48., 32.) } else { Rect::new(8., y, w - 16., 32.) };
            let h = Hit::Cmd(cmd);
            if active {
                p.c.round(r, 16., t.nav_active);
            } else if p.is_hover(&h) {
                p.c.round(r, 16., t.nav_hover);
            }
            let fg = if active { t.nav_active_text } else { t.text };
            if small {
                p.c.icon(p.f, ic, r.cx(), r.cy(), 16., fg);
                if count > 0 {
                    p.c.circle(r.r() - 8., r.y + 6., 4., t.accent);
                }
                p.tips.push((r, label.to_string()));
            } else {
                p.c.icon(p.f, ic, r.x + 24., r.cy(), 16., fg);
                let f = if active || (bold && count > 0) { F14B } else { F14 };
                p.text(label, Rect::new(r.x + 52., r.y, r.w - 52. - 50., r.h), f, fg);
                if count > 0 {
                    let s = if count > 9999 { "9999+".into() } else { count.to_string() };
                    p.text_r(&s, Rect::new(r.r() - 60., r.y, 48., r.h), if bold { F12B } else { F12 }, fg);
                }
            }
            p.hit(r, h);
        };
        for (ic, label, count, cmd, active) in items.drain(..) {
            let bold = matches!(cmd, Cmd::Folder(0) | Cmd::Folder(2));
            nav_item(p, y, ic, &label, count, cmd, active, bold);
            y += 32.;
        }
        // Labels
        y += 12.;
        if !small {
            p.text(p.tr("Labels"), Rect::new(24., y, 140., 32.), F16, t.text);
            p.icon_btn_ex(w - 36., y + 16., icon::ADD, Cmd::NewLabel, p.tr("Create label"), 32., t.text2);
        } else {
            p.c.fill(Rect::new(20., y + 16., 32., 1.), t.line);
        }
        y += 34.;
        for (name, n) in labels {
            let active = self.lib.active.as_ref() == Some(&name);
            nav_item(p, y, icon::TAG, &name, n, Cmd::Label(Some(name.clone())), active, false);
            y += 32.;
        }
        // Accounts
        y += 12.;
        if !small {
            p.text(p.tr("Accounts"), Rect::new(24., y, 140., 32.), F16, t.text);
            p.icon_btn_ex(w - 36., y + 16., icon::ADD, Cmd::AddAccount, p.tr("Add account"), 32., t.text2);
        } else {
            p.c.fill(Rect::new(20., y + 16., 32., 1.), t.line);
        }
        y += 34.;
        if self.acc.len() > 1 {
            nav_item(p, y, icon::PEOPLE, p.tr("All accounts"), self.unread(None, 0), Cmd::Account(None), self.account.is_none(), false);
            y += 32.;
        }
        for (i, a) in self.acc.iter().enumerate() {
            let r = if small { Rect::new(12., y, 48., 36.) } else { Rect::new(8., y, w - 16., 36.) };
            let active = self.account == Some(i) || (self.acc.len() == 1);
            let h = Hit::Cmd(Cmd::Account(Some(i)));
            if active && self.acc.len() > 1 {
                p.c.round(r, 18., t.nav_active);
            } else if p.is_hover(&h) {
                p.c.round(r, 18., t.nav_hover);
            }
            let cx = if small { r.cx() } else { r.x + 24. };
            p.avatar(cx, r.cy(), 12., &a.addr, &a.addr);
            if self.errors.contains_key(&a.addr) {
                p.c.circle(cx + 9., r.cy() + 9., 5., t.surface);
                p.c.circle(cx + 9., r.cy() + 9., 4., t.danger);
            }
            if !small {
                let unread = self.unread(Some(&a.addr), 0);
                let fg = if active && self.acc.len() > 1 { t.nav_active_text } else { t.text };
                let right = if unread > 0 { 56. } else { 16. };
                p.text(&a.addr, Rect::new(r.x + 48., r.y, r.w - 48. - right - if a.alerts { 0. } else { 18. }, r.h), F13, fg);
                if !a.alerts {
                    p.c.icon(p.f, icon::BELL_OFF, r.r() - right - 8., r.cy(), 12., t.text3);
                }
                if unread > 0 {
                    p.text_r(&unread.to_string(), Rect::new(r.r() - 60., r.y, 48., r.h), F12, fg);
                }
            }
            p.tips.push((r, match self.errors.get(&a.addr) {
                Some(e) => format!("{} · {}", a.addr, compact(e, 80)),
                None => a.addr.clone(),
            }));
            p.hit(r, h);
            y += 38.;
        }
        if self.acc.is_empty() {
            nav_item(p, y, icon::ADD, p.tr("Add account"), 0, Cmd::AddAccount, false, false);
            y += 32.;
        }
        y += 16.;
        p.c.unclip();
        p.area = None;
        let content = y - start;
        p.limits.push((Area::Nav, content - area.h, area.h));
        if !small {
            p.scrollbar(Area::Nav, area, &self.nav_scroll, content);
        }
    }

    fn paint_list(&self, p: &mut P, r: Rect) {
        let t = p.t;
        let split = self.split();
        // Header with selection and actions
        let hy = r.y + 4.;
        let marked = !self.marked.is_empty();
        let all = marked && self.marked.len() == self.rows.len();
        let cb = if all { icon::BOX_CHECK } else if marked { icon::BOX_PART } else { icon::BOX };
        p.icon_btn_ex(r.x + 28., hy + 20., cb, if marked { Cmd::SelectNone } else { Cmd::SelectAll }, p.tr("Select"), 36., t.text2);
        p.icon_btn_ex(r.x + 54., hy + 20., icon::DOWN, Cmd::SelectMenu, p.tr("Select…"), 24., t.text2);
        let mut x = r.x + 92.;
        if marked {
            for (ic, cmd, tip) in [
                (icon::ARCHIVE, Cmd::Bulk(6), p.tr("Archive")),
                (icon::SPAM, Cmd::Bulk(7), p.tr("Report spam")),
                (icon::DELETE, Cmd::Bulk(8), p.tr(if self.folder == 4 { "Delete forever" } else { "Delete" })),
                (icon::READ, Cmd::Bulk(3), p.tr("Mark as read")),
                (icon::UNREAD, Cmd::Bulk(4), p.tr("Mark as unread")),
                (icon::STAR, Cmd::Bulk(1), p.tr("Star")),
                (icon::INBOX, Cmd::Bulk(5), p.tr("Move to Inbox")),
            ] {
                p.icon_btn_ex(x, hy + 20., ic, cmd, tip, 36., t.text2);
                x += 40.;
            }
            p.text(&localized!(p.lang, "{} selected", "Đã chọn {}", self.marked.len()), Rect::new(x, hy, 120., 40.), F13, t.text2);
        } else {
            p.icon_btn_ex(x, hy + 20., icon::REFRESH, Cmd::Sync, p.tr("Refresh"), 36., t.text2);
            x += 40.;
            p.icon_btn_ex(x, hy + 20., icon::MORE_V, Cmd::SelectMenu, p.tr("More"), 36., t.text2);
        }
        let n = self.rows.len();
        if !marked && r.w > 420. {
            let s = if n == 0 { String::new() } else { format!("1–{n}") };
            p.text_r(&s, Rect::new(r.r() - 220., hy, 200., 40.), F12, t.text2);
        }
        // Filter chips
        let mut cy = r.y + 48.;
        let mut cx = r.x + 16.;
        let chips_h = 44.;
        p.c.clip(Rect::new(r.x, cy, r.w, chips_h));
        let title = self.view_name();
        p.text(&title, Rect::new(cx, cy + 4., 160., 32.), font(16., 600), t.text);
        cx += p.width(&title, font(16., 600)) + 16.;
        let gmail = self.folder == 0
            && self.lib.active.is_none()
            && self.acc.iter().any(|a| a.gmail() && self.current().is_none_or(|c| c.addr == a.addr));
        cx += p.chip(cx, cy + 4., p.tr("All"), !self.unread_only && (self.view == 0 || self.view >= 6 && false), Cmd::View(0)) + 8.;
        cx += p.chip(cx, cy + 4., p.tr("Unread"), self.unread_only, Cmd::Unread(!self.unread_only)) + 8.;
        if gmail {
            for v in 6..=9 {
                cx += p.chip(cx, cy + 4., p.tr(VIEWS[v]), self.view == v, Cmd::View(v)) + 8.;
            }
        }
        let _ = cx;
        p.c.unclip();
        p.area = None;
        cy += chips_h;
        p.c.fill(Rect::new(r.x, cy - 1., r.w, 1.), t.line);
        // Rows
        let area = Rect::new(r.x, cy, r.w, r.b() - cy - 8.);
        let rh = self.row_h();
        let footer = if n >= self.limit.saturating_sub(5) && n > 0 && self.limit < 2000 { 56. } else { 0. };
        let content = n as f32 * rh + footer;
        p.limits.push((Area::List, content - area.h, area.h));
        p.c.clip(area);
        p.area = Some(area);
        if n == 0 {
            let loading = self.busy.iter().any(|(_, f)| *f == self.folder);
            if loading {
                p.c.arc(area.cx(), area.y + 80., 14., self.spin, 4.2, t.accent, 3.);
                p.text_c(p.tr("Loading…"), Rect::new(area.x, area.y + 104., area.w, 24.), F14, t.text3);
            } else {
                p.c.icon(p.f, if self.acc.is_empty() { icon::MAIL } else { icon::INBOX }, area.cx(), area.y + 90., 40., t.text3.alpha(0.6));
                let msg = if self.acc.is_empty() {
                    p.tr("Add an account to get started")
                } else if !self.query.is_empty() {
                    p.tr("No messages match your search")
                } else {
                    p.tr("Nothing here")
                };
                p.text_c(msg, Rect::new(area.x, area.y + 130., area.w, 28.), F16, t.text2);
                if self.acc.is_empty() {
                    p.button(Rect::new(area.cx() - 80., area.y + 172., 160., 40.), p.tr("Add account"), Some(icon::ADD), Cmd::AddAccount, 0);
                }
            }
        }
        let first = (self.list_scroll.pos / rh).floor().max(0.) as usize;
        let last = (((self.list_scroll.pos + area.h) / rh).ceil() as usize + 1).min(n);
        let picked = self.picked.as_ref().map(|m| (m.owner.as_str(), m.id.as_str()));
        let multi = self.acc.len() > 1 && self.account.is_none();
        for i in first..last {
            let m = &self.rows[i];
            let y = area.y + i as f32 * rh - self.list_scroll.pos;
            let row = Rect::new(area.x, y, area.w, rh);
            let k = key_for(m, self.folder);
            let checked = self.marked.contains(&k);
            let open = picked == Some((m.owner.as_str(), m.id.as_str()));
            let hovered = p.over(row) && p.over(area) && self.menu.is_none() && self.dialog.is_none();
            let focus = self.cursor == Some(i) && self.picked.is_none();
            let bg = if checked {
                t.row_checked
            } else if open {
                t.row_selected
            } else if m.unread {
                t.surface
            } else {
                t.row_read
            };
            p.c.fill(row, bg);
            if hovered && !checked && !open {
                p.c.fill(row, t.row_hover.alpha(0.9));
                p.c.fill(Rect::new(row.x, row.y, row.w, 1.), t.line);
            }
            if focus {
                p.c.fill(Rect::new(row.x, row.y, 3., row.h), t.accent);
            }
            p.c.fill(Rect::new(row.x, row.b() - 1., row.w, 1.), t.line.alpha(0.7));
            p.hit(row, Hit::Row(i));
            let starred = self.lib.stars.contains(&k);
            let count = if self.lib.grouped {
                self.lib.counts.get(&organize::group(m)).copied().unwrap_or(0)
            } else {
                0
            };
            let fw = if m.unread { F14B } else { F14 };
            let sender = {
                let n = name_of(&m.from);
                if self.folder == 1 || self.folder == 2 { localized!(p.lang, "To: {}", "Đến: {}", n) } else { n }
            };
            let sender = if count > 1 { format!("{sender}  {count}") } else { sender };
            let date = short_date(m, p.lang);
            if split {
                // three-line card
                let ax = row.x + 32.;
                if checked || !self.marked.is_empty() {
                    let ic = if checked { icon::BOX_CHECK } else { icon::BOX };
                    p.c.icon(p.f, ic, ax, row.y + 24., 16., if checked { t.accent } else { t.text2 });
                } else {
                    p.avatar(ax, row.y + 24., 16., &name_of(&m.from), &features::sender(m));
                }
                p.cmd(Rect::new(ax - 20., row.y + 4., 40., 40.), Cmd::Check(i));
                if m.unread {
                    p.c.circle(row.x + 9., row.y + 24., 4., t.accent);
                }
                let tx = row.x + 60.;
                let dw = p.width(&date, if m.unread { F12B } else { F12 }) + 4.;
                p.text(&sender, Rect::new(tx, row.y + 8., row.r() - tx - dw - 24., 22.), fw, t.text);
                p.text_r(&date, Rect::new(row.r() - 16. - dw, row.y + 8., dw, 22.), if m.unread { F12B } else { F12 }, if m.unread { t.text } else { t.text2 });
                let subject = if m.subject.is_empty() { p.tr("(no subject)").to_string() } else { compact(&m.subject, 200) };
                p.text(&subject, Rect::new(tx, row.y + 30., row.r() - tx - 48., 20.), if m.unread { F13.with_weight(700) } else { F13 }, t.text);
                let snippet = self.snippet(m);
                let line3 = if !snippet.is_empty() { snippet } else if multi { m.owner.clone() } else { String::new() };
                let mut x3 = tx;
                if m.attached {
                    p.c.icon(p.f, icon::ATTACH, x3 + 7., row.y + 60., 12., t.text3);
                    x3 += 18.;
                }
                if multi {
                    p.c.circle(x3 + 4., row.y + 60., 4., crate::theme::avatar(&m.owner));
                    x3 += 14.;
                }
                p.text(&line3, Rect::new(x3, row.y + 50., row.r() - x3 - 48., 20.), F12, t.text3);
                // star
                let sx = row.r() - 28.;
                if starred || hovered {
                    let h = Hit::Cmd(Cmd::StarRow(i));
                    if p.is_hover(&h) {
                        p.c.circle(sx, row.y + 50., 15., t.text.alpha(0.08));
                    }
                    p.c.icon(p.f, if starred { icon::STAR_FILL } else { icon::STAR }, sx, row.y + 50., 15., if starred { t.star } else { t.text3 });
                    p.cmd(Rect::new(sx - 16., row.y + 34., 32., 32.), Cmd::StarRow(i));
                }
            } else {
                let cy = row.cy();
                let h = Hit::Cmd(Cmd::Check(i));
                if p.is_hover(&h) {
                    p.c.circle(row.x + 28., cy, 16., t.text.alpha(0.08));
                }
                p.c.icon(p.f, if checked { icon::BOX_CHECK } else { icon::BOX }, row.x + 28., cy, 16., if checked { t.accent } else if hovered { t.text } else { t.text3 });
                p.cmd(Rect::new(row.x + 10., row.y, 36., rh), Cmd::Check(i));
                let h = Hit::Cmd(Cmd::StarRow(i));
                if p.is_hover(&h) {
                    p.c.circle(row.x + 62., cy, 16., t.text.alpha(0.08));
                }
                p.c.icon(p.f, if starred { icon::STAR_FILL } else { icon::STAR }, row.x + 62., cy, 16., if starred { t.star } else if hovered { t.text } else { t.text3 });
                p.cmd(Rect::new(row.x + 46., row.y, 32., rh), Cmd::StarRow(i));
                let mut x = row.x + 88.;
                if multi {
                    p.c.circle(x + 4., cy, 4., crate::theme::avatar(&m.owner));
                    p.tips.push((Rect::new(x - 4., cy - 8., 16., 16.), m.owner.clone()));
                    x += 14.;
                }
                let sw = (row.w * 0.2).clamp(120., 220.);
                p.text(&sender, Rect::new(x, row.y, sw - 12., rh), fw, t.text);
                x += sw;
                let right = if hovered { 170. } else { 96. + if m.attached { 24. } else { 0. } };
                let subject = if m.subject.is_empty() { p.tr("(no subject)").to_string() } else { compact(&m.subject, 200) };
                let snippet = self.snippet(m);
                let avail = row.r() - right - x;
                let sw2 = p.width(&subject, fw).min(avail);
                p.text(&subject, Rect::new(x, row.y, sw2 + 2., rh), fw, t.text);
                if !snippet.is_empty() && avail - sw2 > 40. {
                    p.text(&format!(" – {snippet}"), Rect::new(x + sw2, row.y, avail - sw2, rh), F14, t.text3);
                }
                if hovered {
                    let mut bx = row.r() - 28.;
                    for (ic, cmd, tip) in [
                        (icon::CLOCK, Cmd::SnoozeMenu, p.tr("Snooze")),
                        (if m.unread { icon::READ } else { icon::UNREAD }, Cmd::ToggleRead, if m.unread { p.tr("Mark as read") } else { p.tr("Mark as unread") }),
                        (icon::DELETE, Cmd::Delete, p.tr(if self.folder == 4 { "Delete forever" } else { "Delete" })),
                        (icon::ARCHIVE, Cmd::Archive, p.tr("Archive")),
                    ] {
                        p.icon_btn_ex(bx, cy, ic, Cmd::RowAct(i, Box::new(cmd)), tip, 36., t.text2);
                        bx -= 38.;
                    }
                } else {
                    p.text_r(&date, Rect::new(row.r() - 96., row.y, 80., rh), if m.unread { F12B } else { F12 }, if m.unread { t.text } else { t.text2 });
                    if m.attached {
                        p.c.icon(p.f, icon::ATTACH, row.r() - 108., cy, 13., t.text3);
                    }
                }
            }
        }
        if footer > 0. {
            let y = area.y + n as f32 * rh - self.list_scroll.pos;
            let loading = self.busy.iter().any(|(_, f)| *f == self.folder);
            if loading {
                p.c.arc(area.cx(), y + 28., 10., self.spin, 4.2, t.accent, 2.5);
            } else {
                p.button(Rect::new(area.cx() - 70., y + 10., 140., 36.), p.tr("Load more"), None, Cmd::LoadMore, 3);
            }
        }
        p.c.unclip();
        p.area = None;
        p.scrollbar(Area::List, area, &self.list_scroll, content);
    }
    pub fn snippet(&self, m: &Mail) -> String {
        let k = key_for(m, self.folder);
        if let Some(b) = self.recent.get(&(m.owner.clone(), self.folder, m.id.clone())) {
            let _ = b;
        }
        self.lib
            .bodies
            .iter()
            .find(|(key, _)| *key == k)
            .map(|(_, t)| compact(t, 160))
            .unwrap_or_default()
    }

    fn paint_reader(&self, p: &mut P, r: Rect) {
        let t = p.t;
        let Some(m) = &self.picked else {
            p.c.icon(p.f, icon::MAIL, r.cx(), r.cy() - 30., 44., t.text3.alpha(0.5));
            p.text_c(p.tr("No conversation selected"), Rect::new(r.x, r.cy() + 10., r.w, 28.), F16, t.text2);
            if !self.rows.is_empty() {
                p.text_c(p.tr("Select a message to read it here"), Rect::new(r.x, r.cy() + 38., r.w, 24.), F13, t.text3);
            }
            return;
        };
        // Toolbar
        let ty = r.y + 24.;
        let mut x = r.x + 28.;
        if !self.split() {
            p.icon_btn(x, ty, icon::BACK, Cmd::Back, p.tr("Back to list (Esc)"));
            x += 48.;
        }
        let tools: [(char, Cmd, &str); 4] = [
            (icon::ARCHIVE, Cmd::Archive, p.tr("Archive (E)")),
            (icon::SPAM, Cmd::Junk, if self.folder == 3 { p.tr("Not spam") } else { p.tr("Report spam") }),
            (icon::DELETE, Cmd::Delete, p.tr(if self.folder == 4 { "Delete forever" } else { "Delete (#)" })),
            (icon::UNREAD, Cmd::MarkRead(false), p.tr("Mark as unread")),
        ];
        for (ic, cmd, tip) in tools {
            p.icon_btn(x, ty, ic, cmd, tip);
            x += 42.;
        }
        if r.w > 480. {
            for (ic, cmd, tip) in [
                (icon::CLOCK, Cmd::SnoozeMenu, p.tr("Snooze (H)")),
                (icon::MOVE, Cmd::MoveMenu, p.tr("Move to (V)")),
                (icon::TAG, Cmd::LabelMenu, p.tr("Labels")),
            ] {
                p.icon_btn(x, ty, ic, cmd, tip);
                x += 42.;
            }
        }
        p.icon_btn(x, ty, icon::MORE_V, Cmd::MoreMenu, p.tr("More"));
        let pos = self.rows.iter().position(|v| v.owner == m.owner && v.id == m.id);
        if let Some(i) = pos {
            if r.w > 560. {
                p.text_r(&localized!(p.lang, "{} of {}", "{} trên {}", i + 1, self.rows.len()), Rect::new(r.r() - 220., r.y, 120., 48.), F12, t.text2);
            }
            p.icon_btn(r.r() - 76., ty, icon::LEFT, Cmd::Prev, p.tr("Newer (K)"));
            p.icon_btn(r.r() - 36., ty, icon::RIGHT, Cmd::Next, p.tr("Older (J)"));
        }
        let area = Rect::new(r.x, r.y + 48., r.w, r.h - 48. - 8.);
        p.c.clip(area);
        p.area = Some(area);
        let top = area.y - self.reader.scroll.pos;
        let left = r.x + 72.;
        let width = (r.w - 72. - 32.).max(100.);
        let mut y = top + 12.;
        // Subject
        let subject = if m.subject.is_empty() { p.tr("(no subject)").to_string() } else { m.subject.clone() };
        let (_, sh) = p.f.measure_wrapped(&subject, F22, width);
        p.c.wrapped(p.f, &subject, Rect::new(left, y, width, sh + 4.), F22, t.text);
        y += sh + 8.;
        // chips: folder, labels, account
        let mut cx = left;
        let mut chips: Vec<String> = vec![self.view_name()];
        let k = key_for(m, self.folder);
        let mut ls: Vec<_> = self.lib.labels.iter().filter(|(_, v)| v.contains(&k)).map(|(n, _)| n.clone()).collect();
        ls.sort();
        chips.extend(ls);
        if self.acc.len() > 1 {
            chips.push(m.owner.clone());
        }
        for c in chips {
            let w = p.width(&c, F12) + 14.;
            let cr = Rect::new(cx, y, w, 22.);
            p.c.round(cr, 4., t.chip);
            p.text_c(&c, cr, F12, t.text2);
            cx += w + 6.;
        }
        y += 34.;
        // Sender block
        let name = name_of(&m.from);
        let email = email_of(&m.from);
        p.avatar(r.x + 44., y + 20., 20., &name, &features::sender(m));
        let rx = r.r() - 28.;
        let date = long_date(m.stamp, p.lang);
        let dw = (p.width(&date, F12) + 4.).min(260.);
        let available = (rx - 96. - left).max(0.);
        let nw = p.width(&name, F14B) + 4.;
        // Move the timestamp beside recipients when a long sender needs the first row.
        let second = nw + dw + 12. > available;
        let show_date = width > 420.;
        let sender_width = if show_date && !second { available - dw - 12. } else { available };
        p.text(&name, Rect::new(left, y, nw.min(sender_width), 22.), F14B, t.text);
        if email != name && sender_width - nw >= 48. {
            p.text(&format!("<{email}>"), Rect::new(left + nw + 2., y + 1., sender_width - nw - 2., 22.), F12, t.text3);
        }
        let details = self.displayed.as_ref().and_then(|b| b.details()).cloned().unwrap_or_default();
        let me: HashSet<String> = self.acc.iter().map(|a| a.addr.to_lowercase()).collect();
        let to_line = {
            let names: Vec<String> = details
                .to
                .iter()
                .chain(&details.cc)
                .take(4)
                .map(|s| if me.contains(&s.to_lowercase()) { p.tr("me").to_string() } else { s.clone() })
                .collect();
            if names.is_empty() { p.tr("to me").into() } else { localized!(p.lang, "to {}", "đến {}", names.join(", ")) }
        };
        let recipient_end = if show_date && second { rx - dw - 12. } else { rx - 96. };
        let tw = p.width(&to_line, F12).min((recipient_end - left - 22.).max(0.));
        let tr = Rect::new(left, y + 22., tw + 22., 20.);
        if p.is_hover(&Hit::Cmd(Cmd::Details)) {
            p.c.round(tr.inset(-4., 0.), 4., t.text.alpha(0.06));
        }
        p.text(&to_line, Rect::new(left, y + 22., tw, 20.), F12, t.text2);
        p.c.icon(p.f, if self.reader.details { icon::UP } else { icon::DOWN }, left + tw + 10., y + 32., 9., t.text2);
        p.cmd(tr, Cmd::Details);
        // right side: date, star, reply, more
        let starred = self.lib.stars.contains(&k);
        p.icon_btn_ex(rx, y + 12., icon::MORE_V, Cmd::MoreMenu, p.tr("More"), 36., t.text2);
        p.icon_btn_ex(rx - 38., y + 12., icon::REPLY, Cmd::Reply, p.tr("Reply (R)"), 36., t.text2);
        p.icon_btn_ex(rx - 76., y + 12., if starred { icon::STAR_FILL } else { icon::STAR }, Cmd::Star, if starred { p.tr("Starred") } else { p.tr("Not starred") }, 36., if starred { t.star } else { t.text2 });
        if show_date {
            let (right, top) = if second { (rx, y + 24.) } else { (rx - 96., y + 2.) };
            p.text_r(&date, Rect::new(right - dw, top, dw, 20.), F12, t.text2);
        }
        y += 52.;
        if self.reader.details {
            let rows: Vec<(&str, String)> = vec![
                (p.tr("from:"), m.from.clone()),
                (p.tr("to:"), details.to.join(", ")),
                (p.tr("cc:"), details.cc.join(", ")),
                (p.tr("reply-to:"), details.reply.clone()),
                (p.tr("date:"), date.split(" (").next().unwrap_or("").to_string()),
                (p.tr("subject:"), m.subject.clone()),
                (p.tr("account:"), m.owner.clone()),
            ];
            let box_r = Rect::new(left, y, width.min(560.), 0.);
            let mut yy = y + 10.;
            let start = yy;
            let label_w = rows.iter().map(|(key, _)| p.width(key, F12)).fold(80., f32::max);
            let value_x = left + label_w + 12.;
            let value_w = (box_r.r() - value_x - 8.).max(1.);
            for (_, v) in &rows {
                if v.is_empty() {
                    continue;
                }
                let (_, h) = p.f.measure_wrapped(v, F12, value_w);
                yy += h.max(18.) + 4.;
            }
            let bh = yy - start + 20.;
            p.c.round(Rect::new(left - 12., y, box_r.w + 24., bh), 8., t.surface);
            p.c.outline(Rect::new(left - 12., y, box_r.w + 24., bh), 8., t.line, 1.);
            yy = y + 10.;
            for (k, v) in rows {
                if v.is_empty() {
                    continue;
                }
                let (_, h) = p.f.measure_wrapped(&v, F12, value_w);
                p.text_r(k, Rect::new(left, yy, label_w, 18.), F12, t.text3);
                p.c.wrapped(p.f, &v, Rect::new(value_x, yy, value_w, h + 2.), F12, t.text);
                yy += h.max(18.) + 4.;
            }
            y += bh + 12.;
        }
        // banners
        if let Some(code) = &self.reader.code {
            let br = Rect::new(left, y, width.min(520.), 44.);
            p.c.round(br, 10., t.nav_active.alpha(0.6));
            p.c.icon(p.f, icon::KEY, br.x + 22., br.cy(), 15., t.nav_active_text);
            p.text(&localized!(p.lang, "Verification code  {code}", "Mã xác minh  {code}"), Rect::new(br.x + 44., br.y, br.w - 150., br.h), F14M, t.nav_active_text);
            p.button(Rect::new(br.r() - 96., br.y + 6., 88., 32.), p.tr("Copy"), Some(icon::COPY), Cmd::CopyText(code.clone()), 3);
            y += 56.;
        }
        if self.reader.blocked > 0 {
            let br = Rect::new(left, y, width.min(520.), 40.);
            p.c.round(br, 10., t.surface2);
            p.c.icon(p.f, icon::IMAGE, br.x + 20., br.cy(), 14., t.text2);
            p.text(p.tr("Images are not displayed."), Rect::new(br.x + 40., br.y, br.w - 180., br.h), F13, t.text2);
            p.button(Rect::new(br.r() - 128., br.y + 4., 120., 32.), p.tr("Show images"), None, Cmd::ShowImages, 3);
            y += 52.;
        }
        // body
        let body_top = y;
        let scale = self.reader.zoom * self.reader.page.as_ref().map_or(1., |pg| pg.zoom);
        let mut body_h = 120.;
        if let Some(page) = &self.reader.page {
            body_h = page.height * scale;
            let pr = Rect::new(left, body_top, width, body_h);
            if area.intersects(&pr) {
                page.draw(
                    p.c,
                    left,
                    body_top,
                    scale,
                    Rect::new(area.x, area.y.max(pr.y), area.w, area.b().min(pr.b() + 4.) - area.y.max(pr.y)),
                    t.dark,
                    self.reader.sel,
                    t.selection,
                );
            }
            p.page_geo = Some((pr, scale));
            p.hit(Rect::new(left - 8., body_top, width + 16., body_h), Hit::Body);
        } else if self.reader.waiting || self.displayed.is_some() {
            p.c.arc(left + 20., body_top + 30., 12., self.spin, 4.2, t.accent, 2.6);
            p.text(p.tr("Loading message…"), Rect::new(left + 44., body_top + 18., 240., 24.), F14, t.text3);
        }
        y = body_top + body_h + 20.;
        // attachments
        let files = details.files.clone();
        if !files.is_empty() {
            p.c.fill(Rect::new(left, y, width, 1.), t.line);
            y += 14.;
            p.text(
                &match p.lang {
                    language::Language::Vi => format!("{} tệp đính kèm", files.len()),
                    language::Language::En => format!("{} attachment{}", files.len(), if files.len() == 1 { "" } else { "s" }),
                },
                Rect::new(left, y, 300., 22.),
                F14M,
                t.text,
            );
            y += 32.;
            let mut ax = left;
            for (i, f) in files.iter().enumerate() {
                let cw = 220.;
                if ax + cw > left + width && ax > left {
                    ax = left;
                    y += 68.;
                }
                let cr = Rect::new(ax, y, cw, 56.);
                let hovered = p.over(cr);
                p.c.round(cr, 8., if hovered { t.surface2 } else { t.surface });
                p.c.outline(cr, 8., t.line, 1.);
                let ext = f.name.rsplit('.').next().unwrap_or("").to_uppercase();
                let badge = Rect::new(cr.x + 10., cr.y + 12., 32., 32.);
                p.c.round(badge, 6., crate::theme::avatar(&ext));
                p.text_c(&compact(&ext, 4), badge, font(10., 700), Color::rgb(0xffffff));
                p.text(&f.name, Rect::new(cr.x + 52., cr.y + 8., cw - 60. - if hovered { 60. } else { 0. }, 20.), F13, t.text);
                let size = if f.size > 1024 * 1024 { format!("{:.1} MB", f.size as f32 / 1048576.) } else { format!("{} KB", f.size.div_ceil(1024)) };
                p.text(&size, Rect::new(cr.x + 52., cr.y + 28., 120., 18.), F12, t.text3);
                p.cmd(cr, Cmd::OpenFile(i));
                p.tips.push((cr, localized!(p.lang, "{} · click to open", "{} · bấm để mở", f.name)));
                if hovered {
                    p.icon_btn_ex(cr.r() - 22., cr.cy(), icon::DOWNLOAD, Cmd::SaveFile(i), p.tr("Download"), 32., t.text2);
                }
                ax += cw + 12.;
            }
            y += 72.;
        }
        // reply buttons
        y += 8.;
        let mut bx = left;
        for (label, ic, cmd) in [(p.tr("Reply"), icon::REPLY, Cmd::Reply), (p.tr("Reply all"), icon::REPLY_ALL, Cmd::ReplyAll), (p.tr("Forward"), icon::FORWARD, Cmd::Forward)] {
            let w = p.width(label, F14M) + 64.;
            p.button(Rect::new(bx, y, w, 40.), label, Some(ic), cmd, 2);
            bx += w + 12.;
        }
        y += 64.;
        // conversation
        if !m.thread.is_empty() {
            let others: Vec<(usize, &Mail)> = self
                .rows
                .iter()
                .enumerate()
                .filter(|(_, x)| x.owner == m.owner && x.thread == m.thread && x.id != m.id)
                .collect();
            let all: Vec<&Mail> = self
                .data
                .get(&(m.owner.clone(), self.folder))
                .map(|v| v.iter().filter(|x| x.thread == m.thread && x.id != m.id).collect())
                .unwrap_or_default();
            if !all.is_empty() {
                p.text(&localized!(p.lang, "{} more in this conversation", "Còn {} thư trong hội thoại này", all.len()), Rect::new(left, y, 400., 22.), F14M, t.text);
                y += 30.;
                for x in all.iter().take(20) {
                    let rr = Rect::new(left, y, width, 36.);
                    if p.over(rr) {
                        p.c.round(rr, 6., t.row_hover);
                    }
                    p.text(&name_of(&x.from), Rect::new(rr.x + 8., rr.y, 180., rr.h), if x.unread { F13.with_weight(700) } else { F13 }, t.text);
                    p.text(&compact(&x.subject, 120), Rect::new(rr.x + 196., rr.y, rr.w - 300., rr.h), F13, t.text2);
                    p.text_r(&short_date(x, p.lang), Rect::new(rr.r() - 100., rr.y, 92., rr.h), F12, t.text3);
                    if let Some((i, _)) = others.iter().find(|(_, o)| o.id == x.id) {
                        p.cmd(rr, Cmd::Conversation(*i));
                    }
                    y += 36.;
                }
                y += 16.;
            }
        }
        p.c.unclip();
        p.area = None;
        let content = y + self.reader.scroll.pos - area.y + 24.;
        p.limits.push((Area::Reader, content - area.h, area.h));
        p.scrollbar(Area::Reader, area, &self.reader.scroll, content);
        if let Some(link) = &self.reader.hover_link {
            let s = compact(link, 140);
            let w = p.width(&s, F12) + 16.;
            let lr = Rect::new(r.x + 8., r.b() - 34., w.min(r.w - 16.), 26.);
            p.c.round(lr, 4., t.surface2);
            p.c.outline(lr, 4., t.line, 1.);
            p.text(&s, lr.inset(8., 0.), F12, t.text2);
        }
    }

    pub fn compose_rect(&self) -> Option<Rect> {
        let c = self.compose.as_ref()?;
        let content = Rect::new(self.nav_w(), TOP, self.w - self.nav_w(), self.hgt - TOP);
        Some(if c.min {
            Rect::new(self.w - 24. - 320., self.hgt - 48., 320., 48.)
        } else if c.max || self.w < 760. {
            content.inset(24., 12.)
        } else {
            let w = 580f32.min(self.w - 48.);
            let h = 620f32.min(self.hgt - TOP - 8.);
            Rect::new(self.w - 24. - w, self.hgt - h, w, h)
        })
    }
    /// Rows of the compose window: (from, to, cc, bcc, subject, body, files, toolbar)
    pub fn compose_parts(&self) -> Option<[Rect; 8]> {
        let c = self.compose.as_ref()?;
        let r = self.compose_rect()?;
        let mut y = r.y + 40.;
        let row = |y: &mut f32, show: bool| {
            if show {
                let v = Rect::new(r.x + 16., *y, r.w - 32., 40.);
                *y += 40.;
                v
            } else {
                Rect::default()
            }
        };
        let from = row(&mut y, self.acc.len() > 1);
        let to = row(&mut y, true);
        let cc = row(&mut y, c.cc);
        let bcc = row(&mut y, c.bcc);
        let subject = row(&mut y, true);
        let tools = Rect::new(r.x, r.b() - 60., r.w, 60.);
        let files_h = if c.files.is_empty() { 0. } else { (c.files.len().min(4) as f32) * 34. + 8. };
        let files = Rect::new(r.x + 16., tools.y - files_h, r.w - 32., files_h);
        let body = Rect::new(r.x + 16., y + 8., r.w - 32., (files.y - y - 12.).max(40.));
        Some([from, to, cc, bcc, subject, body, files, tools])
    }
    fn paint_compose(&self, p: &mut P) {
        let t = p.t;
        let (Some(c), Some(r)) = (&self.compose, self.compose_rect()) else { return };
        if c.max {
            p.c.fill(Rect::new(0., 0., self.w, self.hgt), t.scrim.alpha(0.5));
        }
        p.c.shadow(r, 12., 2.5);
        p.c.round(r, 12., t.surface);
        let head = Rect::new(r.x, r.y, r.w, if c.min { 48. } else { 40. });
        p.c.clip(Rect::new(r.x, r.y, r.w, head.h));
        p.c.round(Rect::new(r.x, r.y, r.w, head.h + 12.), 12., t.surface2);
        p.c.unclip();
        p.area = None;
        let title = match c.kind {
            Kind::New => p.tr("New message").to_string(),
            Kind::Draft => p.tr("Draft").to_string(),
            _ => {
                let s = txt(self.edits.subject);
                if s.is_empty() { p.tr("Reply").into() } else { s }
            }
        };
        p.text(&title, Rect::new(r.x + 16., r.y, r.w - 140., head.h), F14M, t.text);
        p.cmd(Rect::new(r.x, r.y, r.w - 120., head.h), Cmd::ComposeMin);
        p.icon_btn_ex(r.r() - 24., head.cy(), icon::CLOSE, Cmd::CloseCompose, p.tr("Save & close"), 32., t.text2);
        p.icon_btn_ex(r.r() - 56., head.cy(), if c.max { icon::SHRINK } else { icon::EXPAND }, Cmd::ComposeMax, if c.max { p.tr("Exit full screen") } else { p.tr("Full screen") }, 32., t.text2);
        p.icon_btn_ex(r.r() - 88., head.cy(), icon::MINIMIZE, Cmd::ComposeMin, p.tr("Minimize"), 32., t.text2);
        if c.min {
            return;
        }
        let Some([from, to, cc, bcc, subject, body, files, tools]) = self.compose_parts() else { return };
        let line = |p: &P, r: Rect| p.c.fill(Rect::new(r.x, r.b() - 1., r.w, 1.), t.line);
        if from.h > 0. {
            p.text(p.tr("From"), Rect::new(from.x, from.y, 50., from.h), F14, t.text3);
            p.text(&c.from, Rect::new(from.x + 56., from.y, from.w - 90., from.h), F14, t.text);
            p.c.icon(p.f, icon::DOWN, from.r() - 14., from.cy(), 10., t.text2);
            p.cmd(from, Cmd::FromMenu);
            line(p, from);
        }
        p.text(p.tr("To"), Rect::new(to.x, to.y, 40., to.h), F14, t.text3);
        if !c.cc {
            p.button(Rect::new(to.r() - 76., to.y + 6., 34., 28.), "Cc", None, Cmd::ShowCc, 3);
        }
        if !c.bcc {
            p.button(Rect::new(to.r() - 40., to.y + 6., 40., 28.), "Bcc", None, Cmd::ShowBcc, 3);
        }
        line(p, to);
        if cc.h > 0. {
            p.text("Cc", Rect::new(cc.x, cc.y, 40., cc.h), F14, t.text3);
            line(p, cc);
        }
        if bcc.h > 0. {
            p.text("Bcc", Rect::new(bcc.x, bcc.y, 40., bcc.h), F14, t.text3);
            line(p, bcc);
        }
        line(p, subject);
        let _ = body;
        for (i, f) in c.files.iter().take(4).enumerate() {
            let fr = Rect::new(files.x, files.y + 4. + i as f32 * 34., files.w.min(420.), 30.);
            p.c.round(fr, 6., t.surface2);
            p.c.icon(p.f, if f.photo_type().is_some() {icon::IMAGE} else {icon::ATTACH}, fr.x + 16., fr.cy(), 12., t.text2);
            let size = format!("({} KB)", f.size.div_ceil(1024));
            p.text(&format!("{}  {size}", f.name), Rect::new(fr.x + 32., fr.y, fr.w - 72., fr.h), F13, t.accent);
            p.icon_btn_ex(fr.r() - 16., fr.cy(), icon::CLOSE, Cmd::RemoveFile(i), p.tr("Remove attachment"), 26., t.text2);
        }
        if c.files.len() > 4 {
            p.text(&localized!(p.lang, "+{} more", "Còn {} tệp", c.files.len() - 4), Rect::new(files.x + 430., files.y + 4., 100., 30.), F12, t.text3);
        }
        // toolbar
        let sr = Rect::new(tools.x + 16., tools.y + 10., 96., 40.);
        let h = Hit::Cmd(Cmd::Send);
        p.c.round(sr, 20., t.accent);
        if p.is_hover(&h) {
            p.c.round(sr, 20., t.accent_text.alpha(0.12));
        }
        p.text(p.tr("Send"), Rect::new(sr.x + 22., sr.y, 50., sr.h), F14M, t.accent_text);
        p.hit(Rect::new(sr.x, sr.y, 66., sr.h), h);
        p.tips.push((Rect::new(sr.x, sr.y, 66., sr.h), p.tr("Send (Ctrl+Enter)").into()));
        p.c.fill(Rect::new(sr.x + 68., sr.y + 8., 1., 24.), t.accent_text.alpha(0.4));
        let dh = Hit::Cmd(Cmd::SendLaterMenu);
        if p.is_hover(&dh) {
            p.c.round(Rect::new(sr.x + 66., sr.y, 30., sr.h), 15., t.accent_text.alpha(0.12));
        }
        p.c.icon(p.f, icon::DOWN, sr.x + 82., sr.cy(), 10., t.accent_text);
        p.hit(Rect::new(sr.x + 66., sr.y, 30., sr.h), dh);
        p.tips.push((Rect::new(sr.x + 66., sr.y, 30., sr.h), p.tr("Schedule send").into()));
        let start = sr.r() + 26.;
        let save = tools.w >= 480.;
        let limit = tools.r() - if save { 102. } else { 64. };
        let n = (((limit-start)/36.).floor() as usize).min(compose::TOOLS.len());
        for (i,(ic,cmd,label)) in compose::TOOLS.into_iter().take(n).enumerate() {
            let x = start + i as f32 * 36.;
            if ic == 'A' {
                let r = Rect::new(x-18.,sr.cy()-18.,36.,36.);
                let hit=Hit::Cmd(cmd);
                if p.is_hover(&hit) {p.c.circle(x,sr.cy(),18.,t.text.alpha(0.08));}
                p.text_c("Aa",r,F14M,t.text2);
                p.hit(r,hit);
                p.tips.push((r,p.tr(label).into()));
            } else {
                p.icon_btn_ex(x,sr.cy(),ic,cmd,p.tr(label),36.,t.text2);
            }
        }
        p.icon_btn_ex(start+n as f32*36.,sr.cy(),icon::MORE,Cmd::MoreTools(n),p.tr("More options"),36.,t.text2);
        if save {
            p.icon_btn_ex(tools.r() - 64., sr.cy(), icon::SAVE, Cmd::SaveDraft, p.tr("Save draft (Ctrl+S)"), 36., t.text2);
        }
        p.icon_btn_ex(tools.r() - 26., sr.cy(), icon::DELETE, Cmd::Discard, p.tr("Discard draft"), 36., t.text2);
    }

    fn paint_snack(&self, p: &mut P) {
        let t = p.t;
        let Some(s) = &self.snack else { return };
        let action_w = s.action.as_ref().map_or(0., |(a, _)| p.width(a, F14M) + 32.);
        let tw = p.width(&s.text, F14).min(self.w * 0.5);
        let w = tw + action_w + 72.;
        let r = Rect::new(24., self.hgt - 72., w, 48.);
        p.c.shadow(r, 6., 1.5);
        p.c.round(r, 6., t.snack);
        p.text(&s.text, Rect::new(r.x + 16., r.y, tw + 4., r.h), F14, t.snack_text);
        if let Some((a, cmd)) = &s.action {
            let ar = Rect::new(r.x + 24. + tw, r.y + 6., action_w, 36.);
            let h = Hit::Cmd(cmd.clone());
            if p.is_hover(&h) {
                p.c.round(ar, 4., t.snack_action.alpha(0.12));
            }
            p.text_c(a, ar, F14M, t.snack_action);
            p.hit(ar, h);
        }
        p.icon_btn_ex(r.r() - 24., r.cy(), icon::CLOSE, Cmd::DismissSnack, "", 32., t.snack_text);
    }

    pub fn dialog_rect(&self) -> Rect {
        if let Some(d) = self.dialog.as_ref().filter(|d| !d.sections.is_empty()) {
            let (cols, body_h) = self.help_columns(d);
            let w = (cols.len() as f32 * HELP_COL + 48.).min(self.w - 32.);
            let h = (24. + 44. + body_h + 76.).min(self.hgt - 32.);
            return Rect::new((self.w - w) / 2., ((self.hgt - h) / 2.).max(16.), w, h);
        }
        let w = 480f32.min(self.w - 48.);
        let body_h = self
            .dialog
            .as_ref()
            .map_or(0., |d| self.fonts.measure_wrapped(&d.body, F14, w - 48.).1);
        let input = if self.dialog.as_ref().is_some_and(|d| d.input) { 56. } else { 0. };
        let h = 24. + 36. + body_h + 16. + input + 64.;
        Rect::new((self.w - w) / 2., ((self.hgt - h) / 2.).max(16.), w, h)
    }
    pub fn dialog_input(&self) -> Rect {
        let r = self.dialog_rect();
        let body_h = self
            .dialog
            .as_ref()
            .map_or(0., |d| self.fonts.measure_wrapped(&d.body, F14, r.w - 48.).1);
        Rect::new(r.x + 24., r.y + 24. + 36. + body_h + 12., r.w - 48., 44.)
    }
    /// Split help sections into balanced columns. Returns section indices per column and body height.
    pub fn help_columns(&self, d: &Dialog) -> (Vec<Vec<usize>>, f32) {
        let hs: Vec<f32> = d.sections.iter().map(|(_, r)| HELP_HEAD + HELP_ROW * r.len() as f32 + HELP_GAP).collect();
        let n = hs.len();
        let fit = (((self.w - 80.) / HELP_COL).floor() as usize).clamp(1, 3).min(n.max(1));
        let mut best: (Vec<Vec<usize>>, f32) = ((0..n).map(|i| vec![i]).collect(), f32::MAX);
        // contiguous partitions into `fit` columns (n is small, so brute force is fine)
        fn go(hs: &[f32], start: usize, left: usize, cur: &mut Vec<Vec<usize>>, best: &mut (Vec<Vec<usize>>, f32)) {
            if left == 1 {
                cur.push((start..hs.len()).collect());
                let m = cur.iter().map(|c| c.iter().map(|&i| hs[i]).sum::<f32>()).fold(0., f32::max);
                if m < best.1 {
                    *best = (cur.clone(), m)
                }
                cur.pop();
                return;
            }
            for end in start + 1..=hs.len() - (left - 1) {
                cur.push((start..end).collect());
                go(hs, end, left - 1, cur, best);
                cur.pop();
            }
        }
        if n > 0 {
            go(&hs, 0, fit, &mut vec![], &mut best);
        }
        (best.0, (best.1 - HELP_GAP).max(0.))
    }
    /// Body overflow of the shortcuts dialog: (scroll max, visible height).
    pub fn help_overflow(&self) -> Option<(f32, f32)> {
        let d = self.dialog.as_ref().filter(|d| !d.sections.is_empty())?;
        let (_, body_h) = self.help_columns(d);
        let view = self.dialog_rect().h - 68. - 76.;
        (body_h > view).then_some((body_h - view, view))
    }
    fn paint_help(&self, p: &mut P, d: &Dialog, r: Rect) {
        let t = p.t;
        let (cols, _) = self.help_columns(d);
        let kf = font(12., 600);
        let cap = |p: &P, s: &str| p.width(s, kf) + 16.;
        let keys_w = |p: &P, k: &str| -> f32 { k.split(" / ").map(|x| cap(p, x)).sum::<f32>() + 18. * (k.split(" / ").count() as f32 - 1.) };
        let body = Rect::new(r.x, r.y + 68., r.w, r.h - 68. - 76.);
        p.c.clip(body);
        let over = self.help_overflow();
        let off = if over.is_some() { self.dialog_scroll.pos.min(over.map_or(0., |o| o.0)) } else { 0. };
        let cw = (r.w - 48.) / cols.len().max(1) as f32;
        for (ci, col) in cols.iter().enumerate() {
            let x = r.x + 24. + ci as f32 * cw;
            let kw = col
                .iter()
                .flat_map(|&i| d.sections[i].1.iter())
                .map(|(k, _)| keys_w(p, k))
                .fold(0., f32::max)
                .min(cw * 0.55);
            let mut y = body.y - off;
            for &si in col {
                let (title, rows) = &d.sections[si];
                p.text(title, Rect::new(x, y, cw - 16., HELP_HEAD - 6.), font(13., 700), t.accent);
                p.c.fill(Rect::new(x, y + HELP_HEAD - 7., cw - 24., 1.), t.line);
                y += HELP_HEAD;
                for (k, desc) in rows {
                    let mut kx = x;
                    let parts: Vec<&str> = k.split(" / ").collect();
                    for (pi, part) in parts.iter().enumerate() {
                        if pi > 0 {
                            p.text_c("/", Rect::new(kx, y, 18., HELP_ROW - 4.), F12, t.text3);
                            kx += 18.;
                        }
                        let w = cap(p, part);
                        let kr = Rect::new(kx, y + 2., w, HELP_ROW - 8.);
                        p.c.round(kr, 6., t.surface2);
                        p.c.outline(kr, 6., t.field_line.alpha(0.8), 1.);
                        p.text_c(part, kr, kf, t.text);
                        kx += w;
                    }
                    p.text(desc, Rect::new(x + kw + 12., y, cw - kw - 24., HELP_ROW - 4.), F14, t.text2);
                    y += HELP_ROW;
                }
                y += HELP_GAP;
            }
        }
        p.c.unclip();
        if let Some((max, view)) = over {
            let th = (view * view / (view + max)).max(32.);
            let ty = body.y + (view - th) * (off / max);
            p.c.round(Rect::new(r.r() - 12., ty, 5., th), 3., t.text3.alpha(0.5));
            p.c.fill(Rect::new(body.x + 24., body.b() - 1., body.w - 48., 1.), t.line);
        }
    }
    fn paint_dialog(&self, p: &mut P) {
        let t = p.t;
        let Some(d) = &self.dialog else { return };
        let full = Rect::new(0., 0., self.w, self.hgt);
        p.c.fill(full, t.scrim);
        p.hit(full, Hit::Block);
        let r = self.dialog_rect();
        p.c.shadow(r, 24., 2.);
        p.c.round(r, 24., if t.dark { t.surface } else { Color::rgb(0xffffff) });
        p.hit(r, Hit::Block);
        p.text(&d.title, Rect::new(r.x + 24., r.y + 20., r.w - 48., 36.), font(20., 400), t.text);
        if !d.sections.is_empty() {
            p.icon_btn(r.r() - 36., r.y + 38., icon::CLOSE, Cmd::CloseDialog, p.tr("Close"));
            self.paint_help(p, d, r);
        }
        let (_, bh) = self.fonts.measure_wrapped(&d.body, F14, r.w - 48.);
        p.c.wrapped(p.f, &d.body, Rect::new(r.x + 24., r.y + 60., r.w - 48., bh + 4.), F14, t.text2);
        if d.input {
            let ir = self.dialog_input();
            p.c.round(ir, 6., t.field);
            p.c.outline(ir, 6., t.accent, 2.);
        }
        let mut x = r.r() - 20.;
        for (label, cmd, primary) in d.buttons.iter().rev() {
            let w = p.width(label, F14M) + 40.;
            x -= w;
            p.button(Rect::new(x, r.b() - 60., w, 40.), label, None, cmd.clone(), if *primary { 0 } else { 3 });
            x -= 8.;
        }
    }

    /// Advanced search panel, dropped below the search bar.
    pub fn adv_rect(&self) -> Option<Rect> {
        if self.adv.is_none() || self.screen != Screen::Mail || self.dialog.is_some() {
            return None;
        }
        let sr = self.search_rect();
        let w = sr.w.max(560.).min(self.w - sr.x - 12.).max(320.);
        let x = sr.x.min(self.w - w - 12.).max(8.);
        Some(Rect::new(x, sr.b() + 6., w, 24. + 5. * 50. + 44. + 72.))
    }
    fn adv_label_w(&self, r: Rect) -> f32 {
        if r.w < 460. { 110. } else { 140. }
    }
    /// Boxes of the four text fields of the advanced search panel.
    pub fn adv_fields(&self) -> Option<[Rect; 4]> {
        let r = self.adv_rect()?;
        let lw = self.adv_label_w(r);
        let x = r.x + 24. + lw;
        let w = r.w - 48. - lw;
        Some(std::array::from_fn(|i| Rect::new(x, r.y + 24. + i as f32 * 50., w, 38.)))
    }
    fn paint_adv(&self, p: &mut P) {
        let t = p.t;
        let (Some(a), Some(r), Some(fields)) = (&self.adv, self.adv_rect(), self.adv_fields()) else { return };
        // clicking anywhere outside closes the panel
        p.cmd(Rect::new(0., 0., self.w, self.hgt), Cmd::CloseSearchOptions);
        p.c.shadow(r, 12., 1.6);
        p.c.round(r, 12., if t.dark { Color::rgb(0x2b2d31) } else { Color::rgb(0xffffff) });
        p.hit(r, Hit::Block);
        let lw = self.adv_label_w(r);
        let lx = r.x + 24.;
        let labels = [p.tr("From"), p.tr("Subject"), p.tr("Has the words"), p.tr("Doesn't have")];
        for (i, f) in fields.iter().enumerate() {
            p.text(labels[i], Rect::new(lx, f.y, lw - 12., f.h), F14, t.text2);
            let focused = self.focused() == Some(self.edits.adv[i]);
            p.c.round(*f, 6., t.field);
            p.c.outline(*f, 6., if focused { t.accent } else { t.field_line }, if focused { 2. } else { 1. });
        }
        // date range
        let y = r.y + 24. + 4. * 50.;
        p.text(p.tr("Date within"), Rect::new(lx, y, lw - 12., 38.), F14, t.text2);
        let dr = Rect::new(fields[0].x, y, 200f32.min(fields[0].w), 38.);
        let h = Hit::Cmd(Cmd::AdvWithinMenu);
        p.c.round(dr, 6., t.field);
        p.c.outline(dr, 6., t.field_line, 1.);
        if p.is_hover(&h) {
            p.c.round(dr, 6., t.text.alpha(0.05));
        }
        p.text(p.tr(features::WITHIN[a.within.min(features::WITHIN.len() - 1)].0), Rect::new(dr.x + 12., dr.y, dr.w - 40., dr.h), F14, t.text);
        p.c.icon(p.f, icon::DOWN, dr.r() - 18., dr.cy(), 11., t.text2);
        p.hit(dr, h);
        // flags
        let y = y + 50.;
        let mut x = r.x + 18.;
        for (i, (label, on)) in [(p.tr("Has attachment"), a.attachment), (p.tr("Unread"), a.unread), (p.tr("Starred"), a.starred)].into_iter().enumerate() {
            let w = p.width(label, F14) + 38.;
            let br = Rect::new(x, y, w, 36.);
            let h = Hit::Cmd(Cmd::AdvFlag(i as u8));
            if p.is_hover(&h) {
                p.c.round(br, 18., t.text.alpha(0.06));
            }
            p.c.icon(p.f, if on { icon::BOX_CHECK } else { icon::BOX }, x + 18., br.cy(), 16., if on { t.accent } else { t.text2 });
            p.text(label, Rect::new(x + 34., y, w - 34., 36.), F14, t.text);
            p.hit(br, h);
            x += w + 8.;
        }
        // buttons
        let by = r.b() - 60.;
        let sw = p.width(p.tr("Search"), F14M) + 48.;
        p.button(Rect::new(r.r() - 24. - sw, by, sw, 40.), p.tr("Search"), None, Cmd::AdvSearch, 0);
        let cw = p.width(p.tr("Clear filter"), F14M) + 32.;
        p.button(Rect::new(r.r() - 24. - sw - 8. - cw, by, cw, 40.), p.tr("Clear filter"), None, Cmd::AdvClear, 3);
    }

    /// Menu geometry in main-window DIPs.
    pub fn menu_geometry(&self) -> Option<Rect> {
        let m = self.menu.as_ref()?;
        let icons = m.items.iter().any(|i| i.icon.is_some());
        let _ = icons;
        let h: f32 = m.items.iter().map(|i| item_h(i)).sum::<f32>() + 16.;
        let h = if matches!(m.items.first().and_then(|i|i.cmd.as_ref()),Some(Cmd::InsertText(_))) { 160. } else { h };
        let h = h.min(self.hgt - 24.).max(40.);
        let w = m.width.min(self.w - 16.);
        let a = m.anchor;
        let mut x = a.x;
        if x + w > self.w - 8. {
            x = (a.r() - w).max(8.);
        }
        let below = a.b() + 4.;
        let above = a.y - 4. - h;
        let y = if m.up && above >= 8. {
            above
        } else if below + h <= self.hgt - 8. {
            below
        } else if above >= 8. {
            above
        } else {
            (self.hgt - h - 8.).max(8.)
        };
        Some(Rect::new(x, y, w, h))
    }
    /// Paint the open menu. Called with the popup window's canvas, translated to main coordinates.
    pub fn paint_menu(&self, p: &mut P) {
        let t = p.t;
        let (Some(m), Some(r)) = (&self.menu, self.menu_geometry()) else { return };
        p.c.fill(r, if t.dark { Color::rgb(0x2b2d31) } else { Color::rgb(0xffffff) });
        let icons = m.items.iter().any(|i| i.icon.is_some());
        if matches!(m.items.first().and_then(|i|i.cmd.as_ref()),Some(Cmd::InsertText(_))) {
            let size=(r.w-16.)/8.;
            for (i,it) in m.items.iter().enumerate() {
                let cell=Rect::new(r.x+8.+(i%8) as f32*size,r.y+8.+(i/8) as f32*size,size,size);
                let hit=Hit::Cmd(it.cmd.clone().unwrap());
                if p.is_hover(&hit) || m.focus==Some(i) {p.c.round(cell,8.,t.text.alpha(0.09));}
                p.text_c(&it.label,cell,F16,t.text);
                p.hits.push((cell,hit));
            }
            p.menu_rect=Some(r);
            return;
        }
        let inner = Rect::new(r.x, r.y + 8., r.w, r.h - 16.);
        p.c.clip(inner);
        let mut y = inner.y - m.scroll.pos;
        let mut total = 0.;
        for (i, it) in m.items.iter().enumerate() {
            let h = item_h(it);
            total += h;
            let ir = Rect::new(r.x, y, r.w, h);
            match &it.cmd {
                None if it.label.is_empty() => p.c.fill(Rect::new(r.x, y + 4., r.w, 1.), t.line),
                None => p.text(&it.label, Rect::new(r.x + 16., y, r.w - 32., h), F12B, t.text3),
                Some(cmd) => {
                    let hit = Hit::Cmd(cmd.clone());
                    if p.is_hover(&hit) || m.focus == Some(i) {
                        p.c.fill(ir, t.text.alpha(0.07));
                    }
                    let fg = if it.danger { t.danger } else { t.text };
                    let mut tx = r.x + 16.;
                    if icons {
                        if let Some(g) = it.icon {
                            p.c.icon(p.f, g, r.x + 28., ir.cy(), 14., if it.danger { t.danger } else { t.text2 });
                        }
                        tx = r.x + 52.;
                    }
                    let hw = if it.hint.is_empty() { 0. } else { p.width(&it.hint, F12) + 16. };
                    let cw = if it.checked { 28. } else { 0. };
                    p.text(&it.label, Rect::new(tx, y, r.r() - tx - hw - cw - 12., h), F14, fg);
                    if !it.hint.is_empty() {
                        p.text_r(&it.hint, Rect::new(r.r() - hw - cw - 12., y, hw, h), F12, t.text3);
                    }
                    if it.checked {
                        p.c.icon(p.f, icon::CHECK, r.r() - 24., ir.cy(), 13., t.accent);
                    }
                    p.hits.push((ir, hit));
                }
            }
            y += h;
        }
        p.c.unclip();
        p.area = None;
        p.limits.push((Area::Menu, total - inner.h, inner.h));
        p.menu_rect = Some(r);
    }

    /// Wrap the tabs at narrow widths. The native signature field shares this geometry.
    fn settings_tabs(&self) -> ([Rect; TABS.len()], f32) {
        let card = self.content();
        let left = card.x + 24.;
        let mut x = left;
        let mut y = card.y + 68.;
        let tabs = TABS.map(|(name, _)| {
            let width = self.fonts.measure(self.tr(name), F14M).0 + 52.;
            if x > left && x + width > card.r() - 16. {
                x = left;
                y += 44.;
            }
            let rect = Rect::new(x, y, width, 40.);
            x += width + 6.;
            rect
        });
        (tabs, y + 52.)
    }

    fn paint_settings(&self, p: &mut P) {
        let t = p.t;
        let card = self.content();
        p.c.round(card, 16., t.surface);
        p.text(p.tr("Settings"), Rect::new(card.x + 32., card.y + 16., 300., 44.), font(22., 400), t.text);
        p.icon_btn(card.r() - 32., card.y + 38., icon::CLOSE, Cmd::Back, p.tr("Close settings (Esc)"));
        // tabs
        let (tabs, divider) = self.settings_tabs();
        for (i, ((name, ic), r)) in TABS.iter().zip(tabs).enumerate() {
            let name = p.tr(name);
            let h = Hit::Cmd(Cmd::SettingsTab(i));
            if self.settings_tab == i {
                p.c.round(r, 20., t.nav_active);
            } else if p.is_hover(&h) {
                p.c.round(r, 20., t.nav_hover);
            }
            let fg = if self.settings_tab == i { t.nav_active_text } else { t.text2 };
            p.c.icon(p.f, *ic, r.x + 20., r.cy(), 14., fg);
            p.text(name, Rect::new(r.x + 36., r.y, r.w - 40., r.h), F14M, fg);
            p.hit(r, h);
        }
        p.c.fill(Rect::new(card.x, divider, card.w, 1.), t.line);
        let area = Rect::new(card.x, divider + 1., card.w, card.b() - divider - 9.);
        p.c.clip(area);
        p.area = Some(area);
        let x = card.x + 40.;
        let w = (card.w - 80.).min(760.);
        let mut y = area.y + 24. - self.settings_scroll.pos;
        let start = y;
        let row = |p: &mut P, y: &mut f32, title: &str, sub: &str, on: bool, cmd: Cmd| {
            p.text(title, Rect::new(x, *y, w - 80., 24.), F14M, t.text);
            if !sub.is_empty() {
                let (_, h) = p.f.measure_wrapped(sub, F13, w - 100.);
                p.c.wrapped(p.f, sub, Rect::new(x, *y + 24., w - 100., h + 2.), F13, t.text2);
                p.switch(x + w - 52., *y + 4., on, cmd);
                *y += 24. + h + 20.;
            } else {
                p.switch(x + w - 52., *y - 4., on, cmd);
                *y += 44.;
            }
        };
        match self.settings_tab {
            0 => {
                p.text(p.tr("Language"), Rect::new(x, y, w, 24.), F14M, t.text);
                y += 28.;
                let mut lx = x;
                for (language, name) in language::Language::OPTIONS {
                    let width = p.width(name, F14M) + 32.;
                    let selected = language == p.lang;
                    p.button(
                        Rect::new(lx, y, width, 36.),
                        name,
                        None,
                        Cmd::SetLanguage(language),
                        if selected { 1 } else { 2 },
                    );
                    lx += width + 8.;
                }
                y += 56.;
                row(p, &mut y, p.tr("Dark theme"), p.tr("Use a dark colour scheme. Message colours are adapted for readability."), self.lib.dark, Cmd::ToggleTheme);
                row(p, &mut y, p.tr("Reading pane"), p.tr("Show the open message next to the list when the window is wide enough."), !self.lib.single, Cmd::ToggleSplit);
                row(p, &mut y, p.tr("Conversation view"), p.tr("Group messages with the same thread into one row."), self.lib.grouped, Cmd::ToggleGrouped);
                row(p, &mut y, p.tr("Compact rows"), p.tr("Show more messages in the list without the reading pane."), self.lib.compact, Cmd::ToggleCompact);
                row(p, &mut y, p.tr("Always show external images"), p.tr("Load pictures such as avatars and logos from the sender's servers, like Gmail. Senders may learn when you open a message."), !self.lib.block_images, Cmd::ToggleImages);
                row(p, &mut y, p.tr("Keep running in the background"), p.tr("Closing the window keeps RustMail in the notification area so new mail is still delivered. Quit from the tray icon."), !self.lib.exit_on_close, Cmd::ToggleTray);
                row(p, &mut y, p.tr("Collapsed navigation"), p.tr("Show only icons in the left menu."), self.lib.nav_small, Cmd::ToggleNav);
            }
            1 => {
                for (i, a) in self.acc.iter().enumerate() {
                    let open = self.settings_account == i;
                    let hr = Rect::new(x - 12., y, w + 24., 56.);
                    if open {
                        p.c.round(hr, 12., t.surface2);
                    }
                    p.avatar(x + 18., y + 28., 18., &a.addr, &a.addr);
                    p.text(&a.addr, Rect::new(x + 48., y + 6., w - 260., 24.), F14M, t.text);
                    let kind = if !a.jmap.is_empty() {
                        "JMAP".to_string()
                    } else if !a.host.is_empty() {
                        format!("Exchange · {}", a.host)
                    } else if !a.imap.is_empty() {
                        format!("IMAP {} · SMTP {}", a.imap, a.smtp)
                    } else if a.client.is_empty() {
                        "Gmail · IMAP".into()
                    } else {
                        "Microsoft 365 · OAuth".into()
                    };
                    p.text(&kind, Rect::new(x + 48., y + 28., w - 260., 20.), F12, t.text3);
                    if self.lib.default_from == a.addr {
                        p.text_r(p.tr("Default sender"), Rect::new(x + w - 300., y, 160., 56.), F12, t.accent);
                    }
                    p.button(Rect::new(x + w - 120., y + 10., 108., 36.), p.tr("Remove"), None, Cmd::RemoveAccount(i), 3);
                    if !open {
                        p.cmd(Rect::new(hr.x, hr.y, hr.w - 140., hr.h), Cmd::DefaultFrom(usize::MAX - i));
                    }
                    y += 64.;
                    if open {
                        y += 4.;
                        row(p, &mut y, p.tr("Notifications"), p.tr("Show a Windows notification with the sender and subject when new mail arrives."), a.alerts, Cmd::AccountAlerts(i));
                        row(p, &mut y, p.tr("Default sending account"), p.tr("Use this address for new messages when All accounts is selected."), self.lib.default_from == a.addr, Cmd::DefaultFrom(i));
                        p.text(p.tr("Signature"), Rect::new(x, y, 200., 24.), F14M, t.text);
                        y += 30.;
                        let sr = Rect::new(x, y, w, 120.);
                        p.c.round(sr, 8., t.field);
                        p.c.outline(sr, 8., t.field_line, 1.);
                        y += 132.;
                        p.button(Rect::new(x, y, 150., 36.), p.tr("Save signature"), None, Cmd::SaveSignature(i), 1);
                        y += 56.;
                    }
                    p.c.fill(Rect::new(x, y - 4., w, 1.), t.line);
                    y += 8.;
                }
                p.button(Rect::new(x, y + 8., 180., 40.), p.tr("Add account"), Some(icon::ADD), Cmd::AddAccount, 0);
                y += 64.;
            }
            2 => {
                p.wrapped_text(x, &mut y, w, p.tr("Notifications are delivered by Windows. Keep RustMail running or in the notification area to receive them in real time. IMAP accounts use IDLE push, Exchange uses streaming, other accounts are checked every 30 seconds."));
                row(p, &mut y, p.tr("Hide message previews"), p.tr("Show only “New mail” instead of the sender and subject."), self.lib.quiet_previews, Cmd::TogglePreviews);
                for (i, a) in self.acc.iter().enumerate() {
                    row(p, &mut y, &a.addr, "", a.alerts, Cmd::AccountAlerts(i));
                }
                y += 8.;
                p.button(Rect::new(x, y, p.width(p.tr("Send test notification"), F14M) + 54., 40.), p.tr("Send test notification"), Some(icon::BELL), Cmd::TestNotice, 1);
                y += 64.;
                p.wrapped_text(x, &mut y, w, p.tr("If nothing appears, open Windows Settings › System › Notifications › RustMail and check Do not disturb."));
            }
            3 => {
                p.wrapped_text(x, &mut y, w, p.tr("Click a key to change it. Ctrl shortcuts are fixed: Ctrl+K commands, Ctrl+Z undo, Ctrl+Enter send, Ctrl+1…9 accounts."));
                for (i, (orig, id, name)) in organize::KEYS.iter().enumerate() {
                    let k = *self.lib.keys.get(id).unwrap_or(orig) as char;
                    p.text(p.tr(name), Rect::new(x, y, 300., 40.), F14, t.text);
                    let kr = Rect::new(x + 300., y + 4., 48., 32.);
                    let h = Hit::Cmd(Cmd::KeyMenu(i));
                    p.c.round(kr, 6., if p.is_hover(&h) { t.nav_hover } else { t.surface2 });
                    p.c.outline(kr, 6., t.line, 1.);
                    p.text_c(&k.to_string(), kr, F14M, t.text);
                    p.hit(kr, h);
                    y += 44.;
                }
                y += 8.;
                p.button(Rect::new(x, y, p.width(p.tr("Restore defaults"), F14M) + 32., 40.), p.tr("Restore defaults"), None, Cmd::ResetKeys, 2);
                y += 64.;
            }
            4 => {
                row(p, &mut y, p.tr("Offline copies"), p.tr("Keep recent headers and message text on this PC, encrypted with Windows DPAPI, so the inbox opens instantly and works offline."), !self.lib.private, Cmd::TogglePrivate);
                p.text(p.tr("Download history"), Rect::new(x, y, 300., 24.), F14M, t.text);
                let (_, h) = p.f.measure_wrapped(p.tr("Index older messages for offline search. Headers only, or headers and message text."), F13, w - 240.);
                p.c.wrapped(p.f, p.tr("Index older messages for offline search. Headers only, or headers and message text."), Rect::new(x, y + 24., w - 240., h + 2.), F13, t.text2);
                p.button(Rect::new(x + w - 200., y + 2., 200., 40.), if self.history_stop.is_some() { p.tr("Stop download") } else { p.tr("Download…") }, Some(icon::DOWNLOAD), Cmd::HistoryMenu, 1);
                y += 24. + h + 28.;
                p.wrapped_text(x, &mut y, w, &localized!(p.lang, "Data folder: {}", "Thư mục dữ liệu: {}", root().display()));
            }
            _ => {
                if let Some(l) = logo() {
                    p.c.picture(&l, Rect::new(x, y, 56., 56.), 1.);
                }
                p.text("RustMail", Rect::new(x + 72., y + 2., 300., 30.), font(20., 600), t.text);
                p.text(&localized!(p.lang, "Version {} · native Windows mail client", "Phiên bản {} · Ứng dụng thư Windows", env!("CARGO_PKG_VERSION")), Rect::new(x + 72., y + 30., 500., 22.), F13, t.text2);
                y += 80.;
                p.wrapped_text(x, &mut y, w, p.tr("Built with Rust, Win32, Direct2D and DirectWrite. HTML mail is laid out natively by litehtml — no browser engine, no WebView, no scripts. Accounts and offline data are encrypted with Windows DPAPI."));
                p.wrapped_text(x, &mut y, w, p.tr("Press ? anywhere in the mailbox for keyboard shortcuts."));
                p.button(Rect::new(x, y, 160., 40.), p.tr("Shortcuts"), Some(icon::KEYBOARD), Cmd::Help, 1);
                y += 64.;
            }
        }
        p.c.unclip();
        p.area = None;
        let content = y - start + 32.;
        p.limits.push((Area::Page, content - area.h, area.h));
        p.scrollbar(Area::Page, area, &self.settings_scroll, content);
    }
    /// Signature editor position inside the Accounts tab.
    pub fn signature_rect(&self) -> Option<Rect> {
        if self.screen != Screen::Settings || self.settings_tab != 1 || self.dialog.is_some() {
            return None;
        }
        let card = self.content();
        let (_, divider) = self.settings_tabs();
        let area_y = divider + 1.;
        let x = card.x + 40.;
        let w = (card.w - 80.).min(760.);
        let mut y = area_y + 24. - self.settings_scroll.pos;
        for i in 0..self.acc.len() {
            y += 64.;
            if i == self.settings_account {
                y += 4.;
                let sub1 = self.tr("Show a Windows notification with the sender and subject when new mail arrives.");
                let sub2 = self.tr("Use this address for new messages when All accounts is selected.");
                for s in [sub1, sub2] {
                    let (_, h) = self.fonts.measure_wrapped(s, F13, w - 100.);
                    y += 24. + h + 20.;
                }
                y += 30.;
                let r = Rect::new(x, y, w, 120.).inset(8., 6.);
                let area = Rect::new(card.x, area_y, card.w, card.b() - area_y - 8.);
                if r.y < area.y || r.b() > area.b() {
                    return None;
                }
                return Some(r);
            }
            y += 8.;
        }
        None
    }

    fn paint_setup(&self, p: &mut P) {
        let t = p.t;
        let card = self.content();
        p.c.round(card, 16., t.surface);
        let w = 560f32.min(card.w - 48.);
        let x = card.x + (card.w - w) / 2.;
        let mut y = card.y + 32.;
        if !self.acc.is_empty() {
            p.icon_btn(card.r() - 32., card.y + 32., icon::CLOSE, Cmd::CancelSetup, p.tr("Cancel"));
        }
        if let Some(l) = logo() {
            p.c.picture(&l, Rect::new(x, y, 40., 40.), 1.);
        }
        p.text(if self.acc.is_empty() { p.tr("Welcome to RustMail") } else { p.tr("Add an account") }, Rect::new(x + 56., y, w - 56., 40.), font(22., 400), t.text);
        y += 56.;
        // provider tiles
        let tw = (w - 4. * 8.) / 5.;
        for (i, (name, _)) in PROVIDERS.iter().enumerate() {
            let r = Rect::new(x + i as f32 * (tw + 8.), y, tw, 64.);
            let on = self.provider == i;
            let h = Hit::Cmd(Cmd::Provider(i));
            p.c.round(r, 12., if on { t.nav_active } else if p.is_hover(&h) { t.nav_hover } else { t.surface2 });
            if on {
                p.c.outline(r, 12., t.accent, 2.);
            }
            let ic = [icon::MAIL, icon::CLOUD, icon::LOCK, icon::SERVER, icon::LINK][i];
            p.c.icon(p.f, ic, r.cx(), r.y + 22., 16., if on { t.nav_active_text } else { t.text2 });
            p.text_c(name, Rect::new(r.x + 2., r.y + 36., r.w - 4., 22.), F12B, if on { t.nav_active_text } else { t.text });
            p.hit(r, h);
        }
        y += 76.;
        if self.provider == 0 {
            let half = (w - 8.) / 2.;
            p.button(Rect::new(x, y, half, 40.), p.tr("Continue with Google"), Some(icon::OPEN), Cmd::GoogleAppPassword, 0);
            p.button(Rect::new(x + half + 8., y, half, 40.), p.tr("Enable 2-Step Verification"), None, Cmd::GoogleTwoStep, 3);
            y += super::settings::GOOGLE_ROW;
        }
        let help = p.tr(provider_help(self.provider));
        let (_, hh) = p.f.measure_wrapped(help, F13, w);
        p.c.wrapped(p.f, help, Rect::new(x, y, w, hh + 2.), F13, t.text2);
        y += hh + 16.;
        let labels = form_labels(self.provider);
        for (i, l) in labels.iter().enumerate() {
            let Some(l) = l else { continue };
            p.text(p.tr(l), Rect::new(x, y, w, 20.), F12B, t.text2);
            y += 22.;
            let fr = Rect::new(x, y, w, 44.);
            p.c.round(fr, 8., t.field);
            let focused = self.focused() == Some(self.edits.form[i]);
            p.c.outline(fr, 8., if focused { t.accent } else { t.field_line }, if focused { 2. } else { 1. });
            if i == 1 && self.provider != 1 {
                p.icon_btn_ex(fr.r() - 22., fr.cy(), if self.reveal { icon::HIDE } else { icon::EYE }, Cmd::RevealSecret, if self.reveal { p.tr("Hide") } else { p.tr("Show") }, 32., t.text2);
            }
            y += 56.;
        }
        if !self.device_code.is_empty() {
            let r = Rect::new(x, y, w, 96.);
            p.c.round(r, 12., t.nav_active.alpha(0.6));
            p.text(p.tr("Enter this code at microsoft.com/devicelogin"), Rect::new(r.x + 20., r.y + 10., w - 40., 22.), F13, t.nav_active_text);
            p.text(&self.device_code, Rect::new(r.x + 20., r.y + 36., 260., 44.), font(26., 700), t.nav_active_text);
            p.button(Rect::new(r.r() - 236., r.y + 44., 100., 36.), p.tr("Copy"), Some(icon::COPY), Cmd::CopyDeviceCode, 3);
            p.button(Rect::new(r.r() - 128., r.y + 44., 112., 36.), p.tr("Open"), Some(icon::OPEN), Cmd::OpenDeviceLogin, 1);
            y += 108.;
        }
        if !self.setup_error.is_empty() {
            let (_, eh) = p.f.measure_wrapped(&self.setup_error, F13, w - 40.);
            let r = Rect::new(x, y, w, eh + 20.);
            p.c.round(r, 8., t.danger.alpha(0.12));
            p.c.icon(p.f, icon::WARNING, x + 18., y + 18., 13., t.danger);
            p.c.wrapped(p.f, &self.setup_error, Rect::new(x + 36., y + 10., w - 48., eh + 2.), F13, t.danger);
            y += eh + 32.;
        }
        let br = Rect::new(x + w - 140., y + 4., 140., 44.);
        if self.connecting {
            p.c.round(br, 22., t.accent.alpha(0.6));
            p.c.arc(br.x + 28., br.cy(), 8., self.spin, 4.2, t.accent_text, 2.2);
            p.text(p.tr("Connecting"), Rect::new(br.x + 44., br.y, 90., br.h), F14M, t.accent_text);
        } else {
            p.button(br, p.tr("Connect"), None, Cmd::Connect, 0);
        }
        p.c.wrapped(p.f, p.tr("Your password is encrypted with Windows DPAPI and only sent to your mail server."), Rect::new(x, y + 8., w - 170., 40.), F12, t.text3);
    }
}
fn item_h(i: &MenuItem) -> f32 {
    match (&i.cmd, i.label.is_empty()) {
        (None, true) => 9.,
        (None, false) => 32.,
        _ => 36.,
    }
}
impl<'a> P<'a> {
    pub fn wrapped_text(&mut self, x: f32, y: &mut f32, w: f32, s: &str) {
        let (_, h) = self.f.measure_wrapped(s, F13, w);
        self.c.wrapped(self.f, s, Rect::new(x, *y, w, h + 2.), F13, self.t.text2);
        *y += h + 20.;
    }
}
trait Weight {
    fn with_weight(self, w: u16) -> Self;
}
impl Weight for Font {
    fn with_weight(mut self, w: u16) -> Self {
        self.weight = w;
        self
    }
}
