//! Window procedure, native edit placement, mouse and keyboard handling.
use super::paint::P;
use super::settings::{form_labels, provider_help};
use super::*;
use crate::gfx::font;
use crate::theme::icon;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub const ID_SEARCH: i32 = 100;
pub const ID_TO: i32 = 101;
pub const ID_CC: i32 = 102;
pub const ID_BCC: i32 = 103;
pub const ID_SUBJECT: i32 = 104;
pub const ID_BODY: i32 = 105;
pub const ID_FORM: i32 = 110;
pub const ID_SIGNATURE: i32 = 120;
pub const ID_DIALOG: i32 = 121;
pub const ID_ADV: i32 = 130;
pub const TRAY_MSG: u32 = WM_APP + 1;
const NIN_SELECT: u32 = WM_USER;
const NIN_KEYSELECT: u32 = WM_USER + 1;
const WM_MOUSELEAVE: u32 = 0x02A3;

thread_local! {
    pub static APP: std::cell::RefCell<Option<App>> = const { std::cell::RefCell::new(None) };
}
/// Run `f` with the application, unless it is already borrowed (re-entrant message).
pub fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}
fn ctrl() -> bool {
    unsafe { GetKeyState(VK_CONTROL as i32) < 0 }
}
fn shift() -> bool {
    unsafe { GetKeyState(VK_SHIFT as i32) < 0 }
}
fn alt() -> bool {
    unsafe { GetKeyState(VK_MENU as i32) < 0 }
}

impl App {
    pub fn px(&self, v: f32) -> i32 {
        (v * self.scale).round() as i32
    }
    pub fn focused(&self) -> Option<HWND> {
        let f = unsafe { GetFocus() };
        (!f.is_null()).then_some(f)
    }
    pub fn search_rect(&self) -> Rect {
        let x = if self.w > 760. { self.nav_w().max(236.) } else { 104. };
        let sw = (self.w - x - 236.).clamp(200., 720.);
        Rect::new(x, 8., sw, 48.)
    }
    /// Text-field rectangles of the account setup form (the visible boxes).
    pub fn setup_fields(&self) -> [Option<Rect>; 5] {
        let card = self.content();
        let w = 560f32.min(card.w - 48.);
        let x = card.x + (card.w - w) / 2.;
        let mut y = card.y + 32. + 56. + 76.;
        let (_, hh) = self.fonts.measure_wrapped(self.tr(provider_help(self.provider)), font(13., 400), w);
        if self.provider == 0 {
            y += super::settings::GOOGLE_ROW;
        }
        y += hh + 16.;
        let mut out = [None; 5];
        for (i, l) in form_labels(self.provider).iter().enumerate() {
            if l.is_none() {
                continue;
            }
            y += 22.;
            out[i] = Some(Rect::new(x, y, w, 44.));
            y += 56.;
        }
        out
    }
    pub fn apply_language(&self) {
        for (field, cue) in [
            (self.edits.search, "Search mail"),
            (self.edits.to, "Recipients"),
            (self.edits.subject, "Subject"),
        ] {
            let cue = w(self.tr(cue));
            send(field, 0x1501, 1, cue.as_ptr() as isize); // EM_SETCUEBANNER
        }
        self.title();
    }

    /// Position the native text fields to match the painted layout.
    pub fn layout(&mut self) {
        let place = |h: HWND, r: Option<Rect>| unsafe {
            match r {
                Some(r) if r.w > 4. && r.h > 4. => {
                    SetWindowPos(
                        h,
                        null_mut(),
                        self.px(r.x),
                        self.px(r.y),
                        self.px(r.w),
                        self.px(r.h),
                        SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
                _ => {
                    if GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE != 0 {
                        if GetFocus() == h {
                            SetFocus(self.h);
                        }
                        ShowWindow(h, SW_HIDE);
                    }
                }
            }
        };
        let dialog = self.dialog.is_some();
        // search
        let sr = self.search_rect();
        let right = if self.query.is_empty() && txt(self.edits.search).is_empty() { 56. } else { 96. };
        place(self.edits.search, (!dialog).then(|| Rect::new(sr.x + 56., sr.y + 13., sr.w - 56. - right, 22.)));
        // compose
        let parts = if dialog { None } else { self.compose_parts() };
        let min = self.compose.as_ref().is_none_or(|c| c.min);
        let c = self.compose.as_ref();
        let field = |r: Rect, left: f32, right: f32| Rect::new(r.x + left, r.y + 10., r.w - left - right, 22.);
        if let (Some([_, to, cc, bcc, subject, body, _, _]), false) = (parts, min) {
            let cc_btns = if c.is_some_and(|c| !c.cc || !c.bcc) { 84. } else { 0. };
            place(self.edits.to, Some(field(to, 36., cc_btns)));
            place(self.edits.cc, (cc.h > 0.).then(|| field(cc, 36., 0.)));
            place(self.edits.bcc, (bcc.h > 0.).then(|| field(bcc, 36., 0.)));
            place(self.edits.subject, Some(field(subject, 0., 0.)));
            place(self.edits.body, Some(body));
        } else {
            for h in self.compose_edits() {
                place(h, None)
            }
        }
        // setup form
        let form = self.setup_fields();
        for (i, h) in self.edits.form.into_iter().enumerate() {
            let r = if self.screen == Screen::Setup && !dialog {
                form[i].map(|r| {
                    let eye = if i == 1 && self.provider != 1 { 36. } else { 0. };
                    Rect::new(r.x + 12., r.y + 12., r.w - 24. - eye, 22.)
                })
            } else {
                None
            };
            place(h, r)
        }
        place(self.edits.signature, self.signature_rect());
        let adv = self.adv_fields();
        for (i, h) in self.edits.adv.into_iter().enumerate() {
            place(h, adv.map(|f| f[i].inset(12., 8.)))
        }
        place(
            self.edits.dialog,
            self.dialog.as_ref().is_some_and(|d| d.input).then(|| self.dialog_input().inset(12., 11.)),
        );
        self.invalidate();
    }

    // -----------------------------------------------------------------
    // Hit testing
    // -----------------------------------------------------------------
    pub fn hit_at(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(x, y))
            .map(|(_, h)| h.clone())
    }
    fn menu_hit(&self, x: f32, y: f32) -> Option<Option<Hit>> {
        let r = self.menu_geometry()?;
        if !r.contains(x, y) {
            return None;
        }
        Some(self.menu_hits.iter().rev().find(|(r, _)| r.contains(x, y)).map(|(_, h)| h.clone()))
    }
    fn area_at(&self, x: f32, y: f32) -> Option<Area> {
        if y < TOP {
            return None;
        }
        if let Some(r) = self.compose_rect() {
            if r.contains(x, y) {
                return None;
            }
        }
        if x < self.nav_w() {
            return Some(Area::Nav);
        }
        match self.screen {
            Screen::Mail => {
                let (l, r) = self.panes();
                if l.is_some_and(|l| l.contains(x, y)) {
                    Some(Area::List)
                } else if r.is_some_and(|r| r.contains(x, y)) {
                    Some(Area::Reader)
                } else {
                    None
                }
            }
            Screen::Settings => Some(Area::Page),
            Screen::Setup => None,
        }
    }
    fn scroll_of(&mut self, a: Area) -> Option<&mut Scroll> {
        match a {
            Area::Nav => Some(&mut self.nav_scroll),
            Area::List => Some(&mut self.list_scroll),
            Area::Reader => Some(&mut self.reader.scroll),
            Area::Page => Some(&mut self.settings_scroll),
            Area::Menu => self.menu.as_mut().map(|m| &mut m.scroll),
        }
    }
    fn doc_point(&self, x: f32, y: f32) -> (f32, f32) {
        let r = self.reader.page_rect;
        let s = self.reader.page_scale.max(0.01);
        ((x - r.x) / s, (y - r.y) / s)
    }
    pub fn link_at(&self, x: f32, y: f32) -> Option<String> {
        let page = self.reader.page.as_ref()?;
        if !self.reader.page_rect.contains(x, y) {
            return None;
        }
        let (dx, dy) = self.doc_point(x, y);
        page.link_at(dx, dy).map(str::to_string)
    }

    // -----------------------------------------------------------------
    // Mouse
    // -----------------------------------------------------------------
    pub fn mouse_move(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        if !self.tracking && !self.smoke {
            let mut t = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.h,
                dwHoverTime: 0,
            };
            unsafe { TrackMouseEvent(&mut t) };
            self.tracking = true;
        }
        if let Some((area, y0, start)) = self.drag {
            let (content, view) = {
                let s = match area {
                    Area::Nav => &self.nav_scroll,
                    Area::List => &self.list_scroll,
                    Area::Reader => &self.reader.scroll,
                    Area::Page => &self.settings_scroll,
                    Area::Menu => return,
                };
                (s.max + s.view, s.view)
            };
            if view > 0. && content > view {
                let ratio = content / view;
                if let Some(s) = self.scroll_of(area) {
                    s.to(start + (y - y0) * ratio, false);
                }
            }
            self.invalidate();
            return;
        }
        if self.reader.dragging {
            if let (Some(page), Some(anchor)) = (&self.reader.page, self.reader.anchor) {
                let (dx, dy) = self.doc_point(x, y);
                if let Some(c) = page.caret_at(dx, dy) {
                    self.reader.sel = if c == anchor {
                        None
                    } else {
                        Some((anchor.min(c), anchor.max(c)))
                    };
                }
            }
            // auto-scroll near the edges
            if let (_, Some(r)) = self.panes() {
                if y < r.y + 56. {
                    self.reader.scroll.by(-24.);
                    self.animate();
                } else if y > r.b() - 8. {
                    self.reader.scroll.by(24.);
                    self.animate();
                }
            }
            self.invalidate();
            return;
        }
        let hit = if self.menu.is_some() || self.dialog.is_some() && false {
            None
        } else {
            self.hit_at(x, y)
        };
        let link = if matches!(hit, Some(Hit::Body)) { self.link_at(x, y) } else { None };
        if link != self.reader.hover_link {
            self.reader.hover_link = link;
            self.invalidate();
        }
        if hit != self.hover {
            self.hover = hit;
            self.tip = None;
            self.invalidate();
            if !self.smoke {
                unsafe { SetTimer(self.h, 4, 550, None) };
            }
        }
    }
    pub fn mouse_leave(&mut self) {
        self.tracking = false;
        if self.hover.is_some() || self.tip.is_some() || self.reader.hover_link.is_some() {
            self.hover = None;
            self.tip = None;
            self.reader.hover_link = None;
            self.invalidate();
        }
    }
    pub fn show_tip(&mut self) {
        unsafe { KillTimer(self.h, 4) };
        if self.pressed.is_some() || self.menu.is_some() {
            return;
        }
        let (x, y) = self.mouse;
        self.tip = self
            .tips
            .iter()
            .rev()
            .find(|(r, _)| r.contains(x, y))
            .cloned();
        if self.tip.is_some() {
            self.invalidate()
        }
    }
    pub fn cursor(&self) -> PCWSTR {
        if self.drag.is_some() {
            return IDC_ARROW;
        }
        match &self.hover {
            Some(Hit::Body) => {
                if self.reader.hover_link.is_some() {
                    IDC_HAND
                } else {
                    IDC_IBEAM
                }
            }
            Some(Hit::Cmd(_)) | Some(Hit::Row(_)) => IDC_HAND,
            _ => IDC_ARROW,
        }
    }
    pub fn mouse_down(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        self.tip = None;
        if self.menu.is_some() {
            self.menu = None;
            self.invalidate();
            return;
        }
        let hit = self.hit_at(x, y);
        let keep_focus = matches!(
            hit,
            Some(Hit::Cmd(Cmd::Bold | Cmd::Italic | Cmd::Underline | Cmd::ShowCc | Cmd::ShowBcc))
        );
        if !keep_focus && !self.smoke {
            unsafe { SetFocus(self.h) };
        }
        if self.dialog.is_some() && !matches!(hit, Some(Hit::Cmd(_))) {
            return;
        }
        if !self.smoke {
            unsafe { SetCapture(self.h) };
        }
        match &hit {
            Some(Hit::Thumb(a)) => {
                let a = *a;
                let pos = self.scroll_of(a).map_or(0., |s| s.pos);
                self.drag = Some((a, y, pos));
            }
            Some(Hit::Body) => {
                if let Some(page) = &self.reader.page {
                    let (dx, dy) = self.doc_point(x, y);
                    if let Some(c) = page.caret_at(dx, dy) {
                        if shift() {
                            if let Some(a) = self.reader.anchor {
                                self.reader.sel = Some((a.min(c), a.max(c)));
                            }
                        } else {
                            self.reader.anchor = Some(c);
                            self.reader.sel = None;
                        }
                    }
                    self.reader.dragging = true;
                }
            }
            _ => {}
        }
        self.pressed = hit;
        self.invalidate();
    }
    pub fn mouse_up(&mut self, x: f32, y: f32) {
        unsafe {
            if !self.smoke {
                ReleaseCapture();
            }
        }
        self.mouse = (x, y);
        let pressed = self.pressed.take();
        if self.drag.take().is_some() {
            self.invalidate();
            return;
        }
        if self.reader.dragging {
            self.reader.dragging = false;
            if self.reader.sel.is_none() {
                if let Some(url) = self.link_at(x, y) {
                    self.run(Cmd::OpenLink(url));
                }
            }
            self.invalidate();
            return;
        }
        let now = self.hit_at(x, y);
        if pressed.is_none() || pressed != now {
            self.invalidate();
            return;
        }
        match now {
            Some(Hit::Cmd(c)) => self.run(c),
            Some(Hit::Row(i)) => self.click_row(i),
            _ => {}
        }
        self.mouse_move(x, y);
    }
    fn click_row(&mut self, i: usize) {
        if ctrl() {
            self.run(Cmd::Check(i));
        } else if shift() && !self.marked.is_empty() || shift() && self.cursor.is_some() {
            let from = self.cursor.unwrap_or(i);
            let (a, b) = (from.min(i), from.max(i));
            for j in a..=b {
                if let Some(m) = self.rows.get(j) {
                    self.marked.insert(key_for(m, self.folder));
                }
            }
            self.invalidate();
        } else {
            self.run(Cmd::Open(i));
        }
    }
    pub fn double_click(&mut self, x: f32, y: f32) {
        match self.hit_at(x, y) {
            Some(Hit::Body) => {
                if let Some(page) = &self.reader.page {
                    let (dx, dy) = self.doc_point(x, y);
                    if let Some(c) = page.caret_at(dx, dy) {
                        let (a, b) = word(page, c);
                        self.reader.sel = Some((a, b));
                        self.reader.anchor = Some(a);
                        self.invalidate();
                    }
                }
            }
            Some(Hit::Row(i)) => self.run(Cmd::Open(i)),
            _ => self.mouse_down(x, y),
        }
    }
    pub fn right_click(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        if self.menu.is_some() {
            self.menu = None;
        }
        match self.hit_at(x, y) {
            Some(Hit::Row(i)) => self.run(Cmd::RowMenu(i)),
            Some(Hit::Body) => {
                let mut items = vec![];
                if let Some(url) = self.link_at(x, y) {
                    let mail = url.to_ascii_lowercase().starts_with("mailto:");
                    items.push(item(if mail { self.tr("Write email") } else { self.tr("Open link") }, Some(icon::OPEN), Cmd::OpenLink(url.clone())));
                    items.push(item(if mail { self.tr("Copy email address") } else { self.tr("Copy link address") }, Some(icon::LINK), Cmd::CopyLink(url)));
                    items.push(sep());
                }
                if self.reader.sel.is_some() {
                    items.push(item(self.tr("Copy"), Some(icon::COPY), Cmd::Copy).hint("Ctrl+C"));
                }
                items.push(item(self.tr("Select all"), Some(icon::SEL_ALL), Cmd::SelectBody).hint("Ctrl+A"));
                items.push(sep());
                items.push(item(self.tr("Reply"), Some(icon::REPLY), Cmd::Reply));
                items.push(item(self.tr("Forward"), Some(icon::FORWARD), Cmd::Forward));
                self.menu = Some(Menu {
                    anchor: Rect::new(x, y, 1., 1.),
                    items,
                    width: 240.,
                    focus: None,
                    scroll: Scroll::default(),
                    up: false,
                });
                self.invalidate();
            }
            _ => {}
        }
    }
    pub fn wheel(&mut self, x: f32, y: f32, delta: f32, horizontal: bool) {
        if horizontal {
            return;
        }
        if ctrl() && self.picked.is_some() {
            self.run(if delta > 0. { Cmd::ZoomIn } else { Cmd::ZoomOut });
            return;
        }
        let lines = {
            let mut n: u32 = 3;
            unsafe {
                SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, &mut n as *mut u32 as _, 0);
            }
            if n == u32::MAX { 12 } else { n.clamp(1, 12) }
        };
        let step = -delta / 120. * lines as f32 * 32.;
        if let Some((max, view)) = self.help_overflow() {
            self.dialog_scroll.limit(max, view);
            self.dialog_scroll.by(step);
            self.animate();
            return;
        }
        let area = if self.menu_geometry().is_some_and(|r| r.contains(x, y)) {
            Some(Area::Menu)
        } else if self.menu.is_some() || self.dialog.is_some() {
            None
        } else {
            self.area_at(x, y)
        };
        if let Some(a) = area {
            if let Some(s) = self.scroll_of(a) {
                s.by(step);
            }
            self.tip = None;
            self.animate();
            if a == Area::List {
                self.maybe_load_more();
            }
        }
    }
    pub fn maybe_load_more(&mut self) {
        let s = self.list_scroll;
        if s.max > 0.
            && s.target >= s.max - 4. * self.row_h()
            && self.rows.len() + 5 >= self.limit
            && self.limit < 2000
            && !self.busy.iter().any(|(_, f)| *f == self.folder)
        {
            self.run(Cmd::LoadMore);
        }
    }

    // -----------------------------------------------------------------
    // Keyboard
    // -----------------------------------------------------------------
    fn menu_key(&mut self, vk: u16) -> bool {
        let Some(m) = &mut self.menu else { return false };
        let n = m.items.len();
        let selectable = |i: usize, m: &Menu| m.items[i].cmd.is_some();
        match vk {
            VK_ESCAPE => {
                self.menu = None;
            }
            VK_DOWN | VK_UP => {
                let down = vk == VK_DOWN;
                let mut i = m.focus.unwrap_or(if down { n - 1 } else { 0 });
                for _ in 0..n {
                    i = if down { (i + 1) % n } else { (i + n - 1) % n };
                    if selectable(i, m) {
                        break;
                    }
                }
                m.focus = Some(i);
            }
            VK_RETURN | VK_SPACE => {
                if let Some(c) = m.focus.and_then(|i| m.items[i].cmd.clone()) {
                    self.menu = None;
                    self.run(c);
                } else {
                    return vk == VK_RETURN;
                }
            }
            _ => return false,
        }
        self.invalidate();
        true
    }
    /// Keys pressed while a native text field has focus. Returns true when handled.
    pub fn edit_key(&mut self, h: HWND, vk: u16) -> bool {
        if h == self.edits.body && ctrl() && vk == VK_K {
            self.run(Cmd::LinkDialog(false));
            return true;
        }
        if h == self.edits.body && self.menu.is_some() && matches!(vk, VK_DOWN | VK_UP | VK_RETURN | VK_ESCAPE) {
            return self.menu_key(vk);
        }
        let recipients = [self.edits.to, self.edits.cc, self.edits.bcc];
        if self.menu.is_some() && recipients.contains(&h) && matches!(vk, VK_DOWN | VK_UP | VK_RETURN | VK_ESCAPE) {
            if vk == VK_RETURN && self.menu.as_ref().is_some_and(|m| m.focus.is_none()) {
                if let Some(Menu { items, .. }) = &self.menu {
                    if let Some(c) = items.iter().find_map(|i| i.cmd.clone()) {
                        self.menu = None;
                        self.run(c);
                        return true;
                    }
                }
            }
            return self.menu_key(vk);
        }
        if self.menu.is_some() && vk == VK_ESCAPE {
            self.menu = None;
            self.invalidate();
            return true;
        }
        let compose: Vec<HWND> = self.compose_edits().to_vec();
        match vk {
            VK_RETURN if ctrl() && compose.contains(&h) => {
                self.run(Cmd::Send);
                true
            }
            VK_RETURN if h == self.edits.search => {
                unsafe { KillTimer(self.h, 3) };
                self.search_now();
                if !self.rows.is_empty() {
                    self.cursor = Some(0);
                    unsafe { SetFocus(self.h) };
                }
                true
            }
            VK_RETURN if h == self.edits.dialog => {
                if let Some(c) = self.dialog.as_ref().and_then(|d| d.buttons.iter().find(|b| b.2).map(|b| b.1.clone())) {
                    self.run(c)
                }
                true
            }
            VK_RETURN if self.edits.adv.contains(&h) => {
                self.run(Cmd::AdvSearch);
                true
            }
            VK_ESCAPE if self.edits.adv.contains(&h) && self.dialog.is_none() => {
                self.run(Cmd::CloseSearchOptions);
                unsafe { SetFocus(self.h) };
                true
            }
            VK_RETURN if self.edits.form.contains(&h) => {
                self.run(Cmd::Connect);
                true
            }
            VK_RETURN if compose.contains(&h) && h != self.edits.body => {
                self.focus_next(h, false);
                true
            }
            VK_ESCAPE => {
                if self.dialog.is_some() {
                    self.run(Cmd::CloseDialog);
                } else if h == self.edits.search {
                    if !txt(h).is_empty() {
                        self.run(Cmd::ClearSearch);
                    }
                    unsafe { SetFocus(self.h) };
                } else if self.edits.form.contains(&h) && !self.acc.is_empty() {
                    self.run(Cmd::CancelSetup);
                } else {
                    unsafe { SetFocus(self.h) };
                }
                true
            }
            VK_TAB if !ctrl() => {
                self.focus_next(h, shift());
                true
            }
            0x53 /* S */ if ctrl() && compose.contains(&h) => {
                self.run(Cmd::SaveDraft);
                true
            }
            _ => false,
        }
    }
    fn focus_next(&mut self, h: HWND, back: bool) {
        let mut order: Vec<HWND> = vec![];
        order.extend([self.edits.dialog]);
        order.extend(self.edits.adv);
        order.extend(self.edits.form);
        order.extend([self.edits.to, self.edits.cc, self.edits.bcc, self.edits.subject, self.edits.body]);
        order.push(self.edits.signature);
        order.push(self.edits.search);
        order.retain(|h| unsafe { IsWindowVisible(*h) != 0 });
        if order.is_empty() {
            return;
        }
        let i = order.iter().position(|x| *x == h).unwrap_or(0);
        let n = order.len();
        let next = order[if back { (i + n - 1) % n } else { (i + 1) % n }];
        unsafe {
            SetFocus(next);
        }
        send(next, 0xb1, 0, -1);
    }
    pub fn search_now(&mut self) {
        let q = txt(self.edits.search);
        if q != self.query {
            self.query = q;
            self.screen = Screen::Mail;
            if self.picked.is_some() && !self.split() {
                self.close_reader();
            }
            self.list_scroll.to(0., false);
            self.cursor = None;
            self.render();
            self.layout();
        }
    }
    pub fn key_down(&mut self, vk: u16) -> bool {
        if self.menu_key(vk) {
            return true;
        }
        if self.dialog.is_some() {
            match vk {
                VK_ESCAPE => self.run(Cmd::CloseDialog),
                VK_RETURN => {
                    if let Some(c) = self.dialog.as_ref().and_then(|d| d.buttons.iter().find(|b| b.2).map(|b| b.1.clone())) {
                        self.run(c)
                    }
                }
                _ => {}
            }
            return true;
        }
        if self.adv.is_some() && matches!(vk, VK_ESCAPE | VK_RETURN) {
            self.run(if vk == VK_RETURN { Cmd::AdvSearch } else { Cmd::CloseSearchOptions });
            return true;
        }
        let reading = self.picked.is_some();
        let ctl = ctrl();
        if ctl {
            match vk {
                0x41 /*A*/ => {
                    if reading && self.reader.page.is_some() && (!self.split() || self.reader.sel.is_some()) {
                        self.run(Cmd::SelectBody)
                    } else {
                        self.run(Cmd::SelectAll)
                    }
                }
                0x43 /*C*/ => self.run(Cmd::Copy),
                0x5A /*Z*/ => self.run(Cmd::Undo),
                0x4E /*N*/ => self.run(Cmd::Compose),
                0x52 /*R*/ => self.run(if shift() { Cmd::ReplyAll } else { Cmd::Reply }),
                0x46 /*F*/ => self.run(if shift() { Cmd::Forward } else { Cmd::FocusSearch }),
                0xBC /*,*/ => self.run(Cmd::Settings),
                0xBB | VK_ADD => self.run(Cmd::ZoomIn),
                0xBD | VK_SUBTRACT => self.run(Cmd::ZoomOut),
                0x30 | VK_NUMPAD0 => self.run(Cmd::ZoomReset),
                0x31..=0x39 => {
                    let i = (vk - 0x31) as usize;
                    if i < self.acc.len() {
                        self.run(Cmd::Account(Some(i)))
                    }
                }
                _ => return false,
            }
            return true;
        }
        match vk {
            VK_ESCAPE => {
                if self.reader.sel.is_some() {
                    self.reader.sel = None;
                    self.invalidate();
                } else if !self.marked.is_empty() {
                    self.run(Cmd::SelectNone)
                } else {
                    self.run(Cmd::Back)
                }
            }
            VK_F5 => self.run(Cmd::Sync),
            VK_DELETE => self.run(if self.marked.is_empty() { Cmd::Delete } else { Cmd::Bulk(8) }),
            VK_RETURN => {
                if let (Some(i), Screen::Mail) = (self.cursor, self.screen) {
                    if !reading || self.split() {
                        self.run(Cmd::Open(i))
                    }
                }
            }
            VK_DOWN | VK_UP => {
                let down = vk == VK_DOWN;
                if reading && !self.split() {
                    self.reader.scroll.by(if down { 48. } else { -48. });
                    self.animate();
                } else {
                    self.move_cursor(if down { 1 } else { -1 }, self.split() && reading);
                }
            }
            VK_NEXT | VK_PRIOR | VK_SPACE | VK_HOME | VK_END => {
                let (area, page) = if reading {
                    (Area::Reader, self.reader.scroll.view)
                } else if self.screen == Screen::Settings {
                    (Area::Page, self.settings_scroll.view)
                } else {
                    (Area::List, self.list_scroll.view)
                };
                let page = (page - 48.).max(48.);
                if let Some(s) = self.scroll_of(area) {
                    match vk {
                        VK_HOME => s.to(0., true),
                        VK_END => s.to(s.max, true),
                        VK_PRIOR => s.by(-page),
                        VK_SPACE if shift() => s.by(-page),
                        _ => s.by(page),
                    }
                }
                self.animate();
                if area == Area::List {
                    self.maybe_load_more();
                }
            }
            VK_LEFT if alt() => self.run(Cmd::Back),
            _ => return false,
        }
        true
    }
    fn move_cursor(&mut self, d: i32, open: bool) {
        if self.rows.is_empty() || self.screen != Screen::Mail {
            return;
        }
        let n = self.rows.len() as i32;
        let cur = self
            .picked
            .as_ref()
            .and_then(|p| self.rows.iter().position(|m| m.owner == p.owner && m.id == p.id))
            .or(self.cursor);
        let next = match cur {
            None => 0,
            Some(c) => (c as i32 + d).clamp(0, n - 1) as usize,
        };
        if open {
            self.open(next)
        } else {
            self.cursor = Some(next);
            self.ensure_visible(next);
            if next + 6 >= self.rows.len() {
                self.maybe_load_more()
            }
        }
        self.invalidate();
    }
    pub fn char_key(&mut self, ch: char) -> bool {
        if self.dialog.is_some() || self.menu.is_some() || ctrl() || alt() {
            return false;
        }
        if self.screen != Screen::Mail && !matches!(ch, '/' | '?') && !ch.eq_ignore_ascii_case(&'c') {
            return false;
        }
        let up = ch.to_ascii_uppercase();
        if up.is_ascii_uppercase() {
            if let Some(id) = self.lib.letter(up as u8) {
                let target_row = self.cursor;
                let cmd = match id {
                    10 => Cmd::Compose,
                    13 => Cmd::Reply,
                    57 => Cmd::ReplyAll,
                    56 => Cmd::Forward,
                    77 => match (&self.picked, target_row) {
                        (None, Some(i)) => Cmd::StarRow(i),
                        _ => Cmd::Star,
                    },
                    91 => Cmd::ToggleRead,
                    92 => Cmd::SnoozeMenu,
                    93 => Cmd::MoveMenu,
                    94 => Cmd::Archive,
                    95 => {
                        if self.picked.is_some() {
                            Cmd::Next
                        } else {
                            self.move_cursor(1, false);
                            return true;
                        }
                    }
                    96 => {
                        if self.picked.is_some() {
                            Cmd::Prev
                        } else {
                            self.move_cursor(-1, false);
                            return true;
                        }
                    }
                    _ => return false,
                };
                if matches!(cmd, Cmd::SnoozeMenu | Cmd::MoveMenu) {
                    self.mouse = self.keyboard_anchor();
                }
                self.run(cmd);
                return true;
            }
        }
        match ch {
            '#' => self.run(if self.marked.is_empty() { Cmd::Delete } else { Cmd::Bulk(8) }),
            '!' => self.run(Cmd::Junk),
            '/' => self.run(Cmd::FocusSearch),
            '?' => self.run(Cmd::Help),
            'x' | 'X' => {
                if let Some(i) = self.cursor {
                    self.run(Cmd::Check(i))
                }
            }
            'z' | 'Z' => self.run(Cmd::Undo),
            'o' | 'O' => {
                if let Some(i) = self.cursor {
                    self.run(Cmd::Open(i))
                }
            }
            'l' | 'L' => {
                self.mouse = self.keyboard_anchor();
                self.run(Cmd::LabelMenu)
            }
            _ => return false,
        }
        true
    }
    /// Point used to anchor menus opened from the keyboard.
    fn keyboard_anchor(&self) -> (f32, f32) {
        match self.panes() {
            (_, Some(r)) if self.picked.is_some() => (r.x + 200., r.y + 24.),
            (Some(l), _) => {
                let y = self.cursor.map_or(l.y + 120., |i| l.y + 92. + i as f32 * self.row_h() - self.list_scroll.pos);
                (l.r() - 200., y.clamp(l.y + 92., l.b() - 40.))
            }
            _ => (self.w / 2., self.hgt / 2.),
        }
    }

    // -----------------------------------------------------------------
    // Menu popup window
    // -----------------------------------------------------------------
    pub fn sync_popup(&mut self) {
        if self.popup.is_null() {
            return;
        }
        match self.menu_geometry() {
            Some(r) => unsafe {
                let mut pt = POINT {
                    x: self.px(r.x),
                    y: self.px(r.y),
                };
                ClientToScreen(self.h, &mut pt);
                SetWindowPos(
                    self.popup,
                    HWND_TOPMOST,
                    pt.x,
                    pt.y,
                    self.px(r.w),
                    self.px(r.h),
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                let (width, height) = (self.px(r.w) as u32, self.px(r.h) as u32);
                if self.popup_canvas.as_ref().is_some_and(|c| c.resize(width, height).is_err()) {
                    self.popup_canvas = None;
                }
                InvalidateRect(self.popup, null(), 0);
            },
            None => unsafe {
                if IsWindowVisible(self.popup) != 0 {
                    ShowWindow(self.popup, SW_HIDE);
                }
                self.menu_hits.clear();
            },
        }
    }
    pub fn paint_popup(&mut self) {
        let Some(r) = self.menu_geometry() else { return };
        if self.popup_canvas.is_none() {
            self.popup_canvas = Canvas::for_window(self.popup, self.px(r.w) as u32, self.px(r.h) as u32).ok();
            if let Some(c) = &self.popup_canvas {
                c.set_dpi(96. * self.scale);
            }
        }
        let Some(c) = self.popup_canvas.take() else { return };
        c.begin();
        c.transform(1., -r.x, -r.y);
        let hits = self.draw_menu(&c);
        c.identity();
        if c.end().is_ok() {
            self.popup_canvas = Some(c);
        }
        self.menu_hits = hits;
    }
    /// Draw the menu onto any canvas whose coordinates match the main window.
    pub fn draw_menu(&mut self, c: &Canvas) -> Vec<(Rect, Hit)> {
        let mut p = P {
            c,
            f: &self.fonts,
            t: self.theme(),
            lang: self.lib.language,
            hits: vec![],
            tips: vec![],
            hover: self.hover.clone(),
            pressed: None,
            mouse: self.mouse,
            limits: vec![],
            page_geo: None,
            menu_rect: None,
            area: None,
        };
        self.paint_menu(&mut p);
        let P { hits, limits, .. } = p;
        for (_, max, view) in limits {
            if let Some(m) = &mut self.menu {
                m.scroll.limit(max, view)
            }
        }
        hits
    }
    pub fn popup_mouse(&mut self, msg: u32, x: f32, y: f32) {
        let Some(r) = self.menu_geometry() else { return };
        let (mx, my) = (x + r.x, y + r.y);
        self.mouse = (mx, my);
        let hit = self.menu_hit(mx, my).flatten();
        match msg {
            WM_MOUSEMOVE => {
                if hit != self.hover {
                    self.hover = hit;
                    if let Some(m) = &mut self.menu {
                        m.focus = None;
                    }
                    unsafe { InvalidateRect(self.popup, null(), 0) };
                }
                if !self.smoke {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.popup,
                        dwHoverTime: 0,
                    };
                    unsafe { TrackMouseEvent(&mut t) };
                }
            }
            WM_LBUTTONUP => {
                if let Some(Hit::Cmd(c)) = hit {
                    self.hover = None;
                    let keep = matches!(c, Cmd::FormatMenu | Cmd::AppearanceMenu(_) | Cmd::EmojiMenu | Cmd::MoreTools(_) | Cmd::SendLaterMenu | Cmd::FromMenu | Cmd::HistoryMenu | Cmd::KeyMenu(_));
                    if !keep {
                        self.menu = None;
                    }
                    let suggestion = matches!(c, Cmd::Suggest(_));
                    self.run(c);
                    if let Some(i) = self.suggest_focus().filter(|_| suggestion && !self.smoke) {
                        unsafe { SetFocus(i) };
                    }
                }
            }
            _ => {}
        }
    }
    fn suggest_focus(&self) -> Option<HWND> {
        let c = self.compose.as_ref()?;
        Some([self.edits.to, self.edits.cc, self.edits.bcc][c.field.clamp(0, 2) as usize])
    }
    /// Show address suggestions under the recipient field being edited.
    pub fn show_suggestions(&mut self, field: i32) {
        self.suggest(field);
        let list = self.compose.as_ref().map(|c| c.suggestions.clone()).unwrap_or_default();
        let Some(parts) = self.compose_parts() else { return };
        let r = parts[1 + field.clamp(0, 2) as usize];
        if list.is_empty() || r.h <= 0. {
            if self.menu.as_ref().is_some_and(|m| m.items.iter().all(|i| matches!(i.cmd, Some(Cmd::Suggest(_))))) {
                self.menu = None;
                self.invalidate();
            }
            return;
        }
        let items = list
            .into_iter()
            .map(|s| item(s.clone(), Some(icon::PERSON), Cmd::Suggest(s)))
            .collect();
        self.menu = Some(Menu {
            anchor: Rect::new(r.x + 36., r.y + 4., (r.w - 36.).min(420.), r.h - 8.),
            items,
            width: (r.w - 36.).min(420.),
            focus: Some(0),
            scroll: Scroll::default(),
            up: false,
        });
        self.invalidate();
    }

    // -----------------------------------------------------------------
    // Window messages
    // -----------------------------------------------------------------
    pub fn sync_client_geometry(&mut self) -> Option<(u32, u32)> {
        let mut rc = RECT::default();
        let dpi = unsafe {
            if IsIconic(self.h) != 0 || GetClientRect(self.h, &mut rc) == 0 || rc.right <= 0 || rc.bottom <= 0 {
                return None;
            }
            GetDpiForWindow(self.h)
        };
        let size = (rc.right as u32, rc.bottom as u32);
        self.update_client_geometry(size.0, size.1, dpi);
        Some(size)
    }
    pub fn update_client_geometry(&mut self, wpx: u32, hpx: u32, dpi: u32) {
        let scale = if dpi == 0 { self.scale } else { dpi as f32 / 96. };
        let (w, hgt) = (wpx as f32 / scale, hpx as f32 / scale);
        if self.canvas.as_ref().is_some_and(|c| c.resize(wpx, hpx).is_err()) {
            self.canvas = None;
        }
        let dpi_changed = self.scale != scale;
        if !dpi_changed && self.w == w && self.hgt == hgt {
            return;
        }
        if dpi_changed {
            self.scale = scale;
            if let Some(c) = &self.canvas {
                c.set_dpi(96. * scale);
            }
            self.popup_canvas = None;
            self.make_fonts();
        }
        self.w = w;
        self.hgt = hgt;
        self.menu = None;
        self.tip = None;
        self.request_layout();
        self.layout();
    }
    pub fn make_fonts(&mut self) {
        unsafe {
            DeleteObject(self.edit_font.0 as _);
            DeleteObject(self.edit_font.1 as _);
            let face = wide_of("Segoe UI");
            let mk = |size: f32| {
                CreateFontW(
                    -((size * self.scale).round() as i32),
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    0,
                    0,
                    CLEARTYPE_QUALITY as u32,
                    0,
                    face.as_ptr(),
                )
            };
            self.edit_font = (mk(14.), mk(16.));
        }
        let all = [
            self.edits.to,
            self.edits.cc,
            self.edits.bcc,
            self.edits.subject,
            self.edits.signature,
            self.edits.dialog,
        ];
        for h in all.into_iter().chain(self.edits.form).chain(self.edits.adv) {
            send(h, WM_SETFONT, self.edit_font.0 as usize, 1);
        }
        send(self.edits.search, WM_SETFONT, self.edit_font.1 as usize, 1);
        send(self.edits.body, WM_SETFONT, self.edit_font.0 as usize, 1);
        // RichEdit default char format follows WM_SETFONT; keep margins comfortable
        let m = self.px(4.) as isize;
        for h in [self.edits.to, self.edits.cc, self.edits.bcc, self.edits.subject, self.edits.search] {
            send(h, 0xd3, 3, m | (m << 16));
        }
        self.layout();
    }
    /// Publish the colours used by native fields (read without borrowing the app).
    pub fn publish_colors(&self) {
        let t = self.theme();
        let compose = self.compose_edits();
        EDIT_STYLE.with(|e| {
            e.set(EditStyle {
                text: t.text.colorref(),
                field: (t.field.colorref(), self.brushes.0),
                search: (t.search.colorref(), self.brushes.1),
                surface: (t.surface.colorref(), self.brushes.2),
                search_h: self.edits.search,
                compose,
                search_focus: self.search_focus,
            })
        });
    }
    pub fn command(&mut self, id: i32, code: u32, ctl: HWND) {
        const EN_SETFOCUS: u32 = 0x100;
        const EN_KILLFOCUS: u32 = 0x200;
        const EN_CHANGE: u32 = 0x300;
        match (id, code) {
            (ID_SEARCH, EN_CHANGE) => {
                if !self.smoke {
                    unsafe { SetTimer(self.h, 3, 220, None) };
                }
                self.layout();
            }
            (ID_SEARCH, EN_SETFOCUS) => {
                self.search_focus = true;
                self.menu = None;
                unsafe { InvalidateRect(ctl, null(), 1) };
                self.invalidate()
            }
            (ID_SEARCH, EN_KILLFOCUS) => {
                self.search_focus = false;
                unsafe { InvalidateRect(ctl, null(), 1) };
                self.invalidate()
            }
            (ID_TO | ID_CC | ID_BCC, EN_CHANGE) => {
                self.touch_draft();
                if unsafe { GetFocus() } == ctl {
                    self.show_suggestions(id - ID_TO)
                }
            }
            (ID_TO | ID_CC | ID_BCC, EN_KILLFOCUS) => {
                if self.menu.as_ref().is_some_and(|m| m.items.iter().all(|i| matches!(i.cmd, Some(Cmd::Suggest(_))))) {
                    // allow a click on the popup to land first
                    if !self.smoke {
                        unsafe { SetTimer(self.h, 5, 200, None) };
                    }
                }
            }
            (ID_SUBJECT | ID_BODY, EN_CHANGE) => {
                self.touch_draft();
                if id == ID_SUBJECT {
                    self.invalidate()
                }
            }
            (ID_FORM..=114, EN_SETFOCUS | EN_KILLFOCUS) | (ID_SIGNATURE | ID_DIALOG | ID_ADV..=133, EN_SETFOCUS | EN_KILLFOCUS) => {
                self.invalidate()
            }
            _ => {}
        }
    }
    pub fn timer(&mut self, id: usize) {
        match id {
            1 => self.tick(),
            7 => {
                self.tray_add();
                if self.tray {
                    unsafe { KillTimer(self.h, 7) };
                }
            }
            2 => self.tick_animation(),
            3 => {
                unsafe { KillTimer(self.h, 3) };
                self.search_now();
            }
            4 => self.show_tip(),
            5 => {
                unsafe { KillTimer(self.h, 5) };
                let f = self.focused();
                if !f.is_some_and(|f| [self.edits.to, self.edits.cc, self.edits.bcc].contains(&f))
                    && self.menu.as_ref().is_some_and(|m| m.items.iter().all(|i| matches!(i.cmd, Some(Cmd::Suggest(_)))))
                {
                    self.menu = None;
                    self.invalidate();
                }
            }
            6 => self.poll_page(),
            _ => {}
        }
    }
    pub fn tray_add(&mut self) {
        if self.smoke || self.tray {
            return;
        }
        unsafe {
            let mut d: NOTIFYICONDATAW = std::mem::zeroed();
            d.cbSize = std::mem::size_of_val(&d) as _;
            d.hWnd = self.h;
            d.uID = 1;
            d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            d.uCallbackMessage = TRAY_MSG;
            d.hIcon = LoadImageW(
                windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()),
                1 as _,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            ) as _;
            for (i, c) in "RustMail".encode_utf16().enumerate() {
                d.szTip[i] = c;
            }
            self.tray = Shell_NotifyIconW(NIM_ADD, &d) != 0;
        }
    }
    pub fn tray_remove(&mut self) {
        if !self.tray {
            return;
        }
        unsafe {
            let mut d: NOTIFYICONDATAW = std::mem::zeroed();
            d.cbSize = std::mem::size_of_val(&d) as _;
            d.hWnd = self.h;
            d.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &d);
        }
        self.tray = false;
    }
    pub fn restore(&mut self) {
        unsafe {
            if IsIconic(self.h) != 0 {
                ShowWindow(self.h, SW_RESTORE);
            } else if IsWindowVisible(self.h) == 0 {
                ShowWindow(self.h, SW_SHOW);
            }
            SetForegroundWindow(self.h);
        }
        // ShowWindow can send WM_SIZE while the app is already borrowed.
        self.sync_client_geometry();
        self.invalidate();
    }
    pub fn tray_menu(&mut self) {
        unsafe {
            let m = CreatePopupMenu();
            let entries = [(1, self.tr("Open RustMail")), (2, self.tr("Check for new mail")), (3, self.tr("Compose")), (0, ""), (4, self.tr("Quit"))];
            for (id, label) in entries {
                if id == 0 {
                    AppendMenuW(m, MF_SEPARATOR, 0, null());
                } else {
                    let w = wide_of(label);
                    AppendMenuW(m, MF_STRING, id, w.as_ptr());
                }
            }
            SetMenuDefaultItem(m, 1, 0);
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.h);
            let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, 0, self.h, null());
            DestroyMenu(m);
            match id {
                1 => self.restore(),
                2 => self.run(Cmd::Sync),
                3 => {
                    self.restore();
                    self.run(Cmd::Compose)
                }
                4 => self.run(Cmd::Quit),
                _ => {}
            }
        }
    }
    /// WM_CLOSE: hide to the notification area, or shut down.
    pub fn close(&mut self) -> bool {
        if !self.quitting && !self.lib.exit_on_close && self.tray {
            self.menu = None;
            self.flush_pending(true);
            let _ = self.persist();
            unsafe { ShowWindow(self.h, SW_HIDE) };
            return false;
        }
        if self.compose.is_some() {
            let _ = self.compose_cmd(Cmd::SaveDraft);
        }
        self.flush_pending(true);
        self.dirty = true;
        let _ = self.persist();
        for f in self.stop.values() {
            f.store(true, Ordering::Relaxed)
        }
        if let Some(f) = &self.history_stop {
            f.store(true, Ordering::Relaxed)
        }
        self.tray_remove();
        true
    }
}

#[derive(Clone, Copy)]
pub struct EditStyle {
    text: u32,
    field: (u32, HBRUSH),
    search: (u32, HBRUSH),
    surface: (u32, HBRUSH),
    search_h: HWND,
    compose: [HWND; 5],
    search_focus: bool,
}
thread_local! {
    static EDIT_STYLE: std::cell::Cell<EditStyle> = const { std::cell::Cell::new(EditStyle {
        text: 0,
        field: (0xffffff, null_mut()),
        search: (0xffffff, null_mut()),
        surface: (0xffffff, null_mut()),
        search_h: null_mut(),
        compose: [null_mut(); 5],
        search_focus: false,
    }) };
}
fn color_edit(dc: HDC, ctl: HWND) -> isize {
    let e = EDIT_STYLE.with(|e| e.get());
    let (color, brush) = if ctl == e.search_h {
        if e.search_focus { e.field } else { e.search }
    } else if e.compose.contains(&ctl) {
        e.surface
    } else {
        e.field
    };
    unsafe {
        SetTextColor(dc, e.text);
        SetBkColor(dc, color);
        if brush.is_null() {
            GetStockObject(WHITE_BRUSH) as isize
        } else {
            brush as isize
        }
    }
}

/// Select the word around a caret.
fn word(page: &Page, c: Caret) -> (Caret, Caret) {
    let (a, b) = page.word_at(c);
    let text = page.selected_text(a, b);
    let u: Vec<u16> = text.encode_utf16().collect();
    if u.is_empty() {
        return (a, b);
    }
    let is_word = |ch: u16| char::from_u32(ch as u32).is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '\'');
    let i = (c.ch as usize).min(u.len().saturating_sub(1));
    if !is_word(u[i]) {
        return (Caret { op: c.op, ch: i as u32 }, Caret { op: c.op, ch: i as u32 + 1 });
    }
    let mut s = i;
    while s > 0 && is_word(u[s - 1]) {
        s -= 1
    }
    let mut e = i;
    while e < u.len() && is_word(u[e]) {
        e += 1
    }
    (Caret { op: c.op, ch: s as u32 }, Caret { op: c.op, ch: e as u32 })
}

fn lparam_point(l: LPARAM, scale: f32) -> (f32, f32) {
    let x = (l & 0xffff) as i16 as f32;
    let y = ((l >> 16) & 0xffff) as i16 as f32;
    (x / scale, y / scale)
}

pub unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let r = match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(h, &mut ps);
            with_app(|a| {
                a.paint();
                a.sync_popup();
            });
            EndPaint(h, &ps);
            Some(0)
        }
        WM_ERASEBKGND => Some(1),
        WM_SIZE => {
            if wp != SIZE_MINIMIZED as WPARAM {
                with_app(|a| a.sync_client_geometry());
            }
            Some(0)
        }
        WM_GETMINMAXINFO => {
            let i = &mut *(lp as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(h).max(96) as i32;
            i.ptMinTrackSize = POINT {
                x: 520 * dpi / 96,
                y: 420 * dpi / 96,
            };
            Some(0)
        }
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            with_app(|a| a.sync_client_geometry());
            Some(0)
        }
        WM_SETCURSOR if wp as HWND == h && (lp & 0xffff) as u32 == HTCLIENT => {
            let c = with_app(|a| a.cursor()).unwrap_or(IDC_ARROW);
            SetCursor(LoadCursorW(null_mut(), c));
            Some(1)
        }
        WM_MOUSEMOVE => {
            with_app(|a| {
                let (x, y) = lparam_point(lp, a.scale);
                a.mouse_move(x, y)
            });
            Some(0)
        }
        WM_MOUSELEAVE => {
            with_app(|a| a.mouse_leave());
            Some(0)
        }
        WM_LBUTTONDOWN => {
            with_app(|a| {
                let (x, y) = lparam_point(lp, a.scale);
                a.mouse_down(x, y)
            });
            Some(0)
        }
        WM_LBUTTONDBLCLK => {
            with_app(|a| {
                let (x, y) = lparam_point(lp, a.scale);
                a.double_click(x, y)
            });
            Some(0)
        }
        WM_LBUTTONUP => {
            with_app(|a| {
                let (x, y) = lparam_point(lp, a.scale);
                a.mouse_up(x, y)
            });
            Some(0)
        }
        WM_RBUTTONUP => {
            with_app(|a| {
                let (x, y) = lparam_point(lp, a.scale);
                a.right_click(x, y)
            });
            Some(0)
        }
        WM_MBUTTONUP => {
            with_app(|a| {
                let (x, y) = lparam_point(lp, a.scale);
                if let Some(u) = a.link_at(x, y) {
                    a.run(Cmd::OpenLink(u))
                }
            });
            Some(0)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let delta = ((wp >> 16) & 0xffff) as i16 as f32;
            let mut pt = POINT {
                x: (lp & 0xffff) as i16 as i32,
                y: ((lp >> 16) & 0xffff) as i16 as i32,
            };
            ScreenToClient(h, &mut pt);
            with_app(|a| a.wheel(pt.x as f32 / a.scale, pt.y as f32 / a.scale, delta, m == WM_MOUSEHWHEEL));
            Some(0)
        }
        WM_CAPTURECHANGED => {
            with_app(|a| {
                a.drag = None;
                a.reader.dragging = false;
            });
            None
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let handled = with_app(|a| a.key_down(wp as u16)).unwrap_or(false);
            if handled {
                Some(0)
            } else {
                None
            }
        }
        WM_CHAR => {
            let ch = char::from_u32(wp as u32).unwrap_or('\0');
            with_app(|a| a.char_key(ch));
            Some(0)
        }
        WM_COMMAND => {
            let id = (wp & 0xffff) as i32;
            let code = ((wp >> 16) & 0xffff) as u32;
            with_app(|a| a.command(id, code, lp as HWND));
            Some(0)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => Some(color_edit(wp as HDC, lp as HWND)),
        WM_PARENTNOTIFY if (wp & 0xffff) as u32 == WM_LBUTTONDOWN => {
            with_app(|a| {
                if a.menu.as_ref().is_some_and(|m| !m.items.iter().all(|i| matches!(i.cmd, Some(Cmd::Suggest(_))))) {
                    a.menu = None;
                    a.invalidate();
                }
            });
            None
        }
        WM_TIMER => {
            with_app(|a| a.timer(wp));
            Some(0)
        }
        WM_ACTIVATE => {
            if (wp & 0xffff) as u32 == 0 {
                with_app(|a| {
                    if a.menu.is_some() {
                        a.menu = None;
                        a.invalidate();
                    }
                    a.tip = None;
                });
            }
            None
        }
        WM_MOVE | WM_ENTERSIZEMOVE => {
            with_app(|a| {
                if a.menu.is_some() {
                    a.menu = None;
                    a.invalidate()
                }
            });
            None
        }
        WM_DROPFILES => {
            let drop = wp as HDROP;
            let n = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
            let mut files = vec![];
            for i in 0..n {
                let len = DragQueryFileW(drop, i, null_mut(), 0);
                let mut b = vec![0u16; len as usize + 1];
                DragQueryFileW(drop, i, b.as_mut_ptr(), b.len() as u32);
                files.push(PathBuf::from(String::from_utf16_lossy(&b[..len as usize])));
            }
            DragFinish(drop);
            with_app(|a| {
                if let Err(e) = a.drop_files(files) {
                    a.say(a.tr(&e.to_string()))
                }
            });
            Some(0)
        }
        READY_MAIL => {
            with_app(|a| a.events());
            Some(0)
        }
        alerts::ACTIVATED => {
            match alerts::take_activation() {
                Some(key) => with_app(|a| a.activated(&key)),
                None => with_app(|a| a.restore()),
            };
            Some(0)
        }
        TRAY_MSG => {
            match (lp & 0xffff) as u32 {
                WM_LBUTTONUP | NIN_SELECT | NIN_KEYSELECT => {
                    with_app(|a| a.restore());
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    with_app(|a| a.tray_menu());
                }
                _ => {}
            }
            Some(0)
        }
        WM_CLOSE => {
            let destroy = with_app(|a| a.close()).unwrap_or(true);
            if destroy {
                DestroyWindow(h);
            }
            Some(0)
        }
        WM_QUERYENDSESSION => {
            with_app(|a| {
                a.quitting = true;
                a.close();
            });
            Some(1)
        }
        WM_DESTROY => {
            with_app(|a| a.tray_remove());
            PostQuitMessage(0);
            Some(0)
        }
        _ => None,
    };
    match r {
        Some(v) => v,
        None => DefWindowProcW(h, m, wp, lp),
    }
}

pub unsafe extern "system" fn popup_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(h, &mut ps);
            with_app(|a| a.paint_popup());
            EndPaint(h, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            1
        }
        WM_MOUSEMOVE | WM_LBUTTONUP => {
            with_app(|a| {
                let (x, y) = lparam_point(lp, a.scale);
                a.popup_mouse(m, x, y)
            });
            0
        }
        WM_MOUSELEAVE => {
            with_app(|a| {
                a.hover = None;
                unsafe { InvalidateRect(a.popup, null(), 0) };
            });
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
