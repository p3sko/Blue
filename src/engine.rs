//! Blue's worker: watches the League client and the running game, and turns what it sees into a view for the menu and short notices.
use crate::builds::{self, opgg_position, Build};
use crate::coach::{Coach, Profile};
use crate::data::Data;
use crate::game::Snapshot;
use crate::img::Icon;
use crate::lcu::{ChampSelect, Lcu};
use crate::settings::Settings;
use crate::timers::{self, Announcer};
use crate::voice::Say;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Objective, Item, Coach, Spike, Skill, Info }

#[derive(Clone, Debug)]
pub struct Notice { pub text: String, pub kind: Kind, pub icons: Vec<Icon> }

/// What the window asks the worker to put in the client.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd { Runes(usize), Items, Spells, Undo }

#[derive(Clone, Debug, Default)]
pub struct View {
    /// Where the shown build's items come from (OP.GG unless Lolalytics' clearly win more).
    pub source: &'static str,
    pub champ_key: u32,
    pub champ: String,
    pub position: String,
    pub locked: bool,
    pub build: Option<Build>,
    /// Matchups as (Data Dragon id, name, the player's win rate).
    pub hard: Vec<(String, String, f32)>,
    pub easy: Vec<(String, String, f32)>,
    /// The enemy most likely in the player's lane, and the player's win rate against them when known.
    pub lane_enemy: Option<(String, String, Option<f32>)>,
    /// Before the player picks: champions that beat the likely lane opponent, with their win rate against it.
    pub picks: Vec<(String, String, f32)>,
    pub champ_id: String,
    /// Allies (champion key, LCU position) and enemy champion keys, for the draft analysis.
    pub allies: Vec<(u32, String)>,
    pub enemies: Vec<u32>,
    pub mates: Vec<crate::lcu::Mate>,
    /// The same build from Lolalytics, to compare with OP.GG.
    pub lola: Option<Build>,
}

impl View {
    /// Every picture the menu shows for this view.
    pub fn icons(&self, d: &Data) -> Vec<Icon> {
        let mut v = vec![Icon::Champ(self.champ_id.clone())];
        if let Some(b) = &self.build {
            if let Some(r) = &b.runes { for id in [r.perks.first().copied().unwrap_or(0), r.sub] { if let Some(p) = d.rune_icons.get(&id) { v.push(Icon::Rune(p.clone())); } } }
            v.extend(b.spells.iter().filter_map(|s| d.spell_ids.get(s)).map(|s| Icon::Spell(s.clone())));
            v.extend(b.starters.iter().chain(&b.core).chain(b.boots.iter()).map(|&i| Icon::Item(i)));
        }
        v.extend(self.hard.iter().chain(&self.easy).chain(&self.picks).map(|m| Icon::Champ(m.0.clone())));
        if let Some(l) = &self.lane_enemy { v.push(Icon::Champ(l.0.clone())); }
        v.retain(|i| !matches!(i, Icon::Champ(c) if c.is_empty()));
        v
    }
}

#[derive(Default)]
pub struct State {
    pub settings: Settings,
    pub status: String,
    pub data: Option<Arc<Data>>,
    pub tier: String,
    pub view: Option<View>,
    pub timers: Vec<(String, f32)>,
    pub game_time: Option<f32>,
    /// The last read of the running game, for the live scoreboard.
    pub live: Option<Snapshot>,
    pub notices: VecDeque<Notice>,
    /// This game's notices, newest first, for the game page.
    pub recent: VecDeque<Notice>,
    pub tiers: std::collections::HashMap<String, Vec<crate::library::TierRow>>,
    pub details: std::collections::HashMap<String, crate::library::ChampDetail>,
    pub builds: std::collections::HashMap<String, Build>,
    /// Duo synergies by "champ-POSITION-tier": (champion key, position, games, win rate).
    pub synergies: std::collections::HashMap<String, Vec<(u32, String, u32, f32)>>,
    pub profile: Option<crate::library::Profile>,
    pub recap: Option<crate::recap::Recap>,
    /// In game: the item plan and what to buy now; samples (time, our item value, theirs, the player's CS).
    pub shop: Option<(Vec<crate::shop::Step>, crate::shop::Advice)>,
    pub series: Vec<(f32, u32, u32, u32)>,
    /// In game: the build's skill order, for the panel that stays on screen.
    pub skill_order: Vec<String>,
    pub friends: Option<Vec<crate::library::Friend>>,
    /// Teammates in champion select, by puuid.
    pub mates: std::collections::HashMap<String, crate::library::Ally>,
    pub friend_profiles: std::collections::HashMap<String, crate::library::Profile>,
    pub patch: Option<((u32, u32), Vec<crate::library::PatchEntry>)>,
    /// Finished games opened from the history: all ten players.
    pub game_details: std::collections::HashMap<u64, Vec<crate::library::Line>>,
    pub timelines: std::collections::HashMap<u64, crate::library::Timeline>,
    /// In-game scouting by Riot ID: rank and mastery first, results over the last games when they arrive.
    pub form: std::collections::HashMap<String, crate::library::Form>,
    pub scout: std::collections::HashMap<String, crate::library::Scout>,
    pub loading: std::collections::HashSet<String>,
    /// Loads that failed, and when: retried after 30 s, not on every redraw.
    pub failed: std::collections::HashMap<String, Instant>,
    pub info: String,
    /// A newer Blue published on GitHub, found at startup.
    pub update: Option<String>,
    /// League's display mode (game.cfg), read while the client runs: 0 means full screen, where bubbles cannot show.
    pub league_window: Option<u8>,
    /// Arena builds by champion key.
    pub arena: std::collections::HashMap<u32, crate::builds::Arena>,
    /// After an import: the rune page in use before it (None when there was none), for the undo button.
    pub undo: Option<Option<u64>>,
}

pub type Shared = Arc<Mutex<State>>;

/// The UI's hidden window, poked when there is something new to show.
pub static UI: AtomicIsize = AtomicIsize::new(0);
pub const WM_WAKE: u32 = 0x8001;

pub fn wake() {
    use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::PostMessageW};
    let h = UI.load(Ordering::Relaxed);
    if h != 0 { unsafe { let _ = PostMessageW(HWND(h as _), WM_WAKE, WPARAM(0), LPARAM(0)); } }
}

fn lock(s: &Shared) -> std::sync::MutexGuard<'_, State> { s.lock().unwrap_or_else(|e| e.into_inner()) }

pub fn notify(s: &Shared, voice: &Sender<Say>, text: String, kind: Kind, icons: Vec<Icon>) {
    // Pictures first, so the card shows them from its first frame.
    let version = lock(s).data.as_ref().map(|d| d.version.clone()).unwrap_or_default();
    for i in &icons { i.fetch(&version); }
    let mut st = lock(s);
    let set = st.settings.clone();
    log(&text);
    if set.muted { return; }
    if set.voice && kind != Kind::Info { let _ = voice.send(Say::Line(text.clone())); }
    let n = Notice { text, kind, icons };
    if kind != Kind::Info { st.recent.push_front(n.clone()); st.recent.truncate(12); }
    if set.overlay || kind == Kind::Info { st.notices.push_back(n); }
    drop(st);
    wake();
}

/// One line per notice in %APPDATA%\Blue\blue.log, emptied at each start: what Blue said, for checking and for help.
pub fn log(line: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(crate::net::dir().join("blue.log")) { let _ = writeln!(f, "{line}"); }
}

/// Runs `fetch` on its own thread unless the same `key` is loading or failed in the last 30 s; `put` stores the result.
pub fn spawn_load<T: Send + 'static>(s: &Shared, key: String, fetch: impl FnOnce() -> Option<T> + Send + 'static, put: impl FnOnce(&mut State, T) + Send + 'static) {
    {
        let mut st = lock(s);
        if st.failed.get(&key).map(|t| t.elapsed() < Duration::from_secs(30)).unwrap_or(false) || !st.loading.insert(key.clone()) { return; }
    }
    let s = s.clone();
    std::thread::spawn(move || {
        let r = fetch();
        let mut st = lock(&s);
        st.loading.remove(&key);
        match r { Some(v) => { st.failed.remove(&key); put(&mut st, v); } None => { st.failed.insert(key, Instant::now()); } }
        drop(st);
        wake();
    });
}

fn set_status(s: &Shared, text: &str) {
    let mut st = lock(s);
    if st.status != text { st.status = text.to_string(); drop(st); log(&format!("[état] {text}")); wake(); }
}

fn live_url() -> String { std::env::var("BLUE_LIVE").unwrap_or_else(|_| "https://127.0.0.1:2999/liveclientdata/allgamedata".into()) }

fn live() -> Option<serde_json::Value> {
    let r = crate::net::local().get(&live_url()).call().ok()?;
    serde_json::from_str(&r.into_string().ok()?).ok()
}

fn phase_fr(p: &str) -> &'static str {
    match p {
        "Lobby" => "Client ouvert · salon", "Matchmaking" => "Recherche de partie…", "ReadyCheck" => "Partie trouvée !", "ChampSelect" => "Sélection des champions",
        "GameStart" | "InProgress" | "Reconnect" => "Chargement de la partie…", "WaitingForStats" | "PreEndOfGame" | "EndOfGame" => "Fin de partie", _ => "Client ouvert",
    }
}

/// The menu's view for a champion select, from public stats only.
pub fn select_view(d: &Data, cs: &ChampSelect, tier: &str) -> View {
    let mut v = View { locked: cs.locked, allies: cs.allies.clone(), enemies: cs.enemies.clone(), mates: cs.mates.clone(), ..Default::default() };
    let mut pos = opgg_position(&cs.position).to_string();
    let mine = d.champ_by_key(cs.my_champ).cloned();
    if let Some(c) = &mine {
        v.champ_key = c.key;
        v.champ = c.name.clone();
        v.champ_id = c.id.clone();
        if cs.mode == "ARAM" {
            // ARAM: one build per champion, no lanes, so no lane opponent either.
            v.build = builds::fetch_aram(&c.id, &d.version);
            v.position = "aram".into();
            if let Some(b) = &v.build {
                let r = b.reliable();
                v.hard = r.iter().take(3).filter_map(|m| d.champ_by_key(m.key).map(|c| (c.id.clone(), c.name.clone(), m.win_rate))).collect();
                v.easy = r.iter().rev().take(3).filter_map(|m| d.champ_by_key(m.key).map(|c| (c.id.clone(), c.name.clone(), m.win_rate))).collect();
            }
            return v;
        }
        v.build = builds::fetch(&c.id, if pos.is_empty() { "" } else { &pos }, tier, &d.version);
        if pos.is_empty() { pos = v.build.as_ref().map(|b| b.main_position.to_ascii_lowercase()).unwrap_or_default(); }
        v.lola = builds::lolalytics(&c.id, &pos, tier, &d.version);
        // The better of the two sources: Lolalytics' items when they clearly win more, on enough games (OP.GG keeps runes and matchups).
        if let (Some(b), Some(l)) = (v.build.as_mut(), v.lola.as_ref()) {
            if !l.core.is_empty() && l.games >= 1000 && l.win_rate > b.win_rate + 0.005 {
                b.core = l.core.clone();
                if !l.starters.is_empty() { b.starters = l.starters.clone(); }
                if l.boots.is_some() { b.boots = l.boots; }
                b.win_rate = l.win_rate;
                b.games = l.games;
                v.source = "Lolalytics";
            }
        }
        if let Some(b) = &v.build {
            let r = b.reliable();
            v.hard = r.iter().take(3).filter_map(|m| d.champ_by_key(m.key).map(|c| (c.id.clone(), c.name.clone(), m.win_rate))).collect();
            v.easy = r.iter().rev().take(3).filter_map(|m| d.champ_by_key(m.key).map(|c| (c.id.clone(), c.name.clone(), m.win_rate))).collect();
        }
    }
    v.position = pos.clone();
    if !pos.is_empty() {
        for &e in &cs.enemies {
            let Some(ec) = d.champ_by_key(e) else { continue };
            let Some(eb) = builds::fetch(&ec.id, &pos, tier, &d.version) else { continue };
            if !eb.main_position.eq_ignore_ascii_case(&pos) { continue; }
            let wr = v.build.as_ref().and_then(|b| b.against(e)).map(|m| m.win_rate);
            v.lane_enemy = Some((ec.id.clone(), ec.name.clone(), wr));
            if !cs.locked {
                v.picks = eb.reliable().iter().take(3).filter_map(|m| d.champ_by_key(m.key).map(|c| (c.id.clone(), c.name.clone(), 1. - m.win_rate))).collect();
            }
            break;
        }
    }
    v
}

struct Game {
    announcer: Announcer, coach: Coach, build: Option<Build>,
    /// Game time of the next try at the build: a network hiccup must not cost the player the whole game's advice.
    build_retry: f32, seen: u64, logged_me: bool, fetched: std::collections::HashSet<Icon>,
    /// Shop assistant memory: alive last tick, items already announced as affordable, since when the next one is.
    was_dead: bool, finish_said: std::collections::HashSet<u32>, can_finish_since: Option<f32>, last_level: u32, next_sample: f32,
    /// Components already announced as affordable, and since when the current one is.
    part_said: std::collections::HashSet<u32>, can_part_since: Option<f32>,
    boots: crate::shop::Boots,
    /// Times the player left the shop without an item they could afford: after two, it is unwanted, or owned where the game's data does not show it.
    left: std::collections::HashMap<u32, u8>,
    /// The last purchase said on a death: the same one is not said again at the next.
    told: String,
}

pub fn run(s: Shared, cmds: Receiver<Cmd>, voice: Sender<Say>) {
    let data = loop {
        set_status(&s, "Téléchargement des données de jeu…");
        if let Some(d) = Data::load() { break Arc::new(d); }
        set_status(&s, "Pas de connexion : nouvel essai dans 30 s");
        std::thread::sleep(Duration::from_secs(30));
    };
    lock(&s).data = Some(data.clone());
    // Every picture the pages show, fetched quietly now so they open complete later; paused during games.
    {
        let mut icons: Vec<Icon> = data.champs.keys().map(|c| Icon::Champ(c.clone())).collect();
        icons.extend(data.items.iter().filter(|(_, i)| i.shop).map(|(k, _)| Icon::Item(*k)));
        icons.extend(data.spell_ids.values().map(|s| Icon::Spell(s.clone())));
        icons.extend(data.rune_icons.values().map(|r| Icon::Rune(r.clone())));
        let watch = s.clone();
        crate::img::prefetch(icons, data.version.clone(), move || lock(&watch).game_time.is_some());
    }
    let mut game: Option<Game> = None;
    let mut lcu: Option<Lcu> = None;
    let mut select_key = String::new();
    let mut misses = 0;
    let mut imported = String::new();
    // Said once per session: full screen hides the bubbles.
    let mut warned_fullscreen = false;
    // Favorite friends: their status at the last look (once a minute), to say when one starts a game.
    let mut friends_at: Option<Instant> = None;
    let mut friend_status: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut tier_at = Instant::now() - Duration::from_secs(3600);
    let mut refresh_at: Option<Instant> = None;
    loop {
        let mut pause = Duration::from_secs(2);
        if let Some(mut snap) = live().as_ref().and_then(Snapshot::parse) {
            pause = Duration::from_secs(1);
            misses = 0;
            if game.is_none() { let mut st = lock(&s); st.recent.clear(); st.series.clear(); st.skill_order.clear(); st.shop = None; }
            let g = game.get_or_insert_with(|| Game { announcer: Announcer::default(), coach: Coach::default(), build: None, build_retry: 0., seen: 0, logged_me: false, fetched: Default::default(), was_dead: false, finish_said: Default::default(), can_finish_since: None, last_level: 0, next_sample: 0. , part_said: Default::default(), can_part_since: None, boots: Default::default(), left: Default::default(), told: String::new() });
            g.boots.restore(&data, &mut snap, g.build.as_ref().and_then(|b| b.boots));
            let me = snap.my().cloned();
            if g.build.is_none() && snap.time >= g.build_retry {
                g.build_retry = snap.time + 30.;
                // The champion select build is reused when it is the same champion; else the game's own role is asked.
                let from_select = lock(&s).view.as_ref().and_then(|v| v.build.clone()).filter(|b| me.as_ref().map(|m| b.champ == m.champ).unwrap_or(false));
                let bt_game = { let st = lock(&s); builds::build_tier(st.settings.build_rank, &st.tier) };
                g.build = from_select.or_else(|| me.as_ref().and_then(|m| if snap.mode == "ARAM" { builds::fetch_aram(&m.champ, &data.version) } else { builds::fetch(&m.champ, &m.position, &bt_game, &data.version) }));
                // Without a champion select seen (Blue started mid-game), the menu still gets this champion's build.
                if let (Some(m), Some(b)) = (&me, &g.build) {
                    let mut st = lock(&s);
                    if st.view.as_ref().map(|v| v.champ_id != m.champ).unwrap_or(true) {
                        st.view = Some(View { champ_id: m.champ.clone(), champ: data.champ_name(&m.champ), champ_key: data.champs.get(&m.champ).map(|c| c.key).unwrap_or(0), position: builds::opgg_position(&m.position).into(), locked: true, build: Some(b.clone()), ..Default::default() });
                    }
                }
            }
            // Every event name once, to check the names Riot really sends (HordeKill, InhibKilled...).
            for ev in snap.events.iter().filter(|ev| ev.id >= g.seen) { log(&format!("[événement] {} à {} tueur={:?} dragon={:?} inhib={:?}", ev.name, timers::clock(ev.time), ev.killer, ev.dragon, ev.inhib)); }
            g.seen = snap.events.iter().map(|ev| ev.id + 1).max().unwrap_or(g.seen);
            if !g.logged_me { g.logged_me = true; log(&format!("[partie] moi={:?} mode={} build={}", me.as_ref().map(|m| (&m.champ, &m.position, &m.team)), snap.mode, g.build.is_some())); }
            // Portraits and item pictures for the live scoreboard, each downloaded once.
            let wanted: Vec<Icon> = snap.players.iter().flat_map(|p| std::iter::once(Icon::Champ(p.champ.clone())).chain(p.items.iter().map(|&i| Icon::Item(i))))
                .chain(g.build.iter().flat_map(|b| b.core.iter().map(|&i| Icon::Item(i)))).collect();
            for i in wanted { if g.fetched.insert(i.clone()) { i.fetch(&data.version); } }
            let up = timers::upcoming(&snap);
            {
                let mut st = lock(&s);
                st.status = format!("En partie · {}", timers::clock(snap.time));
                st.game_time = Some(snap.time);
                st.timers = up.iter().filter(|o| o.ours.is_none()).take(3).map(|o| (o.label.clone(), o.at)).collect();
                st.live = Some(snap.clone());
                if let Some(b) = g.build.as_ref().filter(|_| st.skill_order.is_empty()) { st.skill_order = b.skill_order.clone(); }
            }
            let set = lock(&s).settings.clone();
            // Dragons, Baron and the rest exist on Summoner's Rift only.
            let rift = snap.mode == "CLASSIC";
            if !rift { lock(&s).timers.clear(); }
            if set.timers && rift { for line in g.announcer.due(&snap) { notify(&s, &voice, line, Kind::Objective, Vec::new()); } } else { g.announcer.due(&snap); }
            let profile = Profile { tier: lock(&s).tier.clone() };
            // Ranked focus: objectives only, no advice at all.
            let tips = if set.focus { Vec::new() } else { g.coach.tips(&snap, &data, &profile) };
            for t in tips {
                let kind = if t.key.starts_with("opp") || t.key.starts_with("myitem") { Kind::Spike }
                    else if ["cs", "vision"].iter().any(|p| t.key.starts_with(p)) { Kind::Coach } else { Kind::Item };
                let on = match kind { Kind::Item => set.items, _ => set.coaching };
                if on { notify(&s, &voice, t.text, kind, t.icons); }
            }
            // The shop assistant: the plan, what to buy now; announced on death (shop open) and when the next item becomes affordable.
            if let (Some(b), Some(me)) = (g.build.as_ref(), snap.my().cloned()) {
                let mut plan = crate::shop::plan(&data, &snap, b);
                plan.retain(|x| g.left.get(&x.item).is_none_or(|&n| n < 2));
                let advice = crate::shop::advise(&data, &plan, &me.items, snap.gold as u32);
                if set.items && !set.focus {
                    if let Some(a) = &advice {
                        let icons: Vec<Icon> = if a.finish { vec![Icon::Item(a.target)] } else { a.buy.iter().chain(std::iter::once(&a.target)).map(|&i| Icon::Item(i)).collect() };
                        let line = crate::shop::sentence(&data, a);
                        if me.dead && !g.was_dead && (a.finish || !a.buy.is_empty()) && g.told != line { g.told = line.clone(); notify(&s, &voice, line, Kind::Item, icons.clone()); }
                        // Alive with enough gold for 20 s: once per item, the player picks when to go back.
                        if a.finish && !me.dead {
                            let since = *g.can_finish_since.get_or_insert(snap.time);
                            if snap.time - since >= 20. && g.finish_said.insert(a.target) { notify(&s, &voice, crate::shop::sentence(&data, a), Kind::Item, icons.clone()); }
                        } else { g.can_finish_since = None; }
                        // A big enough piece (900 po and up) affordable for 20 s: worth a trip back too.
                        if !a.finish && !me.dead && a.cost >= 900 {
                            let since = *g.can_part_since.get_or_insert(snap.time);
                            if snap.time - since >= 20. && g.part_said.insert(a.buy[0]) { notify(&s, &voice, crate::shop::sentence(&data, a), Kind::Item, icons); }
                        } else { g.can_part_since = None; }
                    }
                }
                if let Some(a) = advice.as_ref().filter(|a| a.finish && g.was_dead && !me.dead) { *g.left.entry(a.target).or_default() += 1; }
                g.was_dead = me.dead;
                // Skill order: one reminder per level, when a point is waiting.
                if set.skills && !set.focus && snap.level > g.last_level {
                    if let Some(k) = snap.skill_to_level(&b.skill_order) {
                        g.last_level = snap.level;
                        notify(&s, &voice, format!("Niveau {} : {k}.", snap.level), Kind::Skill, Vec::new());
                    }
                }
                let mut st = lock(&s);
                st.shop = advice.map(|a| (plan, a));
            }
            // Every 30 s: each team's item value and the player's CS, for the live charts.
            if snap.time >= g.next_sample {
                g.next_sample = snap.time + 30.;
                let value = |team_mine: bool| -> u32 { let mine = snap.my_team().to_string(); snap.players.iter().filter(|p| (p.team == mine) == team_mine).flat_map(|p| p.items.iter()).map(|i| data.items.get(i).map(|x| x.gold).unwrap_or(0)).sum() };
                let cs = snap.my().map(|m| m.cs).unwrap_or(0);
                let mut st = lock(&s);
                st.series.push((snap.time, value(true), value(false), cs));
            }
            wake();
        } else if game.is_some() && misses < 4 {
            // One slow answer is not the end of the game: ending it here would say every notice again.
            misses += 1;
        } else {
            if game.take().is_some() {
                // The game just ended: a recap from its last read, and the profile refreshed a minute later (LP, history).
                let mut st = lock(&s);
                let recap = st.live.as_ref().and_then(|l| crate::recap::recap(l, &st.tier));
                st.scout.clear(); st.form.clear(); st.game_time = None; st.timers.clear(); st.live = None; st.view = None; st.undo = None;
                let ready = recap.is_some();
                st.recap = recap;
                drop(st);
                if ready { info(&s, &voice, "Bilan de ta partie prêt dans Blue (Ctrl+Alt+M).".into()); }
                refresh_at = Some(Instant::now() + Duration::from_secs(60));
            }
            if refresh_at.map(|t| Instant::now() >= t).unwrap_or(false) {
                if let Some(p) = lcu.as_ref().and_then(crate::library::profile) { crate::recap::record_lp(&p.ranks); lock(&s).profile = Some(p); refresh_at = None; wake(); }
            }
            // A closed or restarted client changes port and password: reconnect whenever it stops answering.
            if lcu.as_ref().map(|c| c.phase().is_empty()).unwrap_or(true) { lcu = Lcu::connect(); }
            match &lcu {
                None => set_status(&s, "En attente de League of Legends"),
                Some(c) => {
                    let phase = c.phase();
                    // Out of champion select and game: the last selection is over, so the page shows the recap and the mains,
                    // and the same champion picked again gets its imports again.
                    if selection_over(&phase) {
                        let mut st = lock(&s);
                        if st.view.is_some() { st.view = None; st.undo = None; }
                        select_key.clear();
                        imported.clear();
                    }
                    {
                        if friends_at.map(|t| t.elapsed() >= Duration::from_secs(60)).unwrap_or(true) {
                            friends_at = Some(Instant::now());
                            if let Some(list) = crate::library::friends(&c) {
                                let (favs, streamer, playing) = { let st = lock(&s); (st.settings.fav_friends.clone(), st.settings.streamer, st.game_time.is_some()) };
                                for f in list.iter().filter(|f| favs.contains(&f.puuid)) {
                                    let before = friend_status.insert(f.puuid.clone(), f.status.clone());
                                    // Only a change seen by Blue counts (not the first look), and never during the player's own game.
                                    if before.is_some_and(|b| b != "En partie") && f.status == "En partie" && !playing {
                                        let who = if streamer { "Un pote favori".to_string() } else { f.name.split('#').next().unwrap_or("Un pote").to_string() };
                                        notify(&s, &voice, format!("{who} lance une partie."), Kind::Info, Vec::new());
                                    }
                                }
                                lock(&s).friends = Some(list);
                            }
                        }
                        let mode = crate::lcu::window_mode();
                        lock(&s).league_window = mode;
                        if phase == "ChampSelect" && mode == Some(0) && !warned_fullscreen && lock(&s).settings.overlay {
                            warned_fullscreen = true;
                            notify(&s, &voice, "League est en plein écran : les bulles de Blue ne pourront pas s'afficher. Passe en « Plein écran fenêtré » (Paramètres du jeu > Vidéo > Mode fenêtre).".into(), Kind::Info, Vec::new());
                        }
                        set_status(&s, phase_fr(&phase));
                        if tier_at.elapsed() > Duration::from_secs(600) { lock(&s).tier = c.tier(); tier_at = Instant::now(); }
                        if phase == "ChampSelect" {
                            if let Some(cs) = c.champ_select() {
                                let tier = lock(&s).tier.clone();
                                let key = format!("{}-{}-{:?}-{}-{}", cs.my_champ, cs.position, cs.enemies, cs.locked, tier);
                                if key != select_key {
                                    select_key = key;
                                    let bt = { let st = lock(&s); builds::build_tier(st.settings.build_rank, &st.tier) };
                                    let v = select_view(&data, &cs, &bt);
                                    log(&format!("[sélection] champ={} rôle={:?} rang={tier:?} verrouillé={} build={} face={:?} bons_choix={:?} ennemis={:?}", v.champ, v.position, v.locked, v.build.is_some(), v.lane_enemy, v.picks, cs.enemies));
                                    lock(&s).view = Some(v.clone());
                                    wake();
                                    for i in v.icons(&data) { i.fetch(&data.version); }
                                    wake();
                                    let mark = format!("{}-{}", v.champ_key, v.position);
                                    if v.locked && v.build.is_some() && imported != mark {
                                        imported = mark;
                                        let set = lock(&s).settings.clone();
                                        if set.auto_runes { import(&s, c, &voice, Cmd::Runes(0)); }
                                        if set.auto_items { import(&s, c, &voice, Cmd::Items); }
                                        if set.auto_spells { import(&s, c, &voice, Cmd::Spells); }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let until = Instant::now() + pause;
        loop {
            match cmds.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(cmd) => { if let Some(c) = lcu.as_ref() { import(&s, c, &voice, cmd) } else { info(&s, &voice, "Ouvre League of Legends pour importer.".into()) } }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

/// The build of champion select is still needed while the game loads and runs; in any other client phase it is stale.
fn selection_over(phase: &str) -> bool { !matches!(phase, "ChampSelect" | "GameStart" | "InProgress" | "Reconnect") }

fn info(s: &Shared, voice: &Sender<Say>, text: String) {
    lock(s).info = text.clone();
    notify(s, voice, text, Kind::Info, Vec::new());
}

fn import(s: &Shared, c: &Lcu, voice: &Sender<Say>, what: Cmd) {
    let Some(v) = lock(s).view.clone() else { return info(s, voice, "Choisis d'abord un champion.".into()) };
    let Some(b) = v.build.as_ref() else { return info(s, voice, "Pas encore de build pour ce champion.".into()) };
    let title = format!("Blue {}", v.champ);
    let flash_f = lock(s).settings.flash_f;
    let (r, done) = match what {
        Cmd::Runes(page) => (c.import_runes(b, page, &title).map(|prev| { lock(s).undo = Some(prev); }), "Runes importées"),
        Cmd::Items => (c.import_items(b, v.champ_key, &title).map(|_| { let mut st = lock(s); if st.undo.is_none() { st.undo = Some(None); } }), "Objets recommandés importés"),
        Cmd::Spells => (c.import_spells(b, flash_f), "Sorts importés"),
        Cmd::Undo => { let prev = lock(s).undo.take().flatten(); (c.undo_import(prev), "Import annulé") }
    };
    info(s, voice, match r { Ok(()) => format!("{done} pour {}.", v.champ), Err(e) => format!("Import impossible : {e}.") });
}

#[cfg(test)]
mod tests {
    #[test]
    fn selection_ends_with_the_lobby_or_the_end_screen() {
        for p in ["ChampSelect", "GameStart", "InProgress", "Reconnect"] { assert!(!super::selection_over(p), "{p}"); }
        for p in ["None", "Lobby", "Matchmaking", "EndOfGame"] { assert!(super::selection_over(p), "{p}"); }
    }

    /// A whole bottom lane game through the real engine, with today's item data and build: once the quest hides the boots, nothing speaks of boots again.
    /// Needs the network, about 40 s: `cargo test boots_stay_quiet -- --ignored --nocapture`, with APPDATA set to a scratch folder.
    #[test]
    #[ignore]
    fn boots_stay_quiet_for_a_whole_game() {
        use super::*;
        use std::io::{Read, Write};
        // Game time, gold, alive, items; None: the game does not answer.
        let (doran, plain, zerk, pick) = (1055u32, 1001u32, 3006u32, 1037u32);
        let mut game: Vec<Option<(f32, f32, bool, Vec<u32>)>> = vec![
            Some((600., 900., true, vec![doran, plain])), Some((601., 100., true, vec![doran, zerk])), Some((900., 100., true, vec![doran, zerk, pick])),
            // The quest ends on a kill.
            Some((901., 780., true, vec![doran, pick])), None,
        ];
        for i in 0..5 { let t = 950. + 100. * i as f32; for (dt, alive) in [(0., true), (25., true), (50., false), (75., true)] { game.push(Some((t + dt, 1500., alive, vec![doran, pick]))); } }
        let turns = game.len();
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        std::env::set_var("BLUE_LIVE", format!("http://{}/", door.local_addr().unwrap()));
        let served = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = served.clone();
        std::thread::spawn(move || for turn in 0.. {
            let (mut c, _) = door.accept().unwrap();
            let _ = c.read(&mut [0; 4096]);
            count.store(turn, Ordering::Relaxed);
            let Some((time, gold, alive, items)) = game[turn.min(turns - 1)].clone() else { continue };
            let mut v = crate::game::fixture();
            v["gameData"]["gameTime"] = time.into();
            v["activePlayer"]["currentGold"] = gold.into();
            let me = v["allPlayers"].as_array_mut().unwrap().iter_mut().find(|p| p["championName"] == "Jinx").unwrap();
            me["isDead"] = (!alive).into();
            me["items"] = items.iter().map(|i| serde_json::json!({ "itemID": i })).collect::<Vec<_>>().into();
            let body = v.to_string();
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        });
        let shared: Shared = Arc::new(Mutex::new(State::default()));
        lock(&shared).settings = crate::settings::Settings { voice: true, ..Default::default() };
        let (_cmds, orders) = std::sync::mpsc::channel();
        let (voice, said) = std::sync::mpsc::channel();
        let worker = shared.clone();
        std::thread::spawn(move || run(worker, orders, voice));
        let (mut wrong, mut lines) = (Vec::new(), Vec::new());
        let until = Instant::now() + Duration::from_secs(90);
        while served.load(Ordering::Relaxed) < turns && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
            let (turn, st) = (served.load(Ordering::Relaxed), lock(&shared));
            let Some(d) = st.data.clone() else { continue };
            let shoes: Vec<String> = d.items.values().filter(|i| i.gold >= 900 && (i.tags.iter().any(|t| t == "Boots") || i.from.contains(&3006))).map(|i| i.name.clone()).collect();
            if turn >= 5 { if let Some((plan, _)) = &st.shop { for p in plan { let n = d.item_name(p.item); if shoes.contains(&n) { wrong.push(format!("plan: {n}")); } } } }
            drop(st);
            for l in said.try_iter() { if let Say::Line(l) = l { println!("[{turn}] {l}"); if turn >= 5 && shoes.iter().any(|n| l.contains(n)) { wrong.push(l.clone()); } lines.push(l); } }
        }
        wrong.dedup();
        assert!(served.load(Ordering::Relaxed) >= turns && lock(&shared).shop.is_some() && !lines.is_empty(), "the game was not played");
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}
