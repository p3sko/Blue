//! The window friends see when they open Blue-Setup.exe: what Blue is, two options, one button, then "Lancer Blue".
//! Same drawing as the app (light theme): no installer framework, nothing to trust beyond this one exe.
use crate::draw::{self, Canvas};
use crate::install;
use std::cell::RefCell;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq)]
enum Step { Ask, Working, Done, Failed }

/// What a click on an area does.
#[derive(Clone, Copy, PartialEq)]
enum Hit { Startup, Desktop, Primary, Cancel }

struct Ui { step: Step, startup: bool, desktop: bool, update: bool, error: String, scale: f32, hits: Vec<(RECT, Hit)>, launch: bool }

thread_local! { static UI: RefCell<Option<Ui>> = const { RefCell::new(None) }; }

const ACCENT: u32 = 0x1E5BD8;
const INK: u32 = 0x16181C;
const MUTED: u32 = 0x59616C;
const LINE: u32 = 0xE0E3E7;

fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT { RECT { left: x, top: y, right: x + w, bottom: y + h } }

/// Shows the installer and returns when it closes; true when Blue should start (installed and asked to launch).
pub fn run() -> bool {
    let scale = unsafe { GetDpiForSystem() } as f32 / 96.;
    UI.with(|u| *u.borrow_mut() = Some(Ui { step: Step::Ask, startup: true, desktop: true, update: install::exe().exists(), error: String::new(), scale, hits: Vec::new(), launch: false }));
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let icon = LoadIconW(inst, windows::core::PCWSTR(1 as _)).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("BlueSetup"), hIcon: icon, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
        let (w, h) = ((520. * scale) as i32, (340. * scale) as i32);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let win = CreateWindowExW(WS_EX_APPWINDOW, w!("BlueSetup"), w!("Installation de Blue"), WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, (sw - w) / 2, (sh - h) / 2, w, h, None, None, inst, None).unwrap_or_default();
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(win, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
        let _ = ShowWindow(win, SW_SHOW);
        let _ = SetForegroundWindow(win);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
    }
    UI.with(|u| u.borrow().as_ref().map(|u| u.launch).unwrap_or(false))
}

fn paint(u: &mut Ui, dc: HDC, w: i32, h: i32) {
    let s = u.scale;
    let px = |v: f32| (v * s) as i32;
    let (title, body, small, bold) = (draw::display(px(22.), true), draw::font(px(14.), 400, true), draw::font(px(13.), 400, true), draw::font(px(14.), 600, true));
    let icons = draw::icon_font(px(12.));
    let mut cv = Canvas::new(w, h);
    cv.max_r = 8. * s;
    cv.clear(0xFFFFFF, 255);
    u.hits.clear();
    cv.emblem(px(32.) as f32, px(32.) as f32, 56. * s, 1.);
    let head = match u.step {
        Step::Ask if u.update => "Mettre à jour Blue",
        Step::Ask => "Installer Blue",
        Step::Working => "Installation…",
        Step::Done => "Blue est installé",
        Step::Failed => "L'installation n'a pas abouti",
    };
    cv.text(head, title, INK, rect(px(104.), px(34.), w - px(140.), px(30.)), DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    let sub = match u.step {
        Step::Done => "Blue t'attend près de l'horloge (icône du husky). Il s'ouvre tout seul en sélection des champions.".to_string(),
        Step::Failed => u.error.clone(),
        _ => "Le compagnon League of Legends : builds, objets à acheter, timers d'objectifs et conseils en partie.".to_string(),
    };
    cv.text(&sub, body, MUTED, rect(px(104.), px(66.), w - px(136.), px(44.)), DT_LEFT | DT_WORDBREAK);
    // Close button, top right.
    let close = rect(w - px(44.), px(10.), px(34.), px(30.));
    cv.text("\u{E8BB}", icons, MUTED, close, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    u.hits.push((close, Hit::Cancel));
    if u.step == Step::Ask {
        let mut y = px(136.);
        for (label, on, hit) in [("Lancer Blue au démarrage de Windows", u.startup, Hit::Startup), ("Ajouter un raccourci sur le Bureau", u.desktop, Hit::Desktop)] {
            let b = rect(px(32.), y + px(7.), px(20.), px(20.));
            if on {
                cv.rrect(b.left as f32, b.top as f32, 20. * s, 20. * s, 4. * s, ACCENT, 1.);
                cv.text("\u{E73E}", icons, 0xFFFFFF, b, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            } else {
                cv.rrect(b.left as f32, b.top as f32, 20. * s, 20. * s, 4. * s, 0x8A929C, 1.);
                cv.rrect(b.left as f32 + 1.5 * s, b.top as f32 + 1.5 * s, 17. * s, 17. * s, 3. * s, 0xFFFFFF, 1.);
            }
            cv.text(label, body, INK, rect(px(64.), y, w - px(96.), px(34.)), DT_LEFT | DT_SINGLELINE | DT_VCENTER);
            u.hits.push((rect(px(26.), y, w - px(52.), px(34.)), hit));
            y += px(40.);
        }
        cv.text("Installé dans ton dossier utilisateur, sans droits administrateur. Tu pourras le retirer depuis Paramètres > Applications.", small, MUTED, rect(px(32.), y + px(6.), w - px(64.), px(40.)), DT_LEFT | DT_WORDBREAK);
    }
    // Footer: a hairline, then the buttons on the right, the main one in the accent color.
    let fy = h - px(68.);
    cv.rrect(0., fy as f32, w as f32, s.max(1.), 0., LINE, 1.);
    let primary = match u.step { Step::Ask if u.update => Some("Mettre à jour"), Step::Ask => Some("Installer"), Step::Done => Some("Lancer Blue"), Step::Failed => Some("Fermer"), Step::Working => None };
    let mut x = w - px(32.);
    if let Some(p) = primary {
        let bw = draw::text_width(cv.dc, p, bold) + px(40.);
        x -= bw;
        let r = rect(x, fy + px(16.), bw, px(36.));
        cv.rrect(r.left as f32, r.top as f32, bw as f32, 36. * s, 6. * s, ACCENT, 1.);
        cv.text(p, bold, 0xFFFFFF, r, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        u.hits.push((r, Hit::Primary));
    }
    if u.step == Step::Ask {
        let t = "Annuler";
        let bw = draw::text_width(cv.dc, t, bold) + px(36.);
        x -= bw + px(10.);
        let r = rect(x, fy + px(16.), bw, px(36.));
        cv.rrect(r.left as f32, r.top as f32, bw as f32, 36. * s, 6. * s, LINE, 1.);
        cv.rrect(r.left as f32 + s, r.top as f32 + s, bw as f32 - 2. * s, 34. * s, 5. * s, 0xF6F7F9, 1.);
        cv.text(t, bold, INK, r, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        u.hits.push((r, Hit::Cancel));
    }
    unsafe {
        let _ = BitBlt(dc, 0, 0, w, h, cv.dc, 0, 0, SRCCOPY);
        for f in [title, body, small, bold, icons] { let _ = DeleteObject(f); }
    }
}

fn click(win: HWND, hit: Hit) {
    let step = UI.with(|u| u.borrow().as_ref().map(|u| u.step)).unwrap_or(Step::Ask);
    let close = || unsafe { let _ = DestroyWindow(win); };
    match (step, hit) {
        (Step::Ask, Hit::Startup) => UI.with(|u| if let Some(u) = u.borrow_mut().as_mut() { u.startup = !u.startup }),
        (Step::Ask, Hit::Desktop) => UI.with(|u| if let Some(u) = u.borrow_mut().as_mut() { u.desktop = !u.desktop }),
        (Step::Ask, Hit::Primary) => {
            let (startup, desktop) = UI.with(|u| { let mut b = u.borrow_mut(); let u = b.as_mut().unwrap(); u.step = Step::Working; (u.startup, u.desktop) });
            // Paint "Installation…" before the work, which takes a second or two (shortcuts).
            unsafe { let _ = InvalidateRect(win, None, false); let _ = UpdateWindow(win); }
            let result = install::install(startup, desktop);
            UI.with(|u| { let mut b = u.borrow_mut(); let u = b.as_mut().unwrap(); match result { Ok(()) => u.step = Step::Done, Err(e) => { u.step = Step::Failed; u.error = e; } } });
        }
        (Step::Done, Hit::Primary) => { UI.with(|u| if let Some(u) = u.borrow_mut().as_mut() { u.launch = true }); close(); }
        (Step::Working, _) => {}
        (_, Hit::Cancel) | (Step::Failed, Hit::Primary) => close(),
        _ => {}
    }
    unsafe { let _ = InvalidateRect(win, None, false); }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let xy = || ((lp.0 & 0xFFFF) as i16 as i32, (lp.0 >> 16 & 0xFFFF) as i16 as i32);
    let hit_at = |x: i32, y: i32| UI.with(|u| u.borrow().as_ref().and_then(|u| u.hits.iter().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|h| h.1)));
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            UI.with(|u| if let Some(u) = u.borrow_mut().as_mut() { paint(u, dc, r.right, r.bottom) });
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        // The whole window drags, except its buttons.
        WM_NCHITTEST => {
            let mut p = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: (lp.0 >> 16 & 0xFFFF) as i16 as i32 };
            let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p);
            if hit_at(p.x, p.y).is_some() { LRESULT(HTCLIENT as isize) } else { LRESULT(HTCAPTION as isize) }
        }
        WM_SETCURSOR if (lp.0 & 0xFFFF) as u32 == HTCLIENT => { let _ = SetCursor(LoadCursorW(None, IDC_HAND).unwrap_or_default()); LRESULT(1) }
        WM_LBUTTONUP => { let (x, y) = xy(); if let Some(hit) = hit_at(x, y) { click(h, hit); } LRESULT(0) }
        // Enter does the main action, Escape cancels.
        WM_KEYDOWN => {
            match wp.0 as u32 { 0x0D => click(h, Hit::Primary), 0x1B => click(h, Hit::Cancel), _ => {} }
            LRESULT(0)
        }
        WM_CLOSE => { click(h, Hit::Cancel); LRESULT(0) }
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

/// The installer's screens as pictures, for `--dump`.
pub fn dump(out: &std::path::Path) {
    for (step, update, name) in [(Step::Ask, false, "23-setup"), (Step::Ask, true, "23b-setup-update"), (Step::Done, false, "23c-setup-done")] {
        let mut u = Ui { step, startup: true, desktop: false, update, error: String::new(), scale: 1., hits: Vec::new(), launch: false };
        let mut target = Canvas::new(520, 340);
        paint(&mut u, target.dc, 520, 340);
        let _ = target.save_bmp(&out.join(format!("{name}.bmp")));
    }
}
