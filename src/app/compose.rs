//! Compose window, drafts, scheduled send and undo send.
use super::*;
use crate::outbox::CopyMail;
use crate::theme::icon;

pub const TOOLS: [(char, Cmd, &str); 7] = [
    ('A', Cmd::FormatMenu, "Formatting options"),
    (icon::ATTACH, Cmd::Attach, "Attach files"),
    (icon::LINK, Cmd::LinkDialog(false), "Insert link (Ctrl+K)"),
    ('\u{E899}', Cmd::EmojiMenu, "Insert emoji"),
    (icon::CLOUD, Cmd::LinkDialog(true), "Insert Google Drive link"),
    (icon::IMAGE, Cmd::Photo, "Insert photos below message"),
    (icon::EDIT, Cmd::Signature, "Insert signature"),
];

impl App {
    pub fn compose_edits(&self) -> [HWND; 5] {
        [
            self.edits.to,
            self.edits.cc,
            self.edits.bcc,
            self.edits.subject,
            self.edits.body,
        ]
    }
    pub fn fields(&self) -> [String; 5] {
        self.compose_edits().map(txt)
    }
    pub fn write(&mut self, kind: Kind) -> R<()> {
        if self.compose.as_ref().is_some_and(|c| !c.min) {
            self.save_copy(None)?;
        }
        let m = if kind == Kind::New {
            Mail::default()
        } else {
            self.picked.clone().ok_or(self.tr("Open a message first"))?
        };
        let details = self
            .displayed
            .as_ref()
            .and_then(|b| b.details())
            .cloned()
            .unwrap_or_default();
        let a = if kind == Kind::New {
            self.current()
                .or_else(|| self.acc.iter().find(|a| a.addr == self.lib.default_from))
                .or(self.acc.first())
        } else {
            self.acc.iter().find(|a| a.addr == m.owner)
        }
        .cloned()
        .ok_or(self.tr("Add an account first"))?;
        let reply = matches!(kind, Kind::Reply | Kind::ReplyAll);
        let forward = kind == Kind::Forward;
        let to = if reply {
            if details.reply.is_empty() {
                m.from.clone()
            } else {
                details.reply.clone()
            }
        } else {
            String::new()
        };
        let mut seen = HashSet::from([email_of(&to).to_lowercase(), a.addr.to_lowercase()]);
        let cc = if kind == Kind::ReplyAll {
            details
                .to
                .iter()
                .chain(&details.cc)
                .filter(|s| seen.insert(s.to_lowercase()))
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            String::new()
        };
        let files = if forward { details.files.clone() } else { vec![] };
        let mut text = if a.signature.is_empty() {
            String::new()
        } else {
            format!("\r\n\r\n{}", a.signature)
        };
        let mut subject = String::new();
        if forward || reply {
            let prefix = if forward { "Fwd:" } else { "Re:" };
            subject = if m.subject.to_lowercase().starts_with(&prefix.to_lowercase()) {
                m.subject.clone()
            } else {
                format!("{prefix} {}", m.subject)
            };
            let body = self.reader.plain.replace("\r\n", "\n");
            if forward {
                text += &format!(
                    "\r\n\r\n---------- Forwarded message ---------\r\nFrom: {}\r\nDate: {}\r\nSubject: {}\r\nTo: {}\r\n\r\n{}",
                    m.from,
                    long_date(m.stamp, language::Language::En).split(" (").next().unwrap_or(""),
                    m.subject,
                    details.to.join(", "),
                    body.replace('\n', "\r\n")
                );
            } else {
                let quoted = body
                    .lines()
                    .map(|l| {
                        if l.is_empty() {
                            ">".to_string()
                        } else {
                            format!("> {l}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\r\n");
                text += &format!(
                    "\r\n\r\nOn {}, {} wrote:\r\n{}",
                    long_date(m.stamp, language::Language::En)
                        .split(" (")
                        .next()
                        .unwrap_or(""),
                    m.from,
                    quoted
                );
            }
        }
        self.outbox.next();
        self.compose = Some(Compose {
            kind,
            from: a.addr.clone(),
            files,
            cc: !cc.is_empty(),
            bcc: false,
            max: false,
            min: false,
            suggestions: vec![],
            field: 0,
        });
        set(self.edits.to, &to);
        set(self.edits.cc, &cc);
        set(self.edits.bcc, "");
        set(self.edits.subject, &subject);
        format::put(self.edits.body, &text, &[]);
        self.menu = None;
        self.layout();
        unsafe {
            if !self.smoke {
                windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(if to.is_empty() {
                    self.edits.to
                } else {
                    self.edits.body
                });
            }
        }
        Ok(())
    }
    pub fn compose_cmd(&mut self, cmd: Cmd) -> R<bool> {
        if self.compose.is_none() {
            return Ok(matches!(
                cmd,
                Cmd::Send
                    | Cmd::SendLaterMenu
                    | Cmd::SendLater(_)
                    | Cmd::SaveDraft
                    | Cmd::Discard
                    | Cmd::DiscardNow
                    | Cmd::CloseCompose
                    | Cmd::Attach
                    | Cmd::RemoveFile(_)
                    | Cmd::Bold
                    | Cmd::Italic
                    | Cmd::Underline
                    | Cmd::FromMenu
                    | Cmd::From(_)
                    | Cmd::ShowCc
                    | Cmd::ShowBcc
                    | Cmd::ComposeMax
                    | Cmd::ComposeMin
                    | Cmd::Suggest(_)
            ) && !matches!(cmd, Cmd::SendLater(_)));
        }
        match cmd {
            Cmd::Send => {
                let draft = self.outgoing()?;
                if draft.title.trim().is_empty() && draft.text.trim().is_empty() {
                    return Err(self.tr("Add a subject or message").into());
                }
                self.defer(10)?;
                self.toast(self.tr("Sending…"), Some((self.tr("Undo").into(), Cmd::UndoSend)));
            }
            Cmd::SendLaterMenu => {
                let mut items = vec![header(self.tr("Schedule send"))];
                for (label, secs) in features::DELAYS {
                    items.push(item(self.tr(label), Some(icon::CLOCK), Cmd::SendLater(secs)))
                }
                let (x, y) = self.mouse;
                self.menu = Some(Menu {
                    anchor: Rect::new(x, y, 1., 1.),
                    items,
                    width: 250.,
                    focus: None,
                    scroll: Scroll::default(),
                    up: true,
                });
            }
            Cmd::SendLater(secs) => {
                self.outgoing()?;
                self.defer(secs)?;
                let when = long_date(features::now() + secs, self.lib.language);
                self.toast(
                    &localized!(
                        self.lib.language,
                        "Send scheduled for {}",
                        "Đã hẹn gửi vào {}",
                        when.split(" (").next().unwrap_or("")
                    ),
                    Some((self.tr("Undo").into(), Cmd::UndoSend)),
                );
            }
            Cmd::SaveDraft => {
                self.save_copy(None)?;
                self.say(self.tr("Draft saved on this PC"))
            }
            Cmd::CloseCompose => {
                let empty = self.fields().iter().all(|s| s.trim().is_empty())
                    && self.compose.as_ref().is_some_and(|c| c.files.is_empty());
                if empty {
                    self.outbox.remove(self.outbox.editing)?;
                } else {
                    self.save_copy(None)?;
                }
                self.compose = None;
                self.layout();
                if !empty {
                    self.toast(self.tr("Draft saved"), Some((self.tr("Outbox").into(), Cmd::Outbox)));
                }
            }
            Cmd::Discard | Cmd::DiscardNow => {
                self.outbox.remove(self.outbox.editing)?;
                self.compose = None;
                self.layout();
                self.say(self.tr("Draft discarded"))
            }
            Cmd::FormatMenu | Cmd::AppearanceMenu(_) | Cmd::EmojiMenu | Cmd::MoreTools(_) => {
                let items = match cmd {
                    Cmd::AppearanceMenu(color) => {
                        let labels: &[&str] = if color {
                            &["Automatic", "Blue", "Red", "Green", "Purple"]
                        } else {
                            &["Normal", "Small", "Large", "Huge"]
                        };
                        labels
                            .iter()
                            .enumerate()
                            .map(|(i, label)| item(self.tr(label), None, Cmd::Appearance(color, i)))
                            .collect()
                    }
                    Cmd::FormatMenu => vec![
                        item(self.tr("Text size"), None, Cmd::AppearanceMenu(false)),
                        item(self.tr("Text color"), None, Cmd::AppearanceMenu(true)),
                        item(self.tr("Undo"), Some(icon::UNDO), Cmd::EditUndo(false)),
                        item(self.tr("Redo"), Some('\u{E7A6}'), Cmd::EditUndo(true)),
                        item(self.tr("Bold (Ctrl+B)"), Some(icon::BOLD), Cmd::Bold),
                        item(self.tr("Italic (Ctrl+I)"), Some(icon::ITALIC), Cmd::Italic),
                        item(self.tr("Underline (Ctrl+U)"), Some(icon::UNDERLINE), Cmd::Underline),
                        item(self.tr("Strikethrough"), None, Cmd::Strike),
                        item(self.tr("Remove formatting"), None, Cmd::ClearStyle),
                        item(self.tr("Bullet"), None, Cmd::InsertText("• ")),
                        item(self.tr("Quote"), None, Cmd::InsertText("> ")),
                    ],
                    Cmd::EmojiMenu => [
                        "😀", "😊", "😂", "😍", "🥳", "👍", "🙏", "❤️", "🎉", "✅", "👋", "🔥", "⭐", "🚀", "💡", "👌",
                        "🤝", "👏", "💪", "💯", "📌", "📅", "📎", "💌", "🌷", "☕", "🤔", "😅", "🙏🏻", "😉", "😎", "✨",
                    ]
                    .into_iter()
                    .map(|s| item(s, None, Cmd::InsertText(s)))
                    .collect(),
                    Cmd::MoreTools(n) => {
                        let mut items: Vec<_> = TOOLS
                            .into_iter()
                            .skip(n)
                            .map(|(ic, c, label)| item(self.tr(label), (ic != 'A').then_some(ic), c))
                            .collect();
                        items.push(item(self.tr("Save draft (Ctrl+S)"), Some(icon::SAVE), Cmd::SaveDraft));
                        items.push(item(self.tr("Schedule send"), Some(icon::CLOCK), Cmd::SendLaterMenu));
                        items.push(item(self.tr("Full screen"), Some(icon::EXPAND), Cmd::ComposeMax));
                        items
                    }
                    _ => unreachable!(),
                };
                let (x, y) = self.mouse;
                self.menu = Some(Menu {
                    anchor: Rect::new(x, y, 1., 1.),
                    items,
                    width: if cmd == Cmd::EmojiMenu { 304. } else { 260. },
                    focus: None,
                    scroll: Scroll::default(),
                    up: true,
                });
            }
            Cmd::LinkDialog(drive) => {
                self.dialog = Some(Dialog {
                    title: self
                        .tr(if drive {
                            "Insert Google Drive link"
                        } else {
                            "Insert link (Ctrl+K)"
                        })
                        .into(),
                    body: self
                        .tr(if drive {
                            "Paste a Drive or Docs sharing link. Check access before sending."
                        } else {
                            "Enter an HTTP or HTTPS address. It will replace the selected text."
                        })
                        .into(),
                    buttons: vec![
                        (self.tr("Cancel").into(), Cmd::CloseDialog, false),
                        (self.tr("Insert").into(), Cmd::InsertLink(drive), true),
                    ],
                    input: true,
                    sections: vec![],
                });
                set(self.edits.dialog, "");
                self.layout();
                if !self.smoke {
                    unsafe {
                        windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.edits.dialog);
                    }
                }
            }
            Cmd::Appearance(_, _)
            | Cmd::InsertLink(_)
            | Cmd::InsertText(_)
            | Cmd::Signature
            | Cmd::ClearStyle
            | Cmd::EditUndo(_) => {
                let h = self.edits.body;
                match cmd {
                    Cmd::InsertLink(drive) => {
                        let Some(url) = format::web_url(txt(self.edits.dialog).trim(), drive) else {
                            let msg = self
                                .tr(if drive {
                                    "Use an HTTPS link from drive.google.com or docs.google.com."
                                } else {
                                    "Enter a valid HTTP or HTTPS address."
                                })
                                .to_owned();
                            if let Some(d) = &mut self.dialog {
                                d.body = msg;
                            }
                            self.layout();
                            return Ok(true);
                        };
                        self.dialog = None;
                        self.layout();
                        format::insert(h, &url, true);
                    }
                    Cmd::InsertText(s) => format::insert(h, s, false),
                    Cmd::Signature => {
                        let owner = &self.compose.as_ref().unwrap().from;
                        let sig = self
                            .acc
                            .iter()
                            .find(|a| &a.addr == owner)
                            .map(|a| a.signature.as_str())
                            .filter(|s| !s.is_empty())
                            .ok_or(self.tr("Set a signature in account settings first."))?;
                        format::insert(h, sig, false);
                    }
                    Cmd::Appearance(color, i) => format::appearance(h, (!color).then_some(i), color.then_some(i)),
                    Cmd::ClearStyle => format::clear(h),
                    Cmd::EditUndo(redo) => {
                        send(h, if redo { WM_USER + 84 } else { WM_UNDO }, 0, 0);
                    }
                    _ => unreachable!(),
                }
                if !self.smoke {
                    unsafe {
                        windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(h);
                    }
                }
                self.touch_draft();
            }
            Cmd::Attach | Cmd::Photo => {
                let paths = choose_many(self.h, cmd == Cmd::Photo);
                if !paths.is_empty() {
                    self.add_files(paths, cmd == Cmd::Photo)?;
                }
            }
            Cmd::RemoveFile(i) => {
                if let Some(c) = &mut self.compose {
                    if i < c.files.len() {
                        c.files.remove(i);
                    }
                }
                self.touch_draft();
                self.layout()
            }
            Cmd::Bold | Cmd::Italic | Cmd::Underline | Cmd::Strike => {
                let bit = match cmd {
                    Cmd::Bold => 1,
                    Cmd::Italic => 2,
                    Cmd::Strike => 8,
                    _ => 4,
                };
                format::toggle(self.edits.body, bit);
                self.touch_draft()
            }
            Cmd::FromMenu => {
                let c = self.compose.as_ref().unwrap();
                if c.kind != Kind::New && c.kind != Kind::Draft {
                    return Err(self
                        .tr("Replies are sent from the account that received the message")
                        .into());
                }
                let items = self
                    .acc
                    .iter()
                    .enumerate()
                    .map(|(i, a)| item(a.addr.clone(), Some(icon::PERSON), Cmd::From(i)).checked(a.addr == c.from))
                    .collect();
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
            Cmd::From(i) => {
                let new = self.acc.get(i).cloned().ok_or(self.tr("Account unavailable"))?;
                let c = self.compose.as_mut().unwrap();
                let old = self
                    .acc
                    .iter()
                    .find(|a| a.addr == c.from)
                    .map(|a| a.signature.clone())
                    .unwrap_or_default();
                let body = txt(self.edits.body);
                let mut text = if old.is_empty() {
                    body.clone()
                } else {
                    body.strip_suffix(&format!("\r\n\r\n{old}"))
                        .or_else(|| body.strip_suffix(&format!("\r\r{}", old.replace("\r\n", "\r"))))
                        .unwrap_or(&body)
                        .to_owned()
                };
                if !new.signature.is_empty() {
                    text += &format!("\r\n\r\n{}", new.signature)
                }
                let spans = format::styles(self.edits.body, &body)?;
                format::put(self.edits.body, &text, &spans);
                c.from = new.addr.clone();
                self.touch_draft();
            }
            Cmd::ShowCc => {
                if let Some(c) = &mut self.compose {
                    c.cc = true
                }
                self.layout();
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.edits.cc);
                }
            }
            Cmd::ShowBcc => {
                if let Some(c) = &mut self.compose {
                    c.bcc = true
                }
                self.layout();
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.edits.bcc);
                }
            }
            Cmd::ComposeMax => {
                if let Some(c) = &mut self.compose {
                    c.max = !c.max;
                    c.min = false;
                }
                self.layout()
            }
            Cmd::ComposeMin => {
                if let Some(c) = &mut self.compose {
                    c.min = !c.min;
                }
                self.layout()
            }
            Cmd::Suggest(addr) => {
                let field = self.compose.as_ref().map_or(0, |c| c.field);
                let h = [self.edits.to, self.edits.cc, self.edits.bcc][field.clamp(0, 2) as usize];
                let cur = txt(h);
                let keep = cur
                    .rfind([',', ';'])
                    .map(|i| cur[..=i].to_string() + " ")
                    .unwrap_or_default();
                let v = format!("{keep}{addr}, ");
                set(h, &v);
                send(h, 0xb1, v.encode_utf16().count(), v.encode_utf16().count() as isize);
                if let Some(c) = &mut self.compose {
                    c.suggestions.clear()
                }
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(h);
                }
                self.touch_draft()
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    /// Address suggestions for the recipient field being edited.
    pub fn suggest(&mut self, field: i32) {
        let h = [self.edits.to, self.edits.cc, self.edits.bcc][field.clamp(0, 2) as usize];
        let cur = txt(h);
        let token = cur.rsplit([',', ';']).next().unwrap_or("").trim().to_lowercase();
        let mut out = vec![];
        if token.len() >= 1 {
            let mut seen = HashSet::new();
            let already: HashSet<String> = cur.split([',', ';']).map(|s| email_of(s).to_lowercase()).collect();
            let mut push = |s: &str| {
                let e = email_of(s).to_lowercase();
                if e.contains('@')
                    && !already.contains(&e)
                    && (e.contains(&token) || s.to_lowercase().contains(&token))
                    && seen.insert(e)
                {
                    out.push(s.trim().to_string())
                }
            };
            for ((_, f), v) in &self.data {
                for m in v {
                    if *f == 1 {
                        continue;
                    }
                    push(&m.from);
                }
            }
            for a in &self.acc {
                push(&a.addr)
            }
        }
        out.sort_by_key(|s| (!email_of(s).to_lowercase().starts_with(&token), s.len()));
        out.truncate(6);
        if let Some(c) = &mut self.compose {
            c.suggestions = out;
            c.field = field;
        }
        self.invalidate()
    }
    pub fn touch_draft(&mut self) {
        if self.compose.is_some() {
            self.outbox.next_save = features::now() + 2
        }
    }
    pub fn outgoing(&self) -> R<Draft> {
        Draft::parse(
            &self.fields(),
            &self.compose.as_ref().map(|c| c.files.clone()).unwrap_or_default(),
        )
    }
    pub fn save_copy(&mut self, due: Option<i64>) -> R<()> {
        let Some(c) = &self.compose else { return Ok(()) };
        let fields = self.fields();
        let mut copy = CopyMail {
            id: self.outbox.editing,
            from: c.from.clone(),
            runs: format::styles(self.edits.body, &fields[4])?,
            fields,
            files: c.files.clone(),
            due,
            review: false,
        };
        if due.is_some() {
            copy.draft()?;
            let a = self
                .acc
                .iter()
                .find(|a| a.addr == c.from)
                .ok_or(self.tr("No sending account"))?;
            for file in &mut copy.files {
                if matches!(file.source, Source::Local(_)) {
                    file.source = Source::Bytes(file.load(a)?.into())
                }
            }
        }
        self.outbox.update(copy)?;
        self.outbox.next_save = 0;
        Ok(())
    }
    pub fn defer(&mut self, seconds: i64) -> R<()> {
        self.save_copy(Some(features::now() + seconds))?;
        self.compose = None;
        self.layout();
        Ok(())
    }
    pub fn undo_send(&mut self) -> R<()> {
        let index = self
            .outbox
            .saved
            .iter()
            .position(|m| m.due.is_some() && Some(m.id) != self.outbox.in_flight)
            .ok_or(self.tr("Nothing to undo"))?;
        self.edit_copy(index, true)?;
        self.say(self.tr("Sending cancelled"));
        Ok(())
    }
    pub fn edit_copy(&mut self, i: usize, undo: bool) -> R<()> {
        let mut copy = self.outbox.saved[i].clone();
        if Some(copy.id) == self.outbox.in_flight {
            return Err(self.tr("Already sending").into());
        }
        if !self.acc.iter().any(|a| a.addr == copy.from) {
            return Err(self.tr("The sending account was removed").into());
        }
        if copy.due.is_some() {
            copy.due = None;
            self.outbox.update(copy.clone())?;
            if !undo {
                self.say(self.tr("Scheduled send cancelled. Edit and send again."));
            }
        }
        if copy.review {
            self.say(self.tr("Delivery may have succeeded. Check Sent before sending again."));
        }
        if self.compose.is_some() {
            self.save_copy(None)?;
        }
        self.outbox.editing = copy.id;
        self.outbox.next_save = 0;
        self.compose = Some(Compose {
            kind: Kind::Draft,
            from: copy.from.clone(),
            files: copy.files.clone(),
            cc: !copy.fields[1].is_empty(),
            bcc: !copy.fields[2].is_empty(),
            max: false,
            min: false,
            suggestions: vec![],
            field: 0,
        });
        for (h, s) in self.compose_edits().into_iter().zip(&copy.fields) {
            if h == self.edits.body {
                format::put(h, s, &copy.runs)
            } else {
                set(h, s)
            }
        }
        self.menu = None;
        self.layout();
        Ok(())
    }
    pub fn tick_outbox(&mut self) -> R<()> {
        let t = features::now();
        if self.compose.is_some() && self.outbox.next_save > 0 && t >= self.outbox.next_save {
            self.outbox.next_save = 0;
            if self.fields().iter().any(|s| !s.trim().is_empty()) {
                self.save_copy(None)?;
            }
        }
        if self.outbox.in_flight.is_some() {
            return Ok(());
        }
        let Some(item) = self
            .outbox
            .saved
            .iter()
            .filter(|m| m.due.is_some_and(|at| at <= t) && !m.review)
            .min_by_key(|m| m.due)
        else {
            return Ok(());
        };
        let a = self
            .acc
            .iter()
            .find(|a| a.addr == item.from)
            .ok_or(self.tr("Scheduled account unavailable"))?
            .clone();
        let copy = self.outbox.claim(item.id)?;
        let draft = copy.draft()?;
        self.outbox.in_flight = Some(copy.id);
        self.status = self.tr("Sending…").into();
        self.job(a, 0, Job::Send(draft));
        Ok(())
    }
    pub fn drop_files(&mut self, paths: Vec<PathBuf>) -> R<()> {
        self.add_files(paths, false)
    }
    fn add_files(&mut self, paths: Vec<PathBuf>, inline_photo: bool) -> R<()> {
        if self.compose.is_none() {
            self.write(Kind::New)?;
        }
        let language = self.lib.language;
        let c = self.compose.as_mut().unwrap();
        let mut files = c.files.clone();
        for p in paths {
            let meta = fs::metadata(&p)?;
            if !meta.is_file() {
                return Err(self.tr("Choose regular files").into());
            }
            let size = meta.len() as usize;
            if size > LIMIT || files.iter().map(|f| f.size).fold(size, usize::saturating_add) > LIMIT {
                return Err(self.tr("Attachments are limited to 20 MB in total").into());
            }
            files.push(FilePart {
                inline_photo,
                name: clean(
                    &p.file_name()
                        .ok_or(language.text("Missing filename"))?
                        .to_string_lossy(),
                ),
                size,
                source: Source::Local(p),
            });
        }
        c.files = files;
        c.min = false;
        self.touch_draft();
        self.layout();
        Ok(())
    }
}
pub fn choose_many(h: HWND, photos: bool) -> Vec<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buf = vec![0u16; 65536];
    unsafe {
        let mut dlg: OPENFILENAMEW = std::mem::zeroed();
        dlg.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as _;
        let filter = w("Images\0*.png;*.jpg;*.jpeg;*.gif;*.webp\0");
        if photos {
            dlg.lpstrFilter = filter.as_ptr();
        }
        dlg.hwndOwner = h;
        dlg.lpstrFile = buf.as_mut_ptr();
        dlg.nMaxFile = buf.len() as _;
        dlg.Flags = OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_FILEMUSTEXIST
            | OFN_ALLOWMULTISELECT
            | OFN_DONTADDTORECENT;
        if GetOpenFileNameW(&mut dlg) == 0 {
            return vec![];
        }
    }
    use std::os::windows::ffi::OsStringExt;
    let parts: Vec<PathBuf> = buf
        .split(|c| *c == 0)
        .take_while(|s| !s.is_empty())
        .map(|s| std::ffi::OsString::from_wide(s).into())
        .collect();
    match parts.len() {
        0 => vec![],
        1 => parts,
        _ => parts[1..].iter().map(|f| parts[0].join(f)).collect(),
    }
}
