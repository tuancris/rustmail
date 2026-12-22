//! Command dispatch: every button, menu item and shortcut ends up in `run`.
use super::*;
use crate::theme::icon;

impl App {
    pub fn run(&mut self, cmd: Cmd) {
        if let Err(e) = self.exec(cmd) {
            self.say(self.tr(&e.to_string()))
        }
        self.invalidate();
    }
    fn target(&self) -> R<Mail> {
        self.picked
            .clone()
            .or_else(|| self.cursor.and_then(|i| self.rows.get(i).cloned()))
            .ok_or_else(|| self.tr("Select a message first").into())
    }
    fn account_of(&self, m: &Mail) -> R<Account> {
        self.acc
            .iter()
            .find(|a| a.addr == m.owner)
            .cloned()
            .ok_or_else(|| self.tr("Account unavailable").into())
    }
    fn open_menu(&mut self, anchor: Rect, items: Vec<MenuItem>, width: f32) {
        self.menu = Some(Menu {
            anchor,
            items,
            width,
            focus: None,
            scroll: Scroll::default(),
            up: false,
        });
        self.hover = None;
        self.invalidate();
    }
    /// Menu anchored to the element under the mouse, or the given rectangle.
    fn menu_here(&mut self, items: Vec<MenuItem>, width: f32) {
        let (x, y) = self.mouse;
        let anchor = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(x, y))
            .map(|(r, _)| *r)
            .unwrap_or(Rect::new(x, y, 1., 1.));
        self.open_menu(anchor, items, width)
    }
    pub fn confirm(&mut self, title: &str, body: &str, ok: &str, cmd: Cmd) {
        self.dialog = Some(Dialog {
            title: title.into(),
            body: body.into(),
            buttons: vec![(self.tr("Cancel").into(), Cmd::CloseDialog, false), (ok.into(), cmd, true)],
            input: false,
            sections: vec![],
        });
        self.menu = None;
        self.layout();
    }
    pub fn info(&mut self, title: &str, body: &str) {
        self.dialog = Some(Dialog {
            title: title.into(),
            body: body.into(),
            buttons: vec![(self.tr("OK").into(), Cmd::CloseDialog, true)],
            input: false,
            sections: vec![],
        });
        self.menu = None;
        self.layout();
    }
    pub fn exec(&mut self, cmd: Cmd) -> R<()> {
        let mut close_menu = true;
        match cmd {
            Cmd::None | Cmd::CloseMenu => {}
            Cmd::CloseDialog => {
                self.dialog = None;
                self.layout()
            }
            Cmd::DismissSnack => self.snack = None,
            Cmd::Compose => self.write(Kind::New)?,
            Cmd::Reply => self.write(Kind::Reply)?,
            Cmd::ReplyAll => self.write(Kind::ReplyAll)?,
            Cmd::Forward => self.write(Kind::Forward)?,
            Cmd::FocusSearch => {
                self.screen = Screen::Mail;
                self.layout();
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.edits.search);
                }
                send(self.edits.search, 0xb1, 0, -1);
            }
            Cmd::ClearSearch => {
                set(self.edits.search, "");
                self.query.clear();
                self.render();
            }
            Cmd::Sync => {
                self.updated.clear();
                self.sync();
                self.say(self.tr("Checking for new mail…"))
            }
            Cmd::Folder(f) => {
                self.go(f, 0);
            }
            Cmd::View(v) => {
                if v >= 6 {
                    let gmail: Vec<_> = self
                        .acc
                        .iter()
                        .filter(|a| a.gmail() && self.current().is_none_or(|c| c.addr == a.addr))
                        .cloned()
                        .collect();
                    for a in gmail {
                        self.category(a, v)
                    }
                }
                let folder = if (1..=4).contains(&v) || v >= 6 { 0 } else { self.folder };
                self.go(folder, v);
            }
            Cmd::Unread(u) => {
                self.unread_only = u;
                self.list_scroll.to(0., false);
                self.render()
            }
            Cmd::Account(i) => {
                self.account = i;
                self.marked.clear();
                self.remember();
                if self.picked.is_some() {
                    self.close_reader()
                }
                self.list_scroll.to(0., false);
                self.screen = Screen::Mail;
                self.refresh_folder();
                self.layout();
                self.render()
            }
            Cmd::Label(name) => {
                self.lib.active = name;
                self.view = 0;
                self.unread_only = false;
                self.screen = Screen::Mail;
                if self.picked.is_some() {
                    self.close_reader()
                }
                self.list_scroll.to(0., false);
                self.layout();
                self.render()
            }
            Cmd::Open(i) => {
                self.screen = Screen::Mail;
                self.open(i)
            }
            Cmd::Conversation(i) => self.open(i),
            Cmd::AskPurge(m) => return self.ask_purge(vec![m]),
            Cmd::RowAct(i, inner) => {
                if self.folder == 4 && *inner == Cmd::Delete {
                    let m = self.rows.get(i).cloned().ok_or(self.tr("Select a message first"))?;
                    return self.ask_purge(vec![m]);
                }
                if self.picked.is_none() {
                    self.cursor = Some(i);
                }
                return self.exec(*inner);
            }
            Cmd::Back => {
                if self.dialog.is_some() {
                    self.dialog = None;
                    self.layout();
                } else if self.screen != Screen::Mail {
                    if self.screen == Screen::Setup && self.acc.is_empty() {
                        return Ok(());
                    }
                    self.screen = Screen::Mail;
                    self.layout();
                } else if self.picked.is_some() {
                    self.close_reader()
                } else if !self.marked.is_empty() {
                    self.marked.clear()
                } else if !self.query.is_empty() {
                    self.exec(Cmd::ClearSearch)?
                }
            }
            Cmd::Prev | Cmd::Next => {
                let len = self.rows.len();
                if len == 0 {
                    return Ok(());
                }
                let cur = self
                    .picked
                    .as_ref()
                    .and_then(|p| self.rows.iter().position(|m| m.owner == p.owner && m.id == p.id))
                    .or(self.cursor);
                let next = match (cur, cmd == Cmd::Next) {
                    (None, _) => 0,
                    (Some(i), true) => (i + 1).min(len - 1),
                    (Some(i), false) => i.saturating_sub(1),
                };
                if self.picked.is_some() {
                    self.open(next)
                } else {
                    self.cursor = Some(next);
                    self.ensure_visible(next)
                }
            }
            Cmd::Archive => self.move_to(5)?,
            Cmd::Delete => {
                let m = self.target()?;
                if self.folder == 4 {
                    return self.ask_purge(vec![m]);
                }
                let a = self.account_of(&m)?;
                self.queue(m, Job::Trash(self.target()?.id), a, self.tr("Moved to Trash"))?
            }
            Cmd::Junk => self.move_to(if self.folder == 3 { 0 } else { 3 })?,
            Cmd::MoveTo(f) => self.move_to(f)?,
            Cmd::ToggleRead => {
                let m = self.target()?;
                self.exec(Cmd::MarkRead(m.unread))?
            }
            Cmd::MarkRead(read) => {
                let m = self.target()?;
                let a = self.account_of(&m)?;
                self.update_flag(&m.owner, self.folder, &m.id, read);
                self.job(a, self.folder, Job::Seen(m.id.clone(), read));
                if !read && self.picked.is_some() {
                    self.close_reader()
                }
                self.render();
            }
            Cmd::Star => {
                let m = self.target()?;
                self.toggle_star(&m)
            }
            Cmd::StarRow(i) => {
                if let Some(m) = self.rows.get(i).cloned() {
                    self.toggle_star(&m)
                }
            }
            Cmd::SnoozeMenu | Cmd::RemindMenu => {
                let m = self.target()?;
                let k = key_for(&m, self.folder);
                let snooze = cmd == Cmd::SnoozeMenu;
                let map = if snooze { &self.lib.snooze } else { &self.lib.reminders };
                let mut items = vec![header(if snooze { self.tr("Snooze until…") } else { self.tr("Remind me…") })];
                if map.contains_key(&k) {
                    items.push(item(
                        if snooze { self.tr("Unsnooze") } else { self.tr("Cancel reminder") },
                        Some(icon::CLOSE),
                        if snooze { Cmd::Snooze(0) } else { Cmd::Remind(0) },
                    ));
                }
                for (label, secs) in features::DELAYS {
                    items.push(item(
                        self.tr(label),
                        Some(icon::CLOCK),
                        if snooze { Cmd::Snooze(secs) } else { Cmd::Remind(secs) },
                    ))
                }
                self.menu_here(items, 260.);
                close_menu = false;
            }
            Cmd::Snooze(secs) | Cmd::Remind(secs) => {
                let m = self.target()?;
                let k = key_for(&m, self.folder);
                let snooze = matches!(cmd, Cmd::Snooze(_));
                let map = if snooze {
                    &mut self.lib.snooze
                } else {
                    &mut self.lib.reminders
                };
                if secs == 0 {
                    map.remove(&k);
                    self.say(if snooze { self.tr("Unsnoozed") } else { self.tr("Reminder cancelled") });
                } else {
                    map.insert(k, features::now() + secs);
                    let when = long_date(features::now() + secs, self.lib.language);
                    let when = when.split(" (").next().unwrap_or("").to_string();
                    self.say(&localized!(
                        self.lib.language, "{} until {when}", "{} đến {when}",
                        if snooze { self.tr("Snoozed") } else { self.tr("Reminder set") }
                    ));
                    if snooze && self.picked.is_some() {
                        self.close_reader()
                    }
                }
                self.dirty = true;
                self.render()
            }
            Cmd::MoveMenu => {
                let mut items = vec![header(self.tr("Move to"))];
                for (i, (n, ic)) in [
                    (self.tr("Inbox"), icon::INBOX),
                    (self.tr("Junk"), icon::SPAM),
                    (self.tr("Trash"), icon::DELETE),
                    (self.tr("Archive"), icon::ARCHIVE),
                ]
                .iter()
                .enumerate()
                {
                    let dest = [0, 3, 4, 5][i];
                    if dest != self.folder {
                        items.push(item(*n, Some(*ic), Cmd::MoveTo(dest)))
                    }
                }
                self.menu_here(items, 220.);
                close_menu = false;
            }
            Cmd::LabelMenu => {
                let m = self.target()?;
                let k = key_for(&m, self.folder);
                let mut names: Vec<_> = self.lib.labels.keys().cloned().collect();
                names.sort();
                let mut items = vec![header(self.tr("Label as"))];
                for n in names {
                    let on = self.lib.labels[&n].contains(&k);
                    items.push(item(n.clone(), Some(icon::TAG), Cmd::ToggleLabel(n)).checked(on))
                }
                items.push(sep());
                items.push(item(self.tr("Create new label"), Some(icon::ADD), Cmd::NewLabel));
                self.menu_here(items, 240.);
                close_menu = false;
            }
            Cmd::ToggleLabel(name) => {
                let k = key_for(&self.target()?, self.folder);
                let keys = self.lib.labels.entry(name.clone()).or_default();
                if !keys.remove(&k) {
                    keys.insert(k);
                    self.say(&localized!(self.lib.language, "Labelled “{name}”", "Đã gắn nhãn “{name}”"))
                } else {
                    self.say(&localized!(self.lib.language, "Removed label “{name}”", "Đã bỏ nhãn “{name}”"))
                }
                self.dirty = true;
                self.render()
            }
            Cmd::NewLabel => {
                self.dialog = Some(Dialog {
                    title: self.tr("New label").into(),
                    body: self.tr("Labels are stored on this PC.").into(),
                    buttons: vec![
                        (self.tr("Cancel").into(), Cmd::CloseDialog, false),
                        (self.tr("Create").into(), Cmd::CreateLabel, true),
                    ],
                    input: true,
                    sections: vec![],
                });
                set(self.edits.dialog, "");
                self.layout();
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.edits.dialog);
                }
            }
            Cmd::CreateLabel => {
                let name = txt(self.edits.dialog).trim().to_string();
                if name.is_empty() || name.chars().any(char::is_control) || name.len() > 60 {
                    return Err(self.tr("Enter a label name").into());
                }
                if self.lib.labels.contains_key(&name) {
                    return Err(self.tr("That label already exists").into());
                }
                let target = self.picked.clone().or_else(|| self.cursor.and_then(|i| self.rows.get(i).cloned()));
                let entry = self.lib.labels.entry(name.clone()).or_default();
                if let Some(m) = target {
                    entry.insert(key_for(&m, self.folder));
                }
                self.dialog = None;
                self.dirty = true;
                self.layout();
                self.render();
                self.say(&localized!(self.lib.language, "Label “{name}” created", "Đã tạo nhãn “{name}”"))
            }
            Cmd::DeleteLabel(name) => self.confirm(
                self.tr("Delete label?"),
                &localized!(self.lib.language, "“{name}” will be removed. Messages are kept.", "Nhãn “{name}” sẽ bị xóa. Các thư vẫn được giữ."),
                self.tr("Delete"),
                Cmd::DeleteLabelNow(name),
            ),
            Cmd::DeleteLabelNow(name) => {
                self.lib.labels.remove(&name);
                if self.lib.active.as_ref() == Some(&name) {
                    self.lib.active = None
                }
                self.dialog = None;
                self.dirty = true;
                self.layout();
                self.render()
            }
            Cmd::BlockSender => {
                let m = self.target()?;
                let who = features::sender(&m);
                if who.is_empty() {
                    return Err(self.tr("No sender address").into());
                }
                let id = format!("{}\n{who}", m.owner);
                if self.lib.blocked.remove(&id) {
                    self.dirty = true;
                    self.render();
                    self.say(&localized!(self.lib.language, "Unblocked {who}", "Đã bỏ chặn {who}"));
                } else {
                    self.confirm(
                        &localized!(self.lib.language, "Block {who}?", "Chặn {who}?"),
                        self.tr("Messages from this sender will be hidden from your inbox and notifications on this PC."),
                        self.tr("Block"),
                        Cmd::BlockNow,
                    )
                }
            }
            Cmd::BlockNow => {
                let m = self.target()?;
                let who = features::sender(&m);
                self.lib.blocked.insert(format!("{}\n{who}", m.owner));
                self.dialog = None;
                self.dirty = true;
                if self.picked.is_some() {
                    self.close_reader()
                }
                self.layout();
                self.render();
                self.say(&localized!(self.lib.language, "Blocked {who}", "Đã chặn {who}"))
            }
            Cmd::MoreMenu => {
                let m = self.target()?;
                let k = key_for(&m, self.folder);
                let starred = self.lib.stars.contains(&k);
                let mut items = vec![
                    item(self.tr("Reply"), Some(icon::REPLY), Cmd::Reply).hint(self.key_hint(13, "R")),
                    item(self.tr("Reply all"), Some(icon::REPLY_ALL), Cmd::ReplyAll).hint(self.key_hint(57, "A")),
                    item(self.tr("Forward"), Some(icon::FORWARD), Cmd::Forward).hint(self.key_hint(56, "F")),
                    sep(),
                    item(if starred { self.tr("Remove star") } else { self.tr("Add star") }, Some(if starred { icon::STAR_FILL } else { icon::STAR }), Cmd::Star).hint(self.key_hint(77, "S")),
                    item(if m.unread { self.tr("Mark as read") } else { self.tr("Mark as unread") }, Some(if m.unread { icon::READ } else { icon::UNREAD }), Cmd::ToggleRead).hint(self.key_hint(91, "U")),
                    item(self.tr("Snooze…"), Some(icon::CLOCK), Cmd::SnoozeMenu).hint(self.key_hint(92, "H")),
                    item(self.tr("Remind me…"), Some(icon::BELL), Cmd::RemindMenu),
                    item(self.tr("Label as…"), Some(icon::TAG), Cmd::LabelMenu),
                    item(self.tr("Move to…"), Some(icon::MOVE), Cmd::MoveMenu).hint(self.key_hint(93, "V")),
                    sep(),
                    item(localized!(self.lib.language, "Find emails from {}", "Tìm thư từ {}", compact(&name_of(&m.from), 24)), Some(icon::SEARCH), Cmd::FromSender),
                    item(if self.lib.blocked(&m) { self.tr("Unblock sender") } else { self.tr("Block sender") }, Some(icon::BLOCK), Cmd::BlockSender),
                    item(self.tr("Show verification code"), Some(icon::KEY), Cmd::ShowCode),
                    item(self.tr("Download as text…"), Some(icon::DOWNLOAD), Cmd::SaveText),
                    item(self.tr("Select all text"), Some(icon::SEL_ALL), Cmd::SelectBody),
                ];
                if self.reader.blocked > 0 {
                    items.push(item(self.tr("Show images"), Some(icon::IMAGE), Cmd::ShowImages));
                }
                items.push(sep());
                items.push(item(self.tr("Zoom in"), Some(icon::ZOOM_IN), Cmd::ZoomIn).hint("Ctrl +"));
                items.push(item(self.tr("Zoom out"), Some(icon::ZOOM_OUT), Cmd::ZoomOut).hint("Ctrl −"));
                if (self.reader.zoom - 1.).abs() > 0.01 {
                    items.push(item(localized!(self.lib.language, "Reset zoom ({}%)", "Đặt lại thu phóng ({}%)", (self.reader.zoom * 100.).round()), None, Cmd::ZoomReset).hint("Ctrl 0"));
                }
                self.menu_here(items, 280.);
                close_menu = false;
            }
            Cmd::RowMenu(i) => {
                let Some(m) = self.rows.get(i).cloned() else { return Ok(()) };
                self.cursor = Some(i);
                let starred = self.lib.stars.contains(&key_for(&m, self.folder));
                let items = vec![
                    item(self.tr("Open"), Some(icon::OPEN), Cmd::Open(i)),
                    sep(),
                    item(self.tr("Archive"), Some(icon::ARCHIVE), Cmd::Archive),
                    item(self.tr(if self.folder == 4 { "Delete forever" } else { "Delete" }), Some(icon::DELETE), if self.folder == 4 { Cmd::AskPurge(m.clone()) } else { Cmd::Delete }),
                    item(if m.unread { self.tr("Mark as read") } else { self.tr("Mark as unread") }, Some(if m.unread { icon::READ } else { icon::UNREAD }), Cmd::ToggleRead),
                    item(if starred { self.tr("Remove star") } else { self.tr("Add star") }, Some(icon::STAR), Cmd::Star),
                    item(self.tr("Snooze…"), Some(icon::CLOCK), Cmd::SnoozeMenu),
                    item(self.tr("Move to…"), Some(icon::MOVE), Cmd::MoveMenu),
                    item(self.tr("Label as…"), Some(icon::TAG), Cmd::LabelMenu),
                    sep(),
                    item(self.tr("Select"), Some(icon::BOX_CHECK), Cmd::Check(i)),
                    item(localized!(self.lib.language, "Find emails from {}", "Tìm thư từ {}", compact(&name_of(&m.from), 24)), Some(icon::SEARCH), Cmd::FromSender),
                ];
                let (x, y) = self.mouse;
                self.open_menu(Rect::new(x, y, 1., 1.), items, 250.);
                close_menu = false;
            }
            Cmd::FromSender => {
                let m = self.target()?;
                let q = format!("from:\"{}\"", features::sender(&m));
                set(self.edits.search, &q);
                self.query = q;
                self.view = 0;
                if self.picked.is_some() {
                    self.close_reader()
                }
                self.render()
            }
            Cmd::SaveText => {
                let m = self.target()?;
                if let Some(path) = choose(self.h, Some(&format!("{}.txt", compact(&m.subject, 60)))) {
                    use std::io::Write;
                    let mut file = fs::OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(path)?;
                    write!(
                        file,
                        "{}\r\nFrom: {}\r\nDate: {}\r\n\r\n{}",
                        m.subject,
                        m.from,
                        long_date(m.stamp, self.lib.language),
                        self.reader.plain.replace('\n', "\r\n")
                    )?;
                    self.say(self.tr("Text saved"))
                }
            }
            Cmd::ShowCode => {
                let code = self
                    .reader
                    .code
                    .clone()
                    .ok_or(self.tr("No verification code found in this message"))?;
                clipboard(self.h, &code);
                self.say(&localized!(self.lib.language, "Code {code} copied", "Đã sao chép mã {code}"))
            }
            Cmd::CopyText(s) => {
                clipboard(self.h, &s);
                self.say(self.tr("Copied"))
            }
            Cmd::Copy => {
                if let (Some(p), Some((a, b))) = (&self.reader.page, self.reader.sel) {
                    let t = p.selected_text(a, b);
                    if !t.is_empty() {
                        clipboard(self.h, &t);
                    }
                }
            }
            Cmd::SelectBody => {
                if let Some(p) = &self.reader.page {
                    self.reader.sel = p.all();
                }
            }
            Cmd::OpenLink(url) => {
                if url.to_ascii_lowercase().starts_with("mailto:") {
                    self.write(Kind::New)?;
                    let to = url[7..].split('?').next().unwrap_or("");
                    let to = percent_decode(to);
                    set(self.edits.to, &to);
                    if let Some(q) = url.split_once('?').map(|x| x.1) {
                        for part in q.split('&') {
                            if let Some(v) = part.strip_prefix("subject=") {
                                set(self.edits.subject, &percent_decode(v))
                            }
                        }
                    }
                } else if html::safe_url(&url) {
                    open_url(self.h, &url)
                }
            }
            Cmd::CopyLink(url) => {
                clipboard(self.h, &url);
                self.say(self.tr("Link copied"))
            }
            Cmd::SaveFile(i) | Cmd::OpenFile(i) => {
                let files = self
                    .displayed
                    .as_ref()
                    .and_then(|b| b.details())
                    .map(|d| d.files.clone())
                    .unwrap_or_default();
                let file = files.get(i).cloned().ok_or(self.tr("Attachment unavailable"))?;
                if matches!(file.source, Source::Unavailable) {
                    return Err(self.tr("This attachment is too large or unsupported").into());
                }
                let m = self.picked.clone().ok_or(self.tr("Open a message first"))?;
                let a = self.account_of(&m)?;
                if matches!(cmd, Cmd::OpenFile(_)) {
                    let ext = file.name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                    if ["exe", "bat", "cmd", "com", "scr", "ps1", "vbs", "js", "msi", "lnk", "hta", "jar", "reg", "pif", "cpl", "wsf", "dll"].contains(&ext.as_str()) {
                        return Err(self.tr("Executable attachments can only be saved").into());
                    }
                    let dir = std::env::temp_dir().join("RustMail").join(format!("{}", features::now()));
                    fs::create_dir_all(&dir)?;
                    let path = dir.join(clean(&file.name));
                    let tx = self.tx.clone();
                    let hwnd = self.h as usize;
                    self.say(self.tr("Opening attachment…"));
                    let language = self.lib.language;
                    thread::spawn(move || {
                        let r = file.save(&a, &path).map_err(|e| e.to_string());
                        if r.is_ok() {
                            open_url(hwnd as HWND, &path.to_string_lossy());
                        }
                        let _ = tx.send(Event::Progress(String::new()));
                        if let Err(e) = r {
                            let _ = tx.send(Event::HistoryEnd(localized!(language, "Could not open attachment · {e}", "Không mở được tệp đính kèm · {e}")));
                        }
                    });
                } else if let Some(path) = choose(self.h, Some(&file.name)) {
                    if path.exists() {
                        let _ = fs::remove_file(&path);
                    }
                    self.say(self.tr("Saving attachment…"));
                    self.job(a, self.folder, Job::Save(file, path))
                }
            }
            Cmd::ShowImages => {
                self.reader.show_images = true;
                self.reader.laid = 0.;
                self.reader.fetching = false;
                self.request_layout()
            }
            Cmd::ZoomIn | Cmd::ZoomOut | Cmd::ZoomReset => {
                self.reader.zoom = match cmd {
                    Cmd::ZoomIn => (self.reader.zoom + 0.1).min(2.5),
                    Cmd::ZoomOut => (self.reader.zoom - 0.1).max(0.5),
                    _ => 1.,
                };
                self.reader.laid = 0.;
                self.request_layout();
                self.say(&localized!(self.lib.language, "Zoom {}%", "Thu phóng {}%", (self.reader.zoom * 100.).round()))
            }
            Cmd::Details => self.reader.details = !self.reader.details,
            Cmd::Settings => {
                self.screen = Screen::Settings;
                self.settings_account = self.account.unwrap_or(0);
                self.load_signature();
                self.layout();
            }
            Cmd::SettingsTab(t) => {
                self.settings_tab = t;
                self.settings_scroll.to(0., false);
                self.layout()
            }
            Cmd::SetLanguage(language) => {
                if language != self.lib.language {
                    let previous = self.lib.language;
                    let dirty = self.dirty;
                    self.lib.language = language;
                    self.dirty = true;
                    if let Err(error) = self.persist() {
                        self.lib.language = previous;
                        self.dirty = dirty;
                        return Err(error);
                    }
                    self.settings_scroll.to(0., false);
                    self.snack = None;
                    self.tip = None;
                    self.hover = None;
                    self.apply_language();
                    self.layout();
                }
            }
            Cmd::AddAccount => {
                self.screen = Screen::Setup;
                self.setup_error.clear();
                self.layout();
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.edits.form[0]);
                }
            }
            Cmd::ToggleTheme => {
                self.lib.dark = !self.lib.dark;
                self.dirty = true;
                self.apply_theme();
            }
            Cmd::ToggleNav => {
                self.lib.nav_small = !self.lib.nav_small;
                self.dirty = true;
                self.layout()
            }
            Cmd::ToggleSplit => {
                self.lib.single = !self.lib.single;
                self.dirty = true;
                self.layout();
                self.request_layout()
            }
            Cmd::ToggleGrouped => {
                self.lib.grouped = !self.lib.grouped;
                self.dirty = true;
                self.render()
            }
            Cmd::ToggleCompact => {
                self.lib.compact = !self.lib.compact;
                self.dirty = true;
            }
            Cmd::ToggleImages => {
                self.lib.block_images = !self.lib.block_images;
                self.dirty = true;
            }
            Cmd::ToggleTray => {
                self.lib.exit_on_close = !self.lib.exit_on_close;
                self.dirty = true;
            }
            Cmd::TogglePreviews => {
                self.lib.quiet_previews = !self.lib.quiet_previews;
                self.dirty = true;
            }
            Cmd::TogglePrivate => {
                if self.history_stop.is_some() {
                    return Err(self.tr("Stop the history download first").into());
                }
                if self.lib.private {
                    self.lib.private = false;
                    self.dirty = true;
                    self.persist()?;
                    self.say(self.tr("Offline copies enabled"))
                } else {
                    self.confirm(
                        self.tr("Disable offline copies?"),
                        self.tr("Downloaded headers, history and message text on this PC will be deleted. Accounts and drafts are kept."),
                        self.tr("Delete and disable"),
                        Cmd::PrivateNow,
                    )
                }
            }
            Cmd::PrivateNow => {
                history::clear(None)?;
                self.lib.full.clear();
                self.lib.private = true;
                self.dirty = true;
                self.dialog = None;
                self.persist()?;
                self.layout();
                self.say(self.tr("Offline copies disabled"))
            }
            Cmd::Outbox => {
                let mut items = vec![header(self.tr("Outbox · drafts on this PC"))];
                for m in &self.outbox.saved {
                    items.push(item(m.label(self.lib.language), Some(if m.due.is_some() { icon::CLOCK } else { icon::DRAFT }), Cmd::OpenDraft(m.id)));
                }
                if self.outbox.saved.is_empty() {
                    items.push(MenuItem {
                        label: self.tr("Nothing here. Drafts you save appear here.").into(),
                        ..sep()
                    });
                }
                self.menu_here(items, 420.);
                close_menu = false;
            }
            Cmd::OpenDraft(id) => {
                let i = self
                    .outbox
                    .saved
                    .iter()
                    .position(|m| m.id == id)
                    .ok_or(self.tr("Draft not found"))?;
                self.edit_copy(i, false)?
            }
            Cmd::UndoSend => self.undo_send()?,
            Cmd::Undo => {
                if let Some(p) = self.pending.pop() {
                    self.hidden.remove(&(p.mail.owner.clone(), p.mail.id.clone()));
                    self.render();
                    self.say(self.tr("Action undone"));
                } else {
                    self.undo_send()?
                }
            }
            Cmd::Help => {
                let k = |id: i32, d: char| self.key_char(id, d).to_ascii_uppercase().to_string();
                let rows = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
                let own = |v: Vec<(String, &str)>| v.into_iter().map(|(a, b)| (a, b.to_string())).collect::<Vec<_>>();
                let sections = vec![
                    (self.tr("General").to_string(), own(vec![
                        (k(10, 'C'), self.tr("Compose")),
                        ("/".into(), self.tr("Search")),
                        ("?".into(), self.tr("Keyboard shortcuts")),
                        ("F5".into(), self.tr("Sync now")),
                        ("Ctrl+,".into(), self.tr("Settings")),
                        ("Ctrl+1…9".into(), self.tr("Switch account")),
                    ])),
                    (self.tr("Navigation").to_string(), own(vec![
                        (format!("{} / {}", k(95, 'J'), k(96, 'K')), self.tr("Newer / older")),
                        ("Enter".into(), self.tr("Open conversation")),
                        ("Esc".into(), self.tr("Back / close")),
                        ("X".into(), self.tr("Select")),
                        ("Ctrl+A".into(), self.tr("Select all")),
                    ])),
                    (self.tr("Actions").to_string(), own(vec![
                        (k(13, 'R'), self.tr("Reply")),
                        (k(57, 'A'), self.tr("Reply all")),
                        (k(56, 'F'), self.tr("Forward")),
                        (k(77, 'S'), self.tr("Star")),
                        (k(91, 'U'), self.tr("Read / unread")),
                        (k(92, 'H'), self.tr("Snooze")),
                        (k(94, 'E'), self.tr("Archive")),
                        ("#".into(), self.tr("Delete")),
                        ("!".into(), self.tr("Report junk")),
                        (k(93, 'V'), self.tr("Move to")),
                        ("Z / Ctrl+Z".into(), self.tr("Undo")),
                    ])),
                    (self.tr("Reading").to_string(), rows(&[("Ctrl+C", self.tr("Copy text")), ("Ctrl++ / Ctrl+−", self.tr("Zoom in / out")), ("Ctrl+0", self.tr("Reset zoom"))])),
                    (self.tr("Compose").to_string(), rows(&[("Ctrl+Enter", self.tr("Send")), ("Ctrl+S", self.tr("Save draft")), ("Ctrl+B / I / U", self.tr("Bold / italic / underline"))])),
                    (self.tr("Search").to_string(), rows(&[
                        ("from:alex", self.tr("Sender")),
                        ("subject:\"report\"", self.tr("Subject")),
                        ("has:attachment", self.tr("With files")),
                        ("is:unread", self.tr("Unread / read / starred")),
                        ("after:2026-01-01", self.tr("Date (also before:)")),
                        ("-word", self.tr("Exclude")),
                        ("account:work", self.tr("One account")),
                    ])),
                ];
                self.dialog = Some(Dialog {
                    title: self.tr("Keyboard shortcuts").into(),
                    body: String::new(),
                    buttons: vec![(self.tr("Close").into(), Cmd::CloseDialog, true)],
                    input: false,
                    sections,
                });
                self.adv = None;
                self.menu = None;
                self.dialog_scroll = Scroll::default();
                self.layout();
            }
            Cmd::SearchOptions => {
                if self.adv.is_some() {
                    self.adv = None;
                } else {
                    self.screen = Screen::Mail;
                    let q = txt(self.edits.search);
                    let a = features::Adv::parse(&q, features::now());
                    for (h, v) in self.edits.adv.into_iter().zip([&a.from, &a.subject, &a.words, &a.without]) {
                        set(h, v);
                    }
                    self.adv = Some(a);
                }
                self.layout();
                if self.adv.is_some() {
                    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.edits.adv[0]) };
                    send(self.edits.adv[0], 0xb1, 0, -1);
                }
            }
            Cmd::CloseSearchOptions => {
                self.adv = None;
                self.layout()
            }
            Cmd::AdvWithinMenu => {
                let cur = self.adv.as_ref().map_or(0, |a| a.within);
                let items = features::WITHIN
                    .iter()
                    .enumerate()
                    .map(|(i, (l, _))| item(self.tr(l), None, Cmd::AdvWithin(i)).checked(i == cur))
                    .collect();
                self.menu_here(items, 200.);
                close_menu = false;
            }
            Cmd::AdvWithin(i) => {
                if let Some(a) = &mut self.adv {
                    a.within = i
                }
            }
            Cmd::AdvFlag(f) => {
                if let Some(a) = &mut self.adv {
                    let v = match f {
                        0 => &mut a.attachment,
                        1 => &mut a.unread,
                        _ => &mut a.starred,
                    };
                    *v = !*v
                }
            }
            Cmd::AdvClear => {
                for h in self.edits.adv {
                    set(h, "")
                }
                self.adv = Some(features::Adv::default());
            }
            Cmd::AdvSearch => {
                let Some(mut a) = self.adv.take() else { return Ok(()) };
                [a.from, a.subject, a.words, a.without] = self.edits.adv.map(txt);
                let q = a.query(features::now());
                set(self.edits.search, &q);
                self.query.clear();
                self.layout();
                unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.h) };
                self.search_now();
                if self.query.is_empty() {
                    self.render()
                }
            }
            Cmd::SelectAll => {
                self.marked = self.rows.iter().map(|m| key_for(m, self.folder)).collect()
            }
            Cmd::SelectNone => self.marked.clear(),
            Cmd::SelectRead | Cmd::SelectUnread => {
                let want = cmd == Cmd::SelectUnread;
                self.marked = self
                    .rows
                    .iter()
                    .filter(|m| m.unread == want)
                    .map(|m| key_for(m, self.folder))
                    .collect()
            }
            Cmd::SelectMenu => {
                let items = vec![
                    item(self.tr("All"), None, Cmd::SelectAll),
                    item(self.tr("None"), None, Cmd::SelectNone),
                    item(self.tr("Read"), None, Cmd::SelectRead),
                    item(self.tr("Unread"), None, Cmd::SelectUnread),
                ];
                self.menu_here(items, 160.);
                close_menu = false;
            }
            Cmd::Check(i) => {
                if let Some(m) = self.rows.get(i) {
                    let k = key_for(m, self.folder);
                    if !self.marked.remove(&k) {
                        self.marked.insert(k);
                    }
                    self.cursor = Some(i);
                }
            }
            Cmd::Bulk(i) => {
                let selected = self.selected();
                if selected.is_empty() {
                    return Err(self.tr("Select messages first").into());
                }
                if i == 8 && self.folder == 4 {
                    return self.ask_purge(selected);
                }
                if i <= 2 {
                    for m in &selected {
                        let k = key_for(m, self.folder);
                        if i == 1 {
                            self.lib.stars.insert(k);
                        } else if i == 2 {
                            self.lib.stars.remove(&k);
                        }
                    }
                    self.marked.clear();
                    self.dirty = true;
                    self.render();
                } else if i == 3 || i == 4 {
                    self.exec(Cmd::BulkNow(i))?
                } else {
                    let names = ["", "", "", self.tr("Mark read"), self.tr("Mark unread"), self.tr("Move to Inbox"), self.tr("Archive"), self.tr("Move to Junk"), self.tr("Move to Trash")];
                    if selected.len() > 1 {
                        self.confirm(
                            &localized!(self.lib.language, "{} {} conversations?", "{} {} hội thoại?", names[i], selected.len()),
                            &localized!(self.lib.language, "This applies to {} account(s) on the server.", "Thao tác áp dụng cho {} tài khoản trên máy chủ.", selected.iter().map(|m| &m.owner).collect::<HashSet<_>>().len()),
                            names[i],
                            Cmd::BulkNow(i),
                        )
                    } else {
                        self.exec(Cmd::BulkNow(i))?
                    }
                }
            }
            Cmd::BulkNow(i) => {
                self.dialog = None;
                self.layout();
                self.bulk(i, self.selected())?
            }
            Cmd::Purge(messages) => {
                self.dialog = None;
                self.layout();
                if self.folder != 4 || messages.is_empty() {
                    return Err(self.tr("Select messages first").into());
                }
                self.bulk(9, messages)?
            }
            Cmd::LoadMore => {
                if self.limit < 2000 {
                    self.limit = (self.limit + 100).min(2000);
                    self.sync();
                    self.say(self.tr("Loading more messages…"))
                }
            }
            Cmd::AccountMenu => {
                let mut items = vec![header(self.tr("Accounts"))];
                items.push(item(self.tr("All accounts"), Some(icon::PEOPLE), Cmd::Account(None)).checked(self.account.is_none()));
                for (i, a) in self.acc.iter().enumerate() {
                    items.push(item(a.addr.clone(), Some(icon::PERSON), Cmd::Account(Some(i))).checked(self.account == Some(i)).hint(if i < 9 { format!("Ctrl+{}", i + 1) } else { String::new() }));
                }
                items.push(sep());
                items.push(item(self.tr("Add another account"), Some(icon::ADD), Cmd::AddAccount));
                items.push(item(self.tr("Manage accounts"), Some(icon::SETTINGS), Cmd::SettingsTab(1)));
                self.menu_here(items, 320.);
                close_menu = false;
            }
            Cmd::Quit => {
                self.quitting = true;
                unsafe {
                    PostMessageW(self.h, WM_CLOSE, 0, 0);
                }
            }
            Cmd::Restore => self.restore(),
            // compose, settings and setup
            c => {
                close_menu = !matches!(c, Cmd::FormatMenu | Cmd::AppearanceMenu(_) | Cmd::EmojiMenu | Cmd::MoreTools(_) | Cmd::SendLaterMenu | Cmd::FromMenu | Cmd::HistoryMenu | Cmd::KeyMenu(_));
                if !self.compose_cmd(c.clone())? {
                    self.settings_cmd(c)?;
                }
            }
        }
        if close_menu {
            self.menu = None;
        }
        Ok(())
    }
    pub fn key_char(&self, cmd: i32, default: char) -> char {
        self.lib.keys.get(&cmd).map_or(default, |k| *k as char)
    }
    pub fn key_hint(&self, cmd: i32, default: &str) -> String {
        self.lib
            .keys
            .get(&cmd)
            .map_or(default.to_string(), |k| (*k as char).to_string())
    }
    fn go(&mut self, folder: usize, view: usize) {
        self.screen = Screen::Mail;
        self.marked.clear();
        self.lib.active = None;
        self.view = view;
        self.unread_only = false;
        self.folder = folder;
        if self.picked.is_some() {
            self.close_reader()
        }
        self.cursor = None;
        self.list_scroll.to(0., false);
        self.limit = 50;
        self.remember();
        self.refresh_folder();
        self.layout();
        self.render()
    }
    fn refresh_folder(&mut self) {
        let who = self.current().map(|a| a.addr.clone());
        for account in self.acc.clone() {
            if who.as_ref().is_some_and(|x| *x != account.addr) {
                continue;
            }
            let k = (account.addr.clone(), self.folder);
            if !self
                .updated
                .get(&k)
                .is_some_and(|t| t.elapsed().as_secs() < 30)
            {
                self.job(account, self.folder, Job::List(self.limit))
            }
        }
    }
    fn toggle_star(&mut self, m: &Mail) {
        let k = key_for(m, self.folder);
        if !self.lib.stars.remove(&k) {
            self.lib.stars.insert(k);
        }
        self.dirty = true;
        if self.view == 1 {
            self.render()
        }
    }
    fn move_to(&mut self, dest: usize) -> R<()> {
        let m = self.target()?;
        if dest == self.folder {
            return Err(localized!(self.lib.language, "Already in {}", "Thư đã ở trong {}", self.tr(FOLDERS[dest])).into());
        }
        let a = self.account_of(&m)?;
        let label = match dest {
            0 => self.tr("Moved to Inbox").to_string(),
            3 => self.tr("Marked as junk").into(),
            5 => self.tr("Archived").into(),
            d => localized!(self.lib.language, "Moved to {}", "Đã chuyển đến {}", self.tr(FOLDERS[d])),
        };
        self.queue(m.clone(), Job::Move(m.id.clone(), dest), a, &label)
    }
    /// Hide the message now and run the server operation after a short undo window.
    fn queue(&mut self, m: Mail, job: Job, a: Account, label: &str) -> R<()> {
        let _ = a;
        let index = self
            .rows
            .iter()
            .position(|x| x.owner == m.owner && x.id == m.id);
        self.hidden.insert((m.owner.clone(), m.id.clone()));
        self.pending.push(Pending {
            at: Instant::now(),
            mail: m.clone(),
            folder: self.folder,
            job,
        });
        let reading = self
            .picked
            .as_ref()
            .is_some_and(|p| p.owner == m.owner && p.id == m.id);
        self.render();
        if reading {
            // Continue with the next message like Gmail's auto-advance.
            let next = index.filter(|i| *i < self.rows.len());
            if let (Some(i), true) = (next, self.split()) {
                self.picked = None;
                self.open(i)
            } else {
                self.close_reader()
            }
        }
        self.toast(label, Some((self.tr("Undo").into(), Cmd::Undo)));
        Ok(())
    }
    pub fn flush_pending(&mut self, all: bool) {
        let mut keep = vec![];
        for p in std::mem::take(&mut self.pending) {
            if all || p.at.elapsed().as_secs() >= 6 {
                if let Some(a) = self.acc.iter().find(|a| a.addr == p.mail.owner).cloned() {
                    if all {
                        let _ = a.exec(p.folder, p.job);
                    } else {
                        self.job(a, p.folder, p.job)
                    }
                }
            } else {
                keep.push(p)
            }
        }
        self.pending = keep;
    }
    pub fn selected(&self) -> Vec<Mail> {
        self.rows
            .iter()
            .filter(|m| self.marked.contains(&key_for(m, self.folder)))
            .cloned()
            .collect()
    }
    fn ask_purge(&mut self, messages: Vec<Mail>) -> R<()> {
        let n = messages.len();
        if n > 200 {
            return Err(self.tr("Select up to 200 messages per operation").into());
        }
        let title = if n == 1 {
            localized!(self.lib.language, "Delete this message forever?", "Xóa vĩnh viễn thư này?")
        } else {
            localized!(self.lib.language, "Delete {n} messages forever?", "Xóa vĩnh viễn {n} thư?")
        };
        self.confirm(&title,
            &localized!(self.lib.language, "This cannot be undone.", "Bạn không thể hoàn tác thao tác này."),
            self.tr("Delete forever"), Cmd::Purge(messages));
        Ok(())
    }
    fn bulk(&mut self, i: usize, selected: Vec<Mail>) -> R<()> {
        if self.batch_running {
            return Err(self.tr("Wait for the current selection to finish").into());
        }
        if selected.len() > 200 {
            return Err(self.tr("Select up to 200 messages per operation").into());
        }
        let dest = match i {
            5 => 0,
            6 => 5,
            7 => 3,
            8 => 4,
            _ => usize::MAX,
        };
        let folder = self.folder;
        if dest == folder {
            return Err(self.tr("Already in that folder").into());
        }
        if i == 3 || i == 4 {
            for m in &selected {
                self.pending_flags.entry((m.owner.clone(), folder)).or_default()
                    .insert(m.id.clone(), m.unread);
            }
            for (k, flags) in &self.pending_flags {
                if let Some(rows) = self.data.get_mut(k) {
                    for row in rows {
                        if flags.contains_key(&row.id) {
                            row.unread = i == 4;
                        }
                    }
                }
                if let Some(m) = &mut self.picked {
                    if m.owner == k.0 && flags.contains_key(&m.id) {
                        m.unread = i == 4;
                    }
                }
            }
            self.dirty = true;
        } else {
            for m in &selected {
                self.hidden.insert((m.owner.clone(), m.id.clone()));
            }
        }
        let accounts = self.acc.clone();
        let tx = self.tx.clone();
        let hwnd = self.h as usize;
        self.batch_running = true;
        self.marked.clear();
        self.render();
        self.animate();
        if self.smoke {
            return Ok(());
        }
        thread::spawn(move || {
            let mut ok = vec![];
            let mut failures = 0;
            let mut imap = HashMap::<String, Vec<Mail>>::new();
            for m in selected {
                if matches!(i, 3 | 4) && accounts.iter().any(|a|
                    a.addr == m.owner && a.host.is_empty() && a.jmap.is_empty())
                {
                    imap.entry(m.owner.clone()).or_default().push(m);
                    continue;
                }
                let op = match i {
                    3 | 4 => Job::Seen(m.id.clone(), i == 3),
                    8 => Job::Trash(m.id.clone()),
                    9 => Job::Purge(m.id.clone()),
                    _ => Job::Move(m.id.clone(), dest),
                };
                if accounts
                    .iter()
                    .find(|a| a.addr == m.owner)
                    .is_some_and(|a| matches!(a.exec(folder, op), Ok(ResultData::Done)))
                {
                    ok.push(m)
                } else {
                    failures += 1;
                }
            }
            for (owner, group) in imap {
                let ids = group.iter().map(|m| m.id.clone()).collect();
                if accounts.iter().find(|a| a.addr == owner).is_some_and(|a|
                    matches!(a.exec(folder, Job::ImapSeen(ids, i == 3)), Ok(ResultData::Done)))
                {
                    ok.extend(group);
                } else {
                    failures += group.len();
                }
            }
            let _ = tx.send(Event::Batch(folder, dest, i, ok, failures));
            unsafe {
                PostMessageW(hwnd as HWND, READY_MAIL, 0, 0);
            }
        });
        Ok(())
    }
    pub fn finished_batch(&mut self, folder: usize, dest: usize, i: usize, ok: Vec<Mail>, failures: usize) {
        self.batch_running = false;
        let completed: HashSet<_> = ok.iter().map(|m| (&m.owner, &m.id)).collect();
        for (k, flags) in self.pending_flags.drain() {
            if self.busy.contains(&k) {
                self.stale_flags.entry(k.clone()).or_default().extend(flags.keys().cloned());
            }
            let rollback = |m: &mut Mail| {
                if let Some(&original) = flags.get(&m.id) {
                    if !completed.contains(&(&m.owner, &m.id)) && m.unread == (i == 4) {
                        m.unread = original;
                    }
                }
            };
            if let Some(rows) = self.data.get_mut(&k) {
                rows.iter_mut().for_each(rollback);
            }
            if let Some(m) = &mut self.picked {
                if self.folder == k.1 && m.owner == k.0 {
                    rollback(m);
                }
            }
            if failures > 0 {
                self.updated.remove(&k);
            }
        }
        for m in ok.iter().filter(|_| !matches!(i, 3 | 4)) {
            if i == 9 && self.folder == folder && self.picked.as_ref().is_some_and(|p| p.owner == m.owner && p.id == m.id) {
                self.close_reader();
            }
            let k = key_for(m, folder);
            let source = (m.owner.clone(), folder);
            if let Some(rows) = self.data.get_mut(&source) {
                rows.retain(|r| r.id != m.id);
                self.updated.remove(&(m.owner.clone(), dest));
                self.lib.bodies.retain(|(id, _)| id != &k);
                self.lib.stars.remove(&k);
                self.lib.snooze.remove(&k);
                self.lib.reminders.remove(&k);
                self.recent.entries.retain(|((a, f, id), _, _)| {
                    !(*a == m.owner && *f == folder && *id == m.id)
                });
            }
            self.hidden.remove(&(m.owner.clone(), m.id.clone()));
            self.updated.remove(&source);
        }
        if failures > 0 {
            self.hidden.clear();
        }
        self.dirty = true;
        self.render();
        self.say(&if i == 9 && failures == 0 {
            localized!(self.lib.language, "Permanently deleted: {}", "Đã xóa vĩnh viễn {} thư", ok.len())
        } else if failures == 0 {
            localized!(self.lib.language, "{} conversation(s) updated", "Đã cập nhật {} hội thoại", ok.len())
        } else {
            localized!(self.lib.language, "{} updated · {} failed", "Đã cập nhật {} · Lỗi {}", ok.len(), failures)
        })
    }
}

pub fn clipboard(h: HWND, text: &str) {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    if cfg!(test) {
        return;
    }
    unsafe {
        if OpenClipboard(h) == 0 {
            return;
        }
        EmptyClipboard();
        let w: Vec<u16> = text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().chain([0]).collect();
        let mem = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        if !mem.is_null() {
            let p = GlobalLock(mem) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                GlobalUnlock(mem);
                SetClipboardData(13, mem as _);
            }
        }
        CloseClipboard();
    }
}
pub fn open_url(h: HWND, url: &str) {
    if cfg!(test) {
        return;
    }
    unsafe {
        ShellExecuteW(
            h,
            wide_of("open").as_ptr(),
            wide_of(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() + 0 && i + 2 <= b.len() - 1 {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
#[test]
fn decode_mailto() {
    assert_eq!(percent_decode("a%40b.org"), "a@b.org");
    assert_eq!(percent_decode("Hello+world%21"), "Hello world!");
}
