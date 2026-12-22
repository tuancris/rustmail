//! Settings page and account setup.
use super::*;
use crate::theme::icon;

pub const PROVIDERS: [(&str, &str); 5] = [
    ("Gmail", "Google app password"),
    ("Microsoft 365", "Outlook.com · OAuth device sign-in"),
    ("Exchange", "On-premises EWS · NTLM"),
    ("IMAP / SMTP", "Any provider"),
    ("JMAP", "API token · experimental"),
];
pub const TABS: [(&str, char); 6] = [
    ("General", icon::SETTINGS),
    ("Accounts", icon::PEOPLE),
    ("Notifications", icon::BELL),
    ("Shortcuts", icon::KEYBOARD),
    ("Offline & privacy", icon::SHIELD),
    ("About", icon::INFO),
];
/// Labels for each setup field, or None when the field is hidden.
pub fn form_labels(provider: usize) -> [Option<&'static str>; 5] {
    match provider {
        0 => [Some("Gmail address"), Some("App password"), None, None, None],
        1 => [Some("Email address"), Some("Application (client) ID"), None, None, None],
        2 => [
            Some("Email address"),
            Some("Password"),
            Some("EWS server (host name only)"),
            Some("Windows domain (optional)"),
            Some("User name"),
        ],
        3 => [
            Some("Email address"),
            Some("Password"),
            Some("IMAP server · TLS 993"),
            Some("SMTP server · STARTTLS 587"),
            Some("User name (optional)"),
        ],
        _ => [Some("Email address"), Some("API token"), Some("JMAP session URL (https)"), None, None],
    }
}
pub fn provider_help(provider: usize) -> &'static str {
    match provider {
        0 => "Choose your Google account, name the app RustMail and click Create. Return here and paste the 16-character code. Never enter your Google password.",
        1 => "Use the public client ID of your Entra app registration with device code flow and IMAP / SMTP delegated permissions. You'll get a code to enter at microsoft.com/devicelogin.",
        2 => "Exchange Web Services over HTTPS with NTLM. Use only a server confirmed by your IT team. Leave the domain blank when using a full UPN.",
        3 => "Works with most providers. IMAP over TLS on port 993 and SMTP with STARTTLS on port 587.",
        _ => "Bearer token and HTTPS session URL. Session, API and download endpoints must share one origin.",
    }
}

pub(super) fn google_code(input: &str) -> Option<String> {
    let code: String = input.split_whitespace().collect();
    (code.len() == 16 && code.bytes().all(|c| c.is_ascii_alphanumeric())).then_some(code)
}

#[cfg(test)]
#[test]
fn google_code_accepts_grouped_paste() {
    assert_eq!(google_code("abcd efgh\u{a0}ijkl mnop ").as_deref(), Some("abcdefghijklmnop"));
    assert_eq!(google_code("abcdefghijklmnop"), google_code("abcd efgh ijkl mnop"));
    assert!(google_code("123456").is_none());
    assert!(google_code("abcdefghijklmnopq").is_none());
}

pub const GOOGLE_ROW: f32 = 54.;

impl App {
    pub fn load_signature(&mut self) {
        let sig = self
            .acc
            .get(self.settings_account)
            .map(|a| a.signature.clone())
            .unwrap_or_default();
        set(self.edits.signature, &sig);
    }
    pub fn apply_theme(&mut self) {
        unsafe {
            DeleteObject(self.brushes.0 as _);
            DeleteObject(self.brushes.1 as _);
            DeleteObject(self.brushes.2 as _);
        }
        let t = self.theme();
        self.brushes = (
            unsafe { CreateSolidBrush(t.field.colorref()) },
            unsafe { CreateSolidBrush(t.search.colorref()) },
            unsafe { CreateSolidBrush(t.surface.colorref()) },
        );
        let dark: i32 = self.lib.dark as i32;
        unsafe {
            windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                self.h,
                20,
                &dark as *const _ as _,
                4,
            );
            let caption = t.bg.colorref();
            windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                self.h,
                35,
                &caption as *const _ as _,
                4,
            );
            let text = t.text.colorref();
            windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                self.h,
                36,
                &text as *const _ as _,
                4,
            );
        }
        self.publish_colors();
        // RichEdit colours
        send(self.edits.body, WM_USER + 67, 0, t.field.colorref() as isize);
        #[repr(C)]
        struct Cf {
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
        let cf = Cf {
            size: std::mem::size_of::<Cf>() as u32,
            mask: 0x4000_0000,
            effects: 0,
            height: 0,
            offset: 0,
            color: t.text.colorref(),
            charset: 0,
            pitch: 0,
            face: [0; 32],
        };
        send(self.edits.body, WM_USER + 68, 4, &cf as *const _ as isize);
        unsafe {
            RedrawWindow(self.h, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_FRAME);
        }
    }
    pub fn settings_cmd(&mut self, cmd: Cmd) -> R<()> {
        match cmd {
            Cmd::Provider(p) => {
                if self.connecting {
                    return Ok(());
                }
                self.provider = p;
                self.setup_error.clear();
                self.device_code.clear();
                for h in &self.edits.form[1..] {
                    set(*h, "")
                }
                self.reveal = false;
                self.layout();
            }
            Cmd::RevealSecret => {
                self.reveal = !self.reveal;
                send(
                    self.edits.form[1],
                    0xcc,
                    if self.reveal || self.provider == 1 { 0 } else { 0x25cf },
                    0,
                );
                unsafe {
                    InvalidateRect(self.edits.form[1], null(), 1);
                }
            }
            Cmd::CancelSetup => {
                if self.acc.is_empty() {
                    return Ok(());
                }
                self.screen = Screen::Mail;
                self.setup_error.clear();
                self.layout()
            }
            Cmd::Connect => self.add()?,
            Cmd::CopyDeviceCode => {
                actions::clipboard(self.h, &self.device_code);
                self.say(self.tr("Code copied"))
            }
            Cmd::GoogleAppPassword => actions::open_url(self.h,
                "https://accounts.google.com/AccountChooser?continue=https%3A%2F%2Fmyaccount.google.com%2Fapppasswords"),
            Cmd::GoogleTwoStep => actions::open_url(self.h,
                "https://myaccount.google.com/signinoptions/two-step-verification"),
            Cmd::OpenDeviceLogin => actions::open_url(self.h, "https://microsoft.com/devicelogin"),
            Cmd::AccountAlerts(i) => {
                let mut accounts = self.acc.clone();
                let a = accounts.get_mut(i).ok_or(self.tr("Account unavailable"))?;
                a.alerts = !a.alerts;
                save(&accounts)?;
                self.acc = accounts;
            }
            Cmd::SaveSignature(i) => {
                let mut accounts = self.acc.clone();
                let a = accounts.get_mut(i).ok_or(self.tr("Account unavailable"))?;
                a.signature = txt(self.edits.signature);
                save(&accounts)?;
                self.acc = accounts;
                self.say(self.tr("Signature saved"))
            }
            Cmd::DefaultFrom(i) => {
                let a = self.acc.get(i).ok_or(self.tr("Account unavailable"))?;
                self.lib.default_from = a.addr.clone();
                self.dirty = true;
            }
            Cmd::RemoveAccount(i) => {
                let a = self.acc.get(i).ok_or(self.tr("Account unavailable"))?.addr.clone();
                self.confirm(
                    &localized!(self.lib.language, "Remove {a}?", "Gỡ tài khoản {a}?"),
                    self.tr("The account is disconnected from RustMail on this PC. Its local drafts, scheduled messages and offline copies are deleted. Mail on the server is not affected."),
                    self.tr("Remove"),
                    Cmd::RemoveAccountNow(a),
                )
            }
            Cmd::RemoveAccountNow(addr) => {
                self.dialog = None;
                if self.batch_running || self.outbox.in_flight.is_some() {
                    return Err(self.tr("Wait for the current send to finish").into());
                }
                if self.history_stop.is_some() {
                    return Err(self.tr("Stop the history download first").into());
                }
                history::clear(Some(&addr))?;
                self.outbox.forget(&addr)?;
                let mut accounts = self.acc.clone();
                accounts.retain(|b| b.addr != addr);
                save(&accounts)?;
                self.acc = accounts;
                if let Some(flag) = self.stop.remove(&addr) {
                    flag.store(true, Ordering::Relaxed)
                }
                mail::forget_sessions(&addr);
                self.lib.forget(&addr);
                self.dirty = true;
                self.data.retain(|(id, _), _| id != &addr);
                self.persist()?;
                self.recent.entries.retain(|((id, _, _), _, _)| id != &addr);
                self.updated.retain(|(id, _), _| id != &addr);
                self.account = None;
                self.settings_account = 0;
                self.picked = None;
                self.displayed = None;
                self.load_signature();
                if self.acc.is_empty() {
                    self.screen = Screen::Setup;
                }
                self.layout();
                self.render();
                self.say(&localized!(self.lib.language, "{addr} removed", "Đã gỡ tài khoản {addr}"))
            }
            Cmd::TestNotice => {
                if self.smoke {
                    return Ok(());
                }
                let tx = self.tx.clone();
                let hwnd = self.h as usize;
                let text = self.tr(alerts::TEST);
                thread::spawn(move || {
                    let r = alerts::post(text);
                    let _ = tx.send(Event::Notice(r, String::new(), true));
                    unsafe {
                        PostMessageW(hwnd as HWND, READY_MAIL, 0, 0);
                    }
                });
            }
            Cmd::HistoryMenu => {
                if let Some(s) = &self.history_stop {
                    s.store(true, Ordering::Relaxed);
                    self.say(self.tr("Stopping after the current request…"));
                    return Ok(());
                }
                if self.lib.private {
                    return Err(self.tr("Enable offline copies first").into());
                }
                let mut items = vec![];
                for (i, a) in self.acc.iter().enumerate() {
                    items.push(header(&a.addr));
                    for (j, label) in [
                        self.tr("Current folder · headers"),
                        self.tr("Current folder · headers and text"),
                        self.tr("All folders · headers"),
                        self.tr("All folders · headers and text"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        items.push(item(*label, Some(icon::DOWNLOAD), Cmd::History(i, j)))
                    }
                }
                let (x, y) = self.mouse;
                self.menu = Some(Menu {
                    anchor: Rect::new(x, y, 1., 1.),
                    items,
                    width: 300.,
                    focus: None,
                    scroll: Scroll::default(),
                    up: false,
                });
            }
            Cmd::History(i, choice) => {
                let a = self.acc.get(i).ok_or(self.tr("Account unavailable"))?;
                self.confirm(
                    self.tr("Download history?"),
                    &localized!(
                        self.lib.language, "Download {} for {} ({}). This may use substantial bandwidth and disk space. Encrypted copies stay on this PC.", "Tải {} cho {} ({}). Thao tác có thể dùng nhiều băng thông và dung lượng đĩa. Bản sao mã hóa được lưu trên máy này.",
                        if choice % 2 == 1 { self.tr("headers and message text") } else { self.tr("headers") },
                        a.addr,
                        if choice >= 2 { self.tr("all folders").to_string() } else { self.tr(FOLDERS[self.folder]).to_string() }
                    ),
                    self.tr("Download"),
                    Cmd::HistoryNow(i, choice),
                )
            }
            Cmd::HistoryNow(i, choice) => {
                self.dialog = None;
                self.layout();
                self.history(i, choice)?
            }
            Cmd::StopHistory => {
                if let Some(s) = &self.history_stop {
                    s.store(true, Ordering::Relaxed);
                }
            }
            Cmd::KeyMenu(i) => {
                let letters: Vec<u8> = (b'A'..=b'Z').filter(|k| *k != b'X').collect();
                let items = letters
                    .iter()
                    .map(|k| {
                        let action = self
                            .lib
                            .letter(*k)
                            .and_then(|id| organize::KEYS.iter().find(|v| v.1 == id))
                            .map_or("", |v| self.tr(v.2));
                        item((*k as char).to_string(), None, Cmd::BindKey(i, *k)).hint(action)
                    })
                    .collect();
                let (x, y) = self.mouse;
                self.menu = Some(Menu {
                    anchor: Rect::new(x, y, 1., 1.),
                    items,
                    width: 200.,
                    focus: None,
                    scroll: Scroll::default(),
                    up: false,
                });
            }
            Cmd::BindKey(i, k) => {
                self.lib.bind(i, k)?;
                self.dirty = true;
            }
            Cmd::ResetKeys => {
                self.lib.keys.clear();
                self.dirty = true;
            }
            _ => {}
        }
        Ok(())
    }
    fn history(&mut self, i: usize, choice: usize) -> R<()> {
        let a = self.acc.get(i).ok_or(self.tr("Account unavailable"))?.clone();
        let folders = if choice >= 2 {
            (0..6).collect::<Vec<_>>()
        } else {
            vec![self.folder]
        };
        let bodies = choice % 2 == 1;
        let stop = Arc::new(AtomicBool::new(false));
        self.history_stop = Some(stop.clone());
        let tx = self.tx.clone();
        let language = self.lib.language;
        self.status = language.text("Downloading history…").into();
        let hwnd = self.h as usize;
        thread::spawn(move || {
            let ping = || unsafe {
                PostMessageW(hwnd as HWND, READY_MAIL, 0, 0);
            };
            let mut failed = 0;
            let mut missed = 0;
            let mut done = 0;
            for f in folders {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                match history::backfill(&a, f, &tx, &stop) {
                    Ok(rows) => {
                        let ids: Vec<Mail> = if bodies {
                            rows.iter()
                                .map(|m| Mail {
                                    owner: a.addr.clone(),
                                    id: m.id.clone(),
                                    ..Default::default()
                                })
                                .collect()
                        } else {
                            Vec::new()
                        };
                        done += 1;
                        if tx.send(Event::History((a.addr.clone(), f), rows)).is_err() {
                            return;
                        }
                        ping();
                        for (i, m) in ids.iter().enumerate() {
                            if stop.load(Ordering::Relaxed) {
                                break;
                            }
                            if history::save_body(&a, f, m).is_err() {
                                missed += 1
                            }
                            if i % 10 == 0 {
                                let _ = tx.send(Event::Progress(localized!(
                                    language, "History · {} · {} / {}", "Lịch sử thư · {} · {} / {}",
                                    language.text(FOLDERS[f]),
                                    i + 1,
                                    ids.len()
                                )));
                                ping();
                            }
                            thread::sleep(std::time::Duration::from_millis(80));
                        }
                    }
                    Err(_) => failed += 1,
                }
            }
            let _ = tx.send(Event::HistoryEnd(localized!(
                language, "History {} · {done} folders · {failed} unavailable · {missed} skipped", "Lịch sử thư {} · {done} thư mục · {failed} lỗi · Bỏ qua {missed} thư",
                if stop.load(Ordering::Relaxed) { language.text("stopped") } else { language.text("downloaded") }
            )));
            ping();
        });
        Ok(())
    }
    fn add(&mut self) -> R<()> {
        if self.connecting {
            return Ok(());
        }
        let val = |i: usize| txt(self.edits.form[i]).trim().to_string();
        let mut a = Account {
            addr: val(0).to_lowercase(),
            alerts: true,
            ..Default::default()
        };
        if a.addr.parse::<lettre::Address>().is_err() {
            return Err(self.tr("Check the email address").into());
        }
        if self.acc.iter().any(|b| b.addr == a.addr) {
            return Err(self.tr("This account is already added").into());
        }
        let secret = txt(self.edits.form[1]);
        if secret.is_empty() {
            return Err(localized!(self.lib.language, "Enter the {}", "Nhập {}", self.tr(form_labels(self.provider)[1].unwrap_or("password")).to_lowercase()).into());
        }
        let host_ok = |host: &str| {
            host.len() <= 253
                && host.contains('.')
                && host.split('.').all(|p| {
                    !p.is_empty()
                        && p.len() <= 63
                        && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
        };
        match self.provider {
            4 => {
                let url = jmap::endpoint(&val(2))?;
                if secret.chars().any(char::is_whitespace) {
                    return Err(self.tr("Check the API token").into());
                }
                a.jmap = url.into();
                a.pass = secret;
            }
            3 => {
                a.imap = val(2).to_lowercase();
                a.smtp = val(3).to_lowercase();
                a.user = val(4);
                a.pass = secret;
                if !host_ok(&a.imap) || !host_ok(&a.smtp) {
                    return Err(self.tr("Enter both server names without protocol or port").into());
                }
                if a.user.is_empty() {
                    a.user = a.addr.clone()
                }
            }
            0 => {
                a.pass = google_code(&secret).ok_or(self.tr("Paste the 16-character app password from Google."))?;
            }
            1 => {
                a.client = secret.trim().into();
                if a.client.len() != 36
                    || !a.client.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
                {
                    return Err(self.tr("Expected a Microsoft application GUID").into());
                }
            }
            _ => {
                a.pass = secret;
                a.host = val(2).to_lowercase();
                let user = val(4);
                let domain = val(3);
                if !host_ok(&a.host) || user.is_empty() {
                    return Err(self.tr("Enter the EWS host name and Windows user name").into());
                }
                a.user = if domain.is_empty() {
                    user
                } else {
                    format!("{domain}\\{user}")
                };
            }
        }
        self.connecting = true;
        self.setup_error.clear();
        self.device_code.clear();
        self.animate();
        let tx = self.tx.clone();
        let hwnd = self.h as usize;
        thread::spawn(move || {
            let (inner, outer) = channel();
            let relay = tx.clone();
            thread::spawn(move || {
                while let Ok(e) = outer.recv() {
                    let _ = relay.send(e);
                    unsafe {
                        PostMessageW(hwnd as HWND, READY_MAIL, 0, 0);
                    }
                }
            });
            let check = || -> R<Account> {
                if !a.client.is_empty() {
                    enroll(&mut a, &inner)?
                }
                a.exec(0, Job::List(1))?;
                Ok(a)
            };
            let _ = tx.send(Event::Added(check().map_err(|e| e.to_string())));
            unsafe {
                PostMessageW(hwnd as HWND, READY_MAIL, 0, 0);
            }
        });
        Ok(())
    }
}
