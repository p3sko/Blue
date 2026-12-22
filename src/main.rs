#![cfg_attr(not(test), windows_subsystem = "windows")]
//! Blue: a small League of Legends companion. A tray icon, a menu, short notices in game, and a voice.
mod builds;
mod combos;
mod coach;
mod data;
mod draft;
mod draw;
mod engine;
mod game;
mod img;
mod i18n;
mod i18n_table;
mod insights;
mod install;
mod lcu;
mod library;
mod net;
mod recap;
mod overlay;
mod panel;
mod settings;
mod setup;
mod shop;
mod timers;
mod voice;

use engine::{Cmd, Kind, Notice, Shared, State, WM_WAKE};
use panel::{Act, Panel};
use std::cell::RefCell;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use voice::Say;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = 0x8002;
const TIMER_OVERLAY: usize = 2;
/// In game only: checks whether Tab is held over the game, for the board.
const TIMER_BOARD: usize = 3;
/// On the window: the frames of the tabs rising under the mouse.
const TIMER_TABS: usize = 4;

struct App {
    shared: Shared,
    cmds: Sender<Cmd>,
    voice: Sender<Say>,
    ctl: HWND,
    win: HWND,
    panel: Panel,
    overlay: overlay::Overlay,
    imgs: img::Images,
    shown: bool,
    /// Placed once, on the first show (where it was left last time, else centered); after that it stays where the player drags it.
    placed: bool,
    hover: (Option<usize>, Option<usize>),
    /// "select", "game" or "other": the menu reacts when this changes, not at every clock tick of the status.
    last_phase: &'static str,
    taskbar_created: u32,
}

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

/// Runs `f` on the app unless it is already in use (Windows re-enters window procedures while a call is under way).
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

fn lock(s: &Shared) -> std::sync::MutexGuard<'_, State> { s.lock().unwrap_or_else(|e| e.into_inner()) }

impl App {
    fn tray(&self, msg: NOTIFY_ICON_MESSAGE) {
        let muted = lock(&self.shared).settings.muted;
        let mut nid = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.ctl, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: WM_TRAY, ..Default::default() };
        nid.hIcon = unsafe { LoadIconW(GetModuleHandleW(None).unwrap_or_default(), PCWSTR(1 as _)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default() };
        let tip: Vec<u16> = (if muted { "Blue (muet)" } else { "Blue" }).encode_utf16().collect();
        nid.szTip[..tip.len()].copy_from_slice(&tip);
        unsafe { let _ = Shell_NotifyIconW(msg, &nid); }
    }

    /// `activate`: the player asked for the window (tray, shortcut), so it may take the keyboard, except over a game.
    /// Where Windows does not blur behind the window, the glass is made of the blurred wallpaper, for the window's place on its screen.
    fn wall(&mut self) {
        let wall = if panel::GLASS.load(std::sync::atomic::Ordering::Relaxed) { None } else {
            let (mut r, mut mi) = (RECT::default(), MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() });
            unsafe { let _ = GetWindowRect(self.win, &mut r); let _ = GetMonitorInfoW(MonitorFromWindow(self.win, MONITOR_DEFAULTTONEAREST), &mut mi); }
            let (m, w, h) = (mi.rcMonitor, (mi.rcMonitor.right - mi.rcMonitor.left).max(1) as f32, (mi.rcMonitor.bottom - mi.rcMonitor.top).max(1) as f32);
            // A picture with no light or color in it would leave the glass flat.
            let alive = |px: &Vec<[f32; 3]>| { let (lo, hi) = px.iter().flatten().fold((255f32, 0f32), |(l, h), &v| (l.min(v), h.max(v))); hi - lo > 40. };
            Some(match self.imgs.wallpaper().filter(alive) {
                Some(px) => panel::Wall { px, part: [(r.left - m.left) as f32 / w, (r.top - m.top) as f32 / h, (r.right - r.left) as f32 / w, (r.bottom - r.top) as f32 / h] },
                None => panel::Wall { px: panel::Wall::lights(), part: [0., 0., 1., 1.] },
            })
        };
        self.panel.set_wall(wall);
        self.repaint();
    }

    /// On screen: neither hidden nor minimized.
    fn open(&self) -> bool { self.shown && unsafe { !IsIconic(self.win).as_bool() } }

    fn show(&mut self, on: bool, activate: bool) {
        self.shown = on;
        unsafe {
            if on {
                let (w, h) = (self.panel.width(), self.panel.height());
                if !self.placed {
                    let mut work = RECT::default();
                    let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
                    let centered = (work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2);
                    // The saved place only if it is still on a screen (a monitor may have been unplugged).
                    let saved = lock(&self.shared).settings.window.filter(|&(x, y)| !MonitorFromPoint(POINT { x: x + 40, y: y + 20 }, MONITOR_DEFAULTTONULL).is_invalid());
                    let (x, y) = saved.unwrap_or(centered);
                    let _ = SetWindowPos(self.win, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
                    self.placed = true;
                }
                // Over the game it stays on top without taking the keyboard; elsewhere it is an ordinary window.
                let in_game = self.last_phase == "game";
                // Windows may refuse the keyboard focus to a background program: a pass through "topmost" still raises the window.
                if !in_game { let _ = SetWindowPos(self.win, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
                let _ = SetWindowPos(self.win, if in_game { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOACTIVATE);
                if IsIconic(self.win).as_bool() { let _ = ShowWindow(self.win, if activate && !in_game { SW_RESTORE } else { SW_SHOWNOACTIVATE }); }
                self.wall();
                if activate && !in_game { let _ = SetForegroundWindow(self.win); }
            } else {
                let _ = ShowWindow(self.win, SW_HIDE);
                // Decoded pictures go with the window: small PCs get that memory back.
                self.imgs.clear();
            }
        }
    }

    /// Starts the loads a page asked for; each lands in the shared state and wakes the window.
    fn load(&mut self, wants: Vec<panel::Want>) {
        let ver = self.version();
        for w in wants {
            match w {
                panel::Want::Tiers(t) => engine::spawn_load(&self.shared, format!("tiers-{t}"), { let t = t.clone(); move || if t == "aram" { library::tier_list_aram() } else { library::tier_list(&t) } }, move |st, v| { st.tiers.insert(t, v); }),
                panel::Want::Detail(id) => { let v = ver.clone(); engine::spawn_load(&self.shared, format!("detail-{id}"), { let id = id.clone(); move || library::champ_detail(&v, &id) }, move |st, d| { st.details.insert(id, d); }) }
                panel::Want::Build(id, pos, tier) => {
                    let (v, key) = (ver.clone(), format!("{id}-{}-{tier}", pos.to_uppercase()));
                    engine::spawn_load(&self.shared, format!("build-{key}"), move || builds::fetch(&id, &pos, &tier, &v), move |st, b| { st.builds.insert(key, b); })
                }
                panel::Want::Synergy(id, pos, tier) => {
                    let key = format!("{id}-{}-{tier}", pos.to_uppercase());
                    engine::spawn_load(&self.shared, format!("syn-{key}"), move || builds::synergies(&id, &pos, &tier), move |st, v| { st.synergies.insert(key, v); })
                }
                panel::Want::Friends => engine::spawn_load(&self.shared, "friends".into(), || lcu::Lcu::connect().and_then(|c| library::friends(&c)), |st, f| { st.friends = Some(f); }),
                panel::Want::FriendProfile(i) => {
                    let friend = lock(&self.shared).friends.as_ref().and_then(|l| i.parse::<usize>().ok().and_then(|i| l.get(i).cloned()));
                    if let Some(fr) = friend {
                        let puuid = fr.puuid.clone();
                        engine::spawn_load(&self.shared, format!("friend-{puuid}"), move || lcu::Lcu::connect().and_then(|c| library::friend_profile(&c, &fr)), move |st, p| { st.friend_profiles.insert(puuid, p); });
                    }
                }
                panel::Want::Mate(puuid) => {
                    let mate = lock(&self.shared).view.as_ref().and_then(|v| v.mates.iter().find(|m| m.puuid == puuid).cloned());
                    if let Some(m) = mate { engine::spawn_load(&self.shared, format!("mate-{puuid}"), move || lcu::Lcu::connect().and_then(|c| library::ally(&c, &m)), move |st, a| { st.mates.insert(puuid, a); }); }
                }
                panel::Want::Lola(id, pos) => {
                    let (v, key) = (ver.clone(), format!("{id}-{}-lola", pos.to_uppercase()));
                    { let bt = { let st = lock(&self.shared); builds::build_tier(st.settings.build_rank, &st.tier) }; engine::spawn_load(&self.shared, format!("lola-{key}"), move || builds::lolalytics(&id, &pos, &bt, &v), move |st, b| { st.builds.insert(key, b); }) }
                }
                panel::Want::Scout(rid, champ) => {
                    let known = lock(&self.shared).scout.get(&rid).map(|x| x.puuid.clone());
                    let key = rid.clone();
                    match known {
                        None => engine::spawn_load(&self.shared, format!("scout-{rid}"), move || lcu::Lcu::connect().and_then(|c| library::scout(&c, &rid, champ)), move |st, r| { st.scout.insert(key, r); }),
                        Some(puuid) => engine::spawn_load(&self.shared, format!("form-{rid}"), move || lcu::Lcu::connect().and_then(|c| library::form(&c, &puuid, champ)), move |st, r| { st.form.insert(key, r); }),
                    }
                }
                panel::Want::Arena(key) => { let v = self.version(); engine::spawn_load(&self.shared, format!("arena-{key}"), move || builds::fetch_arena(key, &v), move |st, a| { st.arena.insert(key, a); }) }
                panel::Want::Timeline(id) => engine::spawn_load(&self.shared, format!("timeline-{id}"), move || lcu::Lcu::connect().and_then(|c| library::timeline(&c, id)), move |st, t| { st.timelines.insert(id, t); }),
                panel::Want::Patch => { let v = ver.clone(); engine::spawn_load(&self.shared, "patch".into(), move || library::patch_notes(&v), |st, p| { st.patch = Some(p); }) }
                panel::Want::Profile => engine::spawn_load(&self.shared, "profile".into(), || lcu::Lcu::connect().and_then(|c| library::profile(&c)), |st, p| { recap::record_lp(&p.ranks); st.profile = Some(p); }),
                panel::Want::Game(id) => engine::spawn_load(&self.shared, format!("game-{id}"), move || lcu::Lcu::connect().and_then(|c| library::game_detail(&c, id)), move |st, g| { st.game_details.insert(id, g); }),
            }
        }
    }

    /// Tab held while the game has the focus: the board with the 10 players' ranks; released: hidden.
    fn board_tick(&mut self) {
        let held = unsafe { GetAsyncKeyState(0x09) } as u16 & 0x8000 != 0;
        let over_game = held && overlay::game_window() == Some(unsafe { GetForegroundWindow() });
        let rows = {
            let st = lock(&self.shared);
            let set = &st.settings;
            if !over_game || !set.overlay || set.muted || set.streamer { None } else {
                st.live.as_ref().map(|live| {
                    let mine = live.my_team();
                    live.players.iter().map(|p| {
                        let id = p.names.iter().find(|n| n.contains('#'));
                        let (sc, form) = (id.and_then(|i| st.scout.get(i)), id.and_then(|i| st.form.get(i)));
                        let (rank, color) = match sc.map(|s| &s.rank) {
                            Some(Some(r)) => (format!("{} {} · {} LP", panel::tier_fr(&r.tier), r.division, r.lp).replace("  ", " "), panel::tier_raw(&r.tier)),
                            Some(None) => ("Non classé".to_string(), 0x9AA2AC),
                            None => ("…".to_string(), 0x9AA2AC),
                        };
                        overlay::BoardRow { champ: p.champ.clone(), ally: p.team == mine, rank, color, habit: sc.map(|s| library::habit(s.points, form.map(|f| f.on.0))).unwrap_or_default().into(), all: form.map(|f| f.all), on: form.map(|f| f.on) }
                    }).collect::<Vec<_>>()
                })
            }
        };
        let v = self.version();
        self.overlay.board(rows.as_deref(), &mut self.imgs, &v);
    }

    /// The skill order and combos stay on the game's screen the whole game; they step aside while another program is in front of it.
    fn spells_tick(&mut self) {
        let game = overlay::game_window().filter(|&game| unsafe {
            let front = GetForegroundWindow();
            let same = MonitorFromWindow(game, MONITOR_DEFAULTTOPRIMARY) == MonitorFromWindow(front, MONITOR_DEFAULTTOPRIMARY);
            !IsIconic(game).as_bool() && (front == game || !same)
        });
        let data = game.and_then(|game| {
            let st = lock(&self.shared);
            let set = &st.settings;
            if !set.spells || !set.overlay || set.muted { return None; }
            let (live, me) = (st.live.as_ref()?, st.live.as_ref()?.my()?);
            let icons = st.details.get(&me.champ).map(|d| d.abilities.iter().filter(|a| a.key != "P").map(|a| a.image.clone()).collect()).unwrap_or_default();
            let d = overlay::Spells { level: live.level, now: live.skill_to_level(&st.skill_order), levels: combos::levels(&st.skill_order), icons, combos: combos::of(&me.champ) };
            // Neither an order (no build found) nor combos (a champion newer than Blue): nothing to show.
            (!d.levels.is_empty() || d.combos.is_some()).then_some((d, game))
        });
        let v = self.version();
        self.overlay.spells(data, &mut self.imgs, &v);
    }

    fn repaint(&self) { if self.shown { unsafe { let _ = InvalidateRect(self.win, None, false); } } }

    fn settings_changed(&mut self) {
        let s = lock(&self.shared).settings.clone();
        s.save();
        let _ = self.voice.send(Say::Volume(s.volume));
        self.overlay.style(s.bubble_side, s.bubble_size, s.bubble_time);
        panel::set_theme(s.theme);
        unsafe { glass(self.win); }
        self.wall();
        if (s.lang == 1) != i18n::english() {
            i18n::set(s.lang);
            // Champion and item names come with the game data, loaded once: they follow at the next start.
            self.notice(Notice { text: "Relance Blue pour avoir aussi les noms des champions et des objets dans cette langue.".into(), kind: Kind::Info, icons: Vec::new() });
        }
        let scale = text_scale(&s);
        if (scale - self.panel.scale).abs() > 0.001 {
            self.panel.rescale(scale);
            unsafe { let _ = SetWindowPos(self.win, None, 0, 0, self.panel.width(), self.panel.height(), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
        }
        if s.muted || !s.voice { let _ = self.voice.send(Say::Stop); }
        self.tray(NIM_MODIFY);
        self.repaint();
    }

    fn act(&mut self, a: Act) {
        if self.panel.local(a) {
            if a == Act::Sidebar { let open = self.panel.side_open; lock(&self.shared).settings.sidebar_open = open; lock(&self.shared).settings.save(); }
            let wants = std::mem::take(&mut self.panel.wants);
            self.load(wants);
            if a == Act::Search { unsafe { let _ = SetForegroundWindow(self.win); let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.win); } }
            return self.repaint();
        }
        match a {
            Act::Close => self.show(false, false),
            Act::Minimize => unsafe { let _ = ShowWindow(self.win, SW_MINIMIZE); },
            Act::Mute => { let mut st = lock(&self.shared); st.settings.muted = !st.settings.muted; drop(st); self.settings_changed(); }
            Act::Toggle(i) => {
                let startup = {
                    let mut st = lock(&self.shared);
                    let s = &mut st.settings;
                    let f = [&mut s.voice, &mut s.overlay, &mut s.timers, &mut s.items, &mut s.coaching, &mut s.auto_runes, &mut s.auto_items, &mut s.startup, &mut s.focus, &mut s.auto_spells, &mut s.skills, &mut s.streamer, &mut s.spells];
                    let v = f.into_iter().nth(i).unwrap();
                    *v = !*v;
                    s.startup
                };
                if i == 7 { install::set_startup(startup); }
                self.settings_changed();
            }
            Act::VolDown | Act::VolUp => {
                let mut st = lock(&self.shared);
                st.settings.volume = if a == Act::VolUp { (st.settings.volume + 10).min(100) } else { st.settings.volume.saturating_sub(10) };
                drop(st);
                self.settings_changed();
            }
            Act::Test => {
                // The test speaks only if the voice is on: it never overrides the player's choice.
                let voice_on = { let st = lock(&self.shared); st.settings.voice && !st.settings.muted };
                let line = if voice_on { "Salut, c'est Blue ! Drake dans 1 min." } else { "Voix désactivée : active « Voix » pour l'entendre." };
                if voice_on { let _ = self.voice.send(Say::Line(line.into())); }
                self.notice(Notice { text: line.into(), kind: Kind::Objective, icons: Vec::new() });
            }
            Act::ImportRunes => { let _ = self.cmds.send(Cmd::Runes(self.panel.rune_page)); }
            Act::ImportItems => { let _ = self.cmds.send(Cmd::Items); }
            Act::ImportSpells => { let _ = self.cmds.send(Cmd::Spells); }
            Act::UndoImport => { let _ = self.cmds.send(Cmd::Undo); }
            Act::FavFriend(i) => {
                let mut st = lock(&self.shared);
                if let Some(id) = st.friends.as_ref().and_then(|l| l.get(i)).map(|f| f.puuid.clone()) {
                    let favs = &mut st.settings.fav_friends;
                    if let Some(k) = favs.iter().position(|x| *x == id) { favs.remove(k); } else { favs.push(id); }
                }
                drop(st);
                self.settings_changed();
            }
            Act::Fav(key) => {
                let mut st = lock(&self.shared);
                let id = st.data.as_ref().and_then(|d| d.champ_by_key(key).map(|c| c.id.clone()));
                if let Some(id) = id { let f = &mut st.settings.favorites; if let Some(i) = f.iter().position(|x| *x == id) { f.remove(i); } else { f.push(id); } }
                drop(st);
                self.settings_changed();
            }
            Act::Set(which, v) => {
                let mut st = lock(&self.shared);
                let s = &mut st.settings;
                match which { 0 => s.flash_f = v == 1, 1 => s.bubble_side = v, 2 => s.bubble_size = v, 3 => s.bubble_time = v, 4 => s.theme = v, 5 => s.text_size = v, 6 => s.open_with = v, 7 => s.build_rank = v, _ => s.lang = v }
                drop(st);
                self.settings_changed();
                // A new bubble style shows at once, so the player sees what they chose.
                if (1..=3).contains(&which) { self.notice(Notice { text: "Aperçu des bulles : c'est ici et à cette taille qu'elles apparaîtront en partie.".into(), kind: Kind::Info, icons: Vec::new() }); }
            }
            Act::BugReport => {
                let shared = self.shared.clone();
                std::thread::spawn(move || bug_report(&shared));
            }
            Act::CopyBuild => {
                let text = self.panel.share.clone();
                let msg = match text { Some(t) if set_clipboard(self.win, &t) => "Build copié : colle-le dans Discord (Ctrl+V).", _ => "Rien à copier pour l'instant." };
                lock(&self.shared).info = msg.into();
                self.notice(Notice { text: msg.into(), kind: Kind::Info, icons: Vec::new() });
                self.repaint();
            }
            Act::Quit => self.quit(),
            Act::Feedback(0) => {
                // GitHub's French form, with the version already filled in.
                let url = format!("https://github.com/{}/issues/new?template=avis.yml&version={}", install::REPO, library::url_encode(&format!("{} · Windows", install::VERSION)));
                let w: Vec<u16> = format!("{url}\0").encode_utf16().collect();
                unsafe { windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), PCWSTR(w.as_ptr()), None, None, SW_SHOWNORMAL); }
            }
            Act::Feedback(_) => {
                let text = format!("**Avis sur Blue {}**\n- Ce qui marche bien :\n- Ce qui ne marche pas :\n- Une idée :\n(Pour un bug : Réglages > Rapport de bug, puis envoie le zip créé sur le Bureau.)", install::VERSION);
                let msg = if set_clipboard(self.win, &text) { "Modèle d'avis copié : colle-le dans Discord (Ctrl+V) et complète-le." } else { "Impossible de copier le modèle." };
                lock(&self.shared).info = msg.into();
                self.notice(Notice { text: msg.into(), kind: Kind::Info, icons: Vec::new() });
            }
            Act::ShareRecap => {
                // The recap card drawn once more without its button, cut out, and put on the clipboard as a picture.
                self.panel.exporting = true;
                let mut cv = draw::Canvas::new(self.panel.width(), self.panel.height());
                { let st = lock(&self.shared); self.panel.paint(cv.dc, &st, &mut self.imgs); }
                self.panel.exporting = false;
                let ok = self.panel.recap_rect.map(|r| {
                    // Only what is on the canvas (the card may be partly scrolled away).
                    let r = RECT { left: r.left.max(0), top: r.top.max(0), right: r.right.min(cv.w), bottom: r.bottom.min(cv.h) };
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    if w <= 0 || h <= 0 { return false; }
                    let px = cv.px().to_vec();
                    let crop: Vec<u32> = (0..h).flat_map(|y| px[((r.top + y) * cv.w + r.left) as usize..((r.top + y) * cv.w + r.right) as usize].iter().map(|p| p | 0xFF00_0000).collect::<Vec<_>>()).collect();
                    set_clipboard_image(self.win, w, h, &crop)
                }).unwrap_or(false);
                let msg = if ok { "Image du bilan copiée : colle-la dans Discord (Ctrl+V)." } else { "Pas de bilan à copier pour l'instant." };
                lock(&self.shared).info = msg.into();
                self.notice(Notice { text: msg.into(), kind: Kind::Info, icons: Vec::new() });
                self.repaint();
            }
            Act::Update => unsafe {
                let url: Vec<u16> = format!("{}\0", install::download_url()).encode_utf16().collect();
                windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), PCWSTR(url.as_ptr()), None, None, SW_SHOWNORMAL);
            },
            Act::Uninstall => {
                let r = unsafe { MessageBoxW(self.win, w!("Retirer Blue de ce PC ? Ses réglages, raccourcis et fichiers seront supprimés."), w!("Blue"), MB_YESNO | MB_ICONQUESTION) };
                if r == IDYES { install::uninstall(); self.quit(); }
            }
            _ => {}
        }
    }

    fn version(&self) -> String { lock(&self.shared).data.as_ref().map(|d| d.version.clone()).unwrap_or_default() }

    fn notice(&mut self, n: Notice) {
        self.overlay.push(n);
        let v = self.version();
        self.overlay.tick(&mut self.imgs, &v);
        unsafe { SetTimer(self.ctl, TIMER_OVERLAY, 33, None); }
    }

    /// The worker has news: new notices, a new status.
    fn wake(&mut self) {
        let (notices, status, in_game, recap) = {
            let mut st = lock(&self.shared);
            (st.notices.drain(..).collect::<Vec<_>>(), st.status.clone(), st.game_time.is_some(), st.recap.is_some())
        };
        for n in notices { self.notice(n); }
        // The players are looked up from the start of the game, so that Tab has its answers at once: rank first, then results.
        let wants: Vec<_> = {
            let st = lock(&self.shared);
            st.live.as_ref().zip(st.data.as_ref()).filter(|_| !st.settings.streamer).map(|(live, d)| live.players.iter().filter_map(|p| {
                let id = p.names.iter().find(|n| n.contains('#')).filter(|n| !st.form.contains_key(*n))?;
                Some(panel::Want::Scout(id.clone(), d.champs.get(&p.champ)?.key))
            }).collect()).unwrap_or_default()
        };
        self.load(wants);
        // The ability pictures of the champion being played.
        let mine = { let st = lock(&self.shared); st.live.as_ref().and_then(|l| l.my()).map(|m| m.champ.clone()).filter(|c| !st.details.contains_key(c)) };
        if let Some(c) = mine { self.load(vec![panel::Want::Detail(c)]); }
        let phase = if in_game || status.starts_with("Chargement") { "game" } else if status.starts_with("Sélection") { "select" } else if status.starts_with("En attente") { "off" } else { "other" };
        if phase != self.last_phase {
            // The menu comes up by itself for champion select, and gets out of the way when the game loads; Ctrl+Alt+M brings it back.
            if phase == "select" { self.panel.local(Act::Nav(panel::Page::Game)); if !self.open() { self.show(true, true); } }
            // In game the window starts on the live board (Ctrl+Alt+M), hidden until asked for.
            // In game the window stays open behind the game (like Blitz), on the live board.
            if phase == "game" { self.panel.local(Act::Nav(panel::Page::Game)); }
            unsafe { if phase == "game" { SetTimer(self.ctl, TIMER_BOARD, 50, None); } else { let _ = KillTimer(self.ctl, TIMER_BOARD); self.overlay.board(None, &mut self.imgs, ""); self.overlay.spells(None, &mut self.imgs, ""); } }
            // "Open with League": the window comes up when the client starts.
            if self.last_phase == "off" && phase != "off" && !self.shown && lock(&self.shared).settings.open_with == 1 { self.show(true, false); }
            // Right after a game, its recap opens by itself (without taking the keyboard).
            if self.last_phase == "game" && phase != "game" && recap { self.panel.local(Act::Nav(panel::Page::Game)); self.show(true, false); }
            // Asked as soon as the client is there, before its own profile page limits what it gives; and again after each game.
            if phase == "other" { self.load(vec![panel::Want::Profile]); }
            self.last_phase = phase;
        }
        self.repaint();
    }

    fn quit(&mut self) {
        self.tray(NIM_DELETE);
        unsafe { PostQuitMessage(0); }
    }
}

/// Zips Blue's logs, settings and a short system summary onto the Desktop, then shows the file in Explorer.
fn bug_report(shared: &Shared) {
    let dir = net::dir();
    let (status, version, info) = { let st = lock(shared); (st.status.clone(), st.data.as_ref().map(|d| d.version.clone()).unwrap_or_default(), st.info.clone()) };
    let summary = format!("Blue {}
Windows : {}
Données : {version}
État : {status}
Dernier message : {info}
", env!("CARGO_PKG_VERSION"), std::env::var("OS").unwrap_or_default());
    let _ = std::fs::write(dir.join("rapport-info.txt"), summary);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let zip = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Desktop").join(format!("Blue-rapport-{stamp}.zip"));
    // PowerShell single-quoted strings: a quote inside is written twice.
    let quote = |p: &std::path::Path| format!("'{}'", p.display().to_string().replace('\'', "''"));
    let files = ["rapport-info.txt", "blue.log", "error.log", "settings.ini"].iter().map(|f| dir.join(f)).filter(|p| p.exists()).map(|p| quote(&p)).collect::<Vec<_>>().join(",");
    let ps = format!("Compress-Archive -Force -Path {files} -DestinationPath {}", quote(&zip));
    use std::os::windows::process::CommandExt;
    let ok = std::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &ps]).creation_flags(0x0800_0000).status().map(|s| s.success()).unwrap_or(false) && zip.exists();
    let msg = if ok {
        let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", zip.display())).spawn();
        format!("Rapport créé sur ton Bureau ({}). Il contient les journaux de Blue, qui citent les pseudos des joueurs de tes parties.", zip.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
    } else { "Impossible de créer le rapport sur le Bureau.".to_string() };
    lock(shared).info = msg.clone();
    lock(shared).notices.push_back(Notice { text: msg, kind: Kind::Info, icons: Vec::new() });
    engine::wake();
}

/// Puts a picture (top-down rows of 0xAARRGGBB) on the clipboard as a DIB, for pasting in Discord.
fn set_clipboard_image(owner: HWND, w: i32, h: i32, px: &[u32]) -> bool {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    let mut bytes: Vec<u8> = Vec::with_capacity(40 + px.len() * 4);
    for v in [40u32] { bytes.extend_from_slice(&v.to_le_bytes()); }
    bytes.extend_from_slice(&w.to_le_bytes());
    bytes.extend_from_slice(&h.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&32u16.to_le_bytes());
    bytes.extend_from_slice(&[0u8; 24]);
    // A positive height means bottom-up rows.
    for y in (0..h as usize).rev() { for p in &px[y * w as usize..(y + 1) * w as usize] { bytes.extend_from_slice(&p.to_le_bytes()); } }
    unsafe {
        if OpenClipboard(owner).is_err() { return false; }
        let _ = EmptyClipboard();
        let ok = (|| {
            let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
            let p = GlobalLock(g) as *mut u8;
            if p.is_null() { return None; }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            let _ = GlobalUnlock(g);
            // CF_DIB: the clipboard owns the memory from here on.
            SetClipboardData(8, HANDLE(g.0)).ok()
        })().is_some();
        let _ = CloseClipboard();
        ok
    }
}

/// Puts text on the Windows clipboard, for pasting in Discord.
fn set_clipboard(owner: HWND, text: &str) -> bool {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    let w: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(owner).is_err() { return false; }
        let _ = EmptyClipboard();
        let ok = (|| {
            let h = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2).ok()?;
            let p = GlobalLock(h) as *mut u16;
            if p.is_null() { return None; }
            std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
            let _ = GlobalUnlock(h);
            // CF_UNICODETEXT: the clipboard owns the memory from here on.
            SetClipboardData(13, HANDLE(h.0)).ok()
        })().is_some();
        let _ = CloseClipboard();
        ok
    }
}

unsafe extern "system" fn ctl_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let handled = match m {
        WM_WAKE => with_app(|a| a.wake()).is_some(),
        WM_HOTKEY => with_app(|a| match wp.0 {
            1 => a.act(Act::Mute),
            // Behind other windows, the shortcut brings it forward rather than hiding it. In game it never has the keyboard.
            _ => { let on = !a.open() || (a.last_phase != "game" && GetForegroundWindow() != a.win); a.show(on, true) }
        }).is_some(),
        WM_TIMER if wp.0 == TIMER_BOARD => with_app(|a| { a.board_tick(); a.spells_tick(); }).is_some(),
        WM_TIMER if wp.0 == TIMER_OVERLAY => with_app(|a| { let v = a.version(); if !a.overlay.tick(&mut a.imgs, &v) { let _ = KillTimer(a.ctl, TIMER_OVERLAY); } }).is_some(),
        WM_TRAY => with_app(|a| match (lp.0 & 0xFFFF) as u32 {
            WM_LBUTTONUP => { let on = !a.open(); a.show(on, true) }
            WM_RBUTTONUP => {
                let menu = CreatePopupMenu().unwrap_or_default();
                let muted = lock(&a.shared).settings.muted;
                let _ = AppendMenuW(menu, MF_STRING, 1, w!("Ouvrir le menu"));
                let _ = AppendMenuW(menu, MF_STRING, 2, if muted { w!("Réactiver Blue") } else { w!("Rendre muet") });
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                let _ = AppendMenuW(menu, MF_STRING, 3, w!("Quitter"));
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let _ = SetForegroundWindow(a.ctl);
                let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, a.ctl, None).0;
                let _ = DestroyMenu(menu);
                match cmd { 1 => a.show(true, true), 2 => a.act(Act::Mute), 3 => a.quit(), _ => {} }
            }
            _ => {}
        }).is_some(),
        _ => false,
    };
    if !handled && m != 0 && with_app(|a| m == a.taskbar_created).unwrap_or(false) { with_app(|a| a.tray(NIM_ADD)); }
    if handled { LRESULT(0) } else { DefWindowProcW(h, m, wp, lp) }
}

/// Asks Windows to blur the desktop behind the window: its acrylic on Windows 11 (22H2 and later), the older blur call before that.
/// Where neither answers, the window stays opaque.
unsafe fn glass(win: HWND) {
    let dark = windows::Win32::Foundation::BOOL::from(panel::dark());
    let _ = DwmSetWindowAttribute(win, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
    let whole = windows::Win32::UI::Controls::MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
    let _ = DwmExtendFrameIntoClientArea(win, &whole);
    // With transparency effects off, Windows paints black behind the window: Blue then draws its own glass (App::wall).
    let acrylic = DWMSBT_TRANSIENTWINDOW;
    let ok = transparency() && DwmSetWindowAttribute(win, DWMWA_SYSTEMBACKDROP_TYPE, &acrylic as *const _ as _, 4).is_ok();
    panel::GLASS.store(ok, std::sync::atomic::Ordering::Relaxed);
}

/// Windows' "Transparency effects" setting.
fn transparency() -> bool {
    use windows::Win32::System::Registry::*;
    let (mut v, mut n) = (1u32, 4u32);
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("EnableTransparency"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)) };
    ok.is_err() || v != 0
}

unsafe extern "system" fn panel_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let xy = || ((lp.0 & 0xFFFF) as i16 as i32, (lp.0 >> 16 & 0xFFFF) as i16 as i32);
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            with_app(|a| {
                let head = a.panel.header_rect();
                if ps.rcPaint.bottom <= head.bottom && a.panel.tour.is_none() && !a.panel.searching() { let st = lock(&a.shared); a.panel.paint_header(dc, &st); return; }
                { let st = lock(&a.shared); a.panel.paint(dc, &st, &mut a.imgs); }
                let wants = std::mem::take(&mut a.panel.wants);
                a.load(wants);
            });
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy();
            with_app(|a| {
                if a.panel.mouse.0 < 0 {
                    // Ask for a WM_MOUSELEAVE, to drop the hover when the mouse goes away.
                    let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut tme);
                }
                a.panel.mouse = (x, y);
                let key = a.panel.hover_key(x, y);
                if key != a.hover { a.hover = key; a.repaint(); SetTimer(h, TIMER_TABS, 15, None); }
            });
            LRESULT(0)
        }
        0x02A3 => { with_app(|a| { a.panel.mouse = (-1, -1); a.hover = (None, None); a.repaint(); SetTimer(h, TIMER_TABS, 15, None); }); LRESULT(0) }
        WM_TIMER if wp.0 == TIMER_TABS => {
            with_app(|a| if a.panel.animate() { let r = a.panel.header_rect(); let _ = InvalidateRect(h, Some(&r), false); } else { let _ = KillTimer(h, TIMER_TABS); a.repaint(); });
            LRESULT(0)
        }
        // The blur goes flat when a window is inactive; Blue sits beside the game, so it always counts as active.
        WM_NCACTIVATE => DefWindowProcW(h, m, WPARAM(1), LPARAM(-1)),
        WM_EXITSIZEMOVE => {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            with_app(|a| { { let mut st = lock(&a.shared); st.settings.window = Some((r.left, r.top)); st.settings.save(); } a.wall(); });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = (wp.0 >> 16) as i16 as i32;
            with_app(|a| { let step = (80. * a.panel.scale) as i32; a.panel.scroll_by(-delta * step / 120); a.repaint(); });
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let shift = unsafe { GetKeyState(0x10) } < 0;
            if let Some(act) = with_app(|a| { let act = a.panel.key(wp.0 as u16, shift); a.repaint(); act }).flatten() { with_app(|a| a.act(act)); }
            LRESULT(0)
        }
        // Windows switched between light and dark apps: follow it when the setting says so.
        WM_SETTINGCHANGE => {
            with_app(|a| { panel::set_theme(lock(&a.shared).settings.theme); glass(h); a.wall(); });
            DefWindowProcW(h, m, wp, lp)
        }
        WM_CHAR => {
            if let Some(c) = char::from_u32(wp.0 as u32) { with_app(|a| if a.panel.type_char(c) { a.repaint() }); }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_NCHITTEST => {
            let mut p = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: (lp.0 >> 16 & 0xFFFF) as i16 as i32 };
            let _ = ScreenToClient(h, &mut p);
            let drag = with_app(|a| a.panel.is_header(p.y) && a.panel.hit(p.x, p.y).is_none()).unwrap_or(false);
            if drag { LRESULT(HTCAPTION as isize) } else { LRESULT(HTCLIENT as isize) }
        }
        WM_SETCURSOR => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(h, &mut p);
            let cursor = with_app(|a| match a.panel.hit(p.x, p.y) { Some(Act::Search) => if a.panel.is_header(p.y) { IDC_IBEAM } else { IDC_ARROW }, Some(_) => IDC_HAND, None => IDC_ARROW }).unwrap_or(IDC_ARROW);
            let _ = SetCursor(LoadCursorW(None, cursor).unwrap_or_default());
            LRESULT(1)
        }
        WM_LBUTTONUP => {
            let (x, y) = xy();
            let act = with_app(|a| {
                a.panel.focus = None;
                let act = a.panel.hit(x, y);
                // A click anywhere else puts the search away.
                if act != Some(Act::Search) && a.panel.searching() { a.panel.typing = false; a.panel.query.clear(); a.repaint(); }
                act
            }).flatten();
            if let Some(act) = act { with_app(|a| a.act(act)); }
            LRESULT(0)
        }
        WM_CLOSE => { with_app(|a| a.show(false, false)); LRESULT(0) }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

/// `blue --dump <folder>`: renders every page of the window, and three in-game notices, to BMP files, pictures included.
fn dump(out: &std::path::Path) {
    use panel::Page;
    let _ = std::fs::create_dir_all(out);
    let data = Arc::new(data::Data::load().expect("Data Dragon"));
    let ver = data.version.clone();
    let cs = lcu::ChampSelect { mode: "CLASSIC".into(), my_champ: 222, locked: false, position: "bottom".into(), allies: vec![(412, "utility".into()), (86, "top".into()), (64, "jungle".into())], enemies: vec![51, 16, 266, 8],
        mates: vec![lcu::Mate { puuid: "m1".into(), name: "Allie Supp#EUW".into(), position: "utility".into(), champ: 412, ..Default::default() }, lcu::Mate { puuid: "m2".into(), name: "Allie Top#EUW".into(), position: "top".into(), champ: 86, ..Default::default() }, lcu::Mate { puuid: "m3".into(), name: "Allie Jungle#EUW".into(), position: "jungle".into(), champ: 64, ..Default::default() }] };
    let view = engine::select_view(&data, &cs, builds::BUILD_TIER);
    let live = game::Snapshot::parse(&serde_json::from_str(include_str!("../tests/allgamedata.json")).unwrap()).unwrap();
    let timers = timers::upcoming(&live).iter().filter(|o| o.ours.is_none()).take(3).map(|o| (o.label.clone(), o.at)).collect();
    panel::GLASS.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut base = State { data: Some(data.clone()), tier: "GOLD".into(), ..Default::default() };
    base.tiers.insert("gold".into(), library::tier_list("gold").expect("tier list"));
    base.details.insert("Jinx".into(), library::champ_detail(&ver, "Jinx").expect("champion detail"));
    let bt = builds::BUILD_TIER;
    if let Some(b) = builds::fetch("Jinx", "adc", bt, &ver) { base.builds.insert(format!("Jinx-ADC-{bt}"), b); }
    if let Some(b) = builds::lolalytics("Jinx", "adc", bt, &ver) { base.builds.insert("Jinx-ADC-lola".into(), b); }
    if let Some(s) = builds::synergies("Jinx", "adc", bt) { base.synergies.insert(format!("Jinx-ADC-{bt}"), s); }
    base.tiers.insert(bt.into(), library::tier_list(bt).expect("tier list"));
    for (puuid, name, tier, div, mains) in [("m1", "Allie Supp#EUW", "PLATINUM", "III", [412u32, 89, 111]), ("m2", "Allie Top#EUW", "GOLD", "I", [86, 122, 875]), ("m3", "Allie Jungle#EUW", "", "", [64, 254, 59])] {
        base.mates.insert(puuid.into(), library::Ally { name: name.into(), rank: (!tier.is_empty()).then(|| library::RankLine { queue: "Solo/Duo".into(), tier: tier.into(), division: div.into(), ..Default::default() }), mains: mains.to_vec() });
    }
    // A made-up history, as the client would give it, to show the profile page.
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let games: Vec<library::GameRow> = [(222, true, 9, 2, 7), (51, false, 3, 6, 4), (222, true, 12, 4, 5), (81, true, 6, 3, 11), (222, false, 4, 7, 3), (51, true, 7, 3, 8), (222, true, 11, 5, 9), (103, false, 2, 6, 5), (222, true, 8, 1, 12), (81, false, 5, 5, 6), (51, true, 10, 4, 7), (222, false, 6, 8, 4)].iter().enumerate()
        .map(|(i, &(c, w, k, d, a))| library::GameRow { remake: false, taken: 17_000 + 900 * i as u32, objectives: 6_000, wards: 9, pinks: 2, first_blood: i % 4 == 0, multi: 1 + i as u32 % 4, multis: [1, u32::from(i % 4 > 1), u32::from(i % 4 > 2), 0], runes: [8008, 8300], id: i as u64 + 1, vision: 12 + 2 * i as u32, dmg: 18_000 + 2_500 * i as u32, gold: 11_000 + 600 * i as u32, champ: c, win: w, k, d, a, cs: 180 + 10 * i as u32, items: vec![3031, 3006, 3094, 3036, 0, 1055, 3340], spells: [4, 7], duration: 1650 + 60 * i as u32, created_ms: now_ms - i as u64 * 40 * 3_600_000, queue: 420, level: 15, lane: if i == 2 { "Mid" } else { "ADC" } }).collect();
    base.profile = Some(library::Profile { name: "Blue Tester#EUW".into(), level: 312, icon: 29, ranks: vec![library::RankLine { best: Some(("PLATINUM".into(), "IV".into())), queue: "Solo/Duo".into(), tier: "GOLD".into(), division: "II".into(), lp: 45, wins: 52, losses: 48 }, library::RankLine { queue: "Flex".into(), ..Default::default() }], games, mastery: vec![222, 147, 16] });
    base.patch = library::patch_notes(&ver);
    if let Some(a) = library::tier_list_aram() { base.tiers.insert("aram".into(), a); }
    // A made-up finished game with its timeline, for the game detail page.
    let keys = [86u32, 64, 103, 222, 412, 266, 19, 8, 51, 16];
    base.game_details.insert(1, keys.iter().enumerate().map(|(i, &k)| library::Line { pid: i as u32 + 1, name: format!("Joueur {}", i + 1), champ: k, team: if i < 5 { 100 } else { 200 }, win: i < 5, k: 3 + i as u32 % 4, d: 2 + i as u32 % 3, a: 5, cs: 150 + 10 * i as u32, gold: 11_000 + 300 * i as u32, dmg: 14_000 + 1_800 * i as u32, vision: 20, level: 15, items: vec![3031, 3006, 0, 0, 0, 0, 3340], spells: [4, 7] }).collect());
    let line = base.game_details[&1].clone();
    for g in base.profile.iter().flat_map(|p| p.games.iter()).cloned().collect::<Vec<_>>() {
        let mut l = line.clone();
        (l[3].champ, l[3].k, l[3].d, l[3].a, l[3].dmg) = (g.champ, g.k, g.d, g.a, g.dmg);
        base.game_details.insert(g.id, l);
    }
    base.timelines.insert(1, (0..28u32).map(|m| (m, (1..=10u32).map(|pid| (pid, 500 + m * if pid <= 5 { 420 } else { 395 } + pid * 10, m * 7)).collect())).collect());
    base.friends = Some(vec![
        library::Friend { name: "Pote Un#EUW".into(), puuid: "p1".into(), status: "En partie".into(), icon: 4 },
        library::Friend { name: "Pote Deux#EUW".into(), puuid: "p2".into(), status: "En ligne".into(), icon: 7 },
        library::Friend { name: "Pote Trois#EUW".into(), puuid: "p3".into(), status: "Absent".into(), icon: 12 },
        library::Friend { name: "Pote Quatre#EUW".into(), puuid: "p4".into(), status: "Hors ligne".into(), icon: 20 },
    ]);
    if let Some(p) = base.profile.clone() { base.friend_profiles.insert("p1".into(), library::Profile { name: "Pote Un#EUW".into(), ..p }); }
    let mut imgs = img::Images::default();
    let select = State { status: "Sélection des champions".into(), view: Some(view.clone()), undo: Some(None), ..clone_state(&base) };
    let mut ingame = State { status: "En partie · 10:10".into(), view: Some(view), game_time: Some(live.time), timers, live: Some(live), ..clone_state(&base) };
    for (i, p) in ingame.live.clone().map(|l| l.players).unwrap_or_default().iter().enumerate() {
        if let Some(n) = p.names.iter().find(|n| n.contains('#')) { ingame.scout.insert(n.clone(), library::Scout { rank: (i % 3 != 2).then(|| library::RankLine { queue: "Solo/Duo".into(), tier: if i % 2 == 0 { "GOLD".into() } else { "PLATINUM".into() }, division: "II".into(), ..Default::default() }), points: [150_000, 42_000, 8_000, 0][i % 4], ..Default::default() }); ingame.form.insert(n.clone(), library::Form { all: (50, 21 + i as u32), on: ((i % 4) as u32 * 6, (i % 4) as u32 * 3) }); }
    }
    if let (Some(b), Some(me)) = (base.builds.get(&format!("Jinx-ADC-{bt}")).cloned(), ingame.live.as_ref().and_then(|l| l.my().cloned())) {
        let live = ingame.live.clone().unwrap();
        let plan = shop::plan(&data, &live, &b);
        if let Some(a) = shop::advise(&data, &plan, &me.items, 1450) { ingame.shop = Some((plan, a)); }
    }
    // A made-up game curve for the charts: 20 samples, 30 s apart.
    ingame.series = (0..20).map(|i| { let t = 30. * (i + 1) as f32; (t, (t * 11.) as u32 + 2500, (t * 10.2) as u32 + 2500 + if i > 12 { 900 } else { 0 }, ((t / 60. - 1.5).max(0.) * 5.6) as u32) }).collect();
    ingame.recent.push_back(Notice { text: "Soins en face : Soraka, Vladimir. Anti-soin : Marque du bourreau ou Rappel mortel.".into(), kind: Kind::Item, icons: vec![img::Icon::Champ("Soraka".into()), img::Icon::Item(3123)] });
    ingame.recent.push_back(Notice { text: "Drake dans 1 min. Drakes : 1 à 2.".into(), kind: Kind::Objective, icons: vec![] });
    let mut idle = State { status: "En attente de League of Legends".into(), update: Some("9.9.9".into()), league_window: Some(0), ..clone_state(&base) };
    // Real Arena data for the champion page (needs the network), and the details of every fake game for matchups and duos.
    if let Some(a) = builds::fetch_arena(222, &ver) { for g in &a.augments { for (aug, _) in &g.1 { img::Icon::Url(aug.icon.clone()).fetch(&ver); } } idle.arena.insert(222, a); }
    let mut ended = ingame.live.clone().unwrap();
    ended.events.push(game::Event { id: 99, name: "GameEnd".into(), time: ended.time, result: "Win".into(), ..Default::default() });
    let after = State { status: "Fin de partie".into(), recap: recap::recap(&ended, "GOLD"), ..clone_state(&base) };
    let shots: Vec<(&State, Vec<panel::Act>, &str)> = vec![
        (&select, vec![panel::Act::Nav(Page::Game)], "1-select"), (&select, vec![panel::Act::Nav(Page::Game)], "1b-select-scrolled"), (&ingame, vec![panel::Act::Nav(Page::Game)], "2-live"), (&ingame, vec![panel::Act::Nav(Page::Game)], "2b-live-scrolled"), (&idle, vec![panel::Act::Nav(Page::Champions)], "3-champions"),
        (&idle, vec![panel::Act::Nav(Page::Champions), panel::Act::Champ(222)], "4-champion"), (&idle, vec![panel::Act::Nav(Page::Champions), panel::Act::Champ(222)], "4b-champion-scrolled"), (&idle, vec![panel::Act::Nav(Page::Tiers), panel::Act::Role(4)], "5-tiers"),
        (&idle, vec![panel::Act::Nav(Page::Items), panel::Act::Cat(1)], "6-items"), (&idle, vec![panel::Act::Nav(Page::Profile)], "7-profile"), (&idle, vec![panel::Act::Nav(Page::Settings)], "8-settings"),
        (&after, vec![panel::Act::Nav(Page::Game)], "1c-recap"), (&after, vec![panel::Act::Nav(Page::Game)], "1d-recap-export"), (&idle, vec![panel::Act::Nav(Page::Items), panel::Act::Cat(1), panel::Act::Compare(3031), panel::Act::Compare(3036)], "6b-items-compare"),
        (&idle, vec![panel::Act::Nav(Page::Profile)], "7b-profile-scrolled"), (&idle, vec![panel::Act::Nav(Page::Profile)], "7c-profile-mid"), (&idle, vec![panel::Act::Nav(Page::Settings)], "8b-settings-scrolled"),
        (&idle, vec![panel::Act::Nav(Page::Friends)], "10-friends"), (&idle, vec![panel::Act::Nav(Page::Friends), panel::Act::Friend(0)], "11-friend"),
        (&idle, vec![panel::Act::Nav(Page::Patch)], "12-patch"), (&idle, vec![panel::Act::Nav(Page::Quiz)], "13-quiz"), (&idle, vec![panel::Act::Nav(Page::Quiz), panel::Act::QuizPick(0)], "14-quiz-answered"),
        (&select, vec![panel::Act::Nav(Page::Game)], "15-dark-select"), (&idle, vec![panel::Act::Nav(Page::Tiers)], "16-dark-tiers"), (&ingame, vec![panel::Act::Nav(Page::Game)], "16b-dark-live"), (&idle, vec![panel::Act::Nav(Page::Profile)], "16c-dark-profile"),
        (&idle, vec![panel::Act::Nav(Page::Profile)], "17-search"), (&idle, vec![panel::Act::Nav(Page::Items), panel::Act::Cat(1)], "18-tooltip"),
        (&idle, vec![panel::Act::Nav(Page::Tiers), panel::Act::Sidebar], "19-sidebar-open"),
        (&idle, vec![panel::Act::Nav(Page::Tiers), panel::Act::Role(6)], "21-tiers-aram"), (&idle, vec![panel::Act::Nav(Page::Profile), panel::Act::Game(1)], "22-game-detail"), (&idle, vec![panel::Act::Nav(Page::Profile)], "24-tour"), (&idle, vec![panel::Act::Nav(Page::Game)], "26-home"), (&idle, vec![panel::Act::Nav(Page::Game)], "26b-home-scrolled"),
    ];
    // The shop as the game goes: the purchases of the plan, then one outside it that the plan has to follow.
    let baskets: [(Vec<u32>, u32); 4] = [(vec![1055], 1300), (vec![1055, 6670, 1001], 900), (vec![1055, 6672, 3006], 1300), (vec![1055, 6672, 3006, 3031], 1100)];
    let shops: Vec<State> = baskets.iter().filter_map(|(items, gold)| {
        let mut live = ingame.live.clone()?;
        let key = live.my()?.champ.clone();
        live.players.iter_mut().filter(|p| p.champ == key).for_each(|p| p.items = items.clone());
        let plan = shop::plan(&data, &live, base.builds.get(&format!("Jinx-ADC-{bt}"))?);
        let a = shop::advise(&data, &plan, items, *gold)?;
        Some(State { status: "En partie · 18:20".into(), game_time: Some(live.time), live: Some(live), shop: Some((plan, a)), ..clone_state(&base) })
    }).collect();
    let names: Vec<String> = (0..shops.len()).map(|i| format!("2s{i}-shop-scrolled")).collect();
    let shots = shots.into_iter().chain(shops.iter().zip(&names).map(|(s, n)| (s, vec![panel::Act::Nav(Page::Game)], n.as_str())));
    let mut timings = String::new();
    for (st, acts, name) in shots {
        // BLUE_DUMP_SCALE and BLUE_DUMP_THEME (1 light, 2 dark) render bigger, one-theme shots, for videos and the README.
        let mut p = Panel::new(dump_scale());
        panel::set_theme(std::env::var("BLUE_DUMP_THEME").ok().and_then(|v| v.parse().ok()).unwrap_or(if name.contains("dark") { 2 } else { 1 }));
        if name.contains("search") { p.query = "ja".into(); }
        if name.contains("tour") { p.tour = Some(1); }
        if name.contains("export") { p.exporting = true; }
        // The mouse over the first item of the grid, for its tooltip.
        if name.contains("tooltip") { p.mouse = (128, 134); }
        // The quiz draws its question on the first paint: answer it after that.
        let pick = acts.iter().any(|a| matches!(a, panel::Act::QuizPick(_)));
        for a in acts.iter().filter(|a| !matches!(a, panel::Act::QuizPick(_))) { p.local(*a); }
        if pick { let cv = draw::Canvas::new(p.width(), p.height()); p.paint(cv.dc, st, &mut imgs); p.local(panel::Act::QuizPick(0)); }
        // "-scrolled" shots: one paint to measure the page, then scrolled to its bottom.
        if name.ends_with("-scrolled") || name.ends_with("-mid") { let cv = draw::Canvas::new(p.width(), p.height()); p.paint(cv.dc, st, &mut imgs); p.scroll_by(if name.ends_with("-mid") { 430 } else { 10_000 }); }
        // Pictures download on a background thread: paint until they are all there (or 20 s).
        for _ in 0..40 {
            let (asked, waiting) = (imgs.asked(), imgs.pending());
            let mut cv = draw::Canvas::new(p.width(), p.height());
            p.paint(cv.dc, st, &mut imgs);
            let _ = cv.save_bmp(&out.join(format!("{name}.bmp")));
            // Done once a paint started with every picture on disk and asked for none new.
            if !waiting && imgs.asked() == asked { break; }
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
        // Paint cost once everything is loaded: the average of 10 paints.
        let t0 = std::time::Instant::now();
        for _ in 0..10 { let cv = draw::Canvas::new(p.width(), p.height()); p.paint(cv.dc, st, &mut imgs); }
        timings.push_str(&format!("{name}	{:.1} ms
", t0.elapsed().as_secs_f64() * 100.));
    }
    let _ = std::fs::write(out.join("timings.txt"), &timings);
    // The mascot alone, large, eyes open and closed.
    let mut m = draw::Canvas::new(480, 240);
    m.clear(0x111418, 255);
    m.emblem(20., 20., 200., 1.);
    m.husky(360., 130., 90., 1., 0xF6FAFD, &|_| 0x111418, 1.);
    let _ = m.save_bmp(&out.join("0-mascot.bmp"));
    setup::dump(out);
    // The app icon at 256 px, transparent around it, for assets/blue.ico.
    let mut ic = draw::Canvas::new(256, 256);
    ic.clear(0, 0);
    ic.emblem(0., 0., 256., 1.);
    let _ = ic.save_bmp(&out.join("0-icon.bmp"));
    let mut o = overlay::Overlay::new(dump_scale());
    let healers = vec![img::Icon::Champ("Soraka".into()), img::Icon::Champ("Vladimir".into()), img::Icon::Item(3123), img::Icon::Item(3033)];
    for i in &healers { i.fetch(&ver); }
    for (t, k, icons) in [("Drake dans 1 min. Drakes : 1 à 2.", Kind::Objective, vec![]), ("Soins en face : Soraka, Vladimir. Anti-soin : Marque du bourreau ou Rappel mortel.", Kind::Item, healers), ("10 min : 55 CS, 5,5/min. Repère de ton rang : 6,0.", Kind::Coach, vec![img::Icon::Champ("Jinx".into())])] {
        o.push(Notice { text: t.into(), kind: k, icons });
    }
    if let Some(mut cv) = o.render(std::time::Instant::now() + std::time::Duration::from_secs(1), &mut imgs, &ver) {
        on_game(&mut cv, 0x3A4A3A, out, "9-notices");
    }
    // The panel that stays on screen: real pictures and order.
    if let Some(det) = library::champ_detail(&ver, "Jinx") {
        let images: Vec<String> = det.abilities.iter().filter(|a| a.key != "P").map(|a| a.image.clone()).collect();
        for i in &images { img::Icon::Spell(i.clone()).fetch(&ver); }
        let order: Vec<String> = "QWEQQRQWQWRWWEE".chars().map(String::from).collect();
        for (name, champ, now) in [("27-spells", "Jinx", None), ("27b-spells", "Riven", Some("R"))] {
            let mut cv = o.render_spells(&overlay::Spells { level: 6, now, levels: combos::levels(&order), icons: images.clone(), combos: combos::of(champ) }, &mut imgs, &ver);
            on_game(&mut cv, 0x5A6A4A, out, name);
        }
        for level in 1..=18 {
            let mut cv = o.render_spells(&overlay::Spells { level, now: None, levels: combos::levels(&order), icons: images.clone(), combos: combos::of("Jinx") }, &mut imgs, &ver);
            let _ = cv.save_bmp(&out.join(format!("27-level-{level:02}-alpha.bmp")));
        }
    }
    // The Tab board, with the fake game's champions and made-up ranks.
    let champs = ["Garen", "LeeSin", "Ahri", "Jinx", "Thresh", "Aatrox", "Warwick", "Vladimir", "Caitlyn", "Soraka"];
    for c in champs { img::Icon::Champ(c.into()).fetch(&ver); }
    let board_rows: Vec<overlay::BoardRow> = champs.iter().enumerate().map(|(i, c)| overlay::BoardRow { champ: c.to_string(), ally: i < 5, rank: if i % 3 == 2 { "Non classé".into() } else { format!("{} II · 45 LP", if i % 2 == 0 { "Or" } else { "Platine" }) }, color: if i % 3 == 2 { 0x9AA2AC } else if i % 2 == 0 { panel::tier_raw("GOLD") } else { panel::tier_raw("PLATINUM") }, habit: library::habit([150_000, 42_000, 8_000, 0][i % 4], None).into(), all: (i != 7).then_some((50, 20 + i as u32)), on: Some(((i % 4) as u32 * 6, (i % 4) as u32 * 3 + 1)).filter(|x| x.0 > 0) }).collect();
    let mut board = o.render_board(&board_rows, &mut imgs, &ver);
    on_game(&mut board, 0x3A4A3A, out, "25-board");
}

/// Saves an overlay twice: over a flat color, as a game frame would be behind it, and as raw transparent pixels for videos.
fn on_game(cv: &mut draw::Canvas, under: u32, out: &std::path::Path, name: &str) {
    let _ = cv.save_bmp(&out.join(format!("{name}-alpha.bmp")));
    let mut bg = draw::Canvas::new(cv.w + 40, cv.h + 40);
    bg.clear(under, 255);
    let src = cv.px().to_vec();
    for y in 0..cv.h { for x in 0..cv.w {
        let p = src[(y * cv.w + x) as usize];
        let a = (p >> 24) as f32 / 255.;
        if a > 0. { let un = |s: u32| (((p >> s & 255) as f32 / a).min(255.)) as u32; bg.blend(x + 20, y + 20, un(16) << 16 | un(8) << 8 | un(0), a); }
    } }
    let _ = bg.save_bmp(&out.join(format!("{name}.bmp")));
}

/// The parts of a state the dump pages share (State itself is not Clone: it holds the live notice queue).
fn dump_scale() -> f32 { std::env::var("BLUE_DUMP_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.) }

fn clone_state(s: &State) -> State {
    State { data: s.data.clone(), tier: s.tier.clone(), tiers: s.tiers.clone(), details: s.details.clone(), builds: s.builds.clone(), synergies: s.synergies.clone(), profile: s.profile.clone(),
        friends: s.friends.clone(), friend_profiles: s.friend_profiles.clone(), patch: s.patch.clone(), mates: s.mates.clone(),
        game_details: s.game_details.clone(), timelines: s.timelines.clone(), ..Default::default() }
}

/// The window's scale: the screen's DPI, times 1.15 when the player asked for bigger text.
fn text_scale(s: &settings::Settings) -> f32 { (unsafe { GetDpiForSystem() }) as f32 / 96. * if s.text_size == 1 { 1.15 } else { 1. } }

fn main() {
    net::migrate();
    let args: Vec<String> = std::env::args().collect();
    // The language first: the installer and the window are drawn in it.
    i18n::set(std::env::var("BLUE_DUMP_LANG").ok().and_then(|v| v.parse().ok()).unwrap_or(settings::Settings::load().lang));
    if let Some(i) = args.iter().position(|a| a == "--dump") { return dump(std::path::Path::new(args.get(i + 1).map(String::as_str).unwrap_or("dump"))); }
    std::panic::set_hook(Box::new(|p| { let _ = std::fs::write(net::dir().join("error.log"), format!("{p}\n")); }));
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    // Windows' Apps & features calls this to remove Blue.
    if args.iter().any(|a| a == "--uninstall") {
        let r = unsafe { MessageBoxW(None, w!("Retirer Blue de ce PC ? Ses réglages, raccourcis et fichiers seront supprimés."), w!("Désinstaller Blue"), MB_YESNO | MB_ICONQUESTION) };
        if r == IDYES { install::uninstall(); unsafe { MessageBoxW(None, w!("Blue a été désinstallé."), w!("Blue"), MB_OK | MB_ICONINFORMATION); } }
        return;
    }
    if !install::ensure_installed() { return; }
    // One Blue at a time: a second launch just leaves.
    let _single = unsafe { CreateMutexW(None, true, w!("Local\\BlueCompanion")) };
    if unsafe { windows::Win32::Foundation::GetLastError() } == ERROR_ALREADY_EXISTS { return; }

    let _ = std::fs::write(net::dir().join("blue.log"), "");
    let settings = settings::Settings::load();
    if std::env::current_exe().ok().and_then(|p| p.canonicalize().ok()) == install::exe().canonicalize().ok() { install::set_startup(settings.startup); }
    let shared: Shared = Arc::new(Mutex::new(State { settings: settings.clone(), status: "Démarrage…".into(), ..Default::default() }));
    let voice = voice::spawn();
    let _ = voice.send(Say::Volume(settings.volume));
    let (cmds, rx) = channel();
    let scale = unsafe { GetDpiForSystem() } as f32 / 96.;

    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let icon = LoadIconW(inst, PCWSTR(1 as _)).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ctl_proc), hInstance: inst.into(), lpszClassName: w!("BlueCtl"), ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(panel_proc), hInstance: inst.into(), lpszClassName: w!("BluePanel"), hIcon: icon, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
        let ctl = CreateWindowExW(WINDOW_EX_STYLE(0), w!("BlueCtl"), w!("Blue"), WS_OVERLAPPED, 0, 0, 0, 0, None, None, inst, None).unwrap_or_default();
        let mut panel = Panel::new(text_scale(&settings));
        panel.side_open = settings.sidebar_open;
        // A real app window (taskbar button, minimize), drawn without the system frame.
        let win = CreateWindowExW(WS_EX_APPWINDOW, w!("BluePanel"), w!("Blue"), WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU, 0, 0, panel.width(), panel.height(), None, None, inst, None).unwrap_or_default();
        // Windows 11 rounds the menu's corners and gives it a shadow; older versions ignore this.
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(win, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
        let _ = RegisterHotKey(ctl, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'B' as u32);
        let _ = RegisterHotKey(ctl, 2, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'M' as u32);
        engine::UI.store(ctl.0 as isize, std::sync::atomic::Ordering::Relaxed);
        let mut app = App { shared: shared.clone(), cmds, voice: voice.clone(), ctl, win, panel, overlay: overlay::Overlay::new(scale), imgs: img::Images::default(), shown: false, placed: false, hover: (None, None), last_phase: "other", taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")) };
        app.overlay.style(settings.bubble_side, settings.bubble_size, settings.bubble_time);
        panel::set_theme(settings.theme);
        glass(win);
        app.tray(NIM_ADD);
        APP.with(|a| *a.borrow_mut() = Some(app));
        if std::env::args().any(|a| a == "--welcome") {
            with_app(|a| { a.panel.tour = Some(0); a.show(true, true) });
        } else if settings.open_with == 0 {
            // Always open, like a desktop app: the window is there from the start, without taking the keyboard.
            with_app(|a| a.show(true, false));
        }
        let worker = shared.clone();
        // A newer version on GitHub: say so once, the download is one click in the settings.
        let (upd, upd_voice) = (shared.clone(), voice.clone());
        std::thread::spawn(move || {
            let mut told = String::new();
            loop {
                if let Some(v) = install::newer_release() {
                    upd.lock().unwrap_or_else(|e| e.into_inner()).update = Some(v.clone());
                    // Never a bubble about it in the middle of a game: the dot on Settings is enough until the next check.
                    let in_game = upd.lock().unwrap_or_else(|e| e.into_inner()).game_time.is_some();
                    if v != told && !in_game {
                        engine::notify(&upd, &upd_voice, format!("Blue {v} est disponible : Réglages, puis « Télécharger la mise à jour »."), Kind::Info, Vec::new());
                        engine::wake();
                        told = v;
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(6 * 3600));
            }
        });
        std::thread::spawn(move || engine::run(worker, rx, voice));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
