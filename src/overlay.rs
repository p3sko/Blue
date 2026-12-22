//! In-game notices: small cards at the right edge of the screen that never take focus or clicks, then fade.
use crate::draw::{self, Canvas};
use crate::engine::{Kind, Notice};
use crate::img::{Icon, Images};
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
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

struct Card { text: String, kind: Kind, icons: Vec<Icon>, born: Instant }

/// `side` 0 right / 1 left, `show_secs` how long a card stays; `scale` already includes the chosen size.
pub struct Overlay { win: HWND, cards: Vec<Card>, font: HFONT, title: HFONT, scale: f32, base: f32, shown: bool, side: u8, show_secs: f32, board: HWND, board_on: bool, board_rows: Vec<BoardRow>, board_at: Instant }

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
            let px = |v: f32| (v * scale) as i32;
            Overlay { win, cards: Vec::new(), font: draw::font(px(15.), 400), title: draw::font(px(12.), 500), scale, base: scale, shown: false, side: 0, show_secs: SHOW_SECS, board, board_on: false, board_rows: Vec::new(), board_at: Instant::now() }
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
            let mon = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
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
            let mon = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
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
