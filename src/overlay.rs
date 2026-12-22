//! In-game notices: small cards at the right edge of the screen that never take focus or clicks, then fade.
use crate::draw::{self, Canvas};
use crate::engine::{Kind, Notice};
use crate::img::{Icon, Images};
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const SHOW_SECS: f32 = 8.;
const FADE_SECS: f32 = 0.6;
const MAX_CARDS: usize = 3;
const PLATE: u32 = 0x0D1218;
const EDGE: u32 = 0xFFFFFF;
const SNOW: u32 = 0xF1F4F7;
const SOFT: u32 = 0xA9B4BF;
/// How much of the game shows through a plate: enough to feel light, never so much that the text gets lost.
const PLATE_A: f32 = 0.80;

/// The game's own window, never the client's: by its program, or by its class if Windows refuses to name the program.
/// Looked up at most once a second.
pub fn game_window() -> Option<HWND> {
    static LAST: std::sync::Mutex<Option<(Instant, isize)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_none_or(|(at, _)| at.elapsed().as_secs_f32() >= 1.) {
        let mut found = 0isize;
        unsafe { let _ = EnumWindows(Some(is_game), LPARAM(&mut found as *mut isize as isize)); }
        *last = Some((Instant::now(), found));
    }
    last.map(|x| x.1).filter(|&h| h != 0).map(|h| HWND(h as _))
}

unsafe extern "system" fn is_game(h: HWND, out: LPARAM) -> BOOL {
    let mut r = RECT::default();
    // Small and hidden windows of the same program are not where the game is drawn. A minimized game keeps its screen.
    if !IsWindowVisible(h).as_bool() || (!IsIconic(h).as_bool() && (GetWindowRect(h, &mut r).is_err() || r.right - r.left < 400)) { return TRUE; }
    let (mut pid, mut buf, mut len) = (0, [0u16; 512], 512);
    GetWindowThreadProcessId(h, Some(&mut pid));
    let named = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).is_ok_and(|p| {
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(p);
        ok
    });
    let game = if named { String::from_utf16_lossy(&buf[..len as usize]).ends_with("\\League of Legends.exe") } else {
        let n = GetClassNameW(h, &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize]) == "RiotWindowClass"
    };
    if game { *(out.0 as *mut isize) = h.0 as isize; }
    BOOL(!game as i32)
}

struct Card { text: String, kind: Kind, icons: Vec<Icon>, born: Instant }

/// `side` 0 right / 1 left, `show_secs` how long a card stays; `scale` already includes the chosen size.
pub struct Overlay { win: HWND, cards: Vec<Card>, font: HFONT, title: HFONT, scale: f32, base: f32, shown: bool, side: u8, show_secs: f32, board: HWND, board_on: bool, board_rows: Vec<BoardRow>, board_at: Instant,
    spells: HWND, spells_on: bool, spells_data: Spells, spells_at: Instant, spells_mon: isize }

/// What the panel that stays on screen shows: the player's level, the skill to take now, the ability taken at each level (0 to 3 for Q W E R),
/// the four abilities' pictures and three combos (letters, see combos.rs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spells { pub level: u32, pub now: Option<&'static str>, pub levels: Vec<usize>, pub icons: Vec<String>, pub combos: Option<[&'static str; 3]> }

/// One player on the Tab board: rank and LP, how used to the champion they are, their win rate and the one on this champion
/// (None: not read yet), each as (games, wins).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoardRow { pub champ: String, pub ally: bool, pub rank: String, pub color: u32, pub habit: String, pub all: Option<(u32, u32)>, pub on: Option<(u32, u32)> }

/// One color per kind of notice: void lilac for objectives, brass for items, ice for advice, ember for power spikes.
pub fn accent(k: Kind) -> u32 { match k { Kind::Objective => 0xB59BDB, Kind::Item => 0xD9A94E, Kind::Coach => 0x86C8EC, Kind::Spike => 0xE88A4A, Kind::Skill => 0xA9C4D6, Kind::Info => 0x8A949E } }
fn label(k: Kind) -> &'static str { match k { Kind::Objective => "Objectif", Kind::Item => "Objets", Kind::Coach => "Repère", Kind::Spike => "Palier", Kind::Skill => "Compétence", Kind::Info => "Blue" } }

impl Overlay {
    pub fn new(scale: f32) -> Overlay {
        unsafe {
            let inst = GetModuleHandleW(None).unwrap();
            unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { DefWindowProcW(h, m, wp, lp) }
            let c = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: inst.into(), lpszClassName: w!("BlueOverlay"), ..Default::default() };
            RegisterClassW(&c);
            // Layered + transparent: clicks go to the game; no-activate: the game keeps the keyboard.
            let win = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BlueOverlay"), w!("Blue"), WS_POPUP, 0, 0, 1, 1, None, None, inst, None).unwrap_or_default();
            let board = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BlueOverlay"), w!("Blue"), WS_POPUP, 0, 0, 1, 1, None, None, inst, None).unwrap_or_default();
            let spells = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BlueOverlay"), w!("Blue"), WS_POPUP, 0, 0, 1, 1, None, None, inst, None).unwrap_or_default();
            let px = |v: f32| (v * scale) as i32;
            Overlay { win, cards: Vec::new(), font: draw::font(px(15.), 400), title: draw::font(px(12.), 500), scale, base: scale, shown: false, side: 0, show_secs: SHOW_SECS, board, board_on: false, board_rows: Vec::new(), spells, spells_on: false, spells_data: Spells::default(), spells_at: Instant::now(), spells_mon: 0, board_at: Instant::now() }
        }
    }

    /// The player's choices: side, size (0 small, 1 normal, 2 large) and duration (0 short, 1 normal, 2 long).
    pub fn style(&mut self, side: u8, size: u8, time: u8) {
        let scale = self.base * [0.85, 1., 1.2][size.min(2) as usize];
        if scale != self.scale {
            self.scale = scale;
            let px = |v: f32| (v * scale) as i32;
            unsafe { let _ = DeleteObject(self.font); let _ = DeleteObject(self.title); }
            self.font = draw::font(px(15.), 400);
            self.title = draw::font(px(12.), 500);
        }
        self.side = side;
        self.show_secs = [5., 7., 12.][time.min(2) as usize];
    }

    pub fn push(&mut self, n: Notice) {
        if self.cards.iter().any(|c| c.text == n.text) { return; }
        self.cards.push(Card { text: n.text, kind: n.kind, icons: n.icons, born: Instant::now() });
        if self.cards.len() > MAX_CARDS { self.cards.remove(0); }
    }

    /// The skill order and the combos, as one small pane.
    pub fn render_spells(&self, d: &Spells, imgs: &mut Images, version: &str) -> Canvas {
        let s = self.scale;
        let px = |v: f32| (v * s) as i32;
        const KEYS: [&str; 4] = ["Q", "W", "E", "R"];
        const TINTS: [u32; 4] = [0x5FB4F5, 0x63D6A8, 0xE8B45A, 0xE8776B];
        let (pad, icon, cell, line) = (px(11.), px(19.), px(11.), px(22.));
        let w = pad * 2 + px(39.) + 18 * cell;
        let (grid, combos) = (if d.levels.is_empty() { 0 } else { px(24.) + 4 * line + px(4.) }, if d.combos.is_some() { 3 * px(40.) } else { 0 });
        let mut cv = Canvas::new(w, pad * 2 + grid + combos);
        cv.clear(0, 0);
        cv.pane(0., 0., w as f32, cv.h as f32, 14. * s, PLATE, 0.66, EDGE, 0.16, s);
        let tiny = draw::font(px(10.), 500);
        let small = draw::font(px(11.), 400);
        let mid = DRAW_TEXT_FORMAT(DT_CENTER.0 | DT_SINGLELINE.0 | DT_VCENTER.0);
        let left = DRAW_TEXT_FORMAT(DT_LEFT.0 | DT_SINGLELINE.0 | DT_VCENTER.0);
        let at = |x: i32, y: i32, w: i32, h: i32| RECT { left: x, top: y, right: x + w, bottom: y + h };
        let mut y = pad;
        if grid > 0 {
            // A point to spend is said in the ability's color; otherwise, what the next level brings.
            let (text, col) = match (d.now, d.levels.get(d.level as usize)) {
                (Some(k), _) => (format!("Monte {k} maintenant"), TINTS[KEYS.iter().position(|x| *x == k).unwrap_or(0)]),
                (None, Some(&k)) => (format!("Niveau {} : {}", d.level + 1, KEYS[k]), SNOW),
                _ => ("Ordre des compétences".to_string(), SNOW),
            };
            cv.text(&text, self.title, col, at(pad, y - px(2.), w - pad * 2, px(18.)), left);
            y += px(24.);
            for k in 0..4 {
                if let Some(im) = d.icons.get(k).and_then(|i| imgs.get(&Icon::Spell(i.clone()), version, icon)) { cv.image(pad, y, im, icon as f32 * 0.24, 1.); }
                cv.text(KEYS[k], self.title, TINTS[k], at(pad + icon + px(5.), y, px(14.), icon), left);
                for (i, &taken) in d.levels.iter().enumerate() {
                    let x = pad + px(39.) + i as i32 * cell;
                    let (fx, fy, fw, fh) = (x as f32 + 0.5 * s, y as f32 + 1.5 * s, cell as f32 - s, icon as f32 - 3. * s);
                    let current = i as u32 + 1 == d.level.max(1);
                    if taken != k { cv.rrect(fx, fy, fw, fh, 2.5 * s, EDGE, if current { 0.16 } else { 0.05 }); continue; }
                    let done = (i as u32) + 1 < d.level;
                    cv.rrect(fx, fy, fw, fh, 2.5 * s, TINTS[k], if done { 0.30 } else if current { 1. } else { 0.72 });
                    cv.text(&(i + 1).to_string(), tiny, if done { SOFT } else { PLATE }, at(x - px(2.), y, cell + px(4.), icon), mid);
                }
                y += line;
            }
            y += px(4.);
        }
        for (name, combo) in ["Échange", "All-in", "Combo complet"].into_iter().zip(d.combos.into_iter().flatten()) {
            cv.text(name, small, SOFT, at(pad, y, w - pad * 2, px(14.)), left);
            let n = combo.len() as i32;
            let size = px(20.).min((w - pad * 2) / n - px(2.));
            let step = (size + px(5.)).min((w - pad * 2) / n);
            for (i, c) in combo.chars().enumerate() {
                let (x, iy) = (pad + i as i32 * step, y + px(15.));
                let key = "QWER".find(c);
                let icon = match key { Some(k) => d.icons.get(k).map(|i| Icon::Spell(i.clone())), None if c == 'F' => Some(Icon::Spell("SummonerFlash".into())), None => None };
                match icon.and_then(|i| imgs.get(&i, version, size)) {
                    Some(im) => {
                        cv.image(x, iy, im, size as f32 * 0.24, 1.);
                        // The key sits on the picture: it is what the fingers need.
                        if let Some(k) = key {
                            let h = px(10.);
                            cv.rrect(x as f32, (iy + size - h) as f32, size as f32, h as f32, 3. * s, PLATE, 0.78);
                            cv.text(KEYS[k], tiny, SNOW, at(x, iy + size - h, size, h), mid);
                        }
                    }
                    None => {
                        cv.rrect(x as f32, iy as f32, size as f32, size as f32, size as f32 * 0.24, EDGE, 0.14);
                        cv.text(if c == 'A' { "AA" } else { &combo[i..i + 1] }, tiny, SNOW, at(x, iy, size, size), mid);
                    }
                }
            }
            y += px(40.);
        }
        unsafe { let _ = DeleteObject(tiny); let _ = DeleteObject(small); }
        cv
    }

    /// Keeps the skill panel on the game's screen, or hides it (None). `game` is the game's window.
    pub fn spells(&mut self, d: Option<(Spells, HWND)>, imgs: &mut Images, version: &str) {
        let Some((d, game)) = d else {
            if self.spells_on { unsafe { let _ = ShowWindow(self.spells, SW_HIDE); } self.spells_on = false; }
            return;
        };
        let mon = unsafe { MonitorFromWindow(game, MONITOR_DEFAULTTOPRIMARY) };
        // Drawn when something changed, and again every 2 s: pictures may have arrived, and the game may have come over it.
        if self.spells_on && self.spells_data == d && self.spells_mon == mon.0 as isize && self.spells_at.elapsed().as_secs_f32() < 2. { return; }
        let cv = self.render_spells(&d, imgs, version);
        (self.spells_data, self.spells_at, self.spells_mon) = (d, Instant::now(), mon.0 as isize);
        unsafe {
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let r = mi.rcMonitor;
            // The edge the notices do not use; above the chat (bottom left) and the minimap.
            let gap = (12. * self.scale) as i32;
            let x = if self.side == 1 { r.right - cv.w - gap } else { r.left + gap };
            let pos = POINT { x, y: r.top + (r.bottom - r.top) * 30 / 100 };
            let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
            let _ = UpdateLayeredWindow(self.spells, None, Some(&pos), Some(&SIZE { cx: cv.w, cy: cv.h }), cv.dc, Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            if !self.spells_on { let _ = ShowWindow(self.spells, SW_SHOWNOACTIVATE); self.spells_on = true; }
            let _ = SetWindowPos(self.spells, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    /// The Tab board: allies on the first line, enemies on the second, at the top of the screen above the game's own scoreboard.
    pub fn render_board(&self, rows: &[BoardRow], imgs: &mut Images, version: &str) -> Canvas {
        let s = self.base;
        let px = |v: f32| (v * s) as i32;
        let (cw, ch, gap, pad) = (px(224.), px(52.), px(6.), px(10.));
        let w = pad * 2 + px(10.) + 5 * cw + 4 * gap;
        let h = pad * 2 + 2 * ch + gap;
        let mut cv = Canvas::new(w, h);
        cv.clear(0, 0);
        cv.pane(0., 0., w as f32, h as f32, 16. * s, PLATE, PLATE_A, EDGE, 0.16, s);
        let small = draw::font(px(12.), 400);
        let right = DRAW_TEXT_FORMAT(DT_RIGHT.0 | DT_SINGLELINE.0);
        let left = DRAW_TEXT_FORMAT(DT_LEFT.0 | DT_SINGLELINE.0 | DT_END_ELLIPSIS.0);
        // A win rate is colored only over enough games to mean something.
        let rate = |(n, w): (u32, u32)| { let p = w as f32 * 100. / n.max(1) as f32; (p, if n < 5 { SNOW } else if p >= 52. { 0x5FD39A } else if p < 48. { 0xFF8A80 } else { SNOW }) };
        for (line, ally) in [(0, true), (1, false)] {
            let y = pad + line * (ch + gap);
            // Team color as a bar on the left: blue for allies, red for enemies.
            cv.rrect(pad as f32, y as f32 + 10. * s, 3. * s, ch as f32 - 20. * s, 1.5 * s, if ally { 0x5B95F5 } else { 0xEB6158 }, 1.);
            for (i, r) in rows.iter().filter(|r| r.ally == ally).take(5).enumerate() {
                let x = pad + px(10.) + i as i32 * (cw + gap);
                cv.rrect(x as f32, y as f32, cw as f32, ch as f32, 11. * s, EDGE, 0.05);
                let icon = px(36.);
                if let Some(im) = imgs.get(&Icon::Champ(r.champ.clone()), version, icon) { cv.image(x + px(8.), y + (ch - icon) / 2, im, icon as f32 * 0.28, 1.); }
                let (tx, rx) = (x + px(52.), x + cw - px(10.));
                let (y1, y2) = (y + px(9.), y + px(28.));
                let row = |l: i32, t: i32| RECT { left: l, top: t, right: rx, bottom: t + px(16.) };
                cv.text(&r.rank, self.title, r.color, RECT { right: rx - px(46.), ..row(tx, y1) }, left);
                cv.text(&r.habit, small, SOFT, RECT { right: rx - px(84.), ..row(tx, y2) }, left);
                match r.all { Some(a) if a.0 > 0 => { let (p, c) = rate(a); cv.text(&format!("{p:.0} % WR"), self.title, c, row(tx, y1), right); } Some(_) => {} None => cv.text("…", self.title, SOFT, row(tx, y1), right) }
                if let Some(a) = r.on.filter(|a| a.0 > 0) { let (p, c) = rate(a); cv.text(&format!("{p:.0} % sur {}", a.0), small, c, row(tx, y2), right); }
            }
        }
        unsafe { let _ = DeleteObject(small); }
        cv
    }

    /// Shows the Tab board (Some) or hides it (None). Redrawn only when its rows change.
    pub fn board(&mut self, rows: Option<&[BoardRow]>, imgs: &mut Images, version: &str) {
        let Some(rows) = rows else {
            if self.board_on { unsafe { let _ = ShowWindow(self.board, SW_HIDE); } self.board_on = false; }
            return;
        };
        // Same rows drawn less than a second ago: nothing to do (the timer ticks 20 times a second).
        if self.board_on && self.board_rows == rows && self.board_at.elapsed().as_secs_f32() < 1. { return; }
        self.board_rows = rows.to_vec();
        self.board_at = Instant::now();
        let cv = self.render_board(rows, imgs, version);
        unsafe {
            let mon = MonitorFromWindow(game_window().unwrap_or_else(|| GetForegroundWindow()), MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let r = mi.rcMonitor;
            let pos = POINT { x: r.left + (r.right - r.left - cv.w) / 2, y: r.top + (r.bottom - r.top) * 5 / 100 };
            let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
            let _ = UpdateLayeredWindow(self.board, None, Some(&pos), Some(&SIZE { cx: cv.w, cy: cv.h }), cv.dc, Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            if !self.board_on { let _ = ShowWindow(self.board, SW_SHOWNOACTIVATE); self.board_on = true; }
            let _ = SetWindowPos(self.board, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    /// The cards as they look at `t`, or None when there are none.
    pub fn render(&self, t: Instant, imgs: &mut Images, version: &str) -> Option<Canvas> {
        if self.cards.is_empty() { return None; }
        let s = self.scale;
        let (w, pad) = ((320. * s) as i32, (14. * s) as i32);
        let text_w = w - pad * 2;
        let probe = Canvas::new(1, 1);
        let pic = (26. * s) as i32;
        let heights: Vec<i32> = self.cards.iter().map(|c| draw::measure(probe.dc, &c.text, self.font, text_w)+ pad * 2 + (17. * s) as i32 + if c.icons.is_empty() { 0 } else { pic + (8. * s) as i32 }).collect();
        let gap = (8. * s) as i32;
        let h = heights.iter().sum::<i32>() + gap * (heights.len() as i32 - 1);
        let mut cv = Canvas::new(w, h);
        cv.clear(0, 0);
        let mut y = 0;
        for (c, ch) in self.cards.iter().zip(&heights) {
            let age = t.saturating_duration_since(c.born).as_secs_f32();
            let a = (if age < 0.25 { age / 0.25 } else if age > self.show_secs { 1. - (age - self.show_secs) / FADE_SECS } else { 1. }).clamp(0., 1.);
            let (fy, fh) = (y as f32, *ch as f32);
            // A pane like the app's own, dark enough to read over any part of the game; it only fades, nothing moves.
            cv.pane(0., fy, w as f32, fh, 14. * s, PLATE, PLATE_A * a, EDGE, 0.16 * a, s);
            let tx = pad;
            cv.circle(tx as f32 + 3. * s, fy + pad as f32 + 7. * s, 3. * s, accent(c.kind), a);
            let lab = RECT { left: tx + (12. * s) as i32, top: y + pad - (s) as i32, right: w - pad, bottom: y + pad + (15. * s) as i32 };
            // Text fades by sinking into the plate's color.
            cv.text(label(c.kind), self.title, draw::lerp(PLATE, SOFT, a), lab, DT_LEFT | DT_SINGLELINE);
            let icons_h = if c.icons.is_empty() { 0 } else { pic + (8. * s) as i32 };
            let body = RECT { left: tx, top: y + pad + (17. * s) as i32, right: w - pad, bottom: y + ch - pad + (4. * s) as i32 - icons_h };
            cv.text(&c.text, self.font, draw::lerp(PLATE, SNOW, a), body, DT_LEFT | DT_WORDBREAK);
            // The champions and items the notice is about, in a row under the text.
            let mut ix = tx;
            for i in &c.icons {
                if let Some(im) = imgs.get(i, version, pic) { cv.image(ix, y + ch - pad - pic, im, pic as f32 * 0.2, a); }
                ix += pic + (6. * s) as i32;
            }
            y += ch + gap;
        }
        Some(cv)
    }

    /// Redraws the stack; returns false once every card has faded.
    pub fn tick(&mut self, imgs: &mut Images, version: &str) -> bool {
        let keep = self.show_secs + FADE_SECS;
        self.cards.retain(|c| c.born.elapsed().as_secs_f32() < keep);
        let Some(cv) = self.render(Instant::now(), imgs, version) else {
            if self.shown { unsafe { let _ = ShowWindow(self.win, SW_HIDE); } self.shown = false; }
            return false;
        };
        let s = self.scale;
        unsafe {
            let mon = MonitorFromWindow(game_window().unwrap_or_else(|| GetForegroundWindow()), MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let r = mi.rcMonitor;
            // A third down the chosen edge: clear of League's scoreboard (top right) and minimap (bottom right).
            let x = if self.side == 1 { r.left + (16. * s) as i32 } else { r.right - cv.w - (16. * s) as i32 };
            // Middle right (the player's choice): above the minimap even with three cards.
            let pos = POINT { x, y: r.top + (r.bottom - r.top) * 38 / 100 };
            let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
            let _ = UpdateLayeredWindow(self.win, None, Some(&pos), Some(&SIZE { cx: cv.w, cy: cv.h }), cv.dc, Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            if !self.shown { let _ = ShowWindow(self.win, SW_SHOWNOACTIVATE); self.shown = true; }
            let _ = SetWindowPos(self.win, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The League client, open or not on this PC, is never taken for the game.
    #[test]
    fn the_client_is_not_the_game() {
        let at = Instant::now();
        let game = game_window();
        println!("found {game:?} in {:?}", at.elapsed());
        if let Some(h) = game {
            let mut class = [0u16; 32];
            let n = unsafe { GetClassNameW(h, &mut class) };
            assert_ne!(String::from_utf16_lossy(&class[..n.max(0) as usize]), "RCLIENT");
        }
    }
}
