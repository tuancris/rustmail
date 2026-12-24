//! Application state and mail logic. Painting lives in `paint`, input in `input`.
use crate::gfx::{Canvas, Color, Fonts, Rect};
use crate::html::{Caret, Page};
use crate::theme::{self, Theme};
use crate::*;
use std::time::Instant;

pub mod actions;
pub mod compose;
pub mod input;
pub mod paint;
pub mod settings;

pub const TOP: f32 = 64.;
pub const NAV_W: f32 = 256.;
pub const NAV_SMALL: f32 = 72.;
pub const ROW: f32 = 40.;
pub const CARD: f32 = 76.;

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    None,
    Compose,
    FocusSearch,
    ClearSearch,
    Sync,
    Folder(usize),
    View(usize),
    Account(Option<usize>),
    Label(Option<String>),
    Unread(bool),
    Open(usize),
    Back,
    Reply,
    ReplyAll,
    Forward,
    Archive,
    Delete,
    Junk,
    ToggleRead,
    MarkRead(bool),
    Star,
    StarRow(usize),
    SnoozeMenu,
    Snooze(i64),
    RemindMenu,
    Remind(i64),
    MoveMenu,
    MoveTo(usize),
    LabelMenu,
    ToggleLabel(String),
    NewLabel,
    CreateLabel,
    DeleteLabel(String),
    DeleteLabelNow(String),
    BlockSender,
    BlockNow,
    MoreMenu,
    FromSender,
    SaveText,
    ShowCode,
    CopyText(String),
    Prev,
    Next,
    Settings,
    SettingsTab(usize),
    SetLanguage(language::Language),
    AddAccount,
    ToggleTheme,
    ToggleNav,
    ToggleSplit,
    ToggleGrouped,
    ToggleCompact,
    ToggleImages,
    ToggleTray,
    TogglePreviews,
    TogglePrivate,
    PrivateNow,
    Outbox,
    OpenDraft(u64),
    Undo,
    UndoSend,
    Help,
    SearchOptions,
    CloseSearchOptions,
    AdvWithinMenu,
    AdvWithin(usize),
    AdvFlag(u8),
    AdvSearch,
    AdvClear,
    SelectAll,
    SelectNone,
    SelectRead,
    SelectUnread,
    SelectMenu,
    Check(usize),
    Bulk(usize),
    BulkNow(usize),
    AskPurge(Mail),
    Purge(Vec<Mail>),
    LoadMore,
    Details,
    OpenLink(String),
    CopyLink(String),
    SaveFile(usize),
    OpenFile(usize),
    ShowImages,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Copy,
    SelectBody,
    RowMenu(usize),
    RowAct(usize, Box<Cmd>),
    AccountMenu,
    Conversation(usize),
    // compose
    Send,
    SendLaterMenu,
    SendLater(i64),
    SaveDraft,
    Discard,
    DiscardNow,
    CloseCompose,
    Attach,
    RemoveFile(usize),
    FormatMenu,
    AppearanceMenu(bool),
    Appearance(bool,usize),
    EmojiMenu,
    MoreTools(usize),
    LinkDialog(bool),
    InsertLink(bool),
    Photo,
    Signature,
    InsertText(&'static str),
    Strike,
    ClearStyle,
    EditUndo(bool),
    Bold,
    Italic,
    Underline,
    FromMenu,
    From(usize),
    ShowCc,
    ShowBcc,
    ComposeMax,
    ComposeMin,
    Suggest(String),
    // accounts and settings
    Provider(usize),
    Connect,
    CancelSetup,
    RevealSecret,
    CopyDeviceCode,
    OpenDeviceLogin,
    GoogleAppPassword,
    GoogleTwoStep,
    AccountAlerts(usize),
    RemoveAccount(usize),
    RemoveAccountNow(String),
    SaveSignature(usize),
    DefaultFrom(usize),
    TestNotice,
    HistoryMenu,
    History(usize, usize),
    HistoryNow(usize, usize),
    StopHistory,
    KeyMenu(usize),
    BindKey(usize, u8),
    ResetKeys,
    Quit,
    Restore,
    CloseMenu,
    CloseDialog,
    DismissSnack,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Cmd(Cmd),
    Row(usize),
    Body,
    Thumb(Area),
    Block,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Nav,
    List,
    Reader,
    Page,
    Menu,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Mail,
    Settings,
    Setup,
}

#[derive(Default, Clone, Copy)]
pub struct Scroll {
    pub pos: f32,
    pub target: f32,
    pub max: f32,
    pub view: f32,
}
impl Scroll {
    pub fn by(&mut self, d: f32) {
        self.target = (self.target + d).clamp(0., self.max.max(0.));
    }
    pub fn to(&mut self, v: f32, animate: bool) {
        self.target = v.clamp(0., self.max.max(0.));
        if !animate {
            self.pos = self.target
        }
    }
    pub fn limit(&mut self, max: f32, view: f32) {
        self.max = max.max(0.);
        self.view = view;
        self.target = self.target.clamp(0., self.max);
        self.pos = self.pos.clamp(0., self.max);
    }
    /// Returns true while still animating.
    pub fn step(&mut self) -> bool {
        let d = self.target - self.pos;
        if d.abs() < 0.5 {
            self.pos = self.target;
            return false;
        }
        self.pos += d * 0.28;
        true
    }
}

pub struct MenuItem {
    pub label: String,
    pub icon: Option<char>,
    pub hint: String,
    pub cmd: Option<Cmd>,
    pub checked: bool,
    pub danger: bool,
}
pub fn item(label: impl Into<String>, icon: Option<char>, cmd: Cmd) -> MenuItem {
    MenuItem {
        label: label.into(),
        icon,
        hint: String::new(),
        cmd: Some(cmd),
        checked: false,
        danger: false,
    }
}
pub fn sep() -> MenuItem {
    MenuItem {
        label: String::new(),
        icon: None,
        hint: String::new(),
        cmd: None,
        checked: false,
        danger: false,
    }
}
pub fn header(s: &str) -> MenuItem {
    MenuItem {
        label: s.into(),
        ..sep()
    }
}
impl MenuItem {
    pub fn hint(mut self, s: impl Into<String>) -> Self {
        self.hint = s.into();
        self
    }
    pub fn checked(mut self, c: bool) -> Self {
        self.checked = c;
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}
pub struct Menu {
    pub anchor: Rect,
    pub items: Vec<MenuItem>,
    pub width: f32,
    pub focus: Option<usize>,
    pub scroll: Scroll,
    pub up: bool,
}
pub struct Dialog {
    pub title: String,
    pub body: String,
    pub buttons: Vec<(String, Cmd, bool)>,
    pub input: bool,
    /// Titled tables of (keys, description), painted as aligned columns.
    pub sections: Vec<(String, Vec<(String, String)>)>,
}
pub struct Snack {
    pub text: String,
    pub action: Option<(String, Cmd)>,
    pub until: Instant,
}

pub struct Reader {
    pub gen: u64,
    pub page: Option<Page>,
    pub laid: f32,
    pub waiting: bool,
    pub scroll: Scroll,
    pub zoom: f32,
    pub sel: Option<(Caret, Caret)>,
    pub anchor: Option<Caret>,
    pub dragging: bool,
    pub hover_link: Option<String>,
    pub details: bool,
    pub plain: String,
    pub code: Option<String>,
    pub fetching: bool,
    pub blocked: usize,
    pub show_images: bool,
    pub page_rect: Rect,
    pub page_scale: f32,
    pub body_top: f32,
}
impl Default for Reader {
    fn default() -> Self {
        Self {
            gen: 0,
            page: None,
            laid: 0.,
            waiting: false,
            scroll: Scroll::default(),
            zoom: 1.,
            sel: None,
            anchor: None,
            dragging: false,
            hover_link: None,
            details: false,
            plain: String::new(),
            code: None,
            fetching: false,
            blocked: 0,
            show_images: false,
            page_rect: Rect::default(),
            page_scale: 1.,
            body_top: 0.,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    New,
    Reply,
    ReplyAll,
    Forward,
    Draft,
}
pub struct Compose {
    pub kind: Kind,
    pub from: String,
    pub files: Vec<FilePart>,
    pub cc: bool,
    pub bcc: bool,
    pub max: bool,
    pub min: bool,
    pub suggestions: Vec<String>,
    pub field: i32,
}

pub struct Edits {
    pub search: HWND,
    pub to: HWND,
    pub cc: HWND,
    pub bcc: HWND,
    pub subject: HWND,
    pub body: HWND,
    pub form: [HWND; 5],
    pub signature: HWND,
    pub dialog: HWND,
    /// Advanced search: from, subject, has words, doesn't have.
    pub adv: [HWND; 4],
}

#[derive(Default)]
pub struct Recent {
    pub entries: std::collections::VecDeque<(ReadKey, Body, Instant)>,
}
pub type ReadKey = (String, usize, String);
impl Recent {
    pub fn insert(&mut self, key: ReadKey, body: Body) {
        self.entries.retain(|(k, _, _)| k != &key);
        if body.len() > 4 * 1024 * 1024 {
            return;
        }
        self.entries.push_front((key, body, Instant::now()));
        let mut total = 0;
        let mut keep = 0;
        for (_, b, _) in &self.entries {
            total += b.len();
            if total > 48 * 1024 * 1024 || keep >= 64 {
                break;
            }
            keep += 1
        }
        self.entries.truncate(keep.max(1));
    }
    pub fn get(&self, key: &ReadKey) -> Option<&Body> {
        self.entries
            .iter()
            .find(|(k, _, at)| k == key && at.elapsed().as_secs() < 900)
            .map(|(_, s, _)| s)
    }
}

pub struct Pending {
    pub at: Instant,
    pub mail: Mail,
    pub folder: usize,
    pub job: Job,
}

pub struct App {
    pub h: HWND,
    pub canvas: Option<Canvas>,
    pub fonts: Fonts,
    pub scale: f32,
    pub w: f32,
    pub hgt: f32,
    pub smoke: bool,
    // data
    pub acc: Vec<Account>,
    pub lib: Library,
    pub outbox: outbox::Outbox,
    pub data: HashMap<(String, usize), Vec<Mail>>,
    pub tx: Sender<Event>,
    pub rx: Receiver<Event>,
    pub stop: HashMap<String, Arc<AtomicBool>>,
    pub busy: HashSet<(String, usize)>,
    pub pending_wakes: HashSet<String>,
    pub updated: HashMap<(String, usize), Instant>,
    pub reading: HashSet<ReadKey>,
    pub prefetching: HashSet<ReadKey>,
    pub recent: Recent,
    pub history_stop: Option<Arc<AtomicBool>>,
    pub batch_running: bool,
    // Original unread values for rollback, then a one-response guard for
    // any folder refresh already in flight when the write completes.
    pub single_flags: HashMap<(String, usize, String), (bool, bool)>,
    pub pending_flags: HashMap<(String, usize), HashMap<String, bool>>,
    pub stale_flags: HashMap<(String, usize), HashSet<String>>,
    pub dirty: bool,
    pub flush_at: i64,
    pub errors: HashMap<String, String>,
    pub images: HashMap<String, Option<Arc<picture::Picture>>>,
    pub image_bytes: usize,
    pub pending: Vec<Pending>,
    pub hidden: HashSet<(String, String)>,
    // navigation
    pub folder: usize,
    pub account: Option<usize>,
    pub view: usize,
    pub unread_only: bool,
    pub query: String,
    pub rows: Vec<Mail>,
    pub limit: usize,
    pub picked: Option<Mail>,
    pub displayed: Option<Body>,
    pub marked: HashSet<String>,
    pub cursor: Option<usize>,
    pub screen: Screen,
    pub settings_tab: usize,
    pub settings_account: usize,
    pub provider: usize,
    pub jmap: bool,
    pub reveal: bool,
    pub connecting: bool,
    pub device_code: String,
    pub setup_error: String,
    // ui
    pub hits: Vec<(Rect, Hit)>,
    pub tips: Vec<(Rect, String)>,
    pub hover: Option<Hit>,
    pub pressed: Option<Hit>,
    pub mouse: (f32, f32),
    pub tip: Option<(Rect, String)>,
    pub nav_scroll: Scroll,
    pub list_scroll: Scroll,
    pub settings_scroll: Scroll,
    pub reader: Reader,
    pub compose: Option<Compose>,
    pub menu: Option<Menu>,
    pub dialog: Option<Dialog>,
    pub snack: Option<Snack>,
    pub status: String,
    pub edits: Edits,
    pub edit_font: (HFONT, HFONT),
    pub brushes: (HBRUSH, HBRUSH, HBRUSH),
    pub popup: HWND,
    pub popup_canvas: Option<Canvas>,
    pub menu_hits: Vec<(Rect, Hit)>,
    pub tracking: bool,
    pub drag: Option<(Area, f32, f32)>,
    pub spin: f32,
    pub animating: bool,
    pub page_tx: Sender<(u64, Option<Page>)>,
    pub page_rx: Receiver<(u64, Option<Page>)>,
    pub search_focus: bool,
    pub adv: Option<features::Adv>,
    pub dialog_scroll: Scroll,
    pub tray: bool,
    pub quitting: bool,
}

pub fn wide_of(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Display name from an RFC 5322 address.
pub fn name_of(from: &str) -> String {
    let f = from.trim();
    if let Some(i) = f.rfind('<') {
        let n = f[..i].trim().trim_matches('"').trim();
        if !n.is_empty() {
            return n.to_string();
        }
        return f[i + 1..].trim_end_matches('>').trim().to_string();
    }
    f.trim_matches('"').to_string()
}
pub fn email_of(from: &str) -> String {
    let f = from.trim();
    if let (Some(a), Some(b)) = (f.rfind('<'), f.rfind('>')) {
        if b > a {
            return f[a + 1..b].trim().to_string();
        }
    }
    f.to_string()
}
pub fn initial(s: &str) -> String {
    s.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "?".into())
}
pub fn local(stamp: i64) -> Option<windows_sys::Win32::Foundation::SYSTEMTIME> {
    use windows_sys::Win32::System::Time::*;
    if stamp <= 0 {
        return None;
    }
    let t = (stamp as u64)
        .checked_add(11644473600)?
        .checked_mul(10_000_000)?;
    let ft = FILETIME {
        dwLowDateTime: t as _,
        dwHighDateTime: (t >> 32) as _,
    };
    let mut utc = SYSTEMTIME::default();
    let mut d = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTimeEx(null(), &utc, &mut d) == 0
        {
            return None;
        }
    }
    Some(d)
}
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
/// Gmail-style short date: time for today, day and month this year, full date otherwise.
pub fn short_date(m: &Mail, language: language::Language) -> String {
    let (Some(d), Some(n)) = (local(m.stamp), local(features::now())) else {
        return compact(&m.date, 12);
    };
    if d.wYear == n.wYear && d.wMonth == n.wMonth && d.wDay == n.wDay {
        format!("{:02}:{:02}", d.wHour, d.wMinute)
    } else if d.wYear == n.wYear && language == language::Language::Vi {
        format!("{:02}/{:02}", d.wDay, d.wMonth)
    } else if d.wYear == n.wYear {
        format!("{} {}", d.wDay, MONTHS[(d.wMonth as usize).clamp(1, 12) - 1])
    } else {
        format!("{:02}/{:02}/{}", d.wDay, d.wMonth, d.wYear)
    }
}
pub fn long_date(stamp: i64, language: language::Language) -> String {
    let Some(d) = local(stamp) else {
        return String::new();
    };
    let ago = features::now() - stamp;
    if language == language::Language::Vi {
        let relative = match ago {
            0..=59 => language.text(" (just now)").to_string(),
            60..=3599 => format!(" ({} phút trước)", ago / 60),
            3600..=86399 => format!(" ({} giờ trước)", ago / 3600),
            86400..=604799 => format!(" ({} ngày trước)", ago / 86400),
            _ => String::new(),
        };
        return format!(
            "{:02}/{:02}/{}, {:02}:{:02}{relative}",
            d.wDay, d.wMonth, d.wYear, d.wHour, d.wMinute
        );
    }
    let rel = if ago < 0 {
        String::new()
    } else if ago < 60 {
        " (just now)".into()
    } else if ago < 3600 {
        format!(" ({} min ago)", ago / 60)
    } else if ago < 86400 {
        let h = ago / 3600;
        format!(" ({h} hour{} ago)", if h == 1 { "" } else { "s" })
    } else if ago < 86400 * 7 {
        let d = ago / 86400;
        format!(" ({d} day{} ago)", if d == 1 { "" } else { "s" })
    } else {
        String::new()
    };
    format!(
        "{} {} {}, {:02}:{:02}{rel}",
        d.wDay,
        MONTHS[(d.wMonth as usize).clamp(1, 12) - 1],
        d.wYear,
        d.wHour,
        d.wMinute
    )
}

impl App {
    pub fn tr<'s>(&self, english: &'s str) -> &'s str {
        self.lib.language.text(english)
    }

    pub fn theme(&self) -> &'static Theme {
        if self.lib.dark {
            &theme::DARK
        } else {
            &theme::LIGHT
        }
    }
    pub fn invalidate(&self) {
        unsafe {
            InvalidateRect(self.h, null(), 0);
        }
    }
    pub fn say(&mut self, s: &str) {
        self.toast(s, None)
    }
    pub fn toast(&mut self, s: &str, action: Option<(String, Cmd)>) {
        if s.is_empty() {
            self.snack = None;
        } else {
            self.snack = Some(Snack {
                text: s.to_string(),
                action,
                until: Instant::now() + std::time::Duration::from_secs(7),
            });
        }
        self.invalidate()
    }
    pub fn current(&self) -> Option<&Account> {
        self.account.and_then(|i| self.acc.get(i))
    }
    pub fn split(&self) -> bool {
        !self.lib.single && self.w >= 1080. && self.screen == Screen::Mail
    }
    pub fn nav_w(&self) -> f32 {
        if self.lib.nav_small || self.w < 900. {
            NAV_SMALL
        } else {
            NAV_W
        }
    }
    pub fn content(&self) -> Rect {
        let x = self.nav_w();
        Rect::new(x, TOP, (self.w - x - 16.).max(100.), (self.hgt - TOP - 16.).max(100.))
    }
    /// List and reader rectangles inside the content card.
    pub fn panes(&self) -> (Option<Rect>, Option<Rect>) {
        let c = self.content();
        if self.split() {
            let lw = (c.w * 0.42).clamp(360., 560.);
            (
                Some(Rect::new(c.x, c.y, lw, c.h)),
                Some(Rect::new(c.x + lw, c.y, c.w - lw, c.h)),
            )
        } else if self.picked.is_some() {
            (None, Some(c))
        } else {
            (Some(c), None)
        }
    }
    pub fn row_h(&self) -> f32 {
        if self.split() {
            CARD
        } else if self.lib.compact {
            34.
        } else {
            ROW
        }
    }
    pub fn job(&mut self, a: Account, f: usize, j: Job) {
        if self.smoke {
            return;
        }
        if matches!(j, Job::List(_)) && !self.busy.insert((a.addr.clone(), f)) {
            return;
        }
        let tx = self.tx.clone();
        let hwnd = self.h as usize;
        self.animate();
        thread::spawn(move || {
            let r = a.exec(f, j.clone()).map_err(|e| e.to_string());
            if tx.send(Event::Done(a.addr, f, j, r)).is_ok() {
                unsafe {
                    PostMessageW(hwnd as HWND, READY_MAIL, 0, 0);
                }
            }
        });
    }
    pub fn watch(&mut self, a: Account) {
        if self.smoke {
            return;
        }
        let flag = Arc::new(AtomicBool::new(false));
        self.stop.insert(a.addr.clone(), flag.clone());
        let tx = self.tx.clone();
        let hwnd = self.h as usize;
        thread::spawn(move || {
            let (inner, outer) = channel();
            let relay = tx.clone();
            thread::spawn(move || {
                while let Ok(e) = outer.recv() {
                    if relay.send(e).is_err() {
                        return;
                    }
                    unsafe {
                        PostMessageW(hwnd as HWND, READY_MAIL, 0, 0);
                    }
                }
            });
            a.watch(inner, flag)
        });
    }
    pub fn sync(&mut self) {
        let who = self.current().map(|a| a.addr.clone());
        for a in self.acc.clone() {
            if who.as_ref().is_none_or(|s| s == &a.addr) {
                self.job(a.clone(), self.folder, Job::List(self.limit));
                if self.folder != 0 {
                    self.job(a, 0, Job::List(self.limit.max(50)))
                }
            }
        }
        self.render()
    }
    pub fn syncing(&self) -> bool {
        !self.busy.is_empty() || self.connecting || self.batch_running
    }
    pub fn animate(&mut self) {
        if !self.animating && !self.smoke {
            self.animating = true;
            unsafe {
                SetTimer(self.h, 2, 12, None);
            }
        }
    }
    pub fn tick_animation(&mut self) {
        let mut busy = false;
        for s in [
            &mut self.nav_scroll,
            &mut self.list_scroll,
            &mut self.settings_scroll,
            &mut self.reader.scroll,
            &mut self.dialog_scroll,
        ] {
            busy |= s.step();
        }
        if let Some(m) = &mut self.menu {
            busy |= m.scroll.step();
        }
        if self.syncing() || self.reader.waiting {
            self.spin = (self.spin + 0.13) % (std::f32::consts::PI * 2.);
            busy = true;
        }
        self.invalidate();
        if !busy {
            self.animating = false;
            unsafe {
                KillTimer(self.h, 2);
            }
        }
    }

    /// Rebuild the visible message list from loaded data.
    pub fn render(&mut self) {
        let addr = self.current().map(|a| a.addr.clone()).unwrap_or_default();
        let query = self.query.to_lowercase();
        let mut rows = filtered(&self.data, self.folder, &addr, "");
        rows.retain(|m| {
            !self.hidden.contains(&(m.owner.clone(), m.id.clone()))
                && self.lib.visible(m, self.folder, self.view, &query)
        });
        if self.unread_only {
            rows.retain(|m| m.unread)
        }
        if let Some(name) = &self.lib.active {
            if let Some(ids) = self.lib.labels.get(name) {
                rows.retain(|m| ids.contains(&key_for(m, self.folder)))
            }
        }
        self.lib.counts.clear();
        if self.lib.grouped && self.folder != 4 {
            for m in &rows {
                if !m.thread.is_empty() {
                    *self.lib.counts.entry(organize::group(m)).or_default() += 1
                }
            }
            let mut seen = HashSet::new();
            rows.retain(|m| m.thread.is_empty() || seen.insert(organize::group(m)));
        }
        if !self.marked.is_empty() {
            let visible: HashSet<_> = rows.iter().map(|m| key_for(m, self.folder)).collect();
            self.marked.retain(|k| visible.contains(k));
        }
        self.rows = rows;
        if let Some(c) = self.cursor {
            if c >= self.rows.len() {
                self.cursor = self.rows.len().checked_sub(1)
            }
        }
        self.title();
        self.invalidate();
    }
    pub fn title(&self) {
        let unread: usize = self
            .data
            .iter()
            .filter(|((_, f), _)| *f == 0)
            .flat_map(|(_, v)| v.iter())
            .filter(|m| m.unread && !self.lib.blocked(m))
            .count();
        let s = if unread > 0 {
            localized!(self.lib.language, "Inbox ({unread}) – RustMail", "Hộp thư đến ({unread}) – RustMail")
        } else {
            "RustMail".to_string()
        };
        set(self.h, &s);
    }
    pub fn unread(&self, addr: Option<&str>, folder: usize) -> usize {
        self.data
            .iter()
            .filter(|((a, f), _)| *f == folder && addr.is_none_or(|x| x == a))
            .flat_map(|(_, v)| v.iter())
            .filter(|m| {
                m.unread
                    && !self.lib.blocked(m)
                    && !self.lib.snooze.contains_key(&key_for(m, folder))
            })
            .count()
    }
    pub fn view_name(&self) -> String {
        if let Some(name) = &self.lib.active {
            return name.clone();
        }
        if self.view != 0 {
            return self.tr(VIEWS[self.view]).to_string();
        }
        self.tr(FOLDERS[self.folder]).to_string()
    }

    // -----------------------------------------------------------------
    // Reading
    // -----------------------------------------------------------------
    pub fn open(&mut self, index: usize) {
        let Some(m) = self.rows.get(index).cloned() else {
            return;
        };
        self.cursor = Some(index);
        let k = (m.owner.clone(), self.folder, m.id.clone());
        let same = self
            .picked
            .as_ref()
            .is_some_and(|p| p.owner == m.owner && p.id == m.id);
        if same && self.displayed.is_some() {
            return;
        }
        self.picked = Some(m.clone());
        self.displayed = None;
        self.reader = Reader {
            zoom: self.reader.zoom,
            ..Default::default()
        };
        if self.compose.is_some() && !self.compose.as_ref().unwrap().min {
            if let Some(c) = &mut self.compose {
                c.min = true
            }
            self.layout();
        }
        if m.unread {
            if let Some(a) = self.acc.iter().find(|a| a.addr == m.owner).cloned() {
                self.set_read(a, &m, true);
            }
        }
        let cached = self.recent.get(&k).cloned();
        if let Some(body) = cached {
            self.display(body);
        } else {
            let disk = if !self.lib.private
                && self.lib.full.contains(&(m.owner.clone(), self.folder))
            {
                history::cached(&m.owner, &key_for(&m, self.folder))
            } else {
                None
            };
            if let Some(b) = disk {
                self.display(b)
            } else if let Some((_, text)) = self
                .lib
                .bodies
                .iter()
                .find(|(key, _)| *key == key_for(&m, self.folder))
            {
                let b = Body::Text(text.clone());
                self.display(b);
                self.reader.waiting = true;
            } else {
                self.reader.waiting = true;
                self.animate();
            }
            if let Some(a) = self.acc.iter().find(|a| a.addr == m.owner).cloned() {
                if self.reading.insert(k) {
                    self.job(a, self.folder, Job::Read(m.id))
                }
            }
        }
        self.ensure_visible(index);
        self.layout();
        self.invalidate();
    }
    pub fn display(&mut self, body: Body) {
        self.reader.plain = body.plain();
        let subject = self.picked.as_ref().map(|m| m.subject.clone()).unwrap_or_default();
        self.reader.code = rich::detect(&subject, &self.reader.plain);
        self.reader.page = None;
        self.reader.laid = 0.;
        self.reader.sel = None;
        self.displayed = Some(body);
        self.request_layout();
        self.invalidate();
    }
    pub fn body_width(&self) -> f32 {
        let (_, r) = self.panes();
        r.map_or(600., |r| (r.w - 72. - 32.).max(200.))
    }
    pub fn request_layout(&mut self) {
        let Some(body) = &self.displayed else { return };
        let width = self.body_width();
        if (self.reader.laid - width).abs() < 1. && (self.reader.page.is_some() || self.reader.waiting) {
            return;
        }
        self.reader.laid = width;
        self.reader.gen += 1;
        let mut images = body
            .details()
            .map(|d| picture::images(&d.inline))
            .unwrap_or_default();
        if !self.lib.block_images || self.reader.show_images {
            for (u, p) in &self.images {
                if let Some(p) = p {
                    images.insert(u.clone(), p.clone());
                }
            }
        }
        let src = body.source();
        let z = self.reader.zoom;
        html::request(
            self.reader.gen,
            src,
            (width / z).floor(),
            600.,
            images,
            self.page_tx.clone(),
        );
        if self.reader.page.is_none() {
            self.reader.waiting = true;
            self.animate();
        }
        if self.smoke {
            while let Ok((gen, page)) = self.page_rx.recv_timeout(std::time::Duration::from_secs(10)) {
                if gen == self.reader.gen {
                    self.laid_out(page);
                    break;
                }
            }
        } else {
            unsafe {
                SetTimer(self.h, 6, 15, None);
            }
        }
    }
    pub fn poll_page(&mut self) {
        let mut latest = None;
        while let Ok((gen, page)) = self.page_rx.try_recv() {
            if gen == self.reader.gen {
                latest = Some(page)
            }
        }
        if let Some(p) = latest {
            unsafe {
                KillTimer(self.h, 6);
            }
            self.laid_out(p);
        }
    }
    fn laid_out(&mut self, page: Option<Page>) {
        self.reader.waiting = self.reading.iter().any(|k| {
            self.picked
                .as_ref()
                .is_some_and(|m| m.owner == k.0 && m.id == k.2)
        }) && self.displayed.as_ref().is_some_and(|b| !matches!(b, Body::Message(..)));
        if let Some(p) = &page {
            let missing: Vec<String> = p
                .wanted
                .iter()
                .filter(|u| !self.images.contains_key(*u))
                .cloned()
                .collect();
            self.reader.blocked = if self.lib.block_images && !self.reader.show_images {
                p.wanted.len()
            } else {
                0
            };
            if !missing.is_empty()
                && (!self.lib.block_images || self.reader.show_images)
                && !self.reader.fetching
                && !self.smoke
            {
                self.reader.fetching = true;
                let tx = self.tx.clone();
                let gen = self.reader.gen;
                let hwnd = self.h as usize;
                thread::spawn(move || {
                    let got = html::fetch(missing);
                    if tx.send(Event::Images(gen, got)).is_ok() {
                        unsafe {
                            PostMessageW(hwnd as HWND, READY_MAIL, 0, 0);
                        }
                    }
                });
            }
        }
        self.reader.page = page;
        self.invalidate();
    }
    pub fn images_arrived(&mut self, gen: u64, got: Vec<(String, Option<Arc<picture::Picture>>)>) {
        let mut any = false;
        for (u, p) in got {
            if let Some(p) = &p {
                self.image_bytes += p.pixels.len();
                any = true;
            }
            self.images.insert(u, p);
        }
        if self.image_bytes > 160 * 1024 * 1024 {
            self.images.clear();
            self.image_bytes = 0;
        }
        if gen == self.reader.gen {
            self.reader.fetching = false;
            if any {
                self.reader.laid = 0.;
                let top = self.reader.scroll.pos;
                self.request_layout();
                self.reader.scroll.pos = top;
                self.reader.scroll.target = top;
            }
        }
    }
    pub fn close_reader(&mut self) {
        self.picked = None;
        self.displayed = None;
        self.reader = Reader {
            zoom: self.reader.zoom,
            ..Default::default()
        };
        self.render();
        self.layout();
        if let Some(c) = self.cursor {
            self.ensure_visible(c)
        }
        unsafe {
            if !self.smoke {
                windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.h);
            }
        }
    }
    pub fn ensure_visible(&mut self, i: usize) {
        let Some(list) = self.panes().0 else { return };
        let rh = self.row_h();
        let view = list.h - 48.;
        let y = i as f32 * rh;
        if y < self.list_scroll.target {
            self.list_scroll.to(y, true)
        } else if y + rh > self.list_scroll.target + view {
            self.list_scroll.to(y + rh - view, true)
        }
        self.animate();
    }
    // Serialize changes to a single message. Keep the last confirmed value
    // for rollback and coalesce further clicks while the write is in flight.
    fn set_read(&mut self, a: Account, m: &Mail, read: bool) {
        let key = (m.owner.clone(), self.folder, m.id.clone());
        self.update_flag(&m.owner, self.folder, &m.id, read);
        if let Some((_, desired)) = self.single_flags.get_mut(&key) {
            *desired = read;
        } else {
            self.single_flags.insert(key, (!m.unread, read));
            self.job(a, self.folder, Job::Seen(m.id.clone(), read));
        }
    }
    pub fn update_flag(&mut self, addr: &str, f: usize, id: &str, read: bool) {
        if let Some(m) = self
            .data
            .get_mut(&(addr.to_owned(), f))
            .and_then(|v| v.iter_mut().find(|m| m.id == id))
        {
            m.unread = !read;
        }
        for m in self.rows.iter_mut().chain(self.picked.as_mut()) {
            if m.owner == addr && m.id == id && self.folder == f {
                m.unread = !read
            }
        }
        self.dirty = true;
        self.title();
        self.invalidate();
    }
    pub fn prefetch(&mut self) {
        if self.smoke {
            return;
        }
        let mut n = 0;
        for m in self.rows.iter().take(12).cloned().collect::<Vec<_>>() {
            if n >= 6 {
                break;
            }
            let k = (m.owner.clone(), self.folder, m.id.clone());
            if self.recent.get(&k).is_some() || self.reading.contains(&k) || self.prefetching.contains(&k) {
                continue;
            }
            let Some(a) = self.acc.iter().find(|a| a.addr == m.owner).cloned() else {
                continue;
            };
            if !a.host.is_empty() || !a.jmap.is_empty() {
                continue;
            }
            self.prefetching.insert(k);
            n += 1;
            let tx = self.tx.clone();
            let hwnd = self.h as usize;
            let f = self.folder;
            thread::spawn(move || {
                let j = Job::Prefetch(m.id.clone());
                let r = a.exec(f, j.clone()).map_err(|e| e.to_string());
                if tx.send(Event::Done(a.addr, f, j, r)).is_ok() {
                    unsafe {
                        PostMessageW(hwnd as HWND, READY_MAIL, 0, 0);
                    }
                }
            });
        }
    }

    // -----------------------------------------------------------------
    // Persistence
    // -----------------------------------------------------------------
    pub fn restore_library(&mut self) {
        for (a, f, v) in self.lib.headers.drain(..) {
            if self.acc.iter().any(|x| x.addr == a) {
                self.data.insert((a, f), v);
            }
        }
        self.account = self.acc.iter().position(|a| a.addr == self.lib.last);
        self.folder = self.lib.folder.min(5);
    }
    pub fn remember(&mut self) {
        self.lib.last = self.current().map(|a| a.addr.clone()).unwrap_or_default();
        self.lib.folder = self.folder;
        self.dirty = true
    }
    pub fn persist(&mut self) -> R<()> {
        if !self.dirty || self.smoke {
            return Ok(());
        }
        if self.lib.private {
            self.lib.headers.clear();
            self.lib.bodies.clear();
        } else {
            self.lib.headers = self
                .data
                .iter()
                .map(|((a, f), v)| {
                    (
                        a.clone(),
                        *f,
                        v.iter()
                            .take(if self.lib.full.contains(&(a.clone(), *f)) {
                                v.len()
                            } else {
                                300
                            })
                            .cloned()
                            .collect(),
                    )
                })
                .collect();
        }
        let r = features::store("library.bin", &self.lib);
        self.lib.headers.clear();
        r?;
        self.dirty = false;
        Ok(())
    }
    pub fn tick(&mut self) {
        let t = features::now();
        let mut expired = HashSet::new();
        for map in [&mut self.lib.reminders, &mut self.lib.snooze] {
            map.retain(|key, at| {
                if *at > t {
                    return true;
                }
                expired.insert(key.clone());
                false
            });
        }
        if !expired.is_empty() {
            self.dirty = true;
            self.render();
            for a in self.acc.clone() {
                if !self.smoke
                    && a.alerts
                    && expired
                        .iter()
                        .any(|key| key.split('\n').next() == Some(&a.addr))
                {
                    self.notify(self.tr("Reminder").into(), self.tr("A snoozed message is back in your inbox").into(), a.addr.clone(), String::new())
                }
            }
        }
        if self.dirty && t >= self.flush_at {
            self.flush_at = t + 5;
            if let Err(e) = self.persist() {
                self.say(&localized!(self.lib.language, "Offline cache: {e}", "Bộ đệm ngoại tuyến: {e}"))
            }
        }
        if let Some(s) = &self.snack {
            if Instant::now() > s.until {
                self.snack = None;
                self.invalidate()
            }
        }
        self.flush_pending(false);
        if let Err(e) = self.tick_outbox() {
            self.say(self.tr(&e.to_string()))
        }
    }
    pub fn notify(&mut self, title: String, text: String, footer: String, key: String) {
        if self.smoke {
            return;
        }
        alerts::mail(&title, &text, &footer, &key);
    }

    // -----------------------------------------------------------------
    // Background results
    // -----------------------------------------------------------------
    fn preserve_flags(&self, k: &(String, usize), rows: &mut [Mail]) {
        let pending = self.pending_flags.get(k);
        let stale = self.stale_flags.get(k);
        if pending.is_none() && stale.is_none() && self.single_flags.is_empty() {
            return;
        }
        let singles: HashSet<_> = self.single_flags.keys()
            .filter(|(owner, folder, _)| owner == &k.0 && *folder == k.1)
            .map(|(_, _, id)| id.as_str()).collect();
        if let Some(current) = self.data.get(k) {
            let flags: HashMap<_, _> = current.iter().filter(|m| {
                singles.contains(m.id.as_str())
                    || pending.is_some_and(|p| p.contains_key(&m.id))
                    || stale.is_some_and(|s| s.contains(&m.id))
            }).map(|m| (m.id.as_str(), m.unread)).collect();
            for m in rows {
                if let Some(&unread) = flags.get(m.id.as_str()) {
                    m.unread = unread;
                }
            }
        }
    }
    pub fn events(&mut self) {
        let mut list_changed = false;
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Event::Notice(result, _, test) => {
                    if test {
                        self.say(&result.status(self.lib.language))
                    }
                }
                Event::Images(gen, got) => self.images_arrived(gen, got),
                Event::History(k, mut rows) => {
                    self.preserve_flags(&k, &mut rows);
                    if self.lib.private || !self.acc.iter().any(|a| a.addr == k.0) {
                        continue;
                    }
                    self.lib.full.insert(k.clone());
                    self.data.insert(k, rows);
                    self.dirty = true;
                    list_changed = true;
                }
                Event::Progress(s) => self.status = s,
                Event::HistoryEnd(s) => {
                    self.history_stop = None;
                    self.status.clear();
                    self.say(&s)
                }
                Event::Batch(f, d, i, ok, count) => self.finished_batch(f, d, i, ok, count),
                Event::Code(code) => {
                    self.device_code = code;
                    self.invalidate()
                }
                Event::Added(result) => {
                    self.connecting = false;
                    match result {
                        Err(e) => {
                            self.setup_error = self.tr(&e).to_string();
                            self.invalidate()
                        }
                        Ok(a) => {
                            let mut accounts = self.acc.clone();
                            accounts.push(a.clone());
                            if let Err(e) = save(&accounts) {
                                self.setup_error = e.to_string();
                                continue;
                            }
                            self.acc = accounts;
                            self.watch(a.clone());
                            self.screen = Screen::Mail;
                            for h in self.edits.form {
                                set(h, "")
                            }
                            self.device_code.clear();
                            self.setup_error.clear();
                            self.job(a.clone(), 0, Job::List(50));
                            self.layout();
                            self.render();
                            self.say(&localized!(self.lib.language, "{} connected", "Đã kết nối {}", a.addr))
                        }
                    }
                }
                Event::Wake(addr) => {
                    if self.busy.contains(&(addr.clone(), 0)) {
                        self.pending_wakes.insert(addr);
                        continue;
                    }
                    if let Some(a) = self.acc.iter().find(|a| a.addr == addr).cloned() {
                        self.job(a, 0, Job::List(self.limit.max(50)))
                    }
                }
                Event::Done(addr, f, j, r) => {
                    if self.done(addr, f, j, r) {
                        list_changed = true
                    }
                }
            }
        }
        if list_changed {
            let keep = self.cursor.and_then(|i| self.rows.get(i)).map(|m| (m.owner.clone(), m.id.clone()));
            self.render();
            if let Some((o, id)) = keep {
                self.cursor = self.rows.iter().position(|m| m.owner == o && m.id == id).or(self.cursor);
            }
            self.prefetch();
        }
        self.invalidate();
    }
    /// Handle one finished job. Returns true when the list needs rebuilding.
    fn done(&mut self, addr: String, f: usize, j: Job, r: Result<ResultData, String>) -> bool {
        match &j {
            Job::Seen(id, read) => {
                let key = (addr.clone(), f, id.clone());
                if let Some((previous, desired)) = self.single_flags.remove(&key) {
                    let folder = (addr.clone(), f);
                    if self.busy.contains(&folder) {
                        self.stale_flags.entry(folder).or_default().insert(id.clone());
                    }
                    if desired != *read {
                        if let Some(a) = self.acc.iter().find(|a| a.addr == addr).cloned() {
                            self.single_flags.insert(key, (if r.is_ok() { *read } else { previous }, desired));
                            self.job(a, f, Job::Seen(id.clone(), desired));
                            return false;
                        }
                    }
                    if let Err(e) = &r {
                        self.update_flag(&addr, f, id, previous);
                        self.say(&localized!(self.lib.language, "Could not update read status · {e}", "Không cập nhật được trạng thái đọc · {e}"));
                        return true;
                    }
                }
            }
            Job::Read(id) => {
                self.reading.remove(&(addr.clone(), f, id.clone()));
            }
            Job::Prefetch(id) => {
                self.prefetching.remove(&(addr.clone(), f, id.clone()));
                if let Ok(ResultData::Body(b)) = r {
                    let k = (addr, f, id.clone());
                    if self.recent.get(&k).is_none() {
                        self.recent.insert(k, b)
                    }
                }
                return false;
            }
            Job::List(_) => {
                self.busy.remove(&(addr.clone(), f));
                if r.is_err() {
                    self.stale_flags.remove(&(addr.clone(), f));
                }
                if f == 0 && self.pending_wakes.remove(&addr) {
                    let _ = self.tx.send(Event::Wake(addr.clone()));
                }
            }
            _ => {}
        }
        if matches!(j, Job::Send(..)) {
            if let Some(id) = self.outbox.in_flight.take() {
                match r {
                    Ok(ResultData::Done) => {
                        if let Err(e) = self.outbox.remove(id) {
                            self.say(self.tr(&e.to_string()))
                        } else {
                            self.say(self.tr("Message sent"))
                        };
                        if let Some(a) = self.acc.iter().find(|a| a.addr == addr).cloned() {
                            self.job(a, 1, Job::List(self.limit))
                        }
                    }
                    Err(e) => self.toast(
                        &localized!(self.lib.language, "Sending failed · {e}", "Không gửi được thư · {e}"),
                        Some((self.tr("Outbox").into(), Cmd::Outbox)),
                    ),
                    _ => (),
                }
            }
            return false;
        }
        let Some(a) = self.acc.iter().find(|a| a.addr == addr).cloned() else {
            return false;
        };
        match r {
            Err(e) => {
                if let Job::Read(id) = &j {
                    if self.folder == f
                        && self
                            .picked
                            .as_ref()
                            .is_some_and(|m| m.owner == addr && m.id == *id)
                    {
                        let key = format!("{addr}\n{f}\n{id}");
                        if let Some(body) = (!self.lib.private)
                            .then(|| history::cached(&addr, &key))
                            .flatten()
                        {
                            self.display(body);
                            self.say(self.tr("Offline copy · attachments need a connection"));
                            return false;
                        }
                        self.reader.waiting = false;
                        if self.displayed.is_none() {
                            self.display(Body::Text(localized!(self.lib.language, "This message could not be loaded.\n\n{e}", "Không tải được thư này.\n\n{e}")));
                        }
                    }
                }
                if let Job::Trash(id) | Job::Move(id, _) = &j {
                    self.hidden.remove(&(addr.clone(), id.clone()));
                    self.say(&localized!(self.lib.language, "Could not move the message · {e}", "Không chuyển được thư · {e}"));
                    return true;
                }
                if let Job::Seen(..) = &j {
                    self.say(&localized!(self.lib.language, "Could not update read status · {e}", "Không cập nhật được trạng thái đọc · {e}"));
                }
                if matches!(j, Job::List(_)) {
                    self.errors.insert(addr.clone(), e.clone());
                    if self.updated.get(&(addr.clone(), f)).is_none() {
                        self.status = format!("{addr} · {e}");
                    }
                }
                false
            }
            Ok(ResultData::Category(index, ids)) => {
                self.lib.categories.insert((addr, index), ids);
                self.view == index && self.folder == 0
            }
            Ok(ResultData::HistoryPage(..)) => false,
            Ok(ResultData::List(mut rows)) => {
                self.errors.remove(&addr);
                if self.status.starts_with(&addr) {
                    self.status.clear()
                }
                let k = (addr.clone(), f);
                self.preserve_flags(&k, &mut rows);
                self.stale_flags.remove(&k);
                let full = self.lib.full.contains(&k);
                if full {
                    rows.sort_by_key(|m| std::cmp::Reverse(m.stamp));
                }
                let fresh: Vec<Mail> = alerts::fresh(
                    &a,
                    f,
                    self.data.get(&k).map(Vec::as_slice),
                    &rows,
                    &self.lib,
                )
                .into_iter()
                .cloned()
                .collect();
                if !fresh.is_empty() {
                    let (title, text) = if fresh.len() == 1 {
                        let m = &fresh[0];
                        (
                            name_of(&m.from),
                            if m.subject.is_empty() { self.tr("(no subject)").to_string() } else { m.subject.clone() },
                        )
                    } else {
                        (
                            localized!(self.lib.language, "{} new messages", "{} thư mới", fresh.len()),
                            fresh
                                .iter()
                                .take(3)
                                .map(|m| format!("{}: {}", name_of(&m.from), m.subject))
                                .collect::<Vec<_>>()
                                .join("\n"),
                        )
                    };
                    let (title, text) = if self.lib.quiet_previews {
                        (
                            self.tr("New mail").to_string(),
                            if fresh.len() == 1 { self.tr("1 new message").to_string() } else { localized!(self.lib.language, "{} new messages", "{} thư mới", fresh.len()) },
                        )
                    } else {
                        (title, text)
                    };
                    let key = format!("{}\n{}", addr, fresh[0].id);
                    self.notify(title, text, addr.clone(), key);
                }
                if full {
                    if let (Some(prev), Job::List(limit)) = (self.data.get(&k), &j) {
                        history::merge(prev, &mut rows, *limit)
                    }
                }
                self.updated.insert(k.clone(), Instant::now());
                let changed = self.data.get(&k) != Some(&rows);
                if changed {
                    self.recent.entries.retain(|((owner, folder, id), _, _)| {
                        *owner != addr || *folder != f || rows.iter().any(|m| m.id == *id)
                    });
                    self.data.insert(k, rows);
                    if f == 0 && a.gmail() && self.view >= 6 && self.folder == 0 {
                        self.category(a.clone(), self.view)
                    }
                    self.dirty = true;
                }
                self.title();
                changed && self.folder == f
                    || self.rows.is_empty() && self.folder == f
            }
            Ok(ResultData::Body(body)) => {
                if let Job::Read(id) = j {
                    if self.picked.as_ref().is_some_and(|m| {
                        m.owner == addr && m.id == id && self.folder == f
                    }) {
                        let top = self.reader.scroll.pos;
                        self.reader.waiting = false;
                        self.display(body.clone());
                        self.reader.scroll.to(top, false);
                        self.lib.cache(format!("{addr}\n{f}\n{id}"), self.reader.plain.clone());
                        self.dirty = true;
                    }
                    if f != 2 {
                        self.recent.insert((addr, f, id), body);
                    }
                }
                false
            }
            Ok(ResultData::Saved) => {
                self.say(self.tr("Attachment saved"));
                false
            }
            Ok(ResultData::Done) => {
                if let Job::Seen(..) = &j {
                    return false;
                }
                if let Job::Trash(id) | Job::Move(id, _) = &j {
                    if let Some(rows) = self.data.get_mut(&(addr.clone(), f)) {
                        rows.retain(|m| m.id != *id)
                    }
                    self.hidden.remove(&(addr.clone(), id.clone()));
                    let key = format!("{addr}\n{f}\n{id}");
                    self.lib.stars.remove(&key);
                    self.lib.snooze.remove(&key);
                    self.lib.reminders.remove(&key);
                    self.lib.bodies.retain(|(k, _)| *k != key);
                    self.dirty = true;
                    if let Job::Move(_, dest) = &j {
                        self.updated.remove(&(addr.clone(), *dest));
                    }
                    self.recent
                        .entries
                        .retain(|((x, g, i), _, _)| x != &addr || *g != f || i != id);
                    return true;
                }
                self.job(a, f, Job::List(self.limit));
                false
            }
        }
    }
    pub fn category(&mut self, a: Account, index: usize) {
        if let Some(first) = self.data.get(&(a.addr.clone(), 0)).and_then(|rows| {
            rows.iter()
                .filter_map(|m| m.id.split_once(':')?.1.parse::<u32>().ok())
                .min()
        }) {
            self.job(a, 0, Job::Category(index, first))
        }
    }
    /// Open the message referenced by a clicked notification.
    pub fn activated(&mut self, key: &str) {
        self.restore();
        let Some((addr, id)) = key.split_once('\n') else {
            return;
        };
        self.screen = Screen::Mail;
        self.folder = 0;
        self.view = 0;
        self.unread_only = false;
        self.lib.active = None;
        self.query.clear();
        set(self.edits.search, "");
        if self.current().is_some_and(|a| a.addr != addr) {
            self.account = None
        }
        self.render();
        if let Some(i) = self.rows.iter().position(|m| m.owner == addr && m.id == id) {
            self.open(i)
        }
        self.layout();
    }
}

pub fn filtered(
    data: &HashMap<(String, usize), Vec<Mail>>,
    folder: usize,
    addr: &str,
    q: &str,
) -> Vec<Mail> {
    let mut r: Vec<_> = data
        .iter()
        .filter(|((a, f), _)| *f == folder && (addr.is_empty() || a == addr))
        .flat_map(|(_, v)| v.iter())
        .filter(|m| {
            q.is_empty()
                || format!("{} {} {}", m.subject, m.from, m.owner)
                    .to_lowercase()
                    .contains(q)
        })
        .cloned()
        .collect();
    r.sort_by_key(|m| std::cmp::Reverse(m.stamp));
    r
}
pub fn compact(s: &str, n: usize) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(n)
        .collect()
}
#[test]
fn merged() {
    let mut d = HashMap::new();
    for (a, s) in [("a", 1), ("b", 2)] {
        d.insert(
            (a.to_string(), 0),
            vec![Mail {
                stamp: s,
                owner: a.into(),
                ..Default::default()
            }],
        );
    }
    assert_eq!(filtered(&d, 0, "", "")[0].owner, "b");
    assert_eq!(filtered(&d, 0, "a", "").len(), 1);
    assert_eq!(filtered(&d, 1, "", "").len(), 0);
}
#[test]
fn names() {
    assert_eq!(name_of("\"Alex Doe\" <alex@example.org>"), "Alex Doe");
    assert_eq!(name_of("<alex@example.org>"), "alex@example.org");
    assert_eq!(email_of("Alex <alex@example.org>"), "alex@example.org");
    assert_eq!(initial("  élan"), "É");
}
#[test]
fn bounded_cache() {
    let mut cache = Recent::default();
    let key = ("first".into(), 0, "1".into());
    cache.insert(key.clone(), "one".into());
    assert!(matches!(cache.get(&key), Some(Body::Text(t)) if t == "one"));
    assert!(cache.get(&("second".into(), 0, "1".into())).is_none());
    for n in 0..80 {
        cache.insert(("x".into(), 0, n.to_string()), "test".into())
    }
    assert_eq!(cache.entries.len(), 64);
    assert!(cache.get(&key).is_none());
}
