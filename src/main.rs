#![windows_subsystem = "windows"]
#[macro_use]
mod language;
mod alerts;
mod app;
mod codes;
mod ews;
mod features;
mod format;
mod gfx;
mod history;
mod html;
mod jmap;
mod mail;
mod message;
mod organize;
mod outbox;
mod picture;
mod reader;
mod rich;
mod theme;
use app::input::{with_app, APP};
use app::*;
use features::{key_for, Library, VIEWS};
use gfx::{Canvas, Fonts};
use mail::*;
use message::*;
use reader::Body;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::*,
        Arc,
    },
    thread,
};
use windows_sys::core::PCWSTR;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Security::Cryptography::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn root() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("RustMail")
}
fn crypt(mut b: Vec<u8>, save: bool) -> R<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: b.len() as _,
            pbData: b.as_mut_ptr(),
        };
        let mut out = std::mem::zeroed();
        let ok = if save {
            CryptProtectData(&input, null(), null(), null(), null(), 1, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), 1, &mut out)
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let r = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Ok(r)
    }
}
fn save(a: &[Account]) -> R<()> {
    let path = root().join("accounts.bin");
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, crypt(serde_json::to_vec(a)?, true)?)?;
    fs::rename(tmp, path)?;
    Ok(())
}
fn load() -> R<Vec<Account>> {
    fs::create_dir_all(root())?;
    let p = root().join("accounts.bin");
    if !p.exists() {
        return Ok(vec![]);
    }
    Ok(serde_json::from_slice(&crypt(fs::read(p)?, false)?)?)
}
pub enum Event {
    Notice(alerts::Delivery, String, bool),
    History((String, usize), Vec<Mail>),
    Progress(String),
    HistoryEnd(String),
    Batch(usize, usize, usize, Vec<Mail>, usize),
    Code(String),
    Added(Result<Account, String>),
    Wake(String),
    Done(String, usize, Job, Result<ResultData, String>),
    Images(u64, Vec<(String, Option<Arc<picture::Picture>>)>),
}
const FOLDERS: [&str; 6] = ["Inbox", "Sent", "Drafts", "Junk", "Trash", "Archive"];
const READY_MAIL: u32 = WM_APP + 12;
fn msg(h: HWND, s: &str, flags: u32) -> i32 {
    if cfg!(test) {
        panic!("Unexpected dialog in UI test: {s}")
    }
    unsafe { MessageBoxW(h, w(s).as_ptr(), w("RustMail").as_ptr(), flags) }
}
fn txt(h: HWND) -> String {
    unsafe {
        let mut b = vec![0; GetWindowTextLengthW(h) as usize + 1];
        let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as _);
        String::from_utf16_lossy(&b[..n as usize])
    }
}
fn set(h: HWND, s: &str) {
    unsafe {
        SetWindowTextW(h, w(s).as_ptr());
    }
}
fn send(h: HWND, m: u32, x: usize, y: isize) -> isize {
    unsafe { SendMessageW(h, m, x, y) }
}

const CLASS: &str = "RustMailMain02";
fn main() {
    if std::env::args().any(|a| a == "--verify-notifications") {
        // Silent end-to-end check used after installation: registers the app,
        // delivers a toast straight to the notification centre without a
        // banner, confirms Windows stored it, then removes it.
        alerts::register();
        std::process::exit(match alerts::verify() {
            Ok(()) => 0,
            Err(e) => {
                let _ = std::fs::write(std::env::temp_dir().join("rustmail-notify-check.txt"), e);
                1
            }
        });
    }
    run(false)
}
fn edit(parent: HWND, class: &str, id: i32, style: u32) -> HWND {
    unsafe {
        CreateWindowExW(
            0,
            w(class).as_ptr(),
            null(),
            WS_CHILD | WS_TABSTOP | style,
            0,
            0,
            10,
            10,
            parent,
            id as isize as HMENU,
            GetModuleHandleW(null()),
            null(),
        )
    }
}
fn start_hidden(tray_requested: bool, has_accounts: bool) -> bool {
    tray_requested && has_accounts
}

#[test]
fn startup_visibility() {
    assert!(start_hidden(true, true));
    assert!(!start_hidden(false, true));
    assert!(!start_hidden(true, false));
}

fn run(smoke: bool) {
    let tray_requested = !smoke && std::env::args_os().any(|arg| arg == "--tray");
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if !smoke {
            SetCurrentProcessExplicitAppUserModelID(w(alerts::APP_ID).as_ptr());
            let guard = windows_sys::Win32::System::Threading::CreateMutexW(
                null(),
                0,
                w("Local\\RustMail.Outbox.V1").as_ptr(),
            );
            if guard.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
                // Bring the running copy to the front instead of starting twice.
                if tray_requested { return; }
                let other = FindWindowW(w(CLASS).as_ptr(), null());
                if !other.is_null() {
                    windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
                    PostMessageW(other, alerts::ACTIVATED, 0, 0);
                }
                return;
            }
        }
        #[cfg(test)]
        let started = std::time::Instant::now();
        // Overlap local decryption with native window and font creation.
        let storage = thread::spawn(move || {
            if smoke {
                return Ok((Vec::new(), outbox::Outbox::default(), Library::default()));
            }
            let acc = load().map_err(|e| format!("Accounts could not be opened. {e}"))?;
            let mut outbox = outbox::Outbox::default();
            outbox.saved = features::read("outbox.bin")
                .map_err(|e| format!("Outbox could not be opened. Original retained. {e}"))?;
            let lib = features::read("library.bin")
                .map_err(|e| format!("Cannot load library. Original file retained. {e}"))?;
            Ok::<_, String>((acc, outbox, lib))
        });
        if windows_sys::Win32::System::LibraryLoader::LoadLibraryExW(
            w("Msftedit.dll").as_ptr(),
            null_mut(),
            0x800,
        )
        .is_null()
        {
            msg(null_mut(), "Windows RichEdit unavailable", MB_ICONERROR);
            return;
        }
        let inst = GetModuleHandleW(null());
        let icon = LoadIconW(inst, 1 as _);
        let name = w(CLASS);
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(app::input::proc),
            hInstance: inst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: icon,
            hbrBackground: null_mut(),
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let pname = w("RustMailMenu02");
        let pc = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(app::input::popup_proc),
            hInstance: inst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: pname.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&pc);
        let dpi = if smoke { 96 } else { GetDpiForSystem() };
        let scale = dpi as f32 / 96.;
        let mut work = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut RECT as _, 0);
        let ww = ((1320. * scale) as i32).min(work.right - work.left);
        let wh = ((840. * scale) as i32).min(work.bottom - work.top);
        let h = CreateWindowExW(
            0,
            name.as_ptr(),
            w("RustMail").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            if smoke { 0 } else { work.left + (work.right - work.left - ww) / 2 },
            if smoke { 0 } else { work.top + (work.bottom - work.top - wh) / 2 },
            ww,
            wh,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if h.is_null() {
            return;
        }
        let popup = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            pname.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            10,
            10,
            h,
            null_mut(),
            inst,
            null(),
        );
        let corner: i32 = 3;
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(popup, 33, &corner as *const _ as _, 4);
        let small = LoadImageW(
            inst,
            1 as _,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        );
        send(h, WM_SETICON, ICON_BIG as _, icon as _);
        send(h, WM_SETICON, ICON_SMALL as _, small as _);
        use app::input::*;
        let single = ES_AUTOHSCROLL as u32;
        let edits = Edits {
            search: edit(h, "EDIT", ID_SEARCH, single),
            to: edit(h, "EDIT", ID_TO, single),
            cc: edit(h, "EDIT", ID_CC, single),
            bcc: edit(h, "EDIT", ID_BCC, single),
            subject: edit(h, "EDIT", ID_SUBJECT, single),
            body: edit(
                h,
                "RICHEDIT50W",
                ID_BODY,
                (ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL | ES_NOHIDESEL) as u32 | WS_VSCROLL,
            ),
            form: [
                edit(h, "EDIT", ID_FORM, single),
                edit(h, "EDIT", ID_FORM + 1, single | ES_PASSWORD as u32),
                edit(h, "EDIT", ID_FORM + 2, single),
                edit(h, "EDIT", ID_FORM + 3, single),
                edit(h, "EDIT", ID_FORM + 4, single),
            ],
            signature: edit(
                h,
                "EDIT",
                ID_SIGNATURE,
                (ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL) as u32 | WS_VSCROLL,
            ),
            dialog: edit(h, "EDIT", ID_DIALOG, single),
            adv: [
                edit(h, "EDIT", ID_ADV, single),
                edit(h, "EDIT", ID_ADV + 1, single),
                edit(h, "EDIT", ID_ADV + 2, single),
                edit(h, "EDIT", ID_ADV + 3, single),
            ],
        };
        send(edits.body, WM_USER + 69, 0, 0x0000_0001); // EM_SETEVENTMASK: ENM_CHANGE
        send(edits.body, WM_USER + 53, 0, 4 * 1024 * 1024); // EM_EXLIMITTEXT
        send(edits.body, 0xd3, 3, (12 | 12 << 16) as isize);
        let fonts = match Fonts::new() {
            Ok(f) => f,
            Err(e) => {
                msg(h, &format!("DirectWrite unavailable. {e}"), MB_ICONERROR);
                DestroyWindow(h);
                return;
            }
        };
        let (acc, outbox, lib) = match storage.join().expect("startup storage worker") {
            Ok(data) => data,
            Err(e) => {
                msg(h, &e, MB_ICONERROR);
                DestroyWindow(h);
                return;
            }
        };
        let (tx, rx) = channel();
        let (page_tx, page_rx) = channel();
        let mut rc = RECT::default();
        GetClientRect(h, &mut rc);
        let real = if smoke { 96 } else { GetDpiForWindow(h) };
        let scale = real as f32 / 96.;
        let mut a = App {
            h,
            canvas: None,
            fonts,
            scale,
            w: rc.right as f32 / scale,
            hgt: rc.bottom as f32 / scale,
            smoke,
            acc,
            lib,
            outbox,
            data: Default::default(),
            tx,
            rx,
            stop: Default::default(),
            busy: Default::default(),
            pending_wakes: Default::default(),
            updated: Default::default(),
            reading: Default::default(),
            prefetching: Default::default(),
            recent: Default::default(),
            history_stop: None,
            batch_running: false,
            single_flags: Default::default(),
            pending_flags: Default::default(),
            stale_flags: Default::default(),
            dirty: false,
            flush_at: 0,
            errors: Default::default(),
            images: Default::default(),
            image_bytes: 0,
            pending: vec![],
            hidden: Default::default(),
            folder: 0,
            account: None,
            view: 0,
            unread_only: false,
            query: String::new(),
            rows: vec![],
            limit: 50,
            picked: None,
            displayed: None,
            marked: Default::default(),
            cursor: None,
            screen: Screen::Mail,
            settings_tab: 0,
            settings_account: 0,
            provider: 0,
            jmap: false,
            reveal: false,
            connecting: false,
            device_code: String::new(),
            setup_error: String::new(),
            hits: vec![],
            tips: vec![],
            hover: None,
            pressed: None,
            mouse: (-1., -1.),
            tip: None,
            nav_scroll: Default::default(),
            list_scroll: Default::default(),
            settings_scroll: Default::default(),
            reader: Default::default(),
            compose: None,
            menu: None,
            dialog: None,
            snack: None,
            status: String::new(),
            edits,
            edit_font: (null_mut(), null_mut()),
            brushes: (null_mut(), null_mut(), null_mut()),
            drag: None,
            spin: 0.,
            animating: false,
            page_tx,
            page_rx,
            search_focus: false,
            adv: None,
            dialog_scroll: Default::default(),
            tray: false,
            quitting: false,
            popup,
            popup_canvas: None,
            menu_hits: vec![],
            tracking: false,
        };
        a.restore_library();
        if a.acc.is_empty() {
            a.screen = Screen::Setup;
        }
        a.apply_theme();
        a.apply_language();
        a.make_fonts();
        a.load_signature();
        DragAcceptFiles(h, 1);
        if smoke {
            #[cfg(test)]
            {
                a.render();
                a.layout();
                a.paint();
                eprintln!("Hidden setup first paint: {:?}", started.elapsed());
                app_tests::smoke(&mut a);
            }
            DestroyWindow(popup);
            DestroyWindow(h);
            return;
        }
        a.render();
        a.layout();
        alerts::WINDOW.store(h as isize, Ordering::Relaxed);
        SetTimer(h, 1, 250, None);
        let hidden = start_hidden(tray_requested, !a.acc.is_empty());
        APP.with(|s| s.replace(Some(a)));
        if !hidden {
            ShowWindow(h, SW_SHOW);
            UpdateWindow(h);
        }
        alerts::register();
        with_app(|a| {
            a.tray_add();
            if !a.tray {
                // Explorer may still be starting at sign-in.
                SetTimer(h, 7, 2000, None);
            }
            for acct in a.acc.clone() {
                a.watch(acct.clone());
                a.job(acct, 0, Job::List(50));
            }
        });
        let mut m = MSG::default();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if m.message == WM_MOUSEWHEEL && m.hwnd != h {
                // route the wheel to the pane under the cursor
                let pt = POINT {
                    x: (m.lParam & 0xffff) as i16 as i32,
                    y: ((m.lParam >> 16) & 0xffff) as i16 as i32,
                };
                let under = WindowFromPoint(pt);
                if under == h || under == popup {
                    m.hwnd = h;
                }
            }
            if m.message == WM_KEYDOWN && m.hwnd != h && GetParent(m.hwnd) == h {
                let target = m.hwnd;
                let handled = with_app(|a| a.edit_key(target, m.wParam as u16)).unwrap_or(false);
                if handled {
                    continue;
                }
            }
            if (m.message == WM_CHAR || m.message == WM_SYSCHAR) && m.hwnd != h && matches!(m.wParam, 9 | 27 | 10) {
                continue; // Tab, Esc and Ctrl+Enter already handled
            }
            if m.message == WM_CHAR && m.hwnd != h && m.wParam == 13 {
                let single = (GetWindowLongW(m.hwnd, GWL_STYLE) as u32 & ES_MULTILINE as u32) == 0;
                if single {
                    continue;
                }
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        APP.with(|s| {
            if let Some(mut a) = s.borrow_mut().take() {
                a.dirty = true;
                let _ = a.persist();
            }
        });
    }
}

#[cfg(test)]
mod app_tests;

#[test]
fn dpapi() {
    let b = b"sample".to_vec();
    let c = crypt(b.clone(), true).unwrap();
    assert_ne!(c, b);
    assert_eq!(crypt(c, false).unwrap(), b)
}
#[test]
fn embedded_mark() {
    unsafe {
        let inst = GetModuleHandleW(null());
        for side in [16, 20, 24, 32, 40, 48, 64, 128, 256] {
            let i = LoadImageW(inst, 1 as _, IMAGE_ICON, side, side, LR_DEFAULTCOLOR);
            assert!(!i.is_null());
            DestroyIcon(i);
        }
    }
}
#[test]
fn native_ui() {
    run(true)
}
