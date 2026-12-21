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
const PLATE: u32 = 0x16191D;
const EDGE: u32 = 0x30353C;
const SNOW: u32 = 0xE8ECEF;

struct Card { text: String, kind: Kind, icons: Vec<Icon>, born: Instant }

/// `side` 0 right / 1 left, `show_secs` how long a card stays; `scale` already includes the chosen size.
pub struct Overlay { win: HWND, cards: Vec<Card>, font: HFONT, title: HFONT, scale: f32, base: f32, shown: bool, side: u8, show_secs: f32, strip: HWND, strip_text: Option<String>, board: HWND, board_on: bool, board_rows: Vec<BoardRow>, board_at: Instant }

/// One player on the Tab board: champion, solo rank (already in words and color), and their games on this champion.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoardRow { pub champ: String, pub ally: bool, pub rank: String, pub color: u32, pub extra: String }

/// One color per kind of notice: void lilac for objectives, brass for items, ice for advice, ember for power spikes.
pub fn accent(k: Kind) -> u32 { match k { Kind::Objective => 0xB59BDB, Kind::Item => 0xD9A94E, Kind::Coach => 0x86C8EC, Kind::Spike => 0xE88A4A, Kind::Skill => 0xA9C4D6, Kind::Info => 0x8A949E } }
fn label(k: Kind) -> &'static str { match k { Kind::Objective => "OBJECTIF", Kind::Item => "OBJETS", Kind::Coach => "REPÈRE", Kind::Spike => "PIC DE PUISSANCE", Kind::Skill => "COMPÉTENCE", Kind::Info => "BLUE" } }

impl Overlay {
    pub fn new(scale: f32) -> Overlay {
        unsafe {
            let inst = GetModuleHandleW(None).unwrap();
            unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { DefWindowProcW(h, m, wp, lp) }
            let c = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: inst.into(), lpszClassName: w!("BlueOverlay"), ..Default::default() };
            RegisterClassW(&c);
            // Layered + transparent: clicks go to the game; no-activate: the game keeps the keyboard.
            let win = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BlueOverlay"), w!("Blue"), WS_POPUP, 0, 0, 1, 1, None, None, inst, None).unwrap_or_default();
            let strip = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BlueOverlay"), w!("Blue"), WS_POPUP, 0, 0, 1, 1, None, None, inst, None).unwrap_or_default();
            let board = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BlueOverlay"), w!("Blue"), WS_POPUP, 0, 0, 1, 1, None, None, inst, None).unwrap_or_default();
            let px = |v: f32| (v * scale) as i32;
            Overlay { win, cards: Vec::new(), font: draw::font(px(15.), 500, false), title: draw::display(px(12.), false), scale, base: scale, shown: false, side: 0, show_secs: SHOW_SECS, strip, strip_text: None, board, board_on: false, board_rows: Vec::new(), board_at: Instant::now() }
        }
    }

    /// The player's choices: side, size (0 small, 1 normal, 2 large) and duration (0 short, 1 normal, 2 long).
    pub fn style(&mut self, side: u8, size: u8, time: u8) {
        let scale = self.base * [0.85, 1., 1.2][size.min(2) as usize];
        if scale != self.scale {
            self.scale = scale;
            let px = |v: f32| (v * scale) as i32;
            unsafe { let _ = DeleteObject(self.font); let _ = DeleteObject(self.title); }
            self.font = draw::font(px(15.), 500, false);
            self.title = draw::display(px(12.), false);
        }
        self.side = side;
        self.show_secs = [5., 7., 12.][time.min(2) as usize];
    }

    pub fn push(&mut self, n: Notice) {
        if self.cards.iter().any(|c| c.text == n.text) { return; }
        self.cards.push(Card { text: n.text, kind: n.kind, icons: n.icons, born: Instant::now() });
        if self.cards.len() > MAX_CARDS { self.cards.remove(0); }
    }

    /// The timers strip: one small line ("Drake 12:05 · Nashor 20:00") just above the cards, redrawn only when its text changes.
    pub fn strip(&mut self, text: Option<String>) {
        if text == self.strip_text { return; }
        self.strip_text = text.clone();
        let Some(text) = text else { unsafe { let _ = ShowWindow(self.strip, SW_HIDE); } return };
        let s = self.scale;
        let cv = self.render_strip(&text);
        let (w, h) = (cv.w, cv.h);
        unsafe {
            let mon = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let r = mi.rcMonitor;
            let x = if self.side == 1 { r.left + (16. * s) as i32 } else { r.right - w - (16. * s) as i32 };
            let pos = POINT { x, y: r.top + (r.bottom - r.top) * 38 / 100 - h - (8. * s) as i32 };
            let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
            let _ = UpdateLayeredWindow(self.strip, None, Some(&pos), Some(&SIZE { cx: w, cy: h }), cv.dc, Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            let _ = ShowWindow(self.strip, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(self.strip, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    pub fn render_strip(&self, text: &str) -> Canvas {
        let s = self.scale;
        let probe = Canvas::new(1, 1);
        let (pad, h) = ((12. * s) as i32, (30. * s) as i32);
        let w = draw::text_width(probe.dc, text, self.title) + pad * 2 + (14. * s) as i32;
        let mut cv = Canvas::new(w, h);
        cv.clear(0, 0);
        cv.rrect(0., 0., w as f32, h as f32, 8. * s, EDGE, 0.95);
        cv.rrect(s, s, w as f32 - 2. * s, h as f32 - 2. * s, 7. * s, PLATE, 0.95);
        cv.circle(pad as f32 + 3. * s, h as f32 / 2., 3.5 * s, accent(Kind::Objective), 1.);
        cv.text_alpha(text, self.title, SNOW, RECT { left: pad + (12. * s) as i32, top: 0, right: w - pad / 2, bottom: h }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        cv
    }

    /// The Tab board: allies on the first line, enemies on the second, at the top of the screen above the game's own scoreboard.
    pub fn render_board(&self, rows: &[BoardRow], imgs: &mut Images, version: &str) -> Canvas {
        let s = self.base;
        let px = |v: f32| (v * s) as i32;
        let (cw, ch, gap, pad) = (px(210.), px(44.), px(8.), px(12.));
        let w = pad * 2 + px(6.) + 5 * cw + 4 * gap;
        let h = pad * 2 + 2 * ch + gap;
        let mut cv = Canvas::new(w, h);
        cv.clear(0, 0);
        cv.rrect(0., 0., w as f32, h as f32, 10. * s, EDGE, 0.95);
        cv.rrect(s, s, w as f32 - 2. * s, h as f32 - 2. * s, 9. * s, PLATE, 0.95);
        let small = draw::font(px(12.), 400, false);
        for (line, ally) in [(0, true), (1, false)] {
            let y = pad + line * (ch + gap);
            // Team color as a bar on the left: blue for allies, red for enemies.
            cv.rrect(pad as f32, y as f32 + 6. * s, 3. * s, ch as f32 - 12. * s, 1.5 * s, if ally { 0x5B95F5 } else { 0xEB6158 }, 1.);
            for (i, r) in rows.iter().filter(|r| r.ally == ally).take(5).enumerate() {
                let x = pad + px(10.) + i as i32 * (cw + gap);
                cv.rrect(x as f32, y as f32, cw as f32, ch as f32, 6. * s, 0x20242A, 0.9);
                let icon = px(32.);
                if let Some(im) = imgs.get(&Icon::Champ(r.champ.clone()), version, icon) { cv.image(x + px(6.), y + (ch - icon) / 2, im, icon as f32 * 0.2, 1.); }
                let tx = x + px(46.);
                cv.text_alpha(&r.rank, self.title, r.color, RECT { left: tx, top: y + px(5.), right: x + cw - px(6.), bottom: y + px(23.) }, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
                cv.text_alpha(&r.extra, small, 0xA9B3BC, RECT { left: tx, top: y + px(23.), right: x + cw - px(6.), bottom: y + ch - px(3.) }, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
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
            let pos = POINT { x: r.left + (r.right - r.left - cv.w) / 2, y: r.top + (12. * self.base) as i32 };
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
        let (w, pad, icon) = ((340. * s) as i32, (12. * s) as i32, 30. * s);
        let text_w = w - pad * 3 - icon as i32 - (6. * s) as i32;
        let probe = Canvas::new(1, 1);
        let pic = (26. * s) as i32;
        let heights: Vec<i32> = self.cards.iter().map(|c| draw::measure(probe.dc, &c.text, self.font, text_w).max(icon as i32) + pad * 2 + (14. * s) as i32 + if c.icons.is_empty() { 0 } else { pic + (8. * s) as i32 }).collect();
        let gap = (8. * s) as i32;
        let h = heights.iter().sum::<i32>() + gap * (heights.len() as i32 - 1);
        let mut cv = Canvas::new(w, h);
        cv.clear(0, 0);
        let mut y = 0;
        for (c, ch) in self.cards.iter().zip(&heights) {
            let age = t.saturating_duration_since(c.born).as_secs_f32();
            let a = (if age < 0.25 { age / 0.25 } else if age > self.show_secs { 1. - (age - self.show_secs) / FADE_SECS } else { 1. }).clamp(0., 1.);
            let (fy, fh) = (y as f32, *ch as f32);
            // A card like the app's own, readable over any part of the game: near-opaque, a hairline edge, the kind's color as a side bar.
            cv.rrect(0., fy, w as f32, fh, 10. * s, EDGE, 0.95 * a);
            cv.rrect(s, fy + s, w as f32 - 2. * s, fh - 2. * s, 9. * s, PLATE, 0.95 * a);
            cv.rrect(5. * s, fy + 12. * s, 3. * s, fh - 24. * s, 1.5 * s, accent(c.kind), a);
            cv.emblem(pad as f32 + 2. * s, fy + pad as f32 + 4. * s, icon, a);
            let tx = pad * 2 + icon as i32 + (6. * s) as i32;
            let lab = RECT { left: tx, top: y + pad - (2. * s) as i32, right: w - pad, bottom: y + pad + (14. * s) as i32 };
            // Text fades by sinking into the plate's color.
            cv.text_alpha(label(c.kind), self.title, draw::lerp(PLATE, accent(c.kind), a), lab, DT_LEFT | DT_SINGLELINE);
            let icons_h = if c.icons.is_empty() { 0 } else { pic + (8. * s) as i32 };
            let body = RECT { left: tx, top: y + pad + (14. * s) as i32, right: w - pad, bottom: y + ch - pad + (4. * s) as i32 - icons_h };
            cv.text_alpha(&c.text, self.font, draw::lerp(PLATE, SNOW, a), body, DT_LEFT | DT_WORDBREAK);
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
