use super::*;
use windows::{
    core::HSTRING,
    Data::Xml::Dom::XmlDocument,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager},
};
pub const APP_ID: &str = "RustMail.Desktop";
pub const TEST: &str = "RustMail test notification. No email was sent.";
pub enum Delivery {
    Accepted,
    Disabled,
    Unavailable(String),
}
impl Delivery {
    pub fn status(&self, language: language::Language) -> String {
        match self {
            Self::Accepted => language.text("Test notification sent. If no banner appeared, check Do not disturb and Settings › System › Notifications › RustMail.").into(),
            Self::Disabled => {
                language.text("Windows notifications are turned off for RustMail. Turn them on in Settings › System › Notifications.").into()
            }
            Self::Unavailable(e) => localized!(language, "Windows refused the notification: {e}", "Windows từ chối thông báo: {e}"),
        }
    }
}
fn describe(e: &windows::core::Error) -> String {
    let m = e.message().to_string();
    let m = m.trim();
    if m.is_empty() {
        format!("0x{:08X}", e.code().0 as u32)
    } else {
        format!("{m} (0x{:08X})", e.code().0 as u32)
    }
}
/// Keeps the thread in the Windows Runtime multithreaded apartment.
struct Runtime(bool);
impl Runtime {
    fn start() -> windows::core::Result<Self> {
        match unsafe { RoInitialize(RO_INIT_MULTITHREADED) } {
            Ok(()) => Ok(Self(true)),
            // Already in a single-threaded apartment: toasts work there too.
            Err(e) if e.code().0 as u32 == 0x8001_0106 => Ok(Self(false)),
            Err(e) => Err(e),
        }
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        if self.0 {
            unsafe { RoUninitialize() }
        }
    }
}
fn clean(text: &str, n: usize) -> String {
    let safe: String = text.chars().filter(|c| !c.is_control()).take(n).collect();
    safe.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
#[cfg(test)]
fn build(text: &str) -> windows::core::Result<ToastNotification> {
    build_mail("RustMail", text, "", "")
}
fn build_mail(title: &str, text: &str, footer: &str, key: &str) -> windows::core::Result<ToastNotification> {
    let xml = XmlDocument::new()?;
    let attribution = if footer.is_empty() {
        String::new()
    } else {
        format!(r#"<text placement="attribution">{}</text>"#, clean(footer, 120))
    };
    xml.LoadXml(&HSTRING::from(format!(
        r#"<toast launch="{}"><visual><binding template="ToastGeneric"><text hint-maxLines="1">{}</text><text>{}</text>{attribution}</binding></visual><audio src="ms-winsoundevent:Notification.Mail"/></toast>"#,
        clean(key, 400),
        clean(title, 120),
        clean(text, 300)
    )))?;
    ToastNotification::CreateToastNotification(&xml)
}
/// True only when Windows positively reports notifications as turned off.
/// An unpackaged app that has never shown a toast has no settings entry yet,
/// so `Setting()` fails with ERROR_NOT_FOUND (0x80070490). That must not block
/// delivery: the first `Show` is what creates the entry.
fn blocked(sender: &windows::UI::Notifications::ToastNotifier) -> bool {
    setting_blocks(sender.Setting())
}
fn setting_blocks(s: windows::core::Result<NotificationSetting>) -> bool {
    matches!(s, Ok(v) if v != NotificationSetting::Enabled)
}
/// Registers the AppUserModelID under HKCU\Software\Classes\AppUserModelId.
/// Windows then accepts toasts from RustMail and lists it in Settings ›
/// Notifications even if the Start menu shortcut is missing or was created
/// without the AppUserModelID (portable copy, deleted shortcut, old installer).
pub fn register() {
    use windows_sys::Win32::System::Registry::*;
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    let icon = icon_file();
    let path = wide(&format!("Software\\Classes\\AppUserModelId\\{APP_ID}"));
    let mut key: HKEY = std::ptr::null_mut();
    unsafe {
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        ) != 0
        {
            return;
        }
        let mut values = vec![("DisplayName", "RustMail".to_string())];
        if let Some(i) = icon {
            values.push(("IconUri", i));
        }
        for (name, value) in values {
            let v = wide(&value);
            RegSetValueExW(key, wide(name).as_ptr(), 0, REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32);
        }
        RegCloseKey(key);
    }
}
/// PNG beside the executable used as the notification icon.
fn icon_file() -> Option<String> {
    const PNG: &[u8] = include_bytes!("../packaging/icons/rustmail.png");
    let path = std::env::current_exe().ok()?.parent()?.join("RustMail.png");
    if std::fs::metadata(&path).map(|m| m.len() != PNG.len() as u64).unwrap_or(true) {
        std::fs::write(&path, PNG).ok()?;
    }
    Some(path.to_string_lossy().into_owned())
}
/// Delivers a silent toast straight to the notification centre (no banner,
/// no sound), checks that Windows stored it for RustMail, then removes it.
pub fn verify() -> Result<(), String> {
    let _runtime = Runtime::start().map_err(|e| describe(&e))?;
    let err = |e: windows::core::Error| describe(&e);
    let xml = XmlDocument::new().map_err(err)?;
    xml.LoadXml(&HSTRING::from(
        r#"<toast><visual><binding template="ToastGeneric"><text>RustMail</text><text>Notification check</text></binding></visual><audio silent="true"/></toast>"#,
    ))
    .map_err(err)?;
    let toast = ToastNotification::CreateToastNotification(&xml).map_err(err)?;
    let (tag, group, id) = (HSTRING::from("check"), HSTRING::from("rustmail-check"), HSTRING::from(APP_ID));
    toast.SetTag(&tag).map_err(err)?;
    toast.SetGroup(&group).map_err(err)?;
    toast.SetSuppressPopup(true).map_err(err)?;
    let sender = ToastNotificationManager::CreateToastNotifierWithId(&id).map_err(err)?;
    if blocked(&sender) {
        return Err("Notifications are turned off for RustMail in Windows settings".into());
    }
    let (failed_tx, failed) = std::sync::mpsc::channel::<String>();
    toast
        .Failed(&windows::Foundation::TypedEventHandler::new(
            move |_, args: windows::core::Ref<windows::UI::Notifications::ToastFailedEventArgs>| {
                let code = args.as_ref().and_then(|a| a.ErrorCode().ok()).map(|c| c.0 as u32).unwrap_or(0);
                let _ = failed_tx.send(format!("Show failed (0x{code:08X})"));
                Ok(())
            },
        ))
        .map_err(err)?;
    sender.Show(&toast).map_err(err)?;
    if let Ok(e) = failed.recv_timeout(std::time::Duration::from_millis(1500)) {
        return Err(e);
    }
    let history = ToastNotificationManager::History().map_err(err)?;
    let found = history
        .GetHistoryWithId(&id)
        .map_err(err)?
        .into_iter()
        .any(|t| t.Tag().map(|x| x == tag).unwrap_or(false));
    let _ = history.RemoveGroupedTagWithId(&tag, &group, &id);
    if found {
        Ok(())
    } else {
        Err("Windows accepted the notification but did not keep it".into())
    }
}
/// Window that receives toast activations.
pub static WINDOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
pub const ACTIVATED: u32 = 0x8000 + 21;
static CLICKED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
pub fn take_activation() -> Option<String> {
    CLICKED.lock().ok()?.take()
}
struct Job {
    title: String,
    text: String,
    footer: String,
    key: String,
    reply: Option<std::sync::mpsc::Sender<Delivery>>,
}
static JOBS: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::Sender<Job>>> =
    std::sync::OnceLock::new();
/// Every toast goes through one long-lived thread. It stays in the Windows
/// Runtime apartment for the life of the process, so click events still reach
/// the app minutes after the banner was shown, and the shown toasts are kept
/// alive there instead of being released from a torn-down apartment.
fn submit(job: Job) -> bool {
    let q = JOBS.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        let _ = std::thread::Builder::new()
            .name("notifications".into())
            .spawn(move || worker(rx));
        std::sync::Mutex::new(tx)
    });
    q.lock().map(|tx| tx.send(job).is_ok()).unwrap_or(false)
}
fn worker(rx: std::sync::mpsc::Receiver<Job>) {
    let runtime = Runtime::start();
    let mut alive = std::collections::VecDeque::new();
    for job in rx {
        let r = match &runtime {
            Ok(_) => show(&job, &mut alive).unwrap_or_else(|e| Delivery::Unavailable(describe(&e))),
            Err(e) => Delivery::Unavailable(describe(e)),
        };
        if let Some(reply) = job.reply {
            let _ = reply.send(r);
        }
    }
}
fn show(
    job: &Job,
    alive: &mut std::collections::VecDeque<ToastNotification>,
) -> windows::core::Result<Delivery> {
    let toast = build_mail(&job.title, &job.text, &job.footer, &job.key)?;
    let sender = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?;
    if blocked(&sender) {
        return Ok(Delivery::Disabled);
    }
    let k = job.key.clone();
    toast.Activated(&windows::Foundation::TypedEventHandler::new(move |_, _| {
        if let Ok(mut c) = CLICKED.lock() {
            *c = Some(k.clone())
        }
        let h = WINDOW.load(std::sync::atomic::Ordering::Relaxed);
        if h != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(h as _, ACTIVATED, 0, 0);
            }
        }
        Ok(())
    }))?;
    // Windows can accept Show() and then fail asynchronously; the test button
    // waits briefly for that so it reports the real outcome.
    let (failed_tx, failed) = std::sync::mpsc::channel::<String>();
    toast.Failed(&windows::Foundation::TypedEventHandler::new(
        move |_, args: windows::core::Ref<windows::UI::Notifications::ToastFailedEventArgs>| {
            let code = args
                .as_ref()
                .and_then(|a| a.ErrorCode().ok())
                .map(|c| windows::core::Error::from_hresult(c).message().to_string() + &format!(" (0x{:08X})", c.0 as u32))
                .unwrap_or_else(|| "unknown error".into());
            let _ = failed_tx.send(code);
            Ok(())
        },
    ))?;
    #[cfg(not(test))]
    sender.Show(&toast)?;
    #[cfg(test)]
    panic!("Unexpected notification during test");
    #[allow(unreachable_code)]
    {
        alive.push_back(toast);
        while alive.len() > 24 {
            alive.pop_front();
        }
        if job.reply.is_some() {
            if let Ok(e) = failed.recv_timeout(std::time::Duration::from_millis(1500)) {
                return Ok(Delivery::Unavailable(e));
            }
        }
        Ok(Delivery::Accepted)
    }
}
/// New mail notification with sender, subject and account. Clicking it opens the message.
pub fn mail(title: &str, text: &str, footer: &str, key: &str) {
    submit(Job {
        title: title.into(),
        text: text.into(),
        footer: footer.into(),
        key: key.into(),
        reply: None,
    });
}
/// Test notification; blocks until Windows reports the outcome.
pub fn post(text: &str) -> Delivery {
    let (tx, rx) = std::sync::mpsc::channel();
    if !submit(Job {
        title: "RustMail".into(),
        text: text.into(),
        footer: String::new(),
        key: String::new(),
        reply: Some(tx),
    }) {
        return Delivery::Unavailable("notification thread is not running".into());
    }
    rx.recv_timeout(std::time::Duration::from_secs(10))
        .unwrap_or_else(|_| Delivery::Unavailable("Windows did not answer in time".into()))
}
fn uid(s: &str) -> Option<(&str, u64)> {
    let (scope, num) = s.split_once(':')?;
    Some((scope, num.parse().ok()?))
}
pub fn arrived(
    a: &Account,
    folder: usize,
    previous: Option<&[Mail]>,
    rows: &[Mail],
    lib: &Library,
) -> bool {
    !fresh(a, folder, previous, rows, lib).is_empty()
}
/// Unread messages that were not present in the previous listing.
pub fn fresh<'a>(
    a: &Account,
    folder: usize,
    previous: Option<&[Mail]>,
    rows: &'a [Mail],
    lib: &Library,
) -> Vec<&'a Mail> {
    if folder != 0 || !a.alerts {
        return vec![];
    }
    let Some(old) = previous else { return vec![] };
    let last = old.iter().map(|m| m.stamp).max().unwrap_or(0);
    let high = old.iter().filter_map(|m| uid(&m.id)).max_by_key(|x| x.1);
    rows.iter().filter(|m| {
        if !m.unread
            || m.owner != a.addr
            || lib.blocked(m)
            || lib.snooze.contains_key(&key_for(m, 0))
        {
            return false;
        }
        let fresh = match (high, uid(&m.id)) {
            (Some((v, n)), Some((w, i))) if a.host.is_empty() && a.jmap.is_empty() => {
                v == w && i > n
            }
            _ => old.is_empty() || m.stamp >= last,
        };
        fresh && !old.iter().any(|o| o.id == m.id)
    })
    .collect()
}
#[test]
fn detect_new_mail() {
    let mut a = Account {
        addr: "me@example.org".into(),
        alerts: true,
        ..Default::default()
    };
    let mut lib = Library::default();
    let old = vec![Mail {
        owner: a.addr.clone(),
        id: "1:4".into(),
        stamp: 10,
        ..Default::default()
    }];
    let mut row = Mail {
        owner: a.addr.clone(),
        from: "alex@example.org".into(),
        id: "1:5".into(),
        unread: true,
        stamp: 7,
        ..Default::default()
    };
    let check =
        |a: &Account, m: &Mail, l: &Library| arrived(a, 0, Some(&old), std::slice::from_ref(m), l);
    assert!(!arrived(&a, 0, None, &[row.clone()], &lib));
    assert!(check(&a, &row, &lib));
    assert!(!arrived(&a, 1, Some(&old), &[row.clone()], &lib));
    a.alerts = false;
    assert!(!check(&a, &row, &lib));
    a.alerts = true;
    lib.blocked.insert(format!("{}\n{}", a.addr, row.from));
    assert!(!check(&a, &row, &lib));
    lib.blocked.clear();
    for id in ["1:4", "1:3", "2:8"] {
        row.id = id.into();
        assert!(!check(&a, &row, &lib))
    }
    a.host = "exchange.example.org".into();
    row.id = "ews-id".into();
    row.stamp = 11;
    assert!(check(&a, &row, &lib));
    row.unread = false;
    assert!(!check(&a, &row, &lib));
}
#[test]
fn windows_toast_payload_without_display() {
    let _runtime = Runtime::start().unwrap();
    let t = build("A & B <test> · Thư mới").unwrap();
    let xml = t.Content().unwrap().GetXml().unwrap().to_string();
    assert!(xml.contains("A &amp; B &lt;test&gt; · Thư mới"), "{xml}");
    assert!(build(TEST).is_ok());
    assert!(Delivery::Accepted.status(language::Language::En).contains("Do not disturb"));
    assert!(Delivery::Unavailable("x (0x1)".into()).status(language::Language::En).contains("0x1"));
    // Never-registered app: Setting() fails, delivery must still be attempted.
    let missing = windows::core::Error::from_hresult(windows::core::HRESULT(0x80070490u32 as i32));
    assert!(!setting_blocks(Err(missing)));
    assert!(!setting_blocks(Ok(NotificationSetting::Enabled)));
    assert!(setting_blocks(Ok(NotificationSetting::DisabledForUser)));
}
