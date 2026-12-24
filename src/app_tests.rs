//! Offline UI test: hidden window, synthetic messages, screenshots in target/ui.
use super::*;
use crate::gfx::Rect;
use windows::Win32::Graphics::Direct2D::ID2D1DCRenderTarget;

/// Render the window (Direct2D frame, open menu and native fields) into a PNG.
pub unsafe fn capture(a: &mut App, name: &str) {
    let (wpx, hpx) = (a.px(a.w), a.px(a.hgt));
    let dc = CreateCompatibleDC(null_mut());
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = wpx;
    bi.bmiHeader.biHeight = -hpx;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    let mut bits: *mut std::ffi::c_void = null_mut();
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let old = SelectObject(dc, bmp as _);
    {
        let (canvas, target): (Canvas, ID2D1DCRenderTarget) = Canvas::for_dc().unwrap();
        let rc = windows::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: wpx,
            bottom: hpx,
        };
        target.BindDC(windows::Win32::Graphics::Gdi::HDC(dc as _), &rc).unwrap();
        canvas.set_dpi(96. * a.scale);
        canvas.begin();
        a.draw(&canvas);
        if a.menu.is_some() {
            let r = a.menu_geometry().unwrap();
            canvas.shadow(r, 8., 1.5);
            a.menu_hits = a.draw_menu(&canvas);
        }
        canvas.end().unwrap();
    }
    GdiFlush();
    // Owned popups sit above native child controls in the real window.
    let saved_dc = SaveDC(dc);
    if let Some(r) = a.menu_geometry() {
        ExcludeClipRect(dc, a.px(r.x), a.px(r.y), a.px(r.r()), a.px(r.b()));
    }
    // native child controls
    let mut child = GetWindow(a.h, GW_CHILD);
    while !child.is_null() {
        let visible = GetWindowLongW(child, GWL_STYLE) as u32 & WS_VISIBLE != 0;
        if visible {
            let mut r = RECT::default();
            GetWindowRect(child, &mut r);
            let mut pts = [POINT { x: r.left, y: r.top }];
            MapWindowPoints(null_mut(), a.h, pts.as_mut_ptr(), 1);
            let mut prev = POINT::default();
            SetViewportOrgEx(dc, pts[0].x, pts[0].y, &mut prev);
            SendMessageW(child, WM_PRINT, dc as usize, (PRF_CLIENT | PRF_NONCLIENT | PRF_ERASEBKGND | PRF_CHILDREN) as isize);
            SetViewportOrgEx(dc, prev.x, prev.y, null_mut());
        }
        child = GetWindow(child, GW_HWNDNEXT);
    }
    RestoreDC(dc,saved_dc);
    GdiFlush();
    let n = (wpx * hpx) as usize;
    let src = std::slice::from_raw_parts(bits as *const u8, n * 4);
    let mut rgb = Vec::with_capacity(n * 3);
    for p in src.chunks_exact(4) {
        rgb.extend_from_slice(&[p[2], p[1], p[0]]);
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("ui");
    fs::create_dir_all(&dir).unwrap();
    let f = fs::File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), wpx as u32, hpx as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&rgb).unwrap();
    SelectObject(dc, old);
    DeleteObject(bmp as _);
    DeleteDC(dc);
}

unsafe fn resize(a: &mut App, w: i32, h: i32) {
    SetWindowPos(a.h, null_mut(), 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    let mut rc = RECT::default();
    GetClientRect(a.h, &mut rc);
    a.update_client_geometry(rc.right as u32, rc.bottom as u32, (96. * a.scale) as u32);
}

unsafe fn check_window_render_size(a: &mut App) {
    let dpi = GetDpiForWindow(a.h);
    assert_ne!(dpi, 0);
    let scale = dpi as f32 / 96.;
    for (w, h) in [(1560, 900), (1200, 840), (860, 700), (1560, 900)] {
        // The hidden smoke-test window has no registered App, so the synchronous
        // WM_SIZE is skipped, just as it can be during ShowWindow from the tray.
        assert_ne!(
            SetWindowPos(
                a.h,
                null_mut(),
                0,
                0,
                w * dpi as i32 / 96,
                h * dpi as i32 / 96,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            ),
            0,
        );
        assert_eq!(IsWindowVisible(a.h), 0);
        a.paint();

        let mut client = RECT::default();
        assert_ne!(GetClientRect(a.h, &mut client), 0);
        let canvas = a.canvas.as_ref().expect("HWND render target");
        let pixels = canvas.rt.GetPixelSize();
        let (mut dpi_x, mut dpi_y) = (0., 0.);
        canvas.rt.GetDpi(&mut dpi_x, &mut dpi_y);
        assert_eq!((pixels.width, pixels.height), (client.right as u32, client.bottom as u32));
        assert_eq!((dpi_x, dpi_y), (dpi as f32, dpi as f32));
        assert_eq!((a.px(a.w), a.px(a.hgt)), (client.right, client.bottom));
        assert_eq!(a.scale, scale);

        let search = a.search_rect();
        let mut edit = RECT::default();
        assert_ne!(GetWindowRect(a.edits.search, &mut edit), 0);
        let mut origin = POINT { x: edit.left, y: edit.top };
        ScreenToClient(a.h, &mut origin);
        assert_eq!((origin.x, origin.y), (a.px(search.x + 56.), a.px(search.y + 13.)));
        assert_eq!(edit.right - edit.left, a.px(search.w - 112.));
        assert!(a.hits.iter().any(|(_, hit)| *hit == Hit::Cmd(Cmd::SearchOptions)));
    }
}

fn sample(a: &mut App) {
    let people = [
        ("GitHub <notifications@github.com>", "[tuancris/zeplao] Thiếu tính năng block official account (Issue #1)", true, false),
        ("Linh Tran <linh@example.com>", "Design review · December release", true, true),
        ("Minh Nguyen <minh@example.org>", "Re: Office schedule for Friday", true, false),
        ("Google Calendar <calendar-notification@google.com>", "Invitation: Team sync @ Fri 10:00", false, false),
        ("Figma <no-reply@figma.com>", "New comments on Mail redesign", false, false),
        ("Mai Pham <mai@example.com>", "Kế hoạch triển khai tuần tới", false, true),
        ("Booking.com <noreply@booking.com>", "Your booking confirmation", false, false),
        ("Cloud Billing <billing@example.net>", "The monthly report is ready", false, false),
        ("Lan Nguyen <lan@example.com>", "Updated project brief", false, false),
        ("Engineering <eng@example.org>", "Release notes 2.4", false, false),
        ("Team <team@example.org>", "Agenda for the next meeting", false, false),
        ("Security <no-reply@accounts.example.com>", "Your verification code is 482913", true, false),
    ];
    let now = features::now();
    for (i, (from, subject, unread, attached)) in people.iter().enumerate() {
        let owner = if i % 3 == 1 { "work@example.org" } else { "alex@example.com" };
        let m = Mail {
            owner: owner.into(),
            id: format!("INBOX:{}", 100 - i),
            from: from.to_string(),
            subject: subject.to_string(),
            stamp: now - 3600 * 7 * i as i64,
            unread: *unread,
            attached: *attached,
            ..Default::default()
        };
        a.data.entry((owner.into(), 0)).or_default().push(m);
    }
    a.lib.cache(
        "alex@example.com\n0\nINBOX:100".into(),
        "nthuc left a comment (tuancris/zeplao#1) Còn thiếu tính năng block official account.".into(),
    );
    a.lib.labels.insert("Work".into(), Default::default());
    a.lib.labels.insert("Travel".into(), Default::default());
    for addr in ["alex@example.com", "work@example.org"] {
        a.acc.push(Account {
            addr: addr.into(),
            alerts: true,
            ..Default::default()
        });
    }
}

pub fn smoke(a: &mut App) {
    unsafe {
        assert!(!a.edits.search.is_null() && !a.edits.body.is_null());
        // first run: account setup
        resize(a, 1200, 820);
        assert_eq!(a.screen, Screen::Setup);
        a.layout();
        capture(a, "setup");
        assert!(a.hits.iter().any(|(_, h)| *h == Hit::Cmd(Cmd::GoogleAppPassword)));
        a.lib.language = language::Language::Vi;
        a.layout();
        capture(a, "setup_google_vi");
        assert!(a.hits.iter().any(|(_, h)| *h == Hit::Cmd(Cmd::GoogleTwoStep)));
        a.lib.language = language::Language::En;
        a.layout();
        for p in 0..5 {
            a.run(Cmd::Provider(p));
        }
        a.run(Cmd::Provider(3));
        assert!(GetWindowLongW(a.edits.form[4], GWL_STYLE) as u32 & WS_VISIBLE != 0);
        capture(a, "setup_imap");

        sample(a);
        a.screen = Screen::Mail;
        a.render();
        a.layout();
        assert_eq!(a.rows.len(), 12);
        // Switch tabs while a write is pending, then deliver an older list
        // both before and after the batch acknowledgement.
        let original = a.data.clone();
        a.run(Cmd::Unread(true));
        a.run(Cmd::SelectAll);
        let selected = a.selected();
        assert!(selected.len() > 1);
        a.run(Cmd::Bulk(3));
        assert!(a.rows.is_empty());
        a.run(Cmd::View(0));
        for ((owner, folder), rows) in &original {
            a.tx.send(Event::Done(owner.clone(), *folder, Job::List(50),
                Ok(ResultData::List(rows.clone())))).unwrap();
        }
        a.events();
        assert!(a.rows.iter().all(|m| !m.unread));
        a.busy.extend(original.keys().cloned());
        let failed = &selected[0];
        a.finished_batch(0, usize::MAX, 3, selected[1..].to_vec(), 1);
        for ((owner, folder), rows) in &original {
            a.tx.send(Event::Done(owner.clone(), *folder, Job::List(50),
                Ok(ResultData::List(rows.clone())))).unwrap();
        }
        a.events();
        assert_eq!(a.rows.iter().filter(|m| m.unread).count(), 1);
        assert!(a.rows.iter().any(|m| m.unread && m.owner == failed.owner && m.id == failed.id));
        assert!(a.stale_flags.is_empty());
        // Opening an uncached body must explicitly update Seen even on EWS.
        a.data = original.clone();
        a.render();
        let i = a.rows.iter().position(|m| m.unread).unwrap();
        let m = a.rows[i].clone();
        let folder = (m.owner.clone(), 0);
        let key = (m.owner.clone(), 0, m.id.clone());
        a.open(i);
        assert_eq!(a.single_flags.get(&key), Some(&(false, true)));
        a.close_reader();
        for acknowledged in [false, true] {
            if acknowledged {
                a.busy.insert(folder.clone());
                a.tx.send(Event::Done(m.owner.clone(), 0, Job::Seen(m.id.clone(), true),
                    Ok(ResultData::Done))).unwrap();
            }
            a.tx.send(Event::Done(m.owner.clone(), 0, Job::List(50),
                Ok(ResultData::List(original[&folder].clone())))).unwrap();
            a.events();
            assert!(!a.data[&folder].iter().find(|x| x.id == m.id).unwrap().unread);
        }
        assert!(a.single_flags.is_empty());
        a.reading.remove(&key);
        a.data = original.clone();
        a.render();
        a.open(i);
        a.close_reader();
        a.tx.send(Event::Done(m.owner.clone(), 0, Job::Seen(m.id.clone(), true),
            Err("offline".into()))).unwrap();
        a.events();
        assert!(a.rows.iter().any(|x| x.id == m.id && x.owner == m.owner && x.unread));
        assert!(a.single_flags.is_empty());
        a.reading.remove(&key);
        a.data = original;
        a.render();
        // wide list
        a.lib.single = true;
        resize(a, 1320, 840);
        capture(a, "inbox");
        assert!(a.hits.iter().any(|(_, h)| matches!(h, Hit::Row(0))));
        // hover a row to show quick actions
        let row = a.hits.iter().find(|(_, h)| matches!(h, Hit::Row(1))).unwrap().0;
        a.mouse_move(row.cx(), row.cy());
        capture(a, "inbox_hover");
        assert!(a.hits.iter().any(|(_, h)| matches!(h, Hit::Cmd(Cmd::RowAct(1, _)))));
        // select rows
        a.run(Cmd::Check(0));
        a.run(Cmd::Check(2));
        capture(a, "inbox_selected");
        a.run(Cmd::SelectNone);
        let old_language = a.lib.language;
        a.lib.language = crate::language::Language::Vi;
        a.folder = 4;
        a.run(Cmd::Check(0));
        a.run(Cmd::Check(2));
        a.run(Cmd::Bulk(8));
        assert!(matches!(&a.dialog.as_ref().unwrap().buttons[1].1, Cmd::Purge(v) if v == &a.selected()));
        capture(a, "trash_confirm");
        a.run(Cmd::CloseDialog);
        assert_eq!(a.selected().len(), 2);
        a.run(Cmd::SelectNone);
        a.cursor = Some(0);
        a.run(Cmd::Delete);
        assert!(matches!(&a.dialog.as_ref().unwrap().buttons[1].1, Cmd::Purge(v) if v.len() == 1 && v[0] == a.rows[0]));
        a.run(Cmd::CloseDialog);
        a.picked = Some(a.rows[0].clone());
        a.run(Cmd::RowAct(2, Box::new(Cmd::Delete)));
        assert!(matches!(&a.dialog.as_ref().unwrap().buttons[1].1, Cmd::Purge(v) if v[0] == a.rows[2]));
        a.run(Cmd::CloseDialog);
        a.picked = None;
        a.lib.language = old_language;
        a.folder = 0;
        // open the GitHub notification full width
        a.run(Cmd::Open(0));
        assert!(a.picked.is_some());
        a.display(Body::html(html::GITHUB));
        a.reader.waiting = false;
        capture(a, "reader_github");
        let page = a.reader.page.as_ref().expect("laid out");
        assert!(page.height > 40.);
        // a click on a link must not ask for confirmation; link hit test works
        let (lx, ly) = page.links.iter().map(|(p, _)| (p.x + 2., p.y + 2.)).next().unwrap();
        let r = a.reader.page_rect;
        let s = a.reader.page_scale;
        assert!(a.link_at(r.x + lx * s, r.y + ly * s).is_some());
        // select all text and copy
        a.run(Cmd::SelectBody);
        assert!(a.reader.sel.is_some());
        a.display(Body::html(html::EMAIL_BUTTONS));
        a.reader.waiting = false;
        capture(a, "reader_email_buttons");
        let (job, _) = a.reader.page.as_ref().unwrap().links.iter()
            .find(|(_, url)| url == "https://example.org/job").unwrap();
        let r = a.reader.page_rect;
        let s = a.reader.page_scale;
        a.mouse_move(r.x + (job.x + job.width / 2.) * s, r.y + (job.y + job.height / 2.) * s);
        assert_eq!(a.cursor(), IDC_HAND);
        capture(a, "reader_email_buttons_hover");
        a.mouse_leave();
        let original = a.picked.clone();
        let mut long = original.clone().unwrap();
        long.from = format!("no-reply-{}@mail.example.org", "abc123".repeat(8));
        a.picked = Some(long);
        a.lib.language = language::Language::Vi;
        resize(a, 960, 760);
        capture(a, "reader_long_sender_vi");
        a.picked = original;
        a.lib.language = old_language;
        // split view with a rich HTML card
        a.lib.single = false;
        a.run(Cmd::Open(1));
        a.display(Body::html(html::CARD));
        a.reader.waiting = false;
        resize(a, 1440, 900);
        capture(a, "split_card");
        check_window_render_size(a);
        a.update_client_geometry(a.px(a.w) as u32, a.px(a.hgt) as u32, 96);
        resize(a, 1440, 900);
        // menus
        a.mouse = (900., 120.);
        a.run(Cmd::MoreMenu);
        assert!(a.menu.is_some());
        capture(a, "menu_more");
        a.run(Cmd::CloseMenu);
        a.menu = None;
        // compose
        a.run(Cmd::Compose);
        assert!(a.compose.is_some());
        set(a.edits.to, "linh@example.com");
        set(a.edits.subject, "Lịch họp tuần sau");
        set(a.edits.body, "Chào Linh,\r\n\r\nGửi bạn lịch họp tuần sau.\r\n");
        a.layout();
        capture(a, "compose");
        a.run(Cmd::ComposeMax);
        capture(a, "compose_max");
        a.mouse=(420.,a.hgt-46.);
        a.run(Cmd::FormatMenu);
        assert!(a.menu.as_ref().unwrap().items.len() >= 7);
        capture(a,"compose_formats");
        a.run(Cmd::EmojiMenu);
        capture(a,"compose_emoji");
        assert_eq!(a.menu_hits.len(),32);
        a.run(Cmd::InsertText("🚀"));
        assert!(txt(a.edits.body).contains("🚀"));
        a.run(Cmd::LinkDialog(true));
        set(a.edits.dialog,"https://example.org/");
        a.run(Cmd::InsertLink(true));
        assert!(a.dialog.is_some());
        set(a.edits.dialog,"https://drive.google.com/file/d/example");
        a.run(Cmd::InsertLink(true));
        assert!(a.dialog.is_none());
        assert!(txt(a.edits.body).contains("drive.google.com"));
        crate::format::verify(a.edits.body);
        resize(a, 458, 680);
        capture(a, "compose_narrow");
        let count = a.hits.iter().find_map(|(_,h)| match h {
            Hit::Cmd(Cmd::MoreTools(n)) => Some(*n),
            _ => None,
        }).unwrap();
        // Minimum window size varies with the display DPI.
        assert!((1..=7).contains(&count));
        a.run(Cmd::MoreTools(count));
        for (_,cmd,_) in app::compose::TOOLS.into_iter().skip(count) {
            assert!(a.menu.as_ref().unwrap().items.iter().any(|it| it.cmd.as_ref()==Some(&cmd)));
        }
        a.run(Cmd::MoreTools(4));
        assert!(a.menu.as_ref().unwrap().items.iter().any(|it|it.cmd==Some(Cmd::Signature)));
        a.menu = None;
        resize(a,1440,900);
        a.compose = None;
        a.layout();
        // help dialog
        a.run(Cmd::Help);
        assert!(a.dialog.as_ref().is_some_and(|d| d.sections.len() == 6));
        capture(a, "help");
        a.run(Cmd::CloseDialog);
        // the filter icon in the search bar opens search options, not the help
        let shown = |h: HWND| GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE != 0;
        assert!(a.hits.iter().any(|(_, h)| *h == Hit::Cmd(Cmd::SearchOptions)));
        a.run(Cmd::SearchOptions);
        assert!(a.adv.is_some() && a.dialog.is_none());
        assert!(a.edits.adv.iter().all(|h| shown(*h)));
        set(a.edits.adv[0], "alex");
        a.run(Cmd::AdvFlag(1));
        a.layout();
        capture(a, "search_options");
        a.run(Cmd::AdvSearch);
        assert!(a.adv.is_none() && !shown(a.edits.adv[0]));
        assert_eq!(a.query, "from:alex is:unread");
        assert!(a.rows.iter().all(|m| m.unread && m.from.to_lowercase().contains("alex")));
        a.run(Cmd::SearchOptions);
        assert!(a.adv.as_ref().is_some_and(|v| v.unread && v.from == "alex"));
        assert_eq!(txt(a.edits.adv[0]), "alex");
        a.run(Cmd::CloseSearchOptions);
        a.run(Cmd::ClearSearch);
        assert_eq!(a.rows.len(), 12);
        // settings
        a.run(Cmd::Settings);
        assert_eq!(a.screen, Screen::Settings);
        capture(a, "settings");
        let language_button = a.hits.iter().find(|(_, hit)| {
            *hit == Hit::Cmd(Cmd::SetLanguage(language::Language::Vi))
        }).expect("Vietnamese language button").0;
        let query = "from:alex is:unread";
        set(a.edits.search, query);
        a.run(a.hit_at(language_button.cx(), language_button.cy()).and_then(|hit| match hit {
            Hit::Cmd(cmd) => Some(cmd),
            _ => None,
        }).unwrap());
        assert_eq!(a.lib.language, language::Language::Vi);
        assert!(txt(a.h).starts_with("Hộp thư đến"));
        assert_eq!(txt(a.edits.search), query);
        let mut cue = [0_u16; 64];
        assert_ne!(send(a.edits.search, 0x1502, cue.as_mut_ptr() as usize, cue.len() as isize), 0);
        assert_eq!(String::from_utf16_lossy(&cue[..cue.iter().position(|c| *c == 0).unwrap()]), "Tìm thư");
        set(a.edits.search, "");
        capture(a, "settings_vi");
        let (wide, tall) = (a.w, a.hgt);
        a.w = 520.;
        a.hgt = 420.;
        a.layout();
        capture(a, "settings_vi_narrow");
        assert_eq!(a.hits.iter().filter(|(_, hit)| matches!(hit, Hit::Cmd(Cmd::SettingsTab(_)))).count(), 6);
        assert!(a.hits.iter().any(|(_, hit)| *hit == Hit::Cmd(Cmd::SetLanguage(language::Language::En))));
        (a.w, a.hgt) = (wide, tall);
        a.run(Cmd::SetLanguage(language::Language::En));
        assert_eq!(a.lib.language, language::Language::En);
        assert!(txt(a.h).starts_with("Inbox"));
        a.run(Cmd::SettingsTab(1));
        capture(a, "settings_accounts");
        a.run(Cmd::Back);
        // dark theme, narrow window, larger DPI
        a.run(Cmd::ToggleTheme);
        a.close_reader();
        capture(a, "dark_split");
        a.lib.single = true;
        resize(a, 860, 760);
        capture(a, "dark_narrow");
        a.run(Cmd::Help);
        capture(a, "help_narrow");
        assert!(a.help_overflow().is_some());
        a.wheel(400., 400., -120. * 20., false);
        for _ in 0..80 {
            a.tick_animation();
        }
        assert!(a.dialog_scroll.pos > 0.);
        capture(a, "help_narrow_scrolled");
        a.run(Cmd::CloseDialog);
        a.run(Cmd::SearchOptions);
        capture(a, "search_options_dark");
        a.run(Cmd::CloseSearchOptions);
        a.run(Cmd::ToggleTheme);
        a.scale = 1.5;
        a.make_fonts();
        resize(a, 1800, 1200);
        capture(a, "inbox_150");
        a.scale = 1.;
        a.make_fonts();
        // filtering
        set(a.edits.search, "kế hoạch");
        a.search_now();
        assert_eq!(a.rows.len(), 1);
        set(a.edits.search, "");
        a.search_now();
        assert_eq!(a.rows.len(), 12);
        // timing: 200 full frames
        let start = std::time::Instant::now();
        let (canvas, target) = Canvas::for_dc().unwrap();
        let dc = CreateCompatibleDC(null_mut());
        let bmp = CreateCompatibleBitmap(GetDC(null_mut()), 1400, 900);
        SelectObject(dc, bmp as _);
        let rc = windows::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: 1400,
            bottom: 900,
        };
        target.BindDC(windows::Win32::Graphics::Gdi::HDC(dc as _), &rc).unwrap();
        for _ in 0..200 {
            canvas.begin();
            a.draw(&canvas);
            canvas.end().unwrap();
        }
        let per = start.elapsed() / 200;
        println!("frame time: {per:?}");
        assert!(per.as_millis() < 40, "frames too slow: {per:?}");
        DeleteObject(bmp as _);
        DeleteDC(dc);
        let _ = Rect::default();
    }
}

#[test]
#[ignore]
fn icon_sheet() {
    use crate::gfx::{font, Align, Color, Fonts};
    unsafe {
        let fonts = Fonts::new().unwrap();
        for (n, start) in [(0, 0xE900u32), (1, 0xEC00), (2, 0xE100), (3, 0xED00)] {
            let (wpx, hpx) = (1600, 960);
            let dc = CreateCompatibleDC(null_mut());
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = wpx;
            bi.bmiHeader.biHeight = -hpx;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let mut bits: *mut std::ffi::c_void = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            SelectObject(dc, bmp as _);
            let (canvas, target) = Canvas::for_dc().unwrap();
            let rc = windows::Win32::Foundation::RECT { left: 0, top: 0, right: wpx, bottom: hpx };
            target.BindDC(windows::Win32::Graphics::Gdi::HDC(dc as _), &rc).unwrap();
            canvas.begin();
            canvas.clear(Color::rgb(0xffffff));
            for i in 0..256u32 {
                let (cx, cy) = ((i % 32) as f32 * 50. + 25., (i / 32) as f32 * 120. + 30.);
                let code = start + i;
                canvas.icon(&fonts, char::from_u32(code).unwrap(), cx, cy, 24., Color::rgb(0x202020));
                canvas.text(&fonts, &format!("{:X}", code & 0xfff), Rect::new(cx - 25., cy + 18., 50., 16.), font(11., 400), Color::rgb(0xc00000), Align::Center);
            }
            canvas.end().unwrap();
            GdiFlush();
            let nn = (wpx * hpx) as usize;
            let src = std::slice::from_raw_parts(bits as *const u8, nn * 4);
            let mut rgb = Vec::with_capacity(nn * 3);
            for p in src.chunks_exact(4) {
                rgb.extend_from_slice(&[p[2], p[1], p[0]]);
            }
            let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("ui");
            fs::create_dir_all(&dir).unwrap();
            let f = fs::File::create(dir.join(format!("icons{n}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), wpx as u32, hpx as u32);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&rgb).unwrap();
        }
    }
}
