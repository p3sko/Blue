//! Blue's window: a glass header (search, mark, tabs) over nine pages, drawn by the CPU like the rest. Behind it Windows blurs the desktop.
use crate::builds::{opgg_tier, Build};
use crate::data::Data;
use crate::draw::{self, Canvas};
use crate::engine::{State, View};
use crate::game::{Player, Snapshot};
use crate::img::{Icon, Images};
use crate::library::TierRow;
use crate::timers::clock;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { Game, Champions, Tiers, Items, Profile, Friends, Patch, Quiz, Settings }
const PAGES: [(Page, &str); 9] = [(Page::Game, "Partie"), (Page::Champions, "Champions"), (Page::Tiers, "Tier list"), (Page::Items, "Objets"), (Page::Profile, "Profil"), (Page::Friends, "Potes"), (Page::Patch, "Patch"), (Page::Quiz, "Quiz"), (Page::Settings, "Réglages")];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act { Search, ClearSearch, Queue(usize), Close, Minimize, Mute, Toggle(usize), VolDown, VolUp, Test, ImportRunes, ImportItems, ImportSpells, CopyBuild, RunePage(usize), Quit, Uninstall, Nav(Page), Role(usize), Rank(usize), Cat(usize), Champ(u32), ChampRole(usize), Item(u32), Back, Refresh, Game(u64), Fav(u32), Compare(u32), QuizPick(usize), QuizNext, Friend(usize), Set(u8, u8), BugReport, Sidebar, FindChamp(u32), FindItem(u32), FindFriend(usize), Update, UndoImport, Tour(u8), Feedback(u8), ShareRecap, FavFriend(usize) }

/// Data a page needs that is not loaded yet; main.rs starts the loads after the paint.
#[derive(Clone, Debug, PartialEq)]
pub enum Want { Tiers(String), Detail(String), Build(String, String, String), Synergy(String, String, String), Profile, Game(u64), Friends, FriendProfile(String), Patch, Mate(String), Lola(String, String), Scout(String, u32), Timeline(u64), Arena(u32) }

pub const TOGGLES: [(&str, &str); 13] = [
    ("Voix", "Blue lit ses annonces à voix haute. Désactivée, il ne parle jamais."),
    ("Bulles en jeu", "Petites cartes sur le bord droit de l'écran, sans prendre la souris ni le clavier."),
    ("Objectifs", "Drake, Larves, Héraut, Nashor : une notification une minute avant, puis l'heure du prochain."),
    ("Conseils d'objets", "Anti-soin, résistances, pénétration : quand tu es mort ou dans un moment calme."),
    ("Repères et pics", "CS à 10 et 20 min, vision des supports, pics de puissance (le tien et celui de ton adversaire)."),
    ("Runes auto", "Importe la page de runes dès que ton champion est verrouillé."),
    ("Objets auto", "Ajoute le build dans l'onglet « Recommandés » de la boutique."),
    ("Démarrer avec Windows", "Blue se lance en silence au démarrage du PC."),
    ("Mode focus ranked", "En partie : seulement les objectifs, aucun conseil."),
    ("Sorts auto", "Importe les sorts d'invocateur au verrouillage, Flash sur ta touche."),
    ("Ordre des compétences", "À chaque niveau, la compétence que le build monte (Q, W, E ou R)."),
    ("Mode streamer", "Cache les pseudos et les rangs des autres joueurs, et ton pseudo, partout dans Blue."),
    ("Sorts et combos à l'écran", "Toute la partie, au bord de l'écran : l'ordre des compétences niveau par niveau et trois combos."),
];
/// Choices with several values: (setting id for Act::Set, label, values).
const CHOICES: [(u8, &str, &[&str]); 9] = [
    (0, "Flash sur la touche", &["D", "F"]), (1, "Bulles : côté", &["Droite", "Gauche"]), (2, "Bulles : taille", &["Petites", "Normales", "Grandes"]),
    (3, "Bulles : durée", &["Courtes", "Normales", "Longues"]), (4, "Thème", &["Comme Windows", "Clair", "Sombre"]), (5, "Taille du texte", &["Normale", "Grande"]),
    (6, "Ouvrir Blue", &["Au démarrage de Windows", "Quand League s'ouvre"]), (7, "Stats des builds", &["Émeraude+", "Mon rang", "Rang au-dessus"]), (8, "Langue", &["Français", "English"]),
];
/// The three screens shown once, right after install.
const TOUR: [(&str, &str); 3] = [
    ("Bienvenue dans Blue", "Blue vit près de l'horloge (l'icône du husky) et se lance avec Windows. Ctrl+Alt+M ouvre cette fenêtre à tout moment. Rien à régler pour commencer."),
    ("En sélection des champions", "Dès que ton champion est verrouillé, Blue prépare runes, sorts et objets pour ton rôle et ton rang, et les importe. Le bouton « Annuler l'import » remet tout comme avant."),
    ("En partie", "Des bulles discrètes au milieu à droite : objectifs, quoi acheter, pics de puissance. Ctrl+Alt+B rend Blue muet. Mets League en plein écran fenêtré pour voir les bulles."),
];
const ROLES: [(&str, &str); 6] = [("Tous", ""), ("Top", "TOP"), ("Jungle", "JUNGLE"), ("Mid", "MID"), ("ADC", "ADC"), ("Support", "SUPPORT")];
const RANKS: [(&str, &str); 9] = [("Fer", "iron"), ("Bronze", "bronze"), ("Argent", "silver"), ("Or", "gold"), ("Platine", "platinum"), ("Émeraude", "emerald"), ("Diamant", "diamond"), ("Master+", "master_plus"), ("Tous", "all")];
const CATS: [&str; 5] = ["Tous", "Légendaires", "Bottes", "Composants", "Départ"];


/// Colors of the window; the player picks one of three dark themes in the settings.
/// teal is the brand accent (what is active), gold what stands out; line draws the card borders.
pub struct Theme { bg: u32, side: u32, card: u32, line: u32, ink: u32, muted: u32, teal: u32, gold: u32, off: u32, blue: u32, red: u32, green: u32, label: u32, light: bool }
/// Light and dark, both checked for contrast: body text at least 4.5:1 on its card (WCAG AA).
pub const THEMES: [(&str, Theme); 2] = [
    ("Clair", Theme { bg: 0xF3F4F6, side: 0xFFFFFF, card: 0xFFFFFF, line: 0xE0E3E7, ink: 0x16181C, muted: 0x59616C, teal: 0x1E5BD8, gold: 0x1E5BD8, off: 0x9AA1AB, blue: 0x1E5BD8, red: 0xC23A30, green: 0x157A4B, label: 0x16181C, light: true }),
    ("Sombre", Theme { bg: 0x111317, side: 0x0C0D10, card: 0x1A1D22, line: 0x2B3037, ink: 0xECEEF1, muted: 0xAEB7C4, teal: 0x5B95F5, gold: 0x7DBDF2, off: 0x2E333A, blue: 0x5B95F5, red: 0xEB6158, green: 0x45BF84, label: 0xECEEF1, light: false }),
];
/// How strongly each surface tints what is behind it. The window is a pane over the blurred desktop, cards are panes over it.
const BG_A: [f32; 2] = [0.46, 0.42];
const CARD_A: [f32; 2] = [0.50, 0.38];
/// Dark glass is a night blue, not black: over a dark desktop it still reads as glass, over a bright one its cards keep the text legible.
const NIGHT: u32 = 0x17203A;
const NIGHT_CARD: u32 = 0x25304A;
const EDGE_A: [f32; 2] = [0.13, 0.20];
const SLOT_A: f32 = 0.07;
const BUTTON_A: f32 = 0.09;
const LINE_A: f32 = 0.10;
/// The accent as a tint, for what is chosen.
const TINT_A: f32 = 0.24;
const CARD_R: f32 = 16.;
/// Whether Windows blurs what is behind the window (main.rs asks for it); without that, the window is opaque.
pub static GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static THEME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// The setting: 0 follows Windows (light or dark apps), 1 light, 2 dark.
pub fn set_theme(choice: u8) {
    let dark = match choice { 1 => false, 2 => true, _ => !windows_light() };
    THEME.store(dark as u8, std::sync::atomic::Ordering::Relaxed);
}
fn windows_light() -> bool {
    use windows::Win32::System::Registry::*;
    let (mut v, mut n) = (1u32, 4u32);
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), windows::core::w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)) };
    ok.is_err() || v != 0
}
pub fn dark() -> bool { !th().light }
fn pick(a: [f32; 2]) -> f32 { a[dark() as usize] }
/// The blurred wallpaper (img.rs) and the part of its screen the window covers: x, y, width, height, from 0 to 1.
pub struct Wall { pub px: Vec<[f32; 3]>, pub part: [f32; 4] }
impl Wall {
    /// Soft lights of Blue's own, for behind the glass when the wallpaper is black or a plain color: glass needs something to show.
    pub fn lights() -> Vec<[f32; 3]> {
        let (base, lights): ([f32; 3], [([f32; 3], f32, f32, f32); 4]) = if dark() {
            ([12., 16., 34.], [([38., 104., 214.], 0.12, 0.05, 0.55), ([24., 150., 168.], 0.95, 0.85, 0.50), ([112., 62., 190.], 0.05, 0.95, 0.50), ([34., 76., 170.], 0.80, 0.10, 0.45)])
        } else {
            ([226., 234., 246.], [([150., 190., 255.], 0.12, 0.05, 0.60), ([150., 226., 222.], 0.95, 0.85, 0.55), ([214., 188., 250.], 0.05, 0.95, 0.55), ([176., 206., 255.], 0.80, 0.10, 0.50)])
        };
        (0..64 * 64).map(|i| {
            let (x, y) = ((i % 64) as f32 / 63., (i / 64) as f32 / 63.);
            lights.iter().fold(base, |p, (c, cx, cy, r)| { let k = (1. - ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() / r).max(0.); let k = k * k * (3. - 2. * k); [0, 1, 2].map(|j| p[j] * (1. - k) + c[j] * k) })
        }).collect()
    }
    fn at(&self, fx: f32, fy: f32) -> [f32; 3] {
        let (u, v) = (((self.part[0] + fx * self.part[2]) * 64. - 0.5).clamp(0., 62.99), ((self.part[1] + fy * self.part[3]) * 64. - 0.5).clamp(0., 62.99));
        let (x, y, tx, ty) = (u as usize, v as usize, u.fract(), v.fract());
        let q = |dx: usize, dy: usize| self.px[(y + dy) * 64 + x + dx];
        let (a, b, c, d) = (q(0, 0), q(1, 0), q(0, 1), q(1, 1));
        [0, 1, 2].map(|k| (a[k] * (1. - tx) + b[k] * tx) * (1. - ty) + (c[k] * (1. - tx) + d[k] * tx) * ty)
    }
}
/// The window's own surface, premultiplied: a tint over the blurred desktop, light falling from the top edge, and two soft glows of the
/// accent that give the glass its depth. Opaque where Windows does not blur.
fn surface(w: i32, h: i32, wall: Option<&Wall>) -> Vec<u32> {
    let glass = GLASS.load(std::sync::atomic::Ordering::Relaxed);
    let (dark, base) = (dark(), if (glass || wall.is_some()) && dark() { NIGHT } else { th().bg });
    let tint = pick(BG_A);
    let a0 = if glass { pick(BG_A) } else { 1. };
    let ch = |c: u32, k: u32| (c >> k & 255) as f32;
    let (fw, fh) = (w as f32, h as f32);
    let glow = |x: f32, y: f32, cx: f32, cy: f32, r: f32| { let d = (((x - cx) / r).powi(2) + ((y - cy) / r).powi(2)).sqrt(); (1. - d).max(0.).powi(2) };
    let mut out = Vec::with_capacity((w * h) as usize);
    let mut noise = 0x9E37_79B9u32;
    for y in 0..h {
        let light = (1. - y as f32 / (fh * 0.30)).max(0.).powi(2) * if dark { 0.12 } else { 0.45 };
        for x in 0..w {
            let (px, py) = (x as f32, y as f32);
            let layers = [(0x3E8BFF, glow(px, py, fw * 0.22, -fh * 0.10, fw * 0.62) * if dark { 0.20 } else { 0.16 }), (0x35D0C0, glow(px, py, fw * 0.98, fh * 1.05, fw * 0.55) * if dark { 0.15 } else { 0.14 }), (0xFFFFFF, light)];
            let (mut p, mut a) = ([ch(base, 16) * a0, ch(base, 8) * a0, ch(base, 0) * a0], a0);
            if let Some(wall) = wall { let c = wall.at(px / fw, py / fh); for k in 0..3 { p[k] = p[k] * tint + c[k] * (1. - tint); } }
            for (c, k) in layers { p = [p[0] * (1. - k) + ch(c, 16) * k, p[1] * (1. - k) + ch(c, 8) * k, p[2] * (1. - k) + ch(c, 0) * k]; a = a * (1. - k) + k; }
            // Half a level of noise hides the steps such soft gradients would show.
            noise ^= noise << 13; noise ^= noise >> 17; noise ^= noise << 5;
            let n = (noise & 255) as f32 / 255.;
            let a = (a * 255. + 0.5) as u32;
            let q = p.map(|v| ((v + n) as u32).min(a));
            out.push(a << 24 | q[0] << 16 | q[1] << 8 | q[2]);
        }
    }
    out
}
fn th() -> &'static Theme { &THEMES[THEME.load(std::sync::atomic::Ordering::Relaxed) as usize].1 }
fn lum(c: u32) -> f32 {
    let f = |v: u32| { let v = v as f32 / 255.; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    0.2126 * f(c >> 16 & 255) + 0.7152 * f(c >> 8 & 255) + 0.0722 * f(c & 255)
}
fn contrast(a: u32, b: u32) -> f32 { let (x, y) = (lum(a), lum(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }
/// A color used as text, darkened on the light theme until it reads on a white card (4.5:1).
fn readable(c: u32) -> u32 {
    if !th().light { return c; }
    let mut c = c;
    for _ in 0..12 { if contrast(c, th().card) >= 4.5 { break; } c = draw::lerp(c, 0, 0.12); }
    c
}
/// Black or white, whichever reads best on `fill`.
fn ink_on(fill: u32) -> u32 { if contrast(fill, 0x101214) >= contrast(fill, 0xFFFFFF) { 0x101214 } else { 0xFFFFFF } }

/// One quiz question: four options, the right one, and the player's pick once made.
#[derive(Clone, Debug)]
pub struct Quiz { q: String, icon: Option<Icon>, options: Vec<(String, Option<Icon>)>, answer: usize, picked: Option<usize> }

#[derive(Clone, Copy)]
struct Fonts { huge: HFONT, big: HFONT, body: HFONT, bold: HFONT, small: HFONT, tiny: HFONT, icon: HFONT }
impl Fonts {
    fn new(scale: f32) -> Fonts {
        let px = |v: f32| (v * scale) as i32;
Fonts { huge: draw::font(px(26.), 300), big: draw::font(px(19.), 400), body: draw::font(px(14.5), 400), bold: draw::font(px(14.5), 500), small: draw::font(px(13.), 400), tiny: draw::font(px(12.), 400), icon: draw::icon_font(px(16.)) }
    }
}

pub struct Panel {
    pub scale: f32,
    f: Fonts,
    hits: Vec<(RECT, Act)>,
    pub page: Page,
    scroll: [i32; 9],
    content_h: i32,
    vp: RECT,
    pub query: String,
    role: usize,
    tier_role: usize,
    rank: Option<usize>,
    cat: usize,
    champ: Option<u32>,
    champ_role: Option<&'static str>,
    item: Option<u32>,
    pub wants: Vec<Want>,
    pub rune_page: usize,
    /// A finished game opened from the history.
    game: Option<u64>,
    /// The friend whose profile is open (puuid), the two items compared, the current quiz question and score.
    friend: Option<String>,
    compare: Vec<u32>,
    quiz: Option<Quiz>,
    quiz_score: (u32, u32),
    seed: u64,
    /// Mouse position in the window (for hover and tooltips), and whether the sidebar shows its labels.
    pub mouse: (i32, i32),
    pub side_open: bool,
    /// How high each tab stands (0 to 1), where they are, and how many clickable areas belong to the header.
    lift: [f32; PAGES.len()],
    tabs: [RECT; PAGES.len()],
    header_hits: usize,
    /// The window's surface, kept between paints with what it was made for.
    back: ((i32, i32, bool, bool), Vec<u32>),
    wall: Option<Wall>,
    /// The search field has the keyboard, the results on screen, and the one Enter opens.
    pub typing: bool,
    results: Vec<Act>,
    choice: usize,
    /// Which games the profile counts (insights::keep).
    filter: usize,
    /// Keyboard focus: an index into the clickable areas, moved with Tab, used with Enter.
    pub focus: Option<usize>,
    /// The welcome tour's step, shown over the window after install.
    pub tour: Option<u8>,
    /// Drawing the recap for an image to share: no button, a small signature instead.
    pub exporting: bool,
    /// Where the recap card was last drawn, in window pixels, for that image.
    pub recap_rect: Option<RECT>,
    /// The build shown, as text for the clipboard.
    pub share: Option<String>,
}

fn pct(x: f32) -> String { format!("{:.1} %", x * 100.).replace('.', ",") }
/// Text as people type it in a search: no case, accents, spaces or apostrophes ("Kai'Sa" is found by "kaisa").
fn fold(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' => out.push('a'), 'é' | 'è' | 'ê' | 'ë' => out.push('e'), 'î' | 'ï' | 'í' => out.push('i'), 'ô' | 'ö' | 'ó' => out.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => out.push('u'), 'ç' => out.push('c'), 'ñ' => out.push('n'), 'œ' => out.push_str("oe"),
            c if c.is_alphanumeric() => out.push(c), _ => {}
        }
    }
    out
}
/// How well a name answers a search (lower is better): its start, its initials ("mf"), the start of one of its words, anywhere in it.
fn matches(name: &str, q: &str) -> Option<u8> {
    let whole = fold(name);
    let words = || name.split([' ', '\'', '’', '-', '.']).map(fold).filter(|w| !w.is_empty());
    if q.is_empty() { None } else if whole.starts_with(q) { Some(0) } else if q.len() > 1 && words().filter_map(|w| w.chars().next()).collect::<String>() == q { Some(1) }
    else if words().any(|w| w.starts_with(q)) { Some(2) } else if q.len() > 1 && whole.contains(q) { Some(3) } else { None }
}
fn thousands(n: u32) -> String {
    let s = n.to_string();
    s.chars().enumerate().fold(String::new(), |mut o, (i, c)| { if i > 0 && (s.len() - i) % 3 == 0 { o.push('\u{a0}'); } o.push(c); o })
}
fn wr_color(w: f32) -> u32 { if w >= 0.505 { th().green } else if w <= 0.495 { th().red } else { th().ink } }
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT { RECT { left: x, top: y, right: x + w, bottom: y + h } }
fn page_index(p: Page) -> usize { PAGES.iter().position(|(x, _)| *x == p).unwrap_or(0) }
/// Height of the header, tabs included.
const HEADER: f32 = 108.;
const L: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_LEFT.0 | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_END_ELLIPSIS.0);
const C: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_CENTER.0 | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_END_ELLIPSIS.0);

pub fn toggle_value(st: &State, i: usize) -> bool {
    let s = &st.settings;
    [s.voice, s.overlay, s.timers, s.items, s.coaching, s.auto_runes, s.auto_items, s.startup, s.focus, s.auto_spells, s.skills, s.streamer, s.spells][i]
}

pub fn tier_fr(t: &str) -> &'static str {
    // Rank names are glued to their division ("Platine III"): named in the right language here rather than through the table.
    if crate::i18n::english() {
        return match t.to_ascii_uppercase().as_str() {
            "IRON" => "Iron", "BRONZE" => "Bronze", "SILVER" => "Silver", "GOLD" => "Gold", "PLATINUM" => "Platinum", "EMERALD" => "Emerald",
            "DIAMOND" => "Diamond", "MASTER" => "Master", "GRANDMASTER" => "Grandmaster", "CHALLENGER" => "Challenger", _ => "Unranked",
        };
    }
    match t.to_ascii_uppercase().as_str() {
        "IRON" => "Fer", "BRONZE" => "Bronze", "SILVER" => "Argent", "GOLD" => "Or", "PLATINUM" => "Platine", "EMERALD" => "Émeraude",
        "DIAMOND" => "Diamant", "MASTER" => "Maître", "GRANDMASTER" => "Grand Maître", "CHALLENGER" => "Challenger", _ => "Non classé",
    }
}
fn tier_color(t: &str) -> u32 { readable(tier_raw(t)) }
/// The rank's own color, for dark backgrounds.
pub fn tier_raw(t: &str) -> u32 {
    match t.to_ascii_uppercase().as_str() {
        "IRON" => 0x8E8781, "BRONZE" => 0xB07A5B, "SILVER" => 0xA9B4BE, "GOLD" => 0xD9A94E, "PLATINUM" => 0x4FB3A4, "EMERALD" => 0x3FAE73,
        "DIAMOND" => 0x7C9FE8, "MASTER" => 0xB070D0, "GRANDMASTER" => 0xD9534F, "CHALLENGER" => 0xF0D78C, _ => th().muted,
    }
}
/// OP.GG's tier 0..5 as the letters players use, with a color.
fn tier_badge(t: u8) -> (&'static str, u32) {
    match t { 0 => ("OP", 0xD8473C), 1 => ("S", 0xE0A83A), 2 => ("A", 0x3C8DE8), 3 => ("B", 0x8C96A2), 4 => ("C", 0xB4BBC4), _ => ("D", 0xD3D7DC) }
}
fn class_fr(t: &str) -> &'static str {
    match t { "Fighter" => "Combattant", "Tank" => "Tank", "Mage" => "Mage", "Assassin" => "Assassin", "Marksman" => "Tireur", "Support" => "Support", _ => "" }
}
fn role_label(pos: &str) -> &'static str { ROLES.iter().find(|r| r.1 == pos).map(|r| r.0).unwrap_or("") }
fn ago(ms: u64) -> String {
    if ms == 0 { return String::new(); }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let m = now.saturating_sub(ms) / 60_000;
    if m < 60 { format!("il y a {m} min") } else if m < 48 * 60 { format!("il y a {} h", m / 60) } else { format!("il y a {} j", m / 1440) }
}

thread_local! {
    /// Every picture drawn in the content this paint, with where: hovering one shows its tooltip.
    static TIP_SINK: std::cell::RefCell<Vec<(RECT, Icon)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A picture, or an empty slot while it downloads.
fn pic(cv: &mut Canvas, imgs: &mut Images, ver: &str, icon: &Icon, x: i32, y: i32, size: i32, _round: f32, alpha: f32) {
    if y + size < 0 || y > cv.h || x + size < 0 || x > cv.w { return; }
    TIP_SINK.with(|t| t.borrow_mut().push((rect(x, y, size, size), icon.clone())));
    match imgs.get(icon, ver, size) {
        // Every picture is a rounded square, portraits included: one shape across the app.
        Some(im) => cv.image(x, y, im, size as f32 * 0.2, alpha),
        None => cv.rrect(x as f32, y as f32, size as f32, size as f32, size as f32 * 0.2, th().ink, SLOT_A * alpha),
    }
}

/// What a picture's tooltip says: its name and what it does.
fn tooltip(d: &Data, icon: &Icon) -> Option<(String, String)> {
    match icon {
        Icon::Item(id) => d.items.get(id).map(|i| (format!("{} · {} po", i.name, thousands(i.gold)), i.desc.clone())),
        Icon::Champ(id) => d.champs.get(id).map(|c| (c.name.clone(), [c.title.clone(), c.tags.iter().map(|t| class_fr(t)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n"))),
        Icon::Spell(id) => d.spell_info.get(id).cloned(),
        Icon::Rune(path) => d.rune_info.get(path).cloned(),
        _ => None,
    }
}

impl Panel {
    pub fn new(scale: f32) -> Panel {
        let f = Fonts::new(scale);
        Panel { scale, f, hits: Vec::new(), lift: [0.; PAGES.len()], tabs: [RECT::default(); PAGES.len()], header_hits: 0, back: Default::default(), wall: None, typing: false, results: Vec::new(), choice: 0, filter: 0, page: Page::Profile, scroll: [0; 9], content_h: 0, vp: RECT::default(), query: String::new(), role: 0, tier_role: 3, rank: None, cat: 0, champ: None, champ_role: None, item: None, wants: Vec::new(), rune_page: 0, share: None, game: None, friend: None, compare: Vec::new(), quiz: None, quiz_score: (0, 0), mouse: (-1, -1), side_open: false, focus: None, tour: None, exporting: false, recap_rect: None,
            seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1 }
    }
    pub fn width(&self) -> i32 { self.px(1020.) }
    pub fn height(&self) -> i32 { self.px(680.) }
    fn px(&self, v: f32) -> i32 { (v * self.scale) as i32 }
    pub fn hit(&self, x: i32, y: i32) -> Option<Act> { self.hits.iter().rev().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|h| h.1) }
    /// The top strip of the window, for dragging it.
    /// What is under the mouse (a clickable area, a picture): the window redraws only when this changes.
    pub fn hover_key(&self, x: i32, y: i32) -> (Option<usize>, Option<usize>) {
        let hit = self.hits.iter().rposition(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom);
        let (vx, vy) = (x - self.vp.left, y - self.vp.top);
        let inside = x >= self.vp.left && x < self.vp.right && y >= self.vp.top && y < self.vp.bottom;
        let tip = if inside { TIP_SINK.with(|t| t.borrow().iter().rposition(|(r, _)| vx >= r.left && vx < r.right && vy >= r.top && vy < r.bottom)) } else { None };
        (hit, tip)
    }
    pub fn set_wall(&mut self, wall: Option<Wall>) { self.wall = wall; self.back.1.clear(); }
    pub fn searching(&self) -> bool { self.typing || !self.query.is_empty() }
    pub fn is_header(&self, y: i32) -> bool { y < self.px(HEADER) }

    /// A clickable area in content coordinates, kept only where it shows in the viewport.
    fn hc(&mut self, r: RECT, a: Act) {
        let v = self.vp;
        let r = RECT { left: (r.left + v.left).max(v.left), top: (r.top + v.top).max(v.top), right: (r.right + v.left).min(v.right), bottom: (r.bottom + v.top).min(v.bottom) };
        if r.right > r.left && r.bottom > r.top { self.hits.push((r, a)); }
    }

    pub fn scroll_by(&mut self, dy: i32) {
        let i = page_index(self.page);
        let max = (self.content_h - (self.vp.bottom - self.vp.top)).max(0);
        self.scroll[i] = (self.scroll[i] + dy).clamp(0, max);
    }

    /// Typing filters the champion and item pages. Returns whether the key was used.
    /// Text bigger or normal: the whole window scales, fonts included.
    pub fn rescale(&mut self, scale: f32) { self.scale = scale; self.f = Fonts::new(scale); }

    /// Keys for those who do not use the mouse: Tab and Shift+Tab move, Enter opens, Page Up/Down and Home/End scroll.
    pub fn key(&mut self, vk: u16, shift: bool) -> Option<Act> {
        let n = self.hits.len();
        // While searching, the arrows and Enter are for the results.
        if !self.query.is_empty() && !self.results.is_empty() {
            match vk {
                0x26 | 0x28 => { let n = self.results.len(); self.choice = (self.choice + if vk == 0x28 { 1 } else { n - 1 }) % n; return None; }
                0x0D => return self.results.get(self.choice).copied(),
                _ => {}
            }
        }
        match vk {
            0x09 if n > 0 => { self.focus = Some(match (self.focus, shift) { (None, false) => 0, (None, true) => n - 1, (Some(i), false) => (i + 1) % n, (Some(i), true) => (i + n - 1) % n }); }
            0x0D => return self.focus.and_then(|i| self.hits.get(i)).map(|h| h.1),
            0x21 | 0x22 => { let page = self.vp.bottom - self.vp.top - self.px(40.); self.scroll_by(if vk == 0x21 { -page } else { page }); self.focus = None; }
            0x24 | 0x23 => { self.scroll_by(if vk == 0x24 { -1_000_000 } else { 1_000_000 }); self.focus = None; }
            0x26 | 0x28 => self.scroll_by(if vk == 0x26 { -self.px(60.) } else { self.px(60.) }),
            0x1B => { self.focus = None; self.typing = false; }
            _ => {}
        }
        None
    }

    pub fn type_char(&mut self, c: char) -> bool {
        // One search for the whole window: it filters the champion and item grids, and lists results elsewhere.
        match c {
            '\u{8}' => { self.query.pop(); }
            '\u{1b}' => self.query.clear(),
            c if !c.is_control() && self.query.chars().count() < 24 => self.query.push(c),
            _ => return false,
        }
        self.typing = true;
        self.choice = 0;
        self.scroll[page_index(self.page)] = 0;
        true
    }

    /// Acts that only change what the window shows. Returns false for the ones main.rs handles.
    pub fn local(&mut self, a: Act) -> bool {
        match a {
            Act::Nav(p) => { self.page = p; if p == Page::Champions { self.champ = None; } if p == Page::Profile { self.wants.push(Want::Profile); } }
            Act::Role(i) => { if self.page == Page::Tiers { self.tier_role = i } else { self.role = i } self.scroll[page_index(self.page)] = 0; }
            Act::Rank(i) => self.rank = Some(i),
            Act::Tour(n) => self.tour = if (n as usize) < TOUR.len() { Some(n) } else { None },
            Act::Cat(i) => { self.cat = i; self.scroll[page_index(self.page)] = 0; }
            Act::Champ(k) => {
                // From the tier list, the detail opens on that role.
                self.champ_role = if self.page == Page::Tiers { ROLES.get(self.tier_role).map(|r| r.1) } else { None };
                self.page = Page::Champions;
                self.champ = Some(k);
                self.scroll[page_index(Page::Champions)] = 0;
            }
            Act::ChampRole(i) => self.champ_role = Some(ROLES[i].1),
            Act::Item(i) => self.item = Some(i),
            Act::Back => match self.page {
                Page::Profile => self.game = None,
                Page::Friends => { if self.game.is_some() { self.game = None } else { self.friend = None } }
                _ => self.champ = None,
            },
            Act::Friend(i) => { self.friend = Some(i.to_string()); self.game = None; self.scroll[page_index(self.page)] = 0; }
            Act::Compare(0) => self.compare.clear(),
            Act::Compare(id) => { if !self.compare.contains(&id) { self.compare.push(id); if self.compare.len() > 2 { self.compare.remove(0); } } }
            Act::QuizPick(i) => { if let Some(q) = self.quiz.as_mut().filter(|q| q.picked.is_none()) { q.picked = Some(i); self.quiz_score.1 += 1; if i == q.answer { self.quiz_score.0 += 1; } } }
            Act::QuizNext => self.quiz = None,
            Act::Sidebar => self.side_open = !self.side_open,
            Act::FindChamp(k) => { self.query.clear(); self.page = Page::Champions; self.champ = Some(k); self.champ_role = None; self.scroll[page_index(Page::Champions)] = 0; }
            Act::FindItem(i) => { self.query.clear(); self.page = Page::Items; self.item = Some(i); self.cat = 0; self.scroll[page_index(Page::Items)] = 0; }
            Act::FindFriend(i) => { self.query.clear(); self.page = Page::Friends; self.friend = Some(i.to_string()); self.game = None; }
            Act::Game(id) => { if self.page == Page::Game { self.page = Page::Profile; } self.game = Some(id); self.scroll[page_index(self.page)] = 0; }
            Act::Queue(i) => { self.filter = i; self.scroll[page_index(self.page)] = 0; }
            Act::ClearSearch => self.query.clear(),
            Act::Search => self.typing = true,
            Act::Refresh => self.wants.push(Want::Profile),
            Act::RunePage(i) => self.rune_page = i,
            _ => return false,
        }
        true
    }

    fn rank_index(&self, st: &State) -> usize {
        self.rank.unwrap_or_else(|| { let t = opgg_tier(&st.tier); RANKS.iter().position(|r| r.1 == t).unwrap_or(RANKS.len() - 1) })
    }

    fn chip(&mut self, cc: &mut Canvas, x: i32, y: i32, text: &str, on: bool, a: Act) -> i32 {
        let w = draw::text_width(cc.dc, text, self.f.small) + self.px(24.);
        let h = self.px(28.);
        if on { cc.pane(x as f32, y as f32, w as f32, h as f32, 99., th().teal, TINT_A, th().teal, 0.45, self.scale); }
        cc.text(text, self.f.small, if on { th().ink } else { th().muted }, rect(x, y, w, h), C);
        self.hc(rect(x, y, w, h), a);
        w
    }

    /// The header: search on the left, the mark in the middle, mute and window signs on the right, then the tabs. Returns where the
    /// search is and what its areas say when hovered.
    fn header(&mut self, cv: &mut Canvas, st: &State) -> (RECT, Vec<(RECT, &'static str)>) {
        let (f, s, w) = (self.f, self.scale, self.width());
        let (mx, my) = self.mouse;
        let inside = |r: &RECT| mx >= r.left && mx < r.right && my >= r.top && my < r.bottom;
        let mut labels = Vec::new();
        let edge = pick(EDGE_A);
        let pane = |cv: &mut Canvas, r: &RECT, a: f32| cv.pane(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32, 99., th().ink, a, th().ink, edge, s);
        let (top, hh) = (self.px(14.), self.px(30.));
        let search = rect(self.px(24.), top, self.px(250.), hh);
        let live = self.typing || !self.query.is_empty();
        if live { cv.pane(search.left as f32, search.top as f32, (search.right - search.left) as f32, hh as f32, 99., th().ink, 0.10, th().teal, 0.8, s); } else { pane(cv, &search, if inside(&search) { 0.10 } else { 0.05 }); }
        let (q, qc) = if live { (self.query.clone(), th().ink) } else { ("Champion, objet, pote…".to_string(), th().muted) };
        cv.text(&q, f.small, qc, RECT { left: search.left + self.px(16.), right: search.right - self.px(30.), ..search }, L);
        self.hits.push((search, Act::Search));
        if live {
            let at = (search.left + self.px(17.) + draw::text_width(cv.dc, &self.query, f.small)).min(search.right - self.px(30.)) as f32;
            cv.stroke(at, (top + self.px(8.)) as f32, at, (top + hh - self.px(8.)) as f32, 1.3 * s, th().teal, 1.);
        }
        if !self.query.is_empty() {
            let x = rect(search.right - hh, top, hh, hh);
            cv.sign(true, (x.left + x.right) as f32 / 2., (x.top + x.bottom) as f32 / 2., 3. * s, 1.3 * s, if inside(&x) { th().ink } else { th().muted });
            self.hits.push((x, Act::ClearSearch));
        }
        // The mark, small, in the middle.
        let (size, name_w) = (self.px(20.), draw::text_width(cv.dc, "Blue", f.big));
        let bx = (w - size - self.px(8.) - name_w) / 2;
        cv.emblem(bx as f32, (top + (hh - size) / 2) as f32, size as f32, 1.);
        cv.text("Blue", f.big, th().ink, rect(bx + size + self.px(8.), top, name_w + self.px(4.), hh), L);
        // Window signs, then the mute switch.
        for (i, (close, a)) in [(true, Act::Close), (false, Act::Minimize)].into_iter().enumerate() {
            let r = rect(w - self.px(24.) - hh - i as i32 * (hh + self.px(8.)), top, hh, hh);
            let on = inside(&r);
            if on && close { cv.pane(r.left as f32, r.top as f32, hh as f32, hh as f32, 99., th().red, 0.22, th().red, 0.5, s); } else { pane(cv, &r, if on { 0.12 } else { 0.05 }); }
            cv.sign(close, (r.left + r.right) as f32 / 2., (r.top + r.bottom) as f32 / 2., if close { 3.8 } else { 4.6 } * s, 1.3 * s, if on { th().ink } else { th().muted });
            self.hits.push((r, a));
        }
        let muted = st.settings.muted;
        let pill = rect(w - self.px(24.) - 2 * hh - self.px(16.) - self.px(74.), top, self.px(74.), hh);
        pane(cv, &pill, if inside(&pill) { 0.12 } else { 0.05 });
        cv.circle((pill.left + self.px(17.)) as f32, (top + hh / 2) as f32, 3. * s, if muted { th().muted } else { th().green }, 1.);
        cv.text(if muted { "Muet" } else { "Actif" }, f.small, if muted { th().muted } else { th().ink }, rect(pill.left + self.px(27.), top, self.px(46.), hh), L);
        labels.push((pill, if muted { "Muet en jeu : aucune bulle ni voix (Ctrl+Alt+B)" } else { "Actif en jeu : bulles et voix selon tes réglages (Ctrl+Alt+B)" }));
        self.hits.push((pill, Act::Mute));
        // Tabs: rounded panes in the middle, spaced to fit; the one under the mouse rises a little.
        let (ty, th_, gap) = (self.px(58.), self.px(34.), self.px(6.));
        let names: Vec<i32> = PAGES.iter().map(|(_, n)| draw::text_width(cv.dc, n, f.body)).collect();
        let room = w - self.px(48.) - gap * (PAGES.len() as i32 - 1) - names.iter().sum::<i32>();
        let pad = (room / (2 * PAGES.len() as i32)).min(self.px(18.));
        let mut x = (w - names.iter().map(|n| n + 2 * pad).sum::<i32>() - gap * (PAGES.len() as i32 - 1)) / 2;
        for (i, (p, name)) in PAGES.into_iter().enumerate() {
            let r = rect(x, ty, names[i] + 2 * pad, th_);
            let (on, up) = (self.page == p, self.lift[i]);
            let (fx, fy, fw, fh) = (x as f32, ty as f32 - 3. * s * up, (names[i] + 2 * pad) as f32, th_ as f32);
            if up > 0.01 { cv.shadow(fx, fy + 3. * s, fw, fh, 13. * s, 9. * s, if dark() { 0.30 } else { 0.12 } * up); }
            let (fill, a, ec, ea) = if on { (th().teal, TINT_A + 0.06 * up, th().teal, 0.55) } else { (th().ink, 0.04 + 0.07 * up, th().ink, edge * (0.8 + 0.7 * up)) };
            cv.pane(fx, fy, fw, fh, 13. * s, fill, a, ec, ea, s);
            let ink = if on { th().ink } else { draw::lerp(th().muted, th().ink, up) };
            cv.text(name, f.body, ink, RECT { top: fy.round() as i32, bottom: fy.round() as i32 + th_, ..r }, C);
            // A dot on Settings when a new version is out, until it is installed.
            if p == Page::Settings && st.update.is_some() { cv.circle((r.right - self.px(8.)) as f32, fy + 8. * s, 3.5 * s, th().red, 1.); labels.push((r, "Une nouvelle version de Blue est disponible")); }
            self.tabs[i] = r;
            self.hits.push((r, Act::Nav(p)));
            x += r.right - r.left + gap;
        }
        (search, labels)
    }

    /// One step of the tabs' rise toward the mouse. Returns whether any is still moving.
    pub fn animate(&mut self) -> bool {
        let (mx, my) = self.mouse;
        let mut moving = false;
        for (r, up) in self.tabs.iter().zip(self.lift.iter_mut()) {
            let goal = (self.query.is_empty() && mx >= r.left && mx < r.right && my >= r.top && my < r.bottom) as u8 as f32;
            if (goal - *up).abs() < 0.02 { *up = goal; } else { *up += (goal - *up) * 0.3; moving = true; }
        }
        moving
    }

    /// The header alone, for the frames of that rise: the pages under it do not change.
    pub fn paint_header(&mut self, dc: HDC, st: &State) {
        let (w, h) = (self.width(), self.px(HEADER));
        let mut cv = Canvas::new(w, h);
        self.backdrop(&mut cv, 0, 0);
        let hits = std::mem::take(&mut self.hits);
        self.header(&mut cv, st);
        self.hits = hits;
        unsafe { let _ = BitBlt(dc, 0, 0, w, h, cv.dc, 0, 0, SRCCOPY); }
    }
    pub fn header_rect(&self) -> RECT { rect(0, 0, self.width(), self.px(HEADER)) }

    fn button(&mut self, cc: &mut Canvas, r: RECT, text: &str, a: Act) {
        cc.pane(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32, 99., th().ink, BUTTON_A, th().ink, pick(EDGE_A), self.scale);
        cc.text(text, self.f.bold, th().ink, r, C);
        self.hc(r, a);
    }

    /// Fills a canvas with the part of the window's surface that lies at (ox, oy). Computed once per size and theme.
    fn backdrop(&mut self, c: &mut Canvas, ox: i32, oy: i32) {
        let (w, h) = (self.width(), self.height());
        let key = (w, h, dark(), GLASS.load(std::sync::atomic::Ordering::Relaxed));
        if self.back.0 != key || self.back.1.is_empty() { self.back = (key, surface(w, h, self.wall.as_ref())); }
        let (cw, ch) = (c.w as usize, c.h as usize);
        for y in 0..ch { let from = (y + oy as usize) * w as usize + ox as usize; c.px()[y * cw..(y + 1) * cw].copy_from_slice(&self.back.1[from..from + cw]); }
    }

    pub fn paint(&mut self, dc: HDC, st: &State, imgs: &mut Images) {
        let s = self.scale;
        let (w, h) = (self.width(), self.height());
        let mut cv = Canvas::new(w, h);
        self.backdrop(&mut cv, 0, 0);
        self.hits.clear();
        self.wants.clear();
        self.share = None;
        let ver = st.data.as_ref().map(|d| d.version.clone()).unwrap_or_default();

        TIP_SINK.with(|t| t.borrow_mut().clear());
        let (search, labels) = self.header(&mut cv, st);
        self.header_hits = self.hits.len();

        // Content, scrolled, clipped to its viewport.
        self.vp = RECT { left: self.px(24.), top: self.px(HEADER), right: w - self.px(24.), bottom: h - self.px(14.) };
        let (vw, vh) = (self.vp.right - self.vp.left, self.vp.bottom - self.vp.top);
        let mut cc = Canvas::new(vw, vh);
        self.backdrop(&mut cc, self.vp.left, self.vp.top);
        let top = -self.scroll[page_index(self.page)];
        self.content_h = match self.page {
            Page::Game => self.game(&mut cc, st, imgs, &ver, top),
            Page::Champions => self.champions(&mut cc, st, imgs, &ver, top),
            Page::Tiers => self.tiers(&mut cc, st, imgs, &ver, top),
            Page::Items => self.items(&mut cc, st, imgs, &ver, top),
            Page::Profile => self.profile(&mut cc, st, imgs, &ver, top),
            Page::Friends => self.friends(&mut cc, st, imgs, &ver, top),
            Page::Patch => self.patch(&mut cc, st, imgs, &ver, top),
            Page::Quiz => self.quiz(&mut cc, st, imgs, &ver, top),
            Page::Settings => self.settings(&mut cc, st, top),
        } - top;
        if self.content_h > vh {
            // A thin scroll bar, so it is clear there is more below.
            let bar_h = (vh as f32 * vh as f32 / self.content_h as f32).max(30. * s);
            let pos = (-top) as f32 / (self.content_h - vh) as f32 * (vh as f32 - bar_h);
            // In the margin, clear of the cards.
            cv.rrect((self.vp.right + self.px(10.)) as f32, self.vp.top as f32 + pos, 3. * s, bar_h, 1.5 * s, th().ink, 0.22);
        }
        unsafe { let _ = BitBlt(cv.dc, self.vp.left, self.vp.top, vw, vh, cc.dc, 0, 0, SRCCOPY); }
        let (mx, my) = self.mouse;
        let inside = |r: &RECT| mx >= r.left && mx < r.right && my >= r.top && my < r.bottom;
        self.results.clear();
        if !self.query.is_empty() { self.search_results(&mut cv, st, imgs, &ver, search); }
        // Hover: a light veil on what can be clicked.
        if let Some(r) = self.hits.iter().skip(self.header_hits).rev().find(|(r, _)| inside(r)).map(|h| h.0) {
            cv.rrect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32, CARD_R.min((r.bottom - r.top) as f32 / 2. / s) * s, th().ink, 0.05);
        }
        // Tooltips: page names in the folded sidebar, then whatever picture is under the mouse.
        let tip = labels.iter().find(|(r, _)| inside(r)).map(|(_, n)| (n.to_string(), String::new()))
            .or_else(|| {
                let (vx, vy) = (self.vp.left, self.vp.top);
                if !inside(&self.vp) { return None; }
                let icon = TIP_SINK.with(|t| t.borrow().iter().rev().find(|(r, _)| mx - vx >= r.left && mx - vx < r.right && my - vy >= r.top && my - vy < r.bottom).map(|x| x.1.clone()))?;
                st.data.as_ref().and_then(|d| tooltip(d, &icon))
            });
        // The keyboard focus: a ring in the accent color, visible on both themes.
        if let Some(r) = self.focus.and_then(|i| self.hits.get(i)).map(|h| h.0) {
            let t = (2. * s).max(2.);
            let (x, y, w, h) = (r.left as f32 - t, r.top as f32 - t, (r.right - r.left) as f32 + 2. * t, (r.bottom - r.top) as f32 + 2. * t);
            for (rx, ry, rw, rh) in [(x, y, w, t), (x, y + h - t, w, t), (x, y, t, h), (x + w - t, y, t, h)] { cv.rrect(rx, ry, rw, rh, 0., th().teal, 1.); }
        }
        if let Some(step) = self.tour { self.tour_card(&mut cv, step); }
        if let Some((title, body)) = tip { self.tooltip(&mut cv, &title, &body); }
        unsafe { let _ = BitBlt(dc, 0, 0, w, h, cv.dc, 0, 0, SRCCOPY); }
    }

    /// A small card near the mouse: a title, and a few lines of description.
    fn tooltip(&self, cv: &mut Canvas, title: &str, body: &str) {
        let f = self.f;
        let tw = self.px(300.);
        let body: String = body.lines().take(8).collect::<Vec<_>>().join("\n");
        let bh = if body.is_empty() { 0 } else { draw::measure(cv.dc, &body, f.small, tw - self.px(24.)) + self.px(6.) };
        let title_w = draw::text_width(cv.dc, title, f.bold) + self.px(24.);
        let w = if body.is_empty() { title_w.min(tw) } else { tw };
        let h = self.px(34.) + bh;
        let (mx, my) = self.mouse;
        let x = (mx + self.px(16.)).min(cv.w - w - self.px(8.));
        let y = if my + self.px(20.) + h > cv.h { my - h - self.px(8.) } else { my + self.px(20.) };
        self.popup(cv, rect(x, y, w, h), 12.);
        cv.text(title, f.bold, th().ink, rect(x + self.px(12.), y + self.px(8.), w - self.px(24.), self.px(20.)), L);
        if !body.is_empty() { cv.text(&body, f.small, th().muted, RECT { left: x + self.px(12.), top: y + self.px(32.), right: x + w - self.px(12.), bottom: y + h - self.px(4.) }, DT_LEFT | DT_WORDBREAK); }
    }

    /// The global search's results: champions, items and friends matching what was typed.
    fn search_results(&mut self, cv: &mut Canvas, st: &State, imgs: &mut Images, ver: &str, under: RECT) {
        let Some(d) = st.data.clone() else { return };
        let f = self.f;
        let s = self.scale;
        let q = fold(&self.query);
        let mut champs: Vec<(u8, &crate::data::Champ)> = d.champs.values().filter_map(|c| Some((matches(&c.name, &q)?, c))).collect();
        champs.sort_by_key(|(k, c)| (*k, c.name.clone()));
        let mut items: Vec<(u8, u32, &crate::data::Item)> = d.items.iter().filter(|(_, i)| i.shop).filter_map(|(k, i)| Some((matches(&i.name, &q)?, *k, i))).collect();
        items.sort_by_key(|(k, _, i)| (*k, i.name.clone()));
        // The same item exists several times in Riot's data (one per game mode).
        items.dedup_by(|a, b| a.2.name == b.2.name);
        if st.friends.is_none() { self.wants.push(Want::Friends); }
        let friends: Vec<(usize, &crate::library::Friend)> = st.friends.as_ref().map(|l| l.iter().enumerate().filter(|(_, f)| matches(&f.name, &q).is_some()).take(3).collect()).unwrap_or_default();
        let rows: Vec<(Option<Icon>, String, String, Act)> = champs.iter().take(4).map(|(_, c)| (Some(Icon::Champ(c.id.clone())), c.name.clone(), "Champion".to_string(), Act::FindChamp(c.key)))
            .chain(items.iter().take(4).map(|(_, k, i)| (Some(Icon::Item(*k)), i.name.clone(), format!("Objet · {} po", thousands(i.gold)), Act::FindItem(*k))))
            .chain(friends.iter().map(|(i, fr)| (Some(Icon::Profile(fr.icon)), if st.settings.streamer { format!("Pote {}", i + 1) } else { fr.name.clone() }, format!("Pote · {}", fr.status), Act::FindFriend(*i)))).collect();
        let rh = self.px(44.);
        let h = self.px(12.) + rows.len().max(1) as i32 * rh;
        let (x, y, w) = (under.left, under.bottom + self.px(6.), self.px(400.));
        // Nothing behind the list answers the mouse.
        self.hits.push((rect(x, y, w, h), Act::Search));
        self.popup(cv, rect(x, y, w, h), 14.);
        if rows.is_empty() { cv.text("Rien ne correspond.", f.small, th().muted, rect(x + self.px(16.), y + self.px(6.), w, rh), L); }
        let mut ry = y + self.px(6.);
        self.choice = self.choice.min(rows.len().saturating_sub(1));
        for (i, (icon, name, kind, act)) in rows.into_iter().enumerate() {
            if i == self.choice { cv.rrect((x + self.px(4.)) as f32, ry as f32, (w - self.px(8.)) as f32, rh as f32, 11. * s, th().teal, TINT_A * 0.8); }
            self.results.push(act);
            if let Some(ic) = &icon { pic(cv, imgs, ver, ic, x + self.px(12.), ry + self.px(6.), self.px(32.), 7. * s, 1.); }
            cv.text(&name, f.bold, th().ink, rect(x + self.px(54.), ry, w - self.px(210.), rh), L);
            cv.text(&kind, f.small, th().muted, RECT { left: x + w - self.px(150.), top: ry, right: x + w - self.px(14.), bottom: ry + rh }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            self.hits.push((rect(x + self.px(4.), ry, w - self.px(8.), rh), act));
            ry += rh;
        }
    }

    /// The welcome tour: a card over the dimmed window, three steps.
    fn tour_card(&mut self, cv: &mut Canvas, step: u8) {
        let (f, s) = (self.f, self.scale);
        let (w, h) = (cv.w, cv.h);
        cv.rrect(0., 0., w as f32, h as f32, 0., 0x000000, 0.45);
        // The whole window answers the click, so nothing behind the card can be hit.
        self.hits.push((rect(0, 0, w, h), Act::Tour(step)));
        let (cw, ch) = (self.px(500.), self.px(250.));
        let r = rect((w - cw) / 2, (h - ch) / 2, cw, ch);
        self.popup(cv, r, 18.);
        let (title, body) = TOUR[step as usize];
        cv.emblem((r.left + self.px(28.)) as f32, (r.top + self.px(28.)) as f32, 40. * s, 1.);
        cv.text(title, f.big, th().ink, rect(r.left + self.px(84.), r.top + self.px(34.), cw - self.px(110.), self.px(28.)), L);
        cv.text(body, f.body, th().muted, RECT { left: r.left + self.px(28.), top: r.top + self.px(88.), right: r.right - self.px(28.), bottom: r.bottom - self.px(64.) }, DT_LEFT | DT_WORDBREAK);
        for i in 0..TOUR.len() { cv.circle((r.left + self.px(34.) + i as i32 * self.px(14.)) as f32, (r.bottom - self.px(36.)) as f32, 3.5 * s, if i == step as usize { th().teal } else { th().line }, 1.); }
        let last = step as usize + 1 == TOUR.len();
        let next = rect(r.right - self.px(28.) - self.px(130.), r.bottom - self.px(54.), self.px(130.), self.px(36.));
        cv.rrect(next.left as f32, next.top as f32, self.px(130.) as f32, self.px(36.) as f32, 99., th().teal, 1.);
        cv.text(if last { "C'est parti" } else { "Suivant" }, f.bold, ink_on(th().teal), next, C);
        self.hits.push((next, Act::Tour(step + 1)));
        if !last {
            let skip = rect(next.left - self.px(110.), next.top, self.px(100.), self.px(36.));
            cv.text("Passer", f.bold, th().muted, skip, C);
            self.hits.push((skip, Act::Tour(u8::MAX)));
        }
    }

    /// A section title.
    fn head(&self, cc: &mut Canvas, title: &str, r: RECT) { cc.text(title, self.f.bold, th().label, r, L); }

    /// A card: a lighter pane over the window's glass.
    fn card_bg(&self, cc: &mut Canvas, r: RECT) { self.tinted_card(cc, r, th().card, pick(CARD_A)); }
    fn tinted_card(&self, cc: &mut Canvas, r: RECT, fill: u32, a: f32) {
        let fill = if fill == th().card && dark() { NIGHT_CARD } else { fill };
        cc.pane(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32, CARD_R * self.scale, fill, a, th().ink, pick(EDGE_A), self.scale);
    }
    /// What floats over the page (tooltip, search results, tour): nearly opaque, with a soft shadow.
    fn popup(&self, cv: &mut Canvas, r: RECT, radius: f32) {
        let (x, y, w, h, s) = (r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32, self.scale);
        cv.shadow(x, y + 4. * s, w, h, radius * s, 18. * s, if dark() { 0.35 } else { 0.14 });
        cv.pane(x, y, w, h, radius * s, th().card, 0.97, th().ink, pick(EDGE_A) * 1.4, s);
    }

    // ---------- Game page ----------

    fn game(&mut self, cc: &mut Canvas, st: &State, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        if let Some(live) = &st.live { return self.live(cc, st, live, imgs, ver, top); }
        if let Some(v) = st.view.as_ref().filter(|v| !v.champ.is_empty()) { return self.select(cc, st, v, imgs, ver, top); }
        let f = self.f;
        let mut top = top;
        // The last game's recap, until the next one starts.
        if let (Some(r), Some(d)) = (&st.recap, st.data.clone()) {
            let s = self.scale;
            let lines = r.good.len() + r.work.len();
            let h = self.px(104.) + (lines + r.details.len()) as i32 * self.px(24.);
            self.card_bg(cc, rect(0, top, cc.w, h));
            let (label, col) = match r.win { Some(true) => ("Victoire", th().blue), Some(false) => ("Défaite", th().red), None => ("Partie terminée", th().gold) };
            cc.text(&format!("Ta dernière partie · {label}"), f.tiny, col, rect(self.px(16.), top + self.px(12.), cc.w, self.px(16.)), L);
            pic(cc, imgs, ver, &Icon::Champ(r.champ.clone()), self.px(16.), top + self.px(36.), self.px(52.), 12. * s, 1.);
            cc.text(&d.champ_name(&r.champ), f.big, th().ink, rect(self.px(80.), top + self.px(34.), self.px(220.), self.px(26.)), L);
            let sc = r.score;
            let scol = if sc >= 60 { th().green } else if sc >= 40 { th().gold } else { th().red };
            cc.text(&format!("{sc}"), f.huge, scol, RECT { left: cc.w - self.px(150.), top: top + self.px(30.), right: cc.w - self.px(70.), bottom: top + self.px(70.) }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            cc.text("/ 100
note", f.small, th().muted, RECT { left: cc.w - self.px(64.), top: top + self.px(34.), right: cc.w - self.px(10.), bottom: top + self.px(72.) }, DT_LEFT | DT_WORDBREAK);
            cc.text(&format!("{} / {} / {} · {:.0} min · {:.1} CS/min · vision {:.1}/min", r.k, r.d, r.a, r.minutes, r.cs_min, r.vision_min).replace('.', ","), f.small, th().muted, rect(self.px(80.), top + self.px(62.), cc.w - self.px(96.), self.px(20.)), L);
            let mut ly = top + self.px(96.);
            for t in &r.details { cc.text(t, f.small, th().ink, rect(self.px(16.), ly, cc.w - self.px(32.), self.px(20.)), L); ly += self.px(24.); }
            for g in &r.good { cc.text(&format!("✓  {g}"), f.small, th().green, rect(self.px(16.), ly, cc.w - self.px(32.), self.px(20.)), L); ly += self.px(24.); }
            for w in &r.work { cc.text(&format!("→  {w}"), f.small, th().gold, rect(self.px(16.), ly, cc.w - self.px(32.), self.px(20.)), L); ly += self.px(24.); }
            self.recap_rect = Some(rect(self.vp.left, self.vp.top + top, cc.w, h));
            if self.exporting {
                cc.text("Blue · github.com/p3sko/Blue", f.small, th().muted, RECT { left: 0, top: top + h - self.px(30.), right: cc.w - self.px(16.), bottom: top + h - self.px(8.) }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            } else {
                self.button(cc, rect(cc.w - self.px(186.), top + h - self.px(48.), self.px(170.), self.px(34.)), "Copier l'image", Act::ShareRecap);
            }
            if lines == 0 { cc.text("Une partie dans les repères de ton rang sur tous les points.", f.small, th().muted, rect(self.px(16.), ly, cc.w, self.px(20.)), L); }
            top += h + self.px(12.);
        }
        // With the client open: the player's numbers, mains and friends; without it, what this page is for.
        match (&st.profile, st.data.clone()) {
            (Some(p), Some(d)) if !p.games.is_empty() || !p.mastery.is_empty() => {
                cc.text("En attente d'une partie", f.big, th().ink, rect(0, top, cc.w, self.px(26.)), L);
                cc.text("Tout s'affiche ici dès la sélection des champions.", f.small, th().muted, RECT { left: 0, top, right: cc.w - self.px(8.), bottom: top + self.px(26.) }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
                return self.home(cc, st, &d, p, imgs, ver, top + self.px(38.));
            }
            (None, _) => self.wants.push(Want::Profile),
            _ => {}
        }
        let r = rect(0, top, cc.w, self.px(150.));
        self.card_bg(cc, r);
        cc.text("En attente d'une partie", f.big, th().ink, rect(self.px(20.), top + self.px(18.), cc.w, self.px(26.)), L);
        cc.text("Lance une partie : en sélection des champions, Blue affiche ici runes, sorts, build et matchups pour ton champion, ton rôle et ton rang. En jeu, Ctrl+Alt+M ouvre le tableau des 10 joueurs en direct.\nEn attendant : explore les champions, la tier list et les objets dans les onglets du haut.", f.body, th().muted, RECT { left: self.px(20.), top: top + self.px(52.), right: cc.w - self.px(20.), bottom: top + self.px(150.) }, DT_LEFT | DT_WORDBREAK);
        top + self.px(160.)
    }

    /// Asks for the ten players of the latest games, a few at a time: each answer repaints the page, which asks for the next ones.
    fn want_games(&mut self, st: &State, p: &crate::library::Profile) {
        let missing = p.games.iter().take(60).filter(|g| g.id != 0 && !st.game_details.contains_key(&g.id) && !st.failed.contains_key(&format!("game-{}", g.id)));
        self.wants.extend(missing.take(6).map(|g| Want::Game(g.id)));
    }

    /// You and your friends: the same averages side by side, ranked by the week, and how you do together. Returns the next y.
    fn friends_rank(&mut self, cc: &mut Canvas, st: &State, p: &crate::library::Profile, mut y: i32) -> i32 {
        let f = self.f;
        match &st.friends {
            None => self.wants.push(Want::Friends),
            Some(list) => {
                self.want_games(st, p);
                let mut rows: Vec<(String, &crate::library::Profile, Option<(u32, u32)>)> = vec![("Toi".to_string(), p, None)];
                // Favorite friends first, then the client's order.
                let mut order: Vec<_> = list.iter().enumerate().collect();
                order.sort_by_key(|(_, fr)| !st.settings.fav_friends.contains(&fr.puuid));
                // Up to six who play League: friends without a single game are passed over, those not read yet are asked for.
                let mut asked = 0;
                for (i, fr) in order {
                    if rows.len() + asked > 6 { break; }
                    match st.friend_profiles.get(&fr.puuid) {
                        Some(fp) if fp.games.is_empty() => {}
                        Some(fp) => rows.push((if st.settings.streamer { format!("Pote {}", i + 1) } else { fr.name.split('#').next().unwrap_or("").to_string() }, fp, Some(crate::insights::duo(&p.games, &st.game_details, &fr.name)))),
                        None => { self.wants.push(Want::FriendProfile(i.to_string())); asked += 1; }
                    }
                }
                if rows.len() > 1 {
                    // Ranked by the week's average score (the recap's note), players without a game this week last.
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                    let tier_of = |fp: &crate::library::Profile| fp.ranks.iter().find(|r| r.queue == "Solo/Duo").map(|r| r.tier.clone()).unwrap_or_default();
                    let mut rows: Vec<_> = rows.into_iter().map(|r| { let w = crate::recap::week_score(&r.1.games, &tier_of(r.1), now); (r, w) }).collect();
                    rows.sort_by_key(|(_, w)| std::cmp::Reverse(w.map(|x| x as i64).unwrap_or(-1)));
                    let rh = self.px(28.);
                    let h = self.px(64.) + rows.len() as i32 * rh;
                    self.card_bg(cc, rect(0, y, cc.w, h));
                    self.head(cc, "Toi et tes potes · classement de la semaine", rect(self.px(16.), y + self.px(12.), cc.w, self.px(16.)));
                    let cols = [self.px(16.), self.px(220.), self.px(380.), self.px(490.), self.px(590.), self.px(700.), self.px(830.)];
                    for (i, h) in ["Joueur", "Rang", "Victoires", "KDA", "CS/min", "Ensemble", "Note (7 j)"].iter().enumerate() { cc.text(h, f.tiny, th().muted, rect(cols[i], y + self.px(38.), self.px(150.), self.px(18.)), L); }
                    let mut ry = y + self.px(58.);
                    for (pos, ((name, fp, together), week)) in rows.iter().enumerate() {
                        let refs: Vec<&crate::library::GameRow> = fp.games.iter().filter(|g| crate::insights::rift(g)).collect();
                        let (n, wr, kda, cs, _, _) = crate::recap::averages(&refs);
                        let solo = fp.ranks.iter().find(|r| r.queue == "Solo/Duo" && !r.tier.is_empty()).filter(|_| together.is_none() || !st.settings.streamer);
                        cc.text(&format!("{}. {name}", pos + 1), if together.is_none() { f.bold } else { f.body }, th().ink, rect(cols[0], ry, self.px(200.), rh), L);
                        cc.text(&week.map(|w| w.to_string()).unwrap_or_else(|| "-".into()), f.bold, week.map(|w| if w >= 60 { th().green } else if w >= 40 { th().gold } else { th().red }).unwrap_or(th().muted), rect(cols[6], ry, self.px(90.), rh), L);
                        cc.text(&solo.map(|r| format!("{} {}", tier_fr(&r.tier), r.division)).unwrap_or_else(|| "Non classé".into()), f.small, solo.map(|r| tier_color(&r.tier)).unwrap_or(th().muted), rect(cols[1], ry, self.px(150.), rh), L);
                        let fr = |x: f32| format!("{x:.1}").replace('.', ",");
                        cc.text(&if n > 0 { pct(wr) } else { "-".into() }, f.small, if n > 0 { wr_color(wr) } else { th().muted }, rect(cols[2], ry, self.px(100.), rh), L);
                        cc.text(&fr(kda), f.small, th().ink, rect(cols[3], ry, self.px(90.), rh), L);
                        cc.text(&fr(cs), f.small, th().ink, rect(cols[4], ry, self.px(90.), rh), L);
                        let tg = match together { Some((k, w)) if *k > 0 => format!("{k} · {:.0} %", *w as f32 * 100. / *k as f32), Some(_) => "-".into(), None => String::new() };
                        cc.text(&tg, f.small, th().ink, rect(cols[5], ry, self.px(150.), rh), L);
                        ry += rh;
                    }
                    y += h + self.px(12.);
                }
            }
        }
        y
    }

    /// The Game page between games: the player's own numbers, their three mains, and the friends ranking.
    fn home(&mut self, cc: &mut Canvas, st: &State, d: &Data, p: &crate::library::Profile, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let f = self.f;
        let mut y = top;
        let rift: Vec<crate::library::GameRow> = p.games.iter().filter(|g| crate::insights::rift(g)).cloned().collect();
        self.want_games(st, p);
        let refs: Vec<&crate::library::GameRow> = rift.iter().collect();
        let solo = p.ranks.iter().find(|r| r.queue == "Solo/Duo");
        let tier = p.ranks.iter().find(|r| !r.tier.is_empty()).map(|r| r.tier.clone()).unwrap_or_default();
        // Three cards: where the player stands, how today goes, what to work on.
        let (gap, h) = (self.px(12.), self.px(126.));
        let w3 = (cc.w - 2 * gap) / 3;
        for i in 0..3 { self.card_bg(cc, rect(i * (w3 + gap), y, w3, h)); }
        if let Some(r) = solo {
            self.rank_line(cc, imgs, ver, r, true, self.px(18.), y + self.px(14.), w3 - self.px(36.), th().ink, th().muted, false);
            let next = match r.division.as_str() { "IV" => "III", "III" => "II", "II" => "I", _ => "" };
            if !next.is_empty() { cc.text(&format!("Encore {} LP avant {} {next}", (100 - r.lp).max(1), tier_fr(&r.tier)), f.small, th().ink, rect(self.px(18.), y + h - self.px(28.), w3 - self.px(36.), self.px(18.)), L); }
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        let day = |ms: i64| (ms / 60_000 + crate::insights::local_bias()).div_euclid(1440);
        let today: Vec<&crate::library::GameRow> = p.games.iter().filter(|g| !g.remake && day(g.created_ms as i64) == day(now)).collect();
        let tx = w3 + gap + self.px(18.);
        self.head(cc, "Aujourd'hui", rect(tx, y + self.px(14.), w3 - self.px(36.), self.px(18.)));
        let wins = today.iter().filter(|g| g.win).count();
        if today.is_empty() { cc.text("Pas encore de partie aujourd'hui.", f.small, th().muted, rect(tx, y + self.px(44.), w3 - self.px(36.), self.px(20.)), L); } else {
            cc.text(&format!("{wins} V · {} D", today.len() - wins), f.huge, if 2 * wins >= today.len() { th().green } else { th().red }, rect(tx, y + self.px(36.), w3 - self.px(36.), self.px(34.)), L);
            let (_, _, kda, _, _, _) = crate::recap::averages(&today);
            let mins = today.iter().map(|g| g.duration).sum::<u32>() / 60;
            cc.text(&format!("KDA {kda:.2} · {} h {:02} de jeu", mins / 60, mins % 60).replace('.', ","), f.small, th().muted, rect(tx, y + self.px(72.), w3 - self.px(36.), self.px(18.)), L);
        }
        let (streak, _) = crate::insights::streaks(&rift);
        if streak.abs() >= 2 { cc.text(&if streak > 0 { format!("{streak} victoires d'affilée") } else { format!("{} défaites d'affilée", -streak) }, f.small, if streak > 0 { th().green } else { th().red }, rect(tx, y + h - self.px(28.), w3 - self.px(36.), self.px(18.)), L); }
        let wx = 2 * (w3 + gap) + self.px(18.);
        self.head(cc, "À travailler", rect(wx, y + self.px(14.), w3 - self.px(36.), self.px(18.)));
        // CS says nothing about a support or a jungler.
        let farms = !matches!(crate::insights::roles(&rift).first().map(|r| r.0), Some("Support" | "Jungle"));
        match crate::recap::focus(&refs, &tier, farms) {
            Some((name, v, b)) => {
                let two = |x: f32| format!("{x:.2}").replace('.', ",");
                cc.text(&format!("{} {}", crate::i18n::tr(name), two(v)), f.big, th().red, rect(wx, y + self.px(40.), w3 - self.px(36.), self.px(28.)), L);
                cc.text(&format!("Repère de ton rang : {}", two(b)), f.small, th().muted, rect(wx, y + self.px(72.), w3 - self.px(36.), self.px(18.)), L);
                cc.text(&format!("Sur tes {} dernières parties", refs.len()), f.small, th().muted, rect(wx, y + h - self.px(28.), w3 - self.px(36.), self.px(18.)), L);
            }
            None => cc.text(if refs.is_empty() { "Joue une partie sur la Faille pour le savoir." } else { "Rien sous les repères de ton rang." }, f.small, th().muted, rect(wx, y + self.px(44.), w3 - self.px(36.), self.px(20.)), L),
        }
        y += h + gap;
        let fh = self.figures(cc, st, &refs, &tier, &format!("Tes stats ({} dernières parties)", refs.len()), y);
        if fh > 0 { y += fh + gap; }
        let mains = crate::insights::mains(&rift, &p.mastery);
        let gap = self.px(12.);
        let cw = (cc.w - 2 * gap) / 3;
        let ch = cw;
        for (i, key) in mains.iter().enumerate() {
            if let Some(c) = d.champ_by_key(*key) { self.main_card(cc, st, p, c, imgs, ver, rect(i as i32 * (cw + gap), y, cw, ch)); }
        }
        if !mains.is_empty() { y += ch + gap; }
        if !p.games.is_empty() {
            self.head(cc, "Dernières parties", rect(0, y + self.px(4.), cc.w, self.px(18.)));
            y += self.px(30.);
            for g in p.games.iter().take(5) { y += self.match_row(cc, st, d, g, &tier, imgs, ver, y); }
            y += self.px(4.);
        }
        self.friends_rank(cc, st, p, y)
    }

    /// One main: the champion's art, then the player's numbers on it over a dark fade. White text whatever the theme, since it sits on the art.
    fn main_card(&mut self, cc: &mut Canvas, st: &State, p: &crate::library::Profile, c: &crate::data::Champ, imgs: &mut Images, ver: &str, r: RECT) {
        let (f, s) = (self.f, self.scale);
        const WHITE: u32 = 0xFFFFFF;
        const SOFT: u32 = 0xC3CAD3;
        let (green, red, blue) = (0x4FD08F, 0xFF7A70, 0x6BA3FF);
        let (x, w, h) = (r.left, r.right - r.left, r.bottom - r.top);
        let art = imgs.get(&Icon::Loading(c.id.clone()), ver, w).map(|im| cc.image(x, r.top, im, CARD_R * s, 1.)).is_some();
        if !art { cc.rrect(x as f32, r.top as f32, w as f32, h as f32, CARD_R * s, 0x1A1D22, 1.); }
        // The fade, row by row, following the rounded bottom corners.
        let (fade, rad) = (h * 3 / 4, CARD_R * s);
        for k in 0..fade {
            let low = (rad - (fade - k) as f32 + 0.5).max(0.);
            let inset = rad - (rad * rad - low * low).max(0.).sqrt();
            // A 1 px radius: rrect only fills at full strength with one.
            let a = (k as f32 / fade as f32 * 1.9).min(1.) * 0.86;
            cc.rrect(x as f32 + inset, (r.bottom - fade + k) as f32, w as f32 - 2. * inset, 1., 1., 0x0B0D10, a);
        }
        let games: Vec<crate::library::GameRow> = p.games.iter().filter(|g| g.champ == c.key && crate::insights::rift(g)).cloned().collect();
        let refs: Vec<&crate::library::GameRow> = games.iter().collect();
        let (n, wr, kda, cs, deaths, _) = crate::recap::averages(&refs);
        let role = crate::insights::roles(&games).first().map(|x| x.0).unwrap_or("");
        let (lx, rw) = (x + self.px(16.), w - self.px(32.));
        let mut y = r.bottom - self.px(if n > 0 { 196. } else { 92. });
        cc.text(&c.name, f.huge, WHITE, rect(lx, y, rw, self.px(30.)), L);
        y += self.px(30.);
        let games_t = if n == 1 { "1 partie".to_string() } else { format!("{n} parties") };
        let sub = if n == 0 { "Maîtrise élevée, pas joué récemment".to_string() } else if role.is_empty() { games_t } else { format!("{role} · {games_t}") };
        cc.text(&sub, f.small, SOFT, rect(lx, y, rw, self.px(18.)), L);
        y += self.px(24.);
        if n > 0 {
            let wins = games.iter().filter(|g| g.win).count();
            cc.text(&pct(wr), f.huge, if wr >= 0.5 { green } else { red }, rect(lx, y, rw / 2, self.px(28.)), L);
            cc.text(&format!("{wins} V · {} D", n - wins), f.small, SOFT, RECT { left: lx, top: y, right: lx + rw, bottom: y + self.px(28.) }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            y += self.px(32.);
            cc.rrect(lx as f32, y as f32, rw as f32, 5. * s, 2.5 * s, red, 0.85);
            if wins > 0 { cc.rrect(lx as f32, y as f32, rw as f32 * wr, 5. * s, 2.5 * s, blue, 1.); }
            y += self.px(14.);
            let fr = |x: f32| format!("{x:.1}").replace('.', ",");
            for (i, (label, v)) in [("KDA", fr(kda)), ("CS/min", fr(cs)), ("Morts", fr(deaths))].iter().enumerate() {
                let cx = lx + i as i32 * rw / 3;
                cc.text(v, f.big, WHITE, rect(cx, y, rw / 3, self.px(22.)), L);
                cc.text(label, f.tiny, SOFT, rect(cx, y + self.px(22.), rw / 3, self.px(16.)), L);
            }
            y += self.px(46.);
        }
        // How the champion does for everyone, in the same role and at the tier chosen in the settings.
        let tier = crate::builds::build_tier(st.settings.build_rank, &st.tier);
        let pos = role.to_uppercase();
        match st.builds.get(&format!("{}-{pos}-{tier}", c.id)) {
            Some(b) => cc.text(&format!("Tous les joueurs {} : {}", crate::builds::tier_label(&tier), pct(b.win_rate)), f.small, SOFT, rect(lx, y, rw, self.px(18.)), L),
            None => if !pos.is_empty() { self.wants.push(Want::Build(c.id.clone(), pos.to_lowercase(), tier)); }
        }
        self.hc(r, Act::Champ(c.key));
    }

    fn live(&mut self, cc: &mut Canvas, st: &State, live: &Snapshot, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let f = self.f;
        let s = self.scale;
        let d = st.data.clone();
        let mut y = top;
        cc.text(&format!("Partie en cours · {}", clock(live.time)), f.big, th().ink, rect(0, y, cc.w, self.px(26.)), L);
        let mut cx = self.px(260.);
        for (label, at) in &st.timers {
            let name = label.trim_start_matches("Le ").trim_start_matches("Les ");
            let t = if *at > live.time { format!("{name} {}", clock(*at)) } else { format!("{name} · en jeu") };
            let tw = draw::text_width(cc.dc, &t, f.small) + self.px(18.);
            cc.rrect(cx as f32, (y + self.px(1.)) as f32, tw as f32, self.px(24.) as f32, 12. * s, th().ink, SLOT_A);
            cc.text(&t, f.small, th().ink, rect(cx, y + self.px(1.), tw, self.px(24.)), C);
            cx += tw + self.px(6.);
        }
        y += self.px(30.);
        // Live benchmarks: the player against an ordinary player of their rank.
        if let Some(me) = live.my() {
            let mins = (live.time / 60.).max(1.);
            let b = crate::recap::bench(&st.tier);
            let kda = (me.kills + me.assists) as f32 / me.deaths.max(1) as f32;
            let fmt = |v: f32| format!("{v:.1}").replace('.', ",");
            let items = [("CS/min", me.cs as f32 / mins, b.cs_min), ("KDA", kda, b.kda), ("Vision/min", me.ward_score / mins, b.vision_min)];
            let mut bx = 0;
            for (label, you, bench) in items {
                let t = format!("{label} {} · repère {}", fmt(you), fmt(bench));
                let tw = draw::text_width(cc.dc, &t, f.small) + self.px(18.);
                cc.rrect(bx as f32, y as f32, tw as f32, self.px(22.) as f32, 11. * s, th().ink, SLOT_A);
                cc.text(&t, f.small, if you >= bench { th().green } else { th().red }, rect(bx, y, tw, self.px(22.)), C);
                bx += tw + self.px(6.);
            }
            y += self.px(30.);
        }
        let mine = live.my_team().to_string();
        let col = (cc.w - self.px(12.)) / 2;
        let order = |p: &&Player| ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"].iter().position(|r| *r == p.position).unwrap_or(5);
        let rows_h = self.px(32.) + 5 * self.px(54.);
        for (i, (ours, title, color)) in [(true, "Ton équipe", th().blue), (false, "Équipe adverse", th().red)].into_iter().enumerate() {
            let x0 = i as i32 * (col + self.px(12.));
            self.card_bg(cc, rect(x0, y, col, rows_h));
            cc.text(title, f.bold, color, rect(x0 + self.px(14.), y + self.px(8.), col, self.px(18.)), L);
            if let Some(d) = d.as_ref() {
                let team_value = |mine_side: bool| -> u32 { live.players.iter().filter(|p| (p.team == mine) == mine_side).flat_map(|p| p.items.iter()).map(|i| d.items.get(i).map(|x| x.gold).unwrap_or(0)).sum() };
                let (v, other) = (team_value(ours), team_value(!ours));
                let diff = v as i64 - other as i64;
                let txt = format!("{} po d'objets{}", thousands(v), if ours && diff != 0 { format!("  ({}{})", if diff > 0 { "+" } else { "−" }, thousands(diff.unsigned_abs() as u32)) } else { String::new() });
                cc.text(&txt, f.small, if ours && diff > 0 { th().green } else if ours && diff < 0 { th().red } else { th().muted }, RECT { left: x0, top: y + self.px(6.), right: x0 + col - self.px(14.), bottom: y + self.px(26.) }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            }
            let mut ry = y + self.px(30.);
            let mut team: Vec<&Player> = live.players.iter().filter(|p| (p.team == mine) == ours).collect();
            team.sort_by_key(order);
            for p in team {
                let me = live.my().map(|m| m.names == p.names).unwrap_or(false);
                if me { cc.rrect((x0 + self.px(6.)) as f32, ry as f32, (col - self.px(12.)) as f32, self.px(50.) as f32, 10. * s, th().teal, TINT_A); }
                let a = if p.dead { 0.35 } else { 1. };
                let face = self.px(40.);
                let fx = x0 + self.px(14.);
                pic(cc, imgs, ver, &Icon::Champ(p.champ.clone()), fx, ry + self.px(5.), face, 9. * s, a);
                let (bx, by) = (fx + face - self.px(2.), ry + self.px(3.) + face);
                cc.circle(bx as f32, by as f32, 9. * s, 0x0B0D18, 1.);
                cc.text(&p.level.to_string(), f.tiny, 0xFFFFFF, rect(bx - self.px(9.), by - self.px(9.), self.px(18.), self.px(18.)), C);
                let name = d.as_ref().map(|d| d.champ_name(&p.champ)).unwrap_or_else(|| p.champ.clone());
                let tx = fx + face + self.px(12.);
                cc.text(&name, f.bold, if p.dead { th().muted } else { th().ink }, rect(tx, ry + self.px(5.), self.px(110.), self.px(20.)), L);
                // Scouting: the solo rank of the player behind the champion, looked up from the name on the scoreboard.
                if let Some(id) = p.names.iter().find(|n| n.contains('#')).filter(|_| !st.settings.streamer) {
                    let nw = draw::text_width(cc.dc, &name, f.bold);
                    let (txt, rcol, champ_line) = match st.scout.get(id) {
                        Some(sc) => {
                            let (t, c) = match &sc.rank { Some(r) => (format!("{} {}", tier_fr(&r.tier), r.division), tier_color(&r.tier)), None => ("Non classé".to_string(), th().muted) };
                            (t, c, format!(" · {}", crate::i18n::tr(crate::library::habit(sc.points, st.form.get(id).map(|f| f.on.0)))))
                        }
                        None => { if let Some(c) = d.as_ref().and_then(|d| d.champs.get(&p.champ)) { self.wants.push(Want::Scout(id.clone(), c.key)); } (String::new(), th().muted, String::new()) }
                    };
                    if !txt.is_empty() {
                        cc.text(&txt, f.tiny, rcol, rect(tx + nw + self.px(8.), ry + self.px(5.), self.px(120.), self.px(20.)), L);
                        // How used to this champion they are; LP and win rates are on the Tab board, which has the room.
                        let tw = draw::text_width(cc.dc, &txt, f.tiny);
                        let cx = tx + nw + self.px(8.) + tw;
                        let limit = x0 + col - self.px(14.) - 7 * self.px(29.) - self.px(6.);
                        if limit > cx { cc.text(&champ_line, f.tiny, th().muted, rect(cx, ry + self.px(5.), limit - cx, self.px(20.)), L); }
                    }
                }
                let value: u32 = d.as_ref().map(|d| p.items.iter().map(|i| d.items.get(i).map(|x| x.gold).unwrap_or(0)).sum()).unwrap_or(0);
                cc.text(&format!("{}/{}/{} · {} cs · {} po", p.kills, p.deaths, p.assists, p.cs, thousands(value)), f.small, th().muted, rect(tx, ry + self.px(25.), self.px(170.), self.px(18.)), L);
                let slot = self.px(26.);
                let mut ix = x0 + col - self.px(14.) - 7 * (slot + self.px(3.)) + self.px(3.);
                for k in 0..7 {
                    match p.items.get(k) {
                        Some(&id) => pic(cc, imgs, ver, &Icon::Item(id), ix, ry + self.px(12.), slot, 5. * s, 1.),
                        None => cc.rrect(ix as f32, (ry + self.px(12.)) as f32, slot as f32, slot as f32, 5. * s, th().ink, SLOT_A),
                    }
                    ix += slot + self.px(3.);
                }
                ry += self.px(54.);
            }
        }
        y += rows_h + self.px(12.);
        // The shop assistant, and this game's notices.
        let half = (cc.w - self.px(12.)) / 2;
        let notes_h = self.px(44.) + st.recent.len().min(6) as i32 * self.px(46.);
        let card_h = notes_h.max(self.px(196.));
        self.card_bg(cc, rect(0, y, half, card_h));
        self.head(cc, "Boutique", rect(self.px(14.), y + self.px(10.), half, self.px(18.)));
        match (st.shop.as_ref(), d.as_ref()) {
            (Some((plan, a)), Some(d)) => {
                let mut ry = y + self.px(34.);
                let (head, col) = if a.finish { ("Tu peux terminer", th().green) } else if a.buy.is_empty() { ("Prochain objet", th().muted) } else { ("À acheter maintenant", th().teal) };
                cc.text(head, f.small, col, rect(self.px(14.), ry, half, self.px(18.)), L);
                ry += self.px(22.);
                let mut ix = self.px(14.);
                let shown: Vec<u32> = if a.finish || a.buy.is_empty() { vec![a.target] } else { a.buy.clone() };
                for (k, &it) in shown.iter().enumerate() {
                    if k > 0 { cc.text("+", f.bold, th().muted, rect(ix, ry, self.px(14.), self.px(40.)), C); ix += self.px(14.); }
                    pic(cc, imgs, ver, &Icon::Item(it), ix, ry, self.px(40.), 8. * s, 1.);
                    ix += self.px(44.);
                }
                if !(a.finish || a.buy.is_empty()) {
                    cc.text("→", f.bold, th().muted, rect(ix, ry, self.px(18.), self.px(40.)), C);
                    ix += self.px(20.);
                    pic(cc, imgs, ver, &Icon::Item(a.target), ix, ry + self.px(6.), self.px(28.), 6. * s, 0.8);
                    ix += self.px(34.);
                }
                let price = if a.finish { format!("{} po restants", thousands(a.remaining)) } else if a.buy.is_empty() { format!("encore {} po", thousands(a.short)) } else { format!("{} po", thousands(a.cost)) };
                cc.text(&format!("{}\n{price} · tu as {} po", d.item_name(a.target), live.gold as u32), f.small, th().ink, RECT { left: ix + self.px(6.), top: ry, right: half - self.px(10.), bottom: ry + self.px(40.) }, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS);
                ry += self.px(48.);
                if let Some(why) = &a.why { cc.text(&format!("Pourquoi : {why}"), f.small, th().gold, rect(self.px(14.), ry, half - self.px(28.), self.px(18.)), L); ry += self.px(22.); }
                // The rest of the plan, in order.
                cc.text("Ensuite", f.small, th().muted, rect(self.px(14.), ry, self.px(60.), self.px(28.)), L);
                let mut ix = self.px(76.);
                let done = |i: u32| live.my().map(|m| crate::shop::done(d, &m.items, i)).unwrap_or(false);
                for st_ in plan.iter().filter(|x| x.item != a.target && !done(x.item)).take(5) {
                    pic(cc, imgs, ver, &Icon::Item(st_.item), ix, ry, self.px(28.), 6. * s, 1.);
                    if st_.why.is_some() { cc.circle((ix + self.px(26.)) as f32, (ry + self.px(3.)) as f32, 4. * s, th().gold, 1.); }
                    ix += self.px(32.);
                }
            }
            _ => { cc.text(if st.data.as_ref().zip(live.my()).is_some_and(|(d, m)| crate::shop::full(d, m)) { "Ton build est complet." } else { "Le plan d'achat arrive dès que le build de ton champion est chargé." }, f.small, th().muted, RECT { left: self.px(14.), top: y + self.px(36.), right: half - self.px(14.), bottom: y + self.px(80.) }, DT_LEFT | DT_WORDBREAK); }
        }
        let nx = half + self.px(12.);
        self.card_bg(cc, rect(nx, y, half, card_h));
        self.head(cc, "Conseils", rect(nx + self.px(14.), y + self.px(10.), half, self.px(18.)));
        let mut ny = y + self.px(36.);
        if st.recent.is_empty() { cc.text("Rien pour l'instant : Blue parle peu, et seulement quand c'est utile.", f.small, th().muted, rect(nx + self.px(14.), ny, half - self.px(28.), self.px(20.)), L); }
        for n in st.recent.iter().take(6) {
            let c = crate::overlay::accent(n.kind);
            cc.rrect((nx + self.px(14.)) as f32, (ny + self.px(4.)) as f32, 3. * s, self.px(32.) as f32, 1.5 * s, c, 1.);
            let mut ix = nx + self.px(24.);
            for ic in n.icons.iter().take(2) { pic(cc, imgs, ver, ic, ix, ny + self.px(6.), self.px(28.), 6. * s, 1.); ix += self.px(32.); }
            cc.text(&n.text, f.small, th().ink, RECT { left: ix + self.px(4.), top: ny, right: nx + half - self.px(12.), bottom: ny + self.px(42.) }, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS);
            ny += self.px(46.);
        }
        y += card_h + self.px(12.);
        // Charts: each team's item value over the game, and the player's CS against the rank's benchmark.
        let ch = self.px(170.);
        let mins: Vec<f32> = st.series.iter().map(|x| x.0 / 60.).collect();
        let ours: Vec<f32> = st.series.iter().map(|x| x.1 as f32).collect();
        let theirs: Vec<f32> = st.series.iter().map(|x| x.2 as f32).collect();
        let cs: Vec<f32> = st.series.iter().map(|x| x.3 as f32).collect();
        let target = crate::coach::cs_target(&st.tier);
        let bench: Vec<f32> = mins.iter().map(|m| (m - 1.5).max(0.) * target).collect();
        self.multi_chart(cc, 0, y, half, ch, "Valeur des objets (po)", &[(&ours, th().blue, "ton équipe"), (&theirs, th().red, "adversaires")]);
        self.multi_chart(cc, half + self.px(12.), y, half, ch, "Tes CS et le repère de ton rang", &[(&cs, th().teal, "toi"), (&bench, th().muted, "repère")]);
        y + ch + self.px(8.)
    }

    /// A titled row of champion portraits with a win rate under each (names are in the tooltips); returns its height.
    fn champ_row(&mut self, cc: &mut Canvas, imgs: &mut Images, ver: &str, d: &Data, x: i32, y: i32, w: i32, title: &str, list: &[(String, Option<f32>)], size: i32) -> i32 {
        let f = self.f;
        cc.text(title, f.tiny, th().muted, rect(x, y, w, self.px(15.)), L);
        let step = size + self.px(18.);
        let mut cx = x;
        for (id, wr) in list {
            if cx + size > x + w { break; }
            pic(cc, imgs, ver, &Icon::Champ(id.clone()), cx, y + self.px(17.), size, size as f32 / 2., 1.);
            cc.text(&wr.map(pct).unwrap_or_else(|| "…".into()), f.tiny, wr.map(wr_color).unwrap_or(th().muted), rect(cx - self.px(9.), y + self.px(19.) + size, size + self.px(18.), self.px(13.)), C);
            if let Some(c) = d.champs.get(id) { self.hc(rect(cx, y + self.px(17.), size, size), Act::Champ(c.key)); }
            cx += step;
        }
        self.px(36.) + size
    }

    /// Champion select on one screen: build and teammates, matchups with bans and duos, both compositions and the player's pool.
    fn select(&mut self, cc: &mut Canvas, st: &State, v: &View, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let Some(d) = st.data.clone() else { return top };
        let f = self.f;
        let s = self.scale;
        let rank_s = crate::builds::build_tier(st.settings.build_rank, &st.tier);
        let rank = rank_s.as_str();
        let role = v.position.to_uppercase();
        let gap = self.px(10.);
        // Header: champion, role, win rate, and the four actions.
        let head = self.px(66.);
        self.card_bg(cc, rect(0, top, cc.w, head));
        pic(cc, imgs, ver, &Icon::Champ(v.champ_id.clone()), self.px(12.), top + self.px(8.), self.px(50.), 11. * s, 1.);
        cc.text(&v.champ, f.big, th().ink, rect(self.px(72.), top + self.px(8.), self.px(260.), self.px(26.)), L);
        let wr = v.build.as_ref().map(|b| format!(" · {} sur {} parties", pct(b.win_rate), thousands(b.games))).unwrap_or_default();
        cc.text(&format!("{}{} · stats {} · {}{wr}", if v.position.is_empty() { String::new() } else { role.clone() }, if st.tier.is_empty() { String::new() } else { format!(" · tu es {}", tier_fr(&st.tier)) }, crate::builds::tier_label(rank), if v.source.is_empty() { "OP.GG" } else { v.source }), f.small, th().muted, rect(self.px(72.), top + self.px(36.), cc.w - self.px(if st.undo.is_some() { 630. } else { 480. }), self.px(18.)), L);
        if let Some(b) = &v.build {
            self.share = Some(crate::draft::share_text(&d, &v.champ, &v.position, "Émeraude+", b));
            let bw = self.px(90.);
            for (i, (t, a)) in [("Runes", Act::ImportRunes), ("Objets", Act::ImportItems), ("Sorts", Act::ImportSpells), ("Copier", Act::CopyBuild)].into_iter().enumerate() {
                self.button(cc, rect(cc.w - (4 - i as i32) * (bw + self.px(6.)) - self.px(6.), top + self.px(17.), bw, self.px(32.)), t, a);
            }
            // Whatever Blue imported can be taken back in one click.
            if st.undo.is_some() { let uw = self.px(140.); self.button(cc, rect(cc.w - 4 * (bw + self.px(6.)) - self.px(12.) - uw, top + self.px(17.), uw, self.px(32.)), "Annuler l'import", Act::UndoImport); }
        }
        let y0 = top + head + gap;
        let c1 = cc.w * 37 / 100;
        let c2 = cc.w * 30 / 100;
        let (x2, x3) = (c1 + gap, c1 + c2 + 2 * gap);
        let c3 = cc.w - x3;

        // Column 1: the build, its alternatives, Lolalytics, teammates.
        let mut y1 = y0;
        if let Some(b) = &v.build {
            let page = self.rune_page.min(b.rune_pages.len().saturating_sub(1));
            let r = b.rune_pages.get(page).map(|p| p.0.clone()).or(b.runes.clone());
            let lw = self.px(78.);
            let lola_same = v.lola.as_ref().map(|l| l.core == b.core);
            let mut rows: Vec<(&str, Vec<Icon>, i32, bool, String)> = Vec::new();
            if let Some(r) = &r {
                let key = r.perks.first().copied().unwrap_or(r.primary);
                rows.push(("Runes", [key, r.sub].iter().filter_map(|id| d.rune_icons.get(id)).map(|p| Icon::Rune(p.clone())).collect(), self.px(28.), false, d.rune_name(key)));
            }
            rows.push(("Sorts", b.spells.iter().filter_map(|x| d.spell_ids.get(x)).map(|x| Icon::Spell(x.clone())).collect(), self.px(26.), false, String::new()));
            rows.push(("Départ", b.starters.iter().map(|&i| Icon::Item(i)).collect(), self.px(26.), false, String::new()));
            rows.push(("Build", b.core.iter().map(|&i| Icon::Item(i)).collect(), self.px(30.), true, String::new()));
            rows.push(("Bottes", b.boots.iter().map(|&i| Icon::Item(i)).collect(), self.px(26.), false, b.boots.map(|i| d.item_name(i)).unwrap_or_default()));
            if let Some((core, _, wr)) = b.cores.get(1) { rows.push(("Autre build", core.iter().map(|&i| Icon::Item(i)).collect(), self.px(24.), true, pct(*wr))); }
            if let Some(l) = &v.lola { rows.push(("Lolalytics", l.core.iter().map(|&i| Icon::Item(i)).collect(), self.px(24.), true, format!("{}{}", pct(l.win_rate), if lola_same == Some(true) { " · même build" } else { "" }))); }
            let h = self.px(20.) + rows.iter().map(|r| r.2 + self.px(8.)).sum::<i32>() + if b.max_order.is_empty() { 0 } else { self.px(34.) };
            self.card_bg(cc, rect(0, y1, c1, h));
            let mut ry = y1 + self.px(10.);
            for (name, icons, size, arrows, text) in rows {
                cc.text(name, f.small, th().muted, rect(self.px(12.), ry, lw, size), L);
                let mut ix = self.px(12.) + lw;
                for (k, ic) in icons.iter().enumerate() {
                    if k > 0 && arrows { cc.text("›", f.small, th().muted, rect(ix, ry, self.px(10.), size), C); ix += self.px(10.); }
                    pic(cc, imgs, ver, ic, ix, ry, size, if matches!(ic, Icon::Rune(_)) { size as f32 / 2. } else { 6. * s }, 1.);
                    ix += size + self.px(4.);
                }
                if name == "Runes" && b.rune_pages.len() > 1 {
                    // Rune page choice: small numbered dots at the end of the row.
                    let mut dx = c1 - self.px(12.) - b.rune_pages.len() as i32 * self.px(26.);
                    for k in 0..b.rune_pages.len() {
                        let on = k == page;
                        cc.circle((dx + self.px(11.)) as f32, (ry + size / 2) as f32, 11. * s, if on { th().teal } else { th().ink }, if on { 1. } else { BUTTON_A });
                        cc.text(&(k + 1).to_string(), f.tiny, if on { th().side } else { th().ink }, rect(dx, ry + size / 2 - self.px(11.), self.px(22.), self.px(22.)), C);
                        self.hc(rect(dx, ry + size / 2 - self.px(11.), self.px(22.), self.px(22.)), Act::RunePage(k));
                        dx += self.px(26.);
                    }
                    let right = c1 - self.px(16.) - b.rune_pages.len() as i32 * self.px(26.);
                    cc.text(&text, f.small, th().ink, RECT { left: ix + self.px(4.), top: ry, right, bottom: ry + size }, L);
                } else if !text.is_empty() {
                    cc.text(&text, f.small, if name == "Lolalytics" || name == "Autre build" { th().muted } else { th().ink }, RECT { left: ix + self.px(4.), top: ry, right: c1 - self.px(10.), bottom: ry + size }, L);
                }
                ry += size + self.px(8.);
            }
            if !b.max_order.is_empty() {
                let hh = self.px(24.);
                cc.text("Ordre", f.small, th().muted, rect(self.px(12.), ry, lw, hh), L);
                let mut ix = self.px(12.) + lw;
                for (k, key) in b.max_order.iter().enumerate() {
                    if k > 0 { cc.text("›", f.small, th().muted, rect(ix, ry, self.px(10.), hh), C); ix += self.px(10.); }
                    cc.rrect(ix as f32, ry as f32, hh as f32, hh as f32, 6. * s, th().ink, BUTTON_A);
                    cc.text(key, f.bold, th().ink, rect(ix, ry, hh, hh), C);
                    ix += hh + self.px(4.);
                }
                cc.text("puis R", f.small, th().muted, rect(ix + self.px(4.), ry, self.px(60.), hh), L);
            }
            y1 += h + gap;
        }
        if !v.mates.is_empty() {
            let rh = self.px(30.);
            let h = self.px(30.) + v.mates.len() as i32 * rh;
            self.card_bg(cc, rect(0, y1, c1, h));
            self.head(cc, "Tes alliés", rect(self.px(12.), y1 + self.px(9.), c1, self.px(15.)));
            let mut ry = y1 + self.px(28.);
            for m in &v.mates {
                if let Some(c) = d.champ_by_key(m.champ) { pic(cc, imgs, ver, &Icon::Champ(c.id.clone()), self.px(12.), ry + self.px(2.), self.px(24.), 12. * s, 1.); }
                let info = st.mates.get(&m.puuid);
                if info.is_none() { self.wants.push(Want::Mate(m.puuid.clone())); }
                let name = info.map(|i| i.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| m.name.clone());
                let short = if st.settings.streamer { String::new() } else { name.split('#').next().unwrap_or("").to_string() };
                cc.text(if short.is_empty() { role_label(&crate::builds::opgg_position(&m.position).to_uppercase()) } else { &short }, f.small, th().ink, rect(self.px(44.), ry, c1 / 2 - self.px(50.), rh), L);
                let (txt, col) = match info.and_then(|i| i.rank.clone()).filter(|_| !st.settings.streamer) { Some(r) => (format!("{} {}", tier_fr(&r.tier), r.division), tier_color(&r.tier)), None => (if info.is_some() { "Non classé".into() } else { "…".into() }, th().muted) };
                cc.text(&txt, f.small, col, rect(c1 / 2 - self.px(4.), ry, self.px(90.), rh), L);
                let mut ix = c1 - self.px(12.) - 3 * self.px(24.);
                for &k in info.map(|i| i.mains.as_slice()).unwrap_or(&[]) { if let Some(c) = d.champ_by_key(k) { pic(cc, imgs, ver, &Icon::Champ(c.id.clone()), ix, ry + self.px(4.), self.px(20.), 10. * s, 1.); } ix += self.px(24.); }
                ry += rh;
            }
            y1 += h + gap;
        }
        if let (Some(p), Some(enemy)) = (&st.profile, v.lane_enemy.as_ref().and_then(|l| d.champs.get(&l.0))) {
            self.want_games(st, p);
            let (n, w) = crate::insights::vs_champ(&p.games, &st.game_details, enemy.key);
            let h = self.px(64.);
            self.card_bg(cc, rect(0, y1, c1, h));
            self.head(cc, &format!("Toi contre {}", enemy.name), rect(self.px(12.), y1 + self.px(9.), c1, self.px(15.)));
            let line = if n == 0 { "Aucune partie contre lui récemment.".to_string() } else { format!("{n} {} récemment · {w} V / {} D", if n > 1 { "parties" } else { "partie" }, n - w) };
            cc.text(&line, f.small, if n == 0 { th().muted } else { wr_color(w as f32 / n as f32) }, rect(self.px(12.), y1 + self.px(34.), c1 - self.px(24.), self.px(20.)), L);
            y1 += h + gap;
        }

        // Column 2: matchups, then bans and duos.
        let mut y2 = y0;
        let opt = |l: &[(String, String, f32)]| l.iter().map(|x| (x.0.clone(), Some(x.2))).collect::<Vec<_>>();
        let mut sections: Vec<(&str, Vec<(String, Option<f32>)>)> = Vec::new();
        if let Some((id, _, wr)) = &v.lane_enemy { sections.push(("Face à", vec![(id.clone(), *wr)])); }
        if !v.picks.is_empty() { sections.push(("Bons choix", opt(&v.picks))); }
        sections.push(("Te contrent", opt(&v.hard)));
        sections.push(("Tu contres", opt(&v.easy)));
        sections.retain(|x| !x.1.is_empty());
        let size = self.px(30.);
        let h = self.px(14.) + sections.len() as i32 * (self.px(36.) + size + self.px(4.));
        self.card_bg(cc, rect(x2, y2, c2, h));
        let mut ry = y2 + self.px(10.);
        for (title, list) in &sections { ry += self.champ_row(cc, imgs, ver, &d, x2 + self.px(12.), ry, c2 - self.px(24.), title, list, size) + self.px(4.); }
        y2 += h + gap;
        let tiers = self.tiers_for(st, rank);
        let mut ours: Vec<u32> = v.allies.iter().map(|a| a.0).collect();
        if v.champ_key != 0 { ours.push(v.champ_key); }
        if let (false, Some(rows)) = (v.locked, &tiers) {
            let taken: Vec<u32> = ours.iter().chain(&v.enemies).copied().collect();
            let list: Vec<(String, Option<f32>)> = crate::draft::bans(rows, &role, &taken).iter().filter_map(|r| d.champ_by_key(r.key).map(|c| (c.id.clone(), Some(r.win)))).collect();
            if !list.is_empty() {
                let h = self.px(20.) + self.px(36.) + size;
                self.card_bg(cc, rect(x2, y2, c2, h));
                self.champ_row(cc, imgs, ver, &d, x2 + self.px(12.), y2 + self.px(10.), c2 - self.px(24.), "Bans conseillés", &list, size);
                y2 += h + gap;
            }
        }
        // Column 3: both compositions, then the player's pool.
        let mut y3 = y0;
        let (co, ct) = (crate::draft::analyze(&d, &ours), crate::draft::analyze(&d, &v.enemies));
        let notes = crate::draft::notes(&co, &ct);
        let tw = c3 - self.px(32.);
        let notes_h: i32 = notes.iter().map(|n| draw::measure(cc.dc, n, f.small, tw) + self.px(4.)).sum();
        let h = self.px(30.) + 2 * self.px(56.) + notes_h + self.px(6.);
        self.card_bg(cc, rect(x3, y3, c3, h));
        self.head(cc, "Compositions", rect(x3 + self.px(12.), y3 + self.px(9.), c3, self.px(15.)));
        let mut ry = y3 + self.px(28.);
        for (title, c, keys, color) in [("Ton équipe", &co, &ours, th().blue), ("Adversaires", &ct, &v.enemies, th().red)] {
            cc.text(title, f.bold, color, rect(x3 + self.px(12.), ry, self.px(100.), self.px(20.)), L);
            let mut ix = x3 + c3 - self.px(12.) - 5 * self.px(22.);
            for &k in keys.iter().take(5) { if let Some(ch) = d.champ_by_key(k) { pic(cc, imgs, ver, &Icon::Champ(ch.id.clone()), ix, ry, self.px(20.), 10. * s, 1.); } ix += self.px(22.); }
            let bw = (c3 - self.px(24.)) as f32;
            let by = (ry + self.px(25.)) as f32;
            cc.rrect((x3 + self.px(12.)) as f32, by, bw, 6. * s, 3. * s, 0xE07A5F, 1.);
            cc.rrect((x3 + self.px(12.)) as f32 + bw * (1. - c.magic), by, bw * c.magic, 6. * s, 3. * s, 0x6C8EF5, 1.);
            let eng = if c.engage.is_empty() { "aucun".to_string() } else { c.engage.join(", ") };
            cc.text(&format!("{:.0} % phys. · frontline {} · engage : {eng}", (1. - c.magic) * 100., c.frontline), f.small, th().muted, rect(x3 + self.px(12.), ry + self.px(34.), c3 - self.px(24.), self.px(18.)), L);
            ry += self.px(56.);
        }
        for n in &notes {
            let nh = draw::measure(cc.dc, n, f.small, tw);
            cc.text(n, f.small, th().ink, RECT { left: x3 + self.px(20.), top: ry, right: x3 + self.px(20.) + tw, bottom: ry + nh }, DT_LEFT | DT_WORDBREAK);
            cc.circle((x3 + self.px(13.)) as f32, (ry + self.px(8.)) as f32, 2. * s, th().teal, 1.);
            ry += nh + self.px(4.);
        }
        y3 += h + gap;
        if let Some(p) = &st.profile {
            let lane = v.lane_enemy.as_ref().and_then(|l| d.champs.get(&l.0).map(|c| c.key));
            let mut row = Vec::new();
            for id in crate::draft::pool(&d, &p.games, &st.settings.favorites) {
                let key = format!("{id}-{role}-{rank}");
                let wr = match (st.builds.get(&key), lane) {
                    (Some(b), Some(e)) => b.against(e).map(|m| m.win_rate),
                    (Some(b), None) => Some(b.win_rate),
                    (None, _) => { if !role.is_empty() { self.wants.push(Want::Build(id.clone(), role.to_lowercase(), rank.to_string())); } None }
                };
                row.push((id, wr));
            }
            if !row.is_empty() {
                let hh = self.px(20.) + self.px(36.) + size;
                self.card_bg(cc, rect(x3, y3, c3, hh));
                self.champ_row(cc, imgs, ver, &d, x3 + self.px(12.), y3 + self.px(10.), c3 - self.px(24.), if lane.is_some() { "Ta pool contre ton adversaire" } else { "Ta pool à ce poste" }, &row, size);
                y3 += hh + gap;
            }
        } else { self.wants.push(Want::Profile); }
        // Duos go under the pool, so the whole selection fits without scrolling under the tabs.
        let partner = match role.as_str() { "ADC" => "SUPPORT", "SUPPORT" => "ADC", "JUNGLE" => "MID", "MID" => "JUNGLE", "TOP" => "JUNGLE", _ => "" };
        if !v.champ_id.is_empty() && !partner.is_empty() {
            let key = format!("{}-{role}-{rank}", v.champ_id);
            match st.synergies.get(&key) {
                Some(list) => {
                    let ally = v.allies.iter().find(|a| crate::builds::opgg_position(&a.1).to_uppercase() == partner).map(|a| a.0);
                    let mut row: Vec<(String, Option<f32>)> = Vec::new();
                    let mut title = "Meilleurs duos".to_string();
                    if let Some(a) = ally { if let (Some(c), Some(sy)) = (d.champ_by_key(a), list.iter().find(|x| x.0 == a)) { row.push((c.id.clone(), Some(sy.3))); title = format!("Duos avec {}", c.name); } }
                    let mut best: Vec<&(u32, String, u32, f32)> = list.iter().filter(|x| x.1 == partner && x.2 >= 200 && Some(x.0) != ally).collect();
                    best.sort_by(|a, b| b.3.total_cmp(&a.3));
                    for x in best.into_iter().take(5 - row.len()) { if let Some(c) = d.champ_by_key(x.0) { row.push((c.id.clone(), Some(x.3))); } }
                    let h = self.px(20.) + self.px(36.) + size;
                    self.card_bg(cc, rect(x3, y3, c3, h));
                    self.champ_row(cc, imgs, ver, &d, x3 + self.px(12.), y3 + self.px(10.), c3 - self.px(24.), &title, &row, size);
                    y3 += h + gap;
                }
                None => self.wants.push(Want::Synergy(v.champ_id.clone(), role.to_lowercase(), rank.to_string())),
            }
        }

        y1.max(y2).max(y3)
    }

    /// Runes, spells, starting items, core build, boots and skill order, as a card at (x, y); returns its bottom.
    fn build_block(&mut self, cc: &mut Canvas, d: &Data, b: &Build, page: usize, imgs: &mut Images, ver: &str, x: i32, y: i32, w: i32) -> i32 {
        let f = self.f;
        let s = self.scale;
        let lw = self.px(96.);
        let mut rows: Vec<(&str, Vec<Icon>, i32, bool, String)> = Vec::new();
        if let Some(r) = b.rune_pages.get(page).map(|p| &p.0).or(b.runes.as_ref()) {
            let key = r.perks.first().copied().unwrap_or(r.primary);
            let icons = [key, r.sub].iter().filter_map(|id| d.rune_icons.get(id)).map(|p| Icon::Rune(p.clone())).collect();
            rows.push(("Runes", icons, self.px(34.), false, format!("{} · {}", d.rune_name(key), d.rune_name(r.sub))));
        }
        rows.push(("Sorts", b.spells.iter().filter_map(|s| d.spell_ids.get(s)).map(|s| Icon::Spell(s.clone())).collect(), self.px(30.), false, b.spells.iter().map(|&s| d.spell_name(s)).collect::<Vec<_>>().join(" + ")));
        rows.push(("Départ", b.starters.iter().map(|&i| Icon::Item(i)).collect(), self.px(30.), false, String::new()));
        rows.push(("Build", b.core.iter().map(|&i| Icon::Item(i)).collect(), self.px(40.), true, String::new()));
        rows.push(("Bottes", b.boots.iter().map(|&i| Icon::Item(i)).collect(), self.px(30.), false, b.boots.map(|i| d.item_name(i)).unwrap_or_default()));
        let total: i32 = rows.iter().filter(|r| !r.1.is_empty()).map(|r| r.2 + self.px(12.)).sum::<i32>() + self.px(28.) + if b.max_order.is_empty() { 0 } else { self.px(40.) };
        self.card_bg(cc, rect(x, y, w, total));
        let mut ry = y + self.px(16.);
        for (name, icons, size, arrows, text) in rows {
            if icons.is_empty() { continue; }
            cc.text(name, f.small, th().muted, rect(x + self.px(16.), ry, lw, size), L);
            let mut ix = x + self.px(16.) + lw;
            for (i, ic) in icons.iter().enumerate() {
                if i > 0 && arrows { cc.text("›", f.bold, th().muted, rect(ix, ry, self.px(14.), size), C); ix += self.px(14.); }
                let round = if matches!(ic, Icon::Rune(_)) { size as f32 / 2. } else { 7. * s };
                pic(cc, imgs, ver, ic, ix, ry, size, round, 1.);
                ix += size + self.px(5.);
            }
            if !text.is_empty() { cc.text(&text, f.small, th().ink, RECT { left: ix + self.px(6.), top: ry, right: x + w - self.px(12.), bottom: ry + size }, L); }
            ry += size + self.px(12.);
        }
        if !b.max_order.is_empty() {
            let hh = self.px(28.);
            cc.text("Ordre", f.small, th().muted, rect(x + self.px(16.), ry, lw, hh), L);
            let mut ix = x + self.px(16.) + lw;
            for (i, k) in b.max_order.iter().enumerate() {
                if i > 0 { cc.text("›", f.bold, th().muted, rect(ix, ry, self.px(14.), hh), C); ix += self.px(14.); }
                cc.rrect(ix as f32, ry as f32, hh as f32, hh as f32, 7. * s, th().ink, BUTTON_A);
                cc.text(k, f.bold, th().ink, rect(ix, ry, hh, hh), C);
                ix += hh + self.px(5.);
            }
            cc.text("R dès que possible", f.small, th().muted, RECT { left: ix + self.px(6.), top: ry, right: x + w - self.px(12.), bottom: ry + hh }, L);
        }
        y + total
    }

    // ---------- Champions ----------

    fn tiers_for(&mut self, st: &State, rank: &str) -> Option<Vec<TierRow>> {
        let t = st.tiers.get(rank).cloned();
        if t.is_none() { self.wants.push(Want::Tiers(rank.to_string())); }
        t
    }

    fn champions(&mut self, cc: &mut Canvas, st: &State, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let Some(d) = st.data.clone() else { return top };
        if let Some(key) = self.champ { if let Some(c) = d.champ_by_key(key).cloned() { return self.champ_detail(cc, st, &d, &c, imgs, ver, top); } }
        let f = self.f;
        let rank = RANKS[self.rank_index(st)].1;
        let tiers = self.tiers_for(st, rank);
        let mut x = 0;
        for (i, (name, _)) in ROLES.iter().enumerate() { x += self.chip(cc, x, top + self.px(3.), name, self.role == i, Act::Role(i)); }
        let q = fold(&self.query);
        let role = ROLES[self.role].1;
        let mut list: Vec<&crate::data::Champ> = d.champs.values().filter(|c| q.is_empty() || matches(&c.name, &q).is_some() || fold(&c.id).contains(&q))
            .filter(|c| role.is_empty() || tiers.as_ref().map(|t| t.iter().any(|r| r.key == c.key && r.position == role)).unwrap_or(true)).collect();
        let fav = |c: &crate::data::Champ| st.settings.favorites.contains(&c.id);
        list.sort_by(|a, b| fav(b).cmp(&fav(a)).then(a.name.cmp(&b.name)));
        let (cell_w, cell_h, face) = (self.px(88.), self.px(98.), self.px(64.));
        let cols = (cc.w / cell_w).max(1);
        let y0 = top + self.px(50.);
        if list.is_empty() { cc.text("Aucun champion ne correspond.", f.body, th().muted, rect(0, y0, cc.w, self.px(30.)), L); }
        for (i, c) in list.iter().enumerate() {
            let (gx, gy) = ((i as i32 % cols) * cell_w, y0 + (i as i32 / cols) * cell_h);
            if gy + cell_h < 0 || gy > cc.h { continue; }
            let fx = gx + (cell_w - face) / 2;
            pic(cc, imgs, ver, &Icon::Champ(c.id.clone()), fx, gy, face, 12. * self.scale, 1.);
            cc.text(&c.name, f.small, th().ink, rect(gx, gy + face + self.px(4.), cell_w, self.px(18.)), C);
            if fav(c) { cc.circle((fx + face - self.px(4.)) as f32, (gy + self.px(4.)) as f32, 9. * self.scale, th().bg, 1.); cc.text("★", f.small, th().gold, rect(fx + face - self.px(13.), gy - self.px(5.), self.px(18.), self.px(18.)), C); }
            self.hc(rect(gx, gy, cell_w, cell_h), Act::Champ(c.key));
        }
        y0 + ((list.len() as i32 + cols - 1) / cols) * cell_h
    }

    fn champ_detail(&mut self, cc: &mut Canvas, st: &State, d: &Data, c: &crate::data::Champ, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let f = self.f;
        let s = self.scale;
        let rank = RANKS[self.rank_index(st)].1;
        let detail = st.details.get(&c.id).cloned();
        if detail.is_none() { self.wants.push(Want::Detail(c.id.clone())); }
        let tiers = self.tiers_for(st, rank);
        // The roles this champion is played in, most played first.
        let mut roles: Vec<TierRow> = tiers.as_ref().map(|t| t.iter().filter(|r| r.key == c.key).cloned().collect()).unwrap_or_default();
        roles.sort_by(|a, b| b.games.cmp(&a.games));
        let role = self.champ_role.filter(|r| roles.iter().any(|x| x.position == *r)).map(str::to_string).or_else(|| roles.first().map(|r| r.position.clone())).unwrap_or_default();
        // Builds from the tier chosen in the settings (Emerald+ by default).
        let bt = crate::builds::build_tier(st.settings.build_rank, &st.tier);
        let key = format!("{}-{}-{}", c.id, role, bt);
        let build = st.builds.get(&key).cloned();
        if build.is_none() && !role.is_empty() { self.wants.push(Want::Build(c.id.clone(), role.to_lowercase(), bt.clone())); }
        let lola = st.builds.get(&format!("{}-{}-lola", c.id, role)).cloned();
        if lola.is_none() && !role.is_empty() { self.wants.push(Want::Lola(c.id.clone(), role.to_lowercase())); }

        let back = rect(0, top, self.px(170.), self.px(28.));
        cc.text("‹  Tous les champions", f.bold, th().teal, back, L);
        self.hc(back, Act::Back);
        let mut y = top + self.px(36.);
        let head = self.px(118.);
        self.card_bg(cc, rect(0, y, cc.w, head));
        pic(cc, imgs, ver, &Icon::Champ(c.id.clone()), self.px(18.), y + self.px(16.), self.px(86.), 16. * s, 1.);
        cc.text(&c.name, f.huge, th().ink, rect(self.px(120.), y + self.px(16.), self.px(400.), self.px(32.)), L);
        let sub = [detail.as_ref().map(|d| d.title.clone()).unwrap_or_default(), c.tags.iter().map(|t| class_fr(t)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
        cc.text(&sub, f.body, th().muted, rect(self.px(120.), y + self.px(48.), self.px(520.), self.px(20.)), L);
        if let Some(r) = roles.iter().find(|r| r.position == role) {
            let (lab, col) = tier_badge(r.tier);
            cc.rrect(self.px(120.) as f32, (y + self.px(78.)) as f32, self.px(34.) as f32, self.px(24.) as f32, 6. * s, col, 1.);
            cc.text(lab, f.bold, ink_on(col), rect(self.px(120.), y + self.px(78.), self.px(34.), self.px(24.)), C);
            cc.text(&format!("{} · {} de victoires · {} choisi · {} banni · {}", role_label(&r.position), pct(r.win), pct(r.pick), pct(r.ban), RANKS[self.rank_index(st)].0), f.small, th().ink, rect(self.px(162.), y + self.px(78.), cc.w - self.px(170.), self.px(24.)), L);
        }
        // Favorite toggle, under the role chips.
        let is_fav = st.settings.favorites.contains(&c.id);
        let fr = rect(cc.w - self.px(196.), y + self.px(70.), self.px(180.), self.px(32.));
        cc.rrect(fr.left as f32, fr.top as f32, self.px(180.) as f32, self.px(32.) as f32, 99., if is_fav { th().teal } else { th().ink }, if is_fav { TINT_A } else { BUTTON_A });
        cc.text(if is_fav { "★  Dans tes favoris" } else { "☆  Ajouter aux favoris" }, f.bold, if is_fav { th().gold } else { th().ink }, fr, C);
        self.hc(fr, Act::Fav(c.key));
        // Role chips for this champion, on the right of the header.
        let mut rx = cc.w - self.px(16.);
        for r in roles.iter().rev() {
            let i = ROLES.iter().position(|x| x.1 == r.position).unwrap_or(0);
            let label = ROLES[i].0;
            let w = draw::text_width(cc.dc, label, f.small) + self.px(22.);
            rx -= w + self.px(6.);
            self.chip(cc, rx, y + self.px(18.), label, r.position == role, Act::ChampRole(i));
        }
        y += head + self.px(12.);

        // Left: abilities. Right: build and matchups.
        let lw = cc.w * 52 / 100;
        let mut ly = y;
        if let Some(det) = &detail {
            let text_w = lw - self.px(96.);
            let heights: Vec<i32> = det.abilities.iter().map(|a| draw::measure(cc.dc, &a.desc, f.small, text_w) + self.px(30.)).collect();
            let total = heights.iter().map(|h| h.max(&self.px(56.)) + self.px(12.)).sum::<i32>() + self.px(40.);
            self.card_bg(cc, rect(0, ly, lw, total));
            self.head(cc, "Compétences", rect(self.px(16.), ly + self.px(12.), lw, self.px(16.)));
            let mut ay = ly + self.px(36.);
            for (a, h) in det.abilities.iter().zip(&heights) {
                let icon = if a.key == "P" { Icon::Passive(a.image.clone()) } else { Icon::Spell(a.image.clone()) };
                pic(cc, imgs, ver, &icon, self.px(16.), ay, self.px(48.), 9. * s, 1.);
                cc.rrect((self.px(16.) + self.px(34.)) as f32, (ay + self.px(34.)) as f32, self.px(18.) as f32, self.px(18.) as f32, 4. * s, 0x0B0D18, 1.);
                cc.text(a.key, f.tiny, 0xFFFFFF, rect(self.px(50.), ay + self.px(34.), self.px(18.), self.px(18.)), C);
                let tx = self.px(78.);
                cc.text(&a.name, f.bold, th().ink, rect(tx, ay, text_w - self.px(140.), self.px(20.)), L);
                if !a.cooldown.is_empty() && a.cooldown != "0" { cc.text(&format!("Délai {} s", a.cooldown.replace('.', ",")), f.small, th().muted, RECT { left: lw - self.px(170.), top: ay, right: lw - self.px(16.), bottom: ay + self.px(20.) }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER); }
                cc.text(&a.desc, f.small, th().muted, RECT { left: tx, top: ay + self.px(24.), right: tx + text_w, bottom: ay + *h }, DT_LEFT | DT_WORDBREAK);
                ay += (*h).max(self.px(56.)) + self.px(12.);
            }
            ly += total;
        } else {
            self.card_bg(cc, rect(0, ly, lw, self.px(60.)));
            cc.text("Chargement des compétences…", f.small, th().muted, rect(self.px(16.), ly, lw, self.px(60.)), L);
            ly += self.px(60.);
        }
        let rx0 = lw + self.px(12.);
        let rw = cc.w - rx0;
        let mut ry = y;
        match &build {
            Some(b) => {
                ry = self.build_block(cc, d, b, 0, imgs, ver, rx0, ry, rw) + self.px(12.);
                // The second source, side by side: same core build or not, and its win rate.
                if let Some(l) = &lola {
                    let lh = self.px(64.);
                    self.card_bg(cc, rect(rx0, ry, rw, lh));
                    self.head(cc, "Lolalytics", rect(rx0 + self.px(16.), ry + self.px(8.), rw, self.px(18.)));
                    let mut ix = rx0 + self.px(16.);
                    for (k, &it) in l.core.iter().enumerate() {
                        if k > 0 { cc.text("›", f.small, th().muted, rect(ix, ry + self.px(32.), self.px(10.), self.px(24.)), C); ix += self.px(10.); }
                        pic(cc, imgs, ver, &Icon::Item(it), ix, ry + self.px(32.), self.px(24.), 5. * s, 1.);
                        ix += self.px(28.);
                    }
                    let same = if l.core == b.core { "même build qu'OP.GG" } else { "build différent d'OP.GG" };
                    cc.text(&format!("{} · {same}", pct(l.win_rate)), f.small, th().muted, rect(ix + self.px(8.), ry + self.px(32.), rx0 + rw - ix - self.px(20.), self.px(24.)), L);
                    ry += lh + self.px(12.);
                }
                self.share = Some(crate::draft::share_text(d, &c.name, role_label(&role), RANKS[self.rank_index(st)].0, b));
                let rel = b.reliable();
                let lists = [("Te contrent", rel.iter().take(5).cloned().collect::<Vec<_>>()), ("Tu contres", rel.iter().rev().take(5).cloned().collect())];
                let mh = self.px(28.) + 2 * self.px(92.);
                self.card_bg(cc, rect(rx0, ry, rw, mh));
                let mut my = ry + self.px(14.);
                for (title, list) in lists {
                    cc.text(title, f.tiny, th().muted, rect(rx0 + self.px(16.), my, rw, self.px(16.)), L);
                    let mut x = rx0 + self.px(16.);
                    for m in list {
                        let Some(mc) = d.champ_by_key(m.key) else { continue };
                        if x + self.px(64.) > rx0 + rw { break; }
                        pic(cc, imgs, ver, &Icon::Champ(mc.id.clone()), x + self.px(10.), my + self.px(20.), self.px(40.), 20. * s, 1.);
                        cc.text(&pct(m.win_rate), f.tiny, wr_color(m.win_rate), rect(x, my + self.px(62.), self.px(60.), self.px(14.)), C);
                        cc.text(&mc.name, f.tiny, th().muted, rect(x - self.px(6.), my + self.px(74.), self.px(72.), self.px(14.)), C);
                        self.hc(rect(x, my + self.px(20.), self.px(60.), self.px(68.)), Act::Champ(m.key));
                        x += self.px(72.);
                    }
                    my += self.px(92.);
                }
                ry += mh;
            }
            None => {
                self.card_bg(cc, rect(rx0, ry, rw, self.px(60.)));
                cc.text(if role.is_empty() { "Chargement des statistiques…" } else { "Chargement du build…" }, f.small, th().muted, rect(rx0 + self.px(16.), ry, rw, self.px(60.)), L);
                ry += self.px(60.);
            }
        }
        let mut y = ly.max(ry) + self.px(4.);
        // Arena: items and the augments that win most, by rarity.
        match st.arena.get(&c.key) {
            Some(a) => {
                let size = self.px(32.);
                let rows = a.augments.iter().filter(|g| !g.1.is_empty()).count() as i32;
                let h = self.px(96.) + rows * (size + self.px(30.));
                self.card_bg(cc, rect(0, y, cc.w, h));
                self.head(cc, "Arena : objets et augments", rect(self.px(16.), y + self.px(12.), cc.w, self.px(18.)));
                let mut ix = self.px(16.);
                for &i in a.items.iter().chain(a.boots.iter()).chain(a.prism.iter()) { pic(cc, imgs, ver, &Icon::Item(i), ix, y + self.px(40.), size, 6. * s, 1.); ix += size + self.px(6.); }
                let mut gy = y + self.px(40.) + size + self.px(14.);
                for (rarity, list) in a.augments.iter().filter(|g| !g.1.is_empty()) {
                    let label = match rarity { 1 => "Argent", 4 => "Or", 8 => "Prismatique", _ => "Augments" };
                    cc.text(label, f.small, th().muted, rect(self.px(16.), gy, self.px(90.), size), L);
                    let cw = (cc.w - self.px(120.)) / 4;
                    for (k, (aug, wr)) in list.iter().enumerate() {
                        let ax = self.px(110.) + k as i32 * cw;
                        if !aug.icon.is_empty() { pic(cc, imgs, ver, &Icon::Url(aug.icon.clone()), ax, gy, size, 6. * s, 1.); }
                        cc.text(&aug.name, f.small, th().ink, rect(ax + size + self.px(8.), gy, cw - size - self.px(12.), self.px(18.)), L);
                        cc.text(&format!("{} de victoires", pct(*wr)), f.tiny, wr_color(*wr), rect(ax + size + self.px(8.), gy + self.px(16.), cw - size - self.px(12.), self.px(16.)), L);
                    }
                    gy += size + self.px(30.);
                }
                y += h;
            }
            None => self.wants.push(Want::Arena(c.key)),
        }
        y + self.px(8.)
    }

    // ---------- Tier list ----------

    fn tiers(&mut self, cc: &mut Canvas, st: &State, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let Some(d) = st.data.clone() else { return top };
        let f = self.f;
        let s = self.scale;
        let mut x = 0;
        for i in 1..ROLES.len() { x += self.chip(cc, x, top, ROLES[i].0, self.tier_role == i, Act::Role(i)); }
        // ARAM: its own list, all ranks together (one more chip after the roles).
        let aram = self.tier_role == ROLES.len();
        x += self.px(10.);
        self.chip(cc, x, top, "ARAM", aram, Act::Role(ROLES.len()));
        let ri = self.rank_index(st);
        let mut x = 0;
        if !aram { for (i, (name, _)) in RANKS.iter().enumerate() { x += self.chip(cc, x, top + self.px(36.), name, ri == i, Act::Rank(i)); } }
        let mut y = top + if aram { self.px(44.) } else { self.px(80.) };
        let Some(rows) = self.tiers_for(st, if aram { "aram" } else { RANKS[ri].1 }) else {
            cc.text("Chargement de la tier list…", f.body, th().muted, rect(0, y, cc.w, self.px(30.)), L);
            return y + self.px(30.);
        };
        let role = if aram { "ARAM" } else { ROLES[self.tier_role].1 };
        let mut rows: Vec<&TierRow> = rows.iter().filter(|r| r.position == role).collect();
        rows.sort_by_key(|r| r.rank);
        // Columns: rank, tier, champion, win, pick, ban, games.
        let cols = [0, self.px(44.), self.px(96.), cc.w - self.px(400.), cc.w - self.px(300.), cc.w - self.px(200.), cc.w - self.px(100.)];
        for (i, h) in ["#", "Tier", "Champion", "Victoires", "Choisi", "Banni", "Parties"].iter().enumerate() {
            cc.text(h, f.tiny, th().muted, rect(cols[i] + self.px(8.), y, self.px(100.), self.px(20.)), L);
        }
        y += self.px(24.);
        let rh = self.px(46.);
        for (n, r) in rows.iter().enumerate() {
            if y + rh >= 0 && y <= cc.h {
                if n % 2 == 0 { cc.rrect(0., y as f32, cc.w as f32, rh as f32, 8. * s, if dark() { NIGHT_CARD } else { th().card }, pick(CARD_A)); }
                cc.text(&(n + 1).to_string(), f.bold, th().muted, rect(cols[0] + self.px(8.), y, self.px(36.), rh), L);
                let (lab, col) = tier_badge(r.tier);
                cc.rrect((cols[1] + self.px(6.)) as f32, (y + self.px(11.)) as f32, self.px(34.) as f32, self.px(24.) as f32, 6. * s, col, 1.);
                cc.text(lab, f.bold, ink_on(col), rect(cols[1] + self.px(6.), y + self.px(11.), self.px(34.), self.px(24.)), C);
                if let Some(c) = d.champ_by_key(r.key) {
                    pic(cc, imgs, ver, &Icon::Champ(c.id.clone()), cols[2] + self.px(8.), y + self.px(5.), self.px(36.), 8. * s, 1.);
                    cc.text(&c.name, f.bold, th().ink, rect(cols[2] + self.px(54.), y, self.px(200.), rh), L);
                }
                cc.text(&pct(r.win), f.bold, wr_color(r.win), rect(cols[3] + self.px(8.), y, self.px(90.), rh), L);
                cc.text(&pct(r.pick), f.body, th().ink, rect(cols[4] + self.px(8.), y, self.px(90.), rh), L);
                cc.text(&if aram { "—".to_string() } else { pct(r.ban) }, f.body, th().ink, rect(cols[5] + self.px(8.), y, self.px(90.), rh), L);
                cc.text(&thousands(r.games), f.small, th().muted, rect(cols[6] + self.px(8.), y, self.px(90.), rh), L);
                self.hc(rect(0, y, cc.w, rh), Act::Champ(r.key));
            }
            y += rh;
        }
        y + self.px(8.)
    }

    // ---------- Items ----------

    fn items(&mut self, cc: &mut Canvas, st: &State, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let Some(d) = st.data.clone() else { return top };
        let f = self.f;
        let s = self.scale;
        let mut x = 0;
        for (i, name) in CATS.iter().enumerate() { x += self.chip(cc, x, top + self.px(3.), name, self.cat == i, Act::Cat(i)); }
        let q = fold(&self.query);
        let cat = |it: &crate::data::Item| -> usize {
            if it.tags.iter().any(|t| t == "Boots") { 2 } else if it.into.is_empty() && it.gold >= 2000 { 1 } else if !it.into.is_empty() { 3 } else { 4 }
        };
        let mut list: Vec<(u32, &crate::data::Item)> = d.items.iter().filter(|(_, it)| it.shop).map(|(k, it)| (*k, it))
            .filter(|(_, it)| self.cat == 0 || cat(it) == self.cat).filter(|(_, it)| q.is_empty() || matches(&it.name, &q).is_some()).collect();
        list.sort_by(|a, b| cat(a.1).cmp(&cat(b.1)).then(b.1.gold.cmp(&a.1.gold)).then(a.1.name.cmp(&b.1.name)));
        let side = self.px(320.);
        let gw = cc.w - side - self.px(16.);
        let (cell_w, cell_h, icon) = (self.px(66.), self.px(78.), self.px(48.));
        let cols = (gw / cell_w).max(1);
        let mut y0 = top + self.px(50.);
        if self.compare.len() == 2 {
            let (a, b) = (self.compare[0], self.compare[1]);
            let tw = (cc.w - self.px(48.)) / 2;
            let hs: Vec<i32> = [a, b].iter().map(|i| draw::measure(cc.dc, &d.items.get(i).map(|x| x.desc.clone()).unwrap_or_default(), f.small, tw - self.px(16.))).collect();
            let h = self.px(108.) + hs[0].max(hs[1]);
            self.card_bg(cc, rect(0, y0, cc.w, h));
            self.head(cc, "Comparaison", rect(self.px(16.), y0 + self.px(12.), cc.w, self.px(16.)));
            let close = rect(cc.w - self.px(120.), y0 + self.px(6.), self.px(104.), self.px(26.));
            cc.text("✕  Fermer", f.small, th().muted, close, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            self.hc(close, Act::Compare(0));
            for (k, &id) in [a, b].iter().enumerate() {
                let Some(it) = d.items.get(&id) else { continue };
                let x = self.px(16.) + k as i32 * (tw + self.px(16.));
                pic(cc, imgs, ver, &Icon::Item(id), x, y0 + self.px(36.), self.px(48.), 8. * s, 1.);
                cc.text(&it.name, f.bold, th().ink, rect(x + self.px(58.), y0 + self.px(36.), tw - self.px(60.), self.px(22.)), L);
                let other = d.items.get(&[a, b][1 - k]).map(|o| o.gold).unwrap_or(it.gold);
                let diff = it.gold as i64 - other as i64;
                cc.text(&format!("{} po{}", thousands(it.gold), if diff > 0 { format!(" (+{diff})") } else { String::new() }), f.small, th().gold, rect(x + self.px(58.), y0 + self.px(60.), tw - self.px(60.), self.px(20.)), L);
                cc.text(&it.desc, f.small, th().muted, RECT { left: x, top: y0 + self.px(94.), right: x + tw - self.px(16.), bottom: y0 + h - self.px(8.) }, DT_LEFT | DT_WORDBREAK);
            }
            y0 += h + self.px(12.);
        }
        let sel = self.item.filter(|i| d.items.contains_key(i)).or(list.first().map(|x| x.0));
        for (i, (id, it)) in list.iter().enumerate() {
            let (gx, gy) = ((i as i32 % cols) * cell_w, y0 + (i as i32 / cols) * cell_h);
            if gy + cell_h < 0 || gy > cc.h { continue; }
            if Some(*id) == sel { cc.rrect((gx + self.px(2.)) as f32, (gy - self.px(4.)) as f32, (cell_w - self.px(4.)) as f32, (cell_h - self.px(2.)) as f32, 10. * s, th().teal, TINT_A); }
            pic(cc, imgs, ver, &Icon::Item(*id), gx + (cell_w - icon) / 2, gy, icon, 8. * s, 1.);
            cc.text(&thousands(it.gold), f.bold, th().label, rect(gx, gy + icon + self.px(3.), cell_w, self.px(16.)), C);
            self.hc(rect(gx, gy, cell_w, cell_h), Act::Item(*id));
        }
        let grid_end = y0 + ((list.len() as i32 + cols - 1) / cols) * cell_h;
        // Detail of the selected item, beside the grid.
        let mut end = grid_end;
        if let Some(id) = sel {
            let it = &d.items[&id];
            let dx = cc.w - side;
            let tw = side - self.px(32.);
            let text_h = draw::measure(cc.dc, &it.desc, f.small, tw);
            let parts = |ids: &[u32]| ids.iter().filter(|i| d.items.get(i).map(|x| x.shop).unwrap_or(false)).copied().collect::<Vec<u32>>();
            let (from, into) = (parts(&it.from), parts(&it.into));
            let h = self.px(110.) + if from.is_empty() { 0 } else { self.px(66.) } + if into.is_empty() { 0 } else { self.px(66.) } + text_h + self.px(16.);
            let dy = y0;
            self.card_bg(cc, rect(dx, dy, side, h));
            pic(cc, imgs, ver, &Icon::Item(id), dx + self.px(16.), dy + self.px(16.), self.px(60.), 10. * s, 1.);
            cc.text(&it.name, f.bold, th().ink, RECT { left: dx + self.px(88.), top: dy + self.px(16.), right: dx + side - self.px(12.), bottom: dy + self.px(56.) }, DT_LEFT | DT_WORDBREAK);
            cc.text(&format!("{} po", thousands(it.gold)), f.bold, th().gold, rect(dx + self.px(88.), dy + self.px(56.), self.px(120.), self.px(20.)), L);
            let cmp = rect(dx + side - self.px(112.), dy + self.px(52.), self.px(96.), self.px(28.));
            let picked = self.compare.contains(&id);
            cc.rrect(cmp.left as f32, cmp.top as f32, self.px(96.) as f32, self.px(28.) as f32, 99., if picked { th().teal } else { th().ink }, if picked { TINT_A } else { BUTTON_A });
            cc.text(if picked { "Comparé" } else { "Comparer" }, f.small, if picked { th().teal } else { th().ink }, cmp, C);
            self.hc(cmp, Act::Compare(id));
            let mut yy = dy + self.px(96.);
            for (title, ids) in [("Composé de", &from), ("Mène à", &into)] {
                if ids.is_empty() { continue; }
                cc.text(title, f.tiny, th().muted, rect(dx + self.px(16.), yy, side, self.px(16.)), L);
                let mut ix = dx + self.px(16.);
                for &c in ids.iter().take(8) {
                    pic(cc, imgs, ver, &Icon::Item(c), ix, yy + self.px(20.), self.px(34.), 6. * s, 1.);
                    self.hc(rect(ix, yy + self.px(20.), self.px(34.), self.px(34.)), Act::Item(c));
                    ix += self.px(38.);
                }
                yy += self.px(66.);
            }
            cc.text(&it.desc, f.small, th().muted, RECT { left: dx + self.px(16.), top: yy, right: dx + side - self.px(16.), bottom: yy + text_h + self.px(4.) }, DT_LEFT | DT_WORDBREAK);
            end = end.max(dy + h);
        }
        end + self.px(8.)
    }

    // ---------- Profile ----------

    /// The player's own profile, or a friend's (`friend`): ranks, LP curve, benchmarks, week, champions, history.
    fn profile(&mut self, cc: &mut Canvas, st: &State, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let f = self.f;
        let Some(p) = st.profile.clone() else {
            self.wants.push(Want::Profile);
            self.card_bg(cc, rect(0, top, cc.w, self.px(90.)));
            let t = if st.loading.contains("profile") { "Lecture de ton profil dans le client…" } else { "Ouvre le client League of Legends : ton rang, tes stats et tes dernières parties apparaîtront ici." };
            cc.text(t, f.body, th().muted, RECT { left: self.px(20.), top, right: cc.w - self.px(20.), bottom: top + self.px(90.) }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            return top + self.px(100.);
        };
        self.profile_of(cc, st, &p, true, imgs, ver, top)
    }

    /// A queue's rank: its medal, tier and LP, the record, and how far the next division is.
    #[allow(clippy::too_many_arguments)]
    fn rank_line(&self, cc: &mut Canvas, imgs: &mut Images, ver: &str, r: &crate::library::RankLine, own: bool, x: i32, y: i32, w: i32, ink: u32, soft: u32, on_art: bool) {
        let (f, s) = (self.f, self.scale);
        let medal = if r.tier.is_empty() { 0 } else { self.px(64.) };
        if medal > 0 {
            // OP.GG's medals have wide clear margins: drawn larger than their place, the medal itself fills it.
            let size = self.px(84.);
            if let Some(im) = imgs.get(&Icon::Url(format!("https://opgg-static.akamaized.net/images/medals_new/{}.png", r.tier.to_lowercase())), ver, size) { cc.image(x - self.px(12.), y - self.px(4.), im, 0., 1.); }
        }
        let (tx, tw) = (x + medal, w - medal - self.px(6.));
        cc.text(&r.queue, f.tiny, soft, rect(tx, y, tw, self.px(16.)), L);
        if r.tier.is_empty() { cc.text("Non classé", f.bold, soft, rect(tx, y + self.px(18.), tw, self.px(22.)), L); return; }
        // Iron and bronze are too dark for the shaded art.
        let col = if on_art { draw::lerp(tier_raw(&r.tier), 0xFFFFFF, 0.5) } else { tier_color(&r.tier) };
        cc.text(&format!("{} {} · {} LP", tier_fr(&r.tier), r.division, r.lp).replace("  ", " "), f.bold, col, rect(tx, y + self.px(16.), tw, self.px(22.)), L);
        let games = r.wins + r.losses;
        // The client hides other players' losses: no win rate from a zero that is not one.
        let line = if !own && r.losses == 0 { format!("{} V", r.wins) } else { format!("{} V / {} D · {}", r.wins, r.losses, if games > 0 { pct(r.wins as f32 / games as f32) } else { "-".into() }) };
        cc.text(&line, f.small, ink, rect(tx, y + self.px(37.), tw, self.px(18.)), L);
        // LP on the way to the next division; Master and above have none.
        if !r.division.is_empty() {
            cc.rrect(tx as f32, (y + self.px(59.)) as f32, tw as f32, 4. * s, 2. * s, ink, 0.18);
            cc.rrect(tx as f32, (y + self.px(59.)) as f32, (tw as f32 * r.lp as f32 / 100.).clamp(4. * s, tw as f32), 4. * s, 2. * s, col, 1.);
        }
        if let Some((t, d)) = &r.best { cc.text(&format!("Record : {} {d}", tier_fr(t)), f.tiny, soft, rect(tx, y + self.px(64.), tw, self.px(16.)), L); }
    }

    /// The figures of a set of games in tiles: value, name, and the rank's benchmark or a detail under it. Returns the height used.
    fn figures(&mut self, cc: &mut Canvas, st: &State, games: &[&crate::library::GameRow], tier: &str, title: &str, y: i32) -> i32 {
        let f = self.f;
        let fr = |x: f32| format!("{x:.1}").replace('.', ",");
        let (n, wr, kda, cs, deaths, vision) = crate::recap::averages(games);
        if n == 0 { return 0; }
        let b = crate::recap::bench(tier);
        let (nf, mins) = (n as f32, games.iter().map(|g| g.duration as f32 / 60.).sum::<f32>().max(1.));
        let per_min = |v: fn(&crate::library::GameRow) -> u32| games.iter().map(|g| v(g)).sum::<u32>() as f32 / mins;
        let avg = |v: fn(&crate::library::GameRow) -> u32| games.iter().map(|g| v(g)).sum::<u32>() as f32 / nf;
        let shares: Vec<(f32, f32)> = games.iter().filter_map(|g| crate::insights::share(g, st.game_details.get(&g.id)?)).collect();
        let mean = |k: fn(&(f32, f32)) -> f32| if shares.is_empty() { "…".to_string() } else { format!("{:.0} %", shares.iter().map(k).sum::<f32>() * 100. / shares.len() as f32) };
        // CS says nothing about a support or a jungler.
        let owned: Vec<crate::library::GameRow> = games.iter().map(|g| (*g).clone()).collect();
        let farms = !matches!(crate::insights::roles(&owned).first().map(|r| r.0), Some("Support" | "Jungle"));
        let vs = |ok: bool| if ok { th().green } else { th().red };
        let mark = |v: f32| format!("repère {}", fr(v));
        let wins = games.iter().filter(|g| g.win).count();
        let multis = games.iter().fold([0u32; 4], |t, g| [0, 1, 2, 3].map(|i| t[i] + g.multis[i]));
        let best = ["penta", "quadra", "triple", "double"].iter().zip(multis.iter().rev()).find(|x| *x.1 > 0).map(|(name, k)| format!("{k} {name}{}", if *k > 1 { "s" } else { "" })).unwrap_or_else(|| "-".into());
        let bloods = games.iter().filter(|g| g.first_blood).count();
        let tiles: [(&str, String, u32, String); 12] = [
            ("Victoires", pct(wr), wr_color(wr), format!("{wins} V / {} D", n - wins)),
            ("KDA", format!("{kda:.2}").replace('.', ","), vs(kda >= b.kda), format!("{} / {} / {}", fr(avg(|g| g.k)), fr(deaths), fr(avg(|g| g.a)))),
            ("CS/min", fr(cs), if farms { vs(cs >= b.cs_min) } else { th().ink }, if farms { mark(b.cs_min) } else { format!("{:.0} par partie", avg(|g| g.cs)) }),
            ("Participation", mean(|x| x.0), th().ink, "kills de l'équipe".into()),
            ("Dégâts/min", thousands(per_min(|g| g.dmg) as u32), th().ink, format!("{} de l'équipe", mean(|x| x.1))),
            ("Or/min", thousands(per_min(|g| g.gold) as u32), th().ink, format!("{} par partie", thousands(avg(|g| g.gold) as u32))),
            ("Vision/min", format!("{vision:.2}").replace('.', ","), vs(vision >= b.vision_min), mark(b.vision_min)),
            ("Morts/partie", fr(deaths), vs(deaths <= b.deaths), mark(b.deaths)),
            ("Dégâts subis/min", thousands(per_min(|g| g.taken) as u32), th().ink, format!("{} aux objectifs", thousands(avg(|g| g.objectives) as u32))),
            ("Balises/partie", fr(avg(|g| g.wards)), th().ink, format!("{} de contrôle", fr(avg(|g| g.pinks)))),
            ("Meilleur multikill", best, th().ink, format!("{} doubles, {} triples", multis[0], multis[1])),
            ("Premier sang", format!("{bloods}"), th().ink, format!("{:.0} % des parties", bloods as f32 * 100. / nf)),
        ];
        let (cols, th_) = (6, self.px(74.));
        let h = self.px(44.) + 2 * th_;
        self.card_bg(cc, rect(0, y, cc.w, h));
        self.head(cc, title, rect(self.px(18.), y + self.px(12.), cc.w / 2, self.px(18.)));
        cc.text(&format!("{:.0} min en moyenne · {:.0} h de jeu", mins / nf, mins / 60.), f.small, th().muted, RECT { left: cc.w / 2, top: y + self.px(12.), right: cc.w - self.px(18.), bottom: y + self.px(30.) }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
        let tw = (cc.w - self.px(36.)) / cols;
        for (i, (label, value, col, sub)) in tiles.iter().enumerate() {
            let (x, ty) = (self.px(18.) + i as i32 % cols * tw, y + self.px(38.) + i as i32 / cols * th_);
            cc.text(label, f.tiny, th().muted, rect(x, ty, tw - self.px(6.), self.px(16.)), L);
            cc.text(value, f.big, *col, rect(x, ty + self.px(16.), tw - self.px(6.), self.px(26.)), L);
            cc.text(sub, f.tiny, th().muted, rect(x, ty + self.px(42.), tw - self.px(6.), self.px(16.)), L);
        }
        h
    }

    /// One game of the history, a click opens it. Returns the height used.
    fn match_row(&mut self, cc: &mut Canvas, st: &State, d: &Data, g: &crate::library::GameRow, tier: &str, imgs: &mut Images, ver: &str, y: i32) -> i32 {
        let (f, s) = (self.f, self.scale);
        let rh = self.px(74.);
        if y + rh < 0 || y > cc.h { return rh; }
        let h = rh - self.px(8.);
        let col = if g.remake { th().muted } else if g.win { th().blue } else { th().red };
        cc.pane(0., y as f32, cc.w as f32, h as f32, 13. * s, col, if dark() { 0.13 } else { 0.16 }, col, 0.35, s);
        cc.rrect(self.px(8.) as f32, (y + self.px(12.)) as f32, 3. * s, (h - self.px(24.)) as f32, 1.5 * s, col, 1.);
        let line = |cc: &mut Canvas, t: &str, font: HFONT, c: u32, x: f32, top: f32, w: f32| cc.text(t, font, c, rect(self.px(x), y + self.px(top), self.px(w), self.px(18.)), L);
        line(cc, if g.remake { "Annulée" } else if g.win { "Victoire" } else { "Défaite" }, f.bold, col, 20., 7., 76.);
        // The recap's note, on the Rift only: its benchmarks come from there.
        if crate::insights::rift(g) {
            let n = crate::recap::game_score(g, tier);
            line(cc, &format!("note {n}"), f.small, if n >= 60 { th().green } else if n >= 40 { th().gold } else { th().red }, 96., 7., 60.);
        }
        line(cc, crate::library::queue_name(g.queue), f.small, th().ink, 20., 25., 136.);
        line(cc, &[ago(g.created_ms), format!("{} min", g.duration / 60)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "), f.tiny, th().muted, 20., 43., 136.);
        if let Some(c) = d.champ_by_key(g.champ) { pic(cc, imgs, ver, &Icon::Champ(c.id.clone()), self.px(160.), y + self.px(9.), self.px(48.), 10. * s, 1.); }
        for (i, sp) in g.spells.iter().enumerate() { if let Some(id) = d.spell_ids.get(sp) { pic(cc, imgs, ver, &Icon::Spell(id.clone()), self.px(213.), y + self.px(9.) + i as i32 * self.px(25.), self.px(23.), 4. * s, 1.); } }
        for (i, ru) in g.runes.iter().enumerate() { if let Some(p) = d.rune_icons.get(ru) { pic(cc, imgs, ver, &Icon::Rune(p.clone()), self.px(239.), y + self.px(9.) + i as i32 * self.px(25.), self.px(23.), 4. * s, 1.); } }
        let mins = (g.duration as f32 / 60.).max(1.);
        line(cc, &format!("{} / {} / {}", g.k, g.d, g.a), f.bold, th().ink, 274., 7., 92.);
        line(cc, &format!("KDA {:.2}", (g.k + g.a) as f32 / g.d.max(1) as f32).replace('.', ","), f.small, th().muted, 274., 25., 92.);
        if let Some(m) = ["Double", "Triple", "Quadra", "Penta"].get((g.multi as usize).wrapping_sub(2)) { line(cc, m, f.tiny, th().gold, 274., 43., 92.); }
        let share = st.game_details.get(&g.id).and_then(|l| crate::insights::share(g, l));
        line(cc, &format!("{} CS · {:.1}/min", g.cs, g.cs as f32 / mins).replace('.', ","), f.small, th().ink, 370., 7., 122.);
        line(cc, &share.map(|x| format!("Participation {:.0} %", x.0 * 100.)).unwrap_or_default(), f.small, th().muted, 370., 25., 122.);
        line(cc, &format!("Vision {} · niv. {}", g.vision, g.level), f.tiny, th().muted, 370., 43., 122.);
        line(cc, &format!("{} dégâts", thousands(g.dmg)), f.small, th().ink, 496., 7., 116.);
        line(cc, &share.map(|x| format!("{:.0} % de l'équipe", x.1 * 100.)).unwrap_or_default(), f.small, th().muted, 496., 25., 116.);
        line(cc, &format!("{} po", thousands(g.gold)), f.tiny, th().muted, 496., 43., 116.);
        // Both teams, the player's own champion framed.
        if let Some(l) = st.game_details.get(&g.id) {
            let size = self.px(21.);
            for (t, team) in [100, 200].into_iter().enumerate() {
                for (i, p) in l.iter().filter(|p| p.team == team).take(5).enumerate() {
                    let (x, ty) = (self.px(616.) + i as i32 * (size + self.px(2.)), y + self.px(10.) + t as i32 * self.px(24.));
                    if let Some(c) = d.champ_by_key(p.champ) { pic(cc, imgs, ver, &Icon::Champ(c.id.clone()), x, ty, size, 4. * s, if p.champ == g.champ { 1. } else { 0.75 }); }
                    if p.champ == g.champ { cc.rrect(x as f32, (ty + size) as f32, size as f32, 2. * s, s, col, 1.); }
                }
            }
        }
        let slot = self.px(29.);
        let mut ix = cc.w - 7 * (slot + self.px(3.)) - self.px(9.);
        for &it in &g.items {
            if it == 0 { cc.rrect(ix as f32, (y + self.px(18.)) as f32, slot as f32, slot as f32, 6. * s, th().ink, SLOT_A); } else { pic(cc, imgs, ver, &Icon::Item(it), ix, y + self.px(18.), slot, 6. * s, 1.); }
            ix += slot + self.px(3.);
        }
        if g.id != 0 { self.hc(rect(0, y, cc.w, h), Act::Game(g.id)); }
        rh
    }

    fn profile_of(&mut self, cc: &mut Canvas, st: &State, p: &crate::library::Profile, own: bool, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let f = self.f;
        let s = self.scale;
        let Some(d) = st.data.clone() else { return top };
        if let Some(id) = self.game { return self.game_detail(cc, st, &d, id, imgs, ver, top); }
        let mut y = top;
        // The banner: the splash art of the most played champion, darkened so the text on it reads.
        let mut count: Vec<(u32, usize)> = Vec::new();
        for g in &p.games { match count.iter_mut().find(|c| c.0 == g.champ) { Some(c) => c.1 += 1, None => count.push((g.champ, 1)) } }
        let main = count.iter().max_by_key(|c| c.1).and_then(|c| d.champ_by_key(c.0)).map(|c| c.id.clone());
        let head = (cc.w as f32 * 0.145) as i32;
        let banner = main.as_ref().and_then(|m| imgs.get(&Icon::Splash(m.clone()), ver, cc.w).map(|im| { cc.image(0, y, im, CARD_R * s, 1.); true })).unwrap_or(false);
        let (name_col, sub_col) = if banner {
            let r = CARD_R * s;
            for i in 0..cc.w {
                let k = 1. - i as f32 / cc.w as f32;
                // The shade follows the art's rounded corners.
                let out = (r - (i as f32 + 0.5).min(cc.w as f32 - i as f32 - 0.5)).max(0.);
                let inset = r - (r * r - out * out).max(0.).sqrt();
                cc.rrect(i as f32, y as f32 + inset, 1., head as f32 - 2. * inset, 0.5, 0x0B0D10, 0.50 + 0.35 * k);
            }
            (0xFFFFFF, 0xD5DAE0)
        } else { self.card_bg(cc, rect(0, y, cc.w, head)); (th().ink, th().muted) };
        pic(cc, imgs, ver, &Icon::Profile(p.icon), self.px(18.), y + (head - self.px(72.)) / 2, self.px(72.), 36. * s, 1.);
        cc.text(if st.settings.streamer { if own { "Ton profil" } else { "Un pote" } } else { &p.name }, f.huge, name_col, rect(self.px(106.), y + head / 2 - self.px(30.), self.px(300.), self.px(32.)), L);
        cc.text(&format!("Niveau {}{}", p.level, main.as_ref().filter(|_| banner).and_then(|m| d.champs.get(m)).map(|c| format!(" · main {}", c.name)).unwrap_or_default()), f.body, sub_col, rect(self.px(106.), y + head / 2 + self.px(4.), self.px(300.), self.px(20.)), L);
        if own { self.button(cc, rect(cc.w - self.px(136.), y + head / 2 - self.px(17.), self.px(118.), self.px(34.)), "Actualiser", Act::Refresh); }
        let mut rx = self.px(392.);
        for r in &p.ranks {
            let rw = self.px(222.);
            if rx + rw > cc.w - if own { self.px(142.) } else { 0 } { break; }
            self.rank_line(cc, imgs, ver, r, own, rx, y + head / 2 - self.px(38.), rw, name_col, sub_col, banner);
            rx += rw;
        }
        y += head + self.px(12.);

        // LP curve (own profile only: it is recorded on this PC).
        if own {
            let hist = crate::recap::lp_history();
            let ch = self.px(150.);
            self.card_bg(cc, rect(0, y, cc.w, ch));
            self.head(cc, "Courbe de LP (Solo/Duo)", rect(self.px(16.), y + self.px(12.), cc.w, self.px(16.)));
            if hist.len() < 2 {
                cc.text("La courbe se remplit au fil de tes parties : Blue note ton rang après chacune.", f.small, th().muted, rect(self.px(16.), y + self.px(40.), cc.w - self.px(32.), self.px(40.)), L);
            } else {
                let (min, max) = hist.iter().fold((i64::MAX, i64::MIN), |m, h| (m.0.min(h.1), m.1.max(h.1)));
                let span = (max - min).max(50) as f32;
                let (gx, gy, gw, gh) = (self.px(16.) as f32, (y + self.px(36.)) as f32, (cc.w - self.px(150.)) as f32, (ch - self.px(52.)) as f32);
                let pt = |i: usize, v: i64| (gx + gw * i as f32 / (hist.len() - 1) as f32, gy + gh - gh * (v - min) as f32 / span);
                for i in 1..hist.len() {
                    let ((x1, y1), (x2, y2)) = (pt(i - 1, hist[i - 1].1), pt(i, hist[i].1));
                    let steps = ((x2 - x1).abs().max((y2 - y1).abs()) as usize).max(1);
                    for k in 0..=steps { let t = k as f32 / steps as f32; cc.circle(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, 1.6 * s, th().teal, 1.); }
                }
                for (i, h) in hist.iter().enumerate() { let (x, yy) = pt(i, h.1); cc.circle(x, yy, 3. * s, if i + 1 == hist.len() { th().gold } else { th().teal }, 1.); }
                let last = hist.last().unwrap();
                let first = &hist[0];
                cc.text(&format!("{} {} · {} LP", tier_fr(&last.2), last.3, last.4), f.bold, tier_color(&last.2), rect(cc.w - self.px(130.), y + self.px(40.), self.px(120.), self.px(20.)), L);
                let delta = last.1 - first.1;
                cc.text(&format!("{}{} depuis le début", if delta >= 0 { "+" } else { "" }, delta), f.small, if delta >= 0 { th().green } else { th().red }, rect(cc.w - self.px(130.), y + self.px(62.), self.px(120.), self.px(18.)), L);
                cc.text(&format!("{} relevés", hist.len()), f.small, th().muted, rect(cc.w - self.px(130.), y + self.px(82.), self.px(120.), self.px(18.)), L);
            }
            y += ch + self.px(12.);
        }
        self.want_games(st, p);
        // Everything below counts the chosen games only: ARAM figures would blur those of the Rift.
        let mut x = 0;
        for (i, name) in ["Faille", "Solo/Duo", "Flex", "ARAM", "Toutes"].into_iter().enumerate() {
            let n = p.games.iter().filter(|g| crate::insights::keep(g, i)).count();
            x += self.chip(cc, x, y, &format!("{} · {n}", crate::i18n::tr(name)), self.filter == i, Act::Queue(i)) + self.px(4.);
        }
        y += self.px(40.);
        let everything = p;
        let chosen = crate::library::Profile { games: p.games.iter().filter(|g| crate::insights::keep(g, self.filter)).cloned().collect(), ..p.clone() };
        let p = &chosen;
        if p.games.is_empty() {
            cc.text("Pas encore de parties de ce type.", f.body, th().muted, rect(0, y, cc.w, self.px(30.)), L);
            return y + self.px(30.);
        }

        // You against your rank, and this week against the last.
        let all: Vec<&crate::library::GameRow> = p.games.iter().collect();
        let (n, wr, kda, cs, deaths, vision) = crate::recap::averages(&all);
        let tier = p.ranks.iter().find(|r| !r.tier.is_empty()).map(|r| r.tier.clone()).unwrap_or_default();
        y += self.figures(cc, st, &all, &tier, &format!("Tes stats ({n} dernières parties)"), y) + self.px(12.);
        let b = crate::recap::bench(&tier);
        let half = (cc.w - self.px(12.)) / 2;
        let bh = self.px(206.);
        self.card_bg(cc, rect(0, y, half, bh));
        self.head(cc, &format!("Toi contre {} ({n} parties)", if tier.is_empty() { "un joueur moyen" } else { tier_fr(&tier) }), rect(self.px(16.), y + self.px(12.), half, self.px(16.)));
        let rows = [("CS/min", cs, b.cs_min, true), ("Morts/partie", deaths, b.deaths, false), ("KDA", kda, b.kda, true), ("Vision/min", vision, b.vision_min, true)];
        let mut ry = y + self.px(38.);
        for (label, you, bench, higher) in rows {
            let better = if higher { you >= bench } else { you <= bench };
            cc.text(label, f.small, th().muted, rect(self.px(16.), ry, self.px(100.), self.px(20.)), L);
            cc.text(&format!("{:.1}", you).replace('.', ","), f.bold, if better { th().green } else { th().red }, rect(self.px(118.), ry, self.px(60.), self.px(20.)), L);
            let bw = (half - self.px(260.)) as f32;
            let ratio = if higher { you / bench.max(0.01) } else { bench / you.max(0.01) };
            cc.rrect(self.px(176.) as f32, (ry + self.px(7.)) as f32, bw, 6. * s, 3. * s, th().ink, LINE_A);
            cc.rrect(self.px(176.) as f32, (ry + self.px(7.)) as f32, bw * (ratio / 1.5).clamp(0.05, 1.), 6. * s, 3. * s, if better { th().green } else { th().red }, 1.);
            cc.text(&format!("repère {:.1}", bench).replace('.', ","), f.small, th().muted, rect(half - self.px(80.), ry, self.px(76.), self.px(20.)), L);
            ry += self.px(28.);
        }
        cc.text(&format!("{} de victoires · repères approximatifs", pct(wr)), f.small, th().muted, rect(self.px(16.), y + bh - self.px(26.), half, self.px(18.)), L);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let (this, last) = crate::recap::weeks(&p.games, now);
        let (a, z) = (crate::recap::averages(&this), crate::recap::averages(&last));
        let wx = half + self.px(12.);
        self.card_bg(cc, rect(wx, y, half, bh));
        self.head(cc, "Progrès de la semaine", rect(wx + self.px(16.), y + self.px(12.), half, self.px(16.)));
        if a.0 == 0 {
            cc.text("Aucune partie ces 7 derniers jours.", f.small, th().muted, rect(wx + self.px(16.), y + self.px(40.), half - self.px(32.), self.px(20.)), L);
        } else {
            let lines = [("Parties", a.0 as f32, z.0 as f32, true, 0), ("Victoires", a.1 * 100., z.1 * 100., true, 1), ("KDA", a.2, z.2, true, 2), ("CS/min", a.3, z.3, true, 2), ("Morts/partie", a.4, z.4, false, 2)];
            let mut ry = y + self.px(38.);
            for (label, now_v, before, higher, kind) in lines {
                let fmt = |v: f32| match kind { 0 => format!("{}", v as u32), 1 => format!("{:.0} %", v), _ => format!("{:.1}", v).replace('.', ",") };
                cc.text(label, f.small, th().muted, rect(wx + self.px(16.), ry, self.px(110.), self.px(20.)), L);
                cc.text(&fmt(now_v), f.bold, th().ink, rect(wx + self.px(126.), ry, self.px(80.), self.px(20.)), L);
                if z.0 > 0 {
                    let up = now_v > before;
                    let good = if higher { up } else { !up };
                    let col = if (now_v - before).abs() < 0.05 { th().muted } else if good { th().green } else { th().red };
                    cc.text(&format!("{} {} (semaine d'avant)", if up { "▲" } else { "▼" }, fmt(before)), f.small, col, rect(wx + self.px(206.), ry, half - self.px(220.), self.px(20.)), L);
                }
                ry += self.px(26.);
            }
            if z.0 == 0 { cc.text("Pas de partie la semaine d'avant pour comparer.", f.small, th().muted, rect(wx + self.px(16.), y + bh - self.px(26.), half, self.px(18.)), L); }
        }
        y += bh + self.px(12.);

        // Roles, streaks and the best time of day, from the same games.
        let third = (cc.w - 2 * self.px(12.)) / 3;
        let ch = self.px(170.);
        self.card_bg(cc, rect(0, y, third, ch));
        self.head(cc, "Rôles joués", rect(self.px(14.), y + self.px(12.), third, self.px(16.)));
        let roles = crate::insights::roles(&p.games);
        if roles.is_empty() { cc.text("Rôle inconnu pour ces parties.", f.small, th().muted, rect(self.px(14.), y + self.px(40.), third, self.px(20.)), L); }
        let total = p.games.len().max(1) as f32;
        for (i, (r, n, w)) in roles.iter().take(5).enumerate() {
            let ry = y + self.px(40.) + i as i32 * self.px(24.);
            cc.text(r, f.small, th().ink, rect(self.px(14.), ry, self.px(70.), self.px(20.)), L);
            let bw = (third - self.px(190.)) as f32;
            cc.rrect(self.px(84.) as f32, (ry + self.px(7.)) as f32, bw, 6. * s, 3. * s, th().ink, SLOT_A);
            cc.rrect(self.px(84.) as f32, (ry + self.px(7.)) as f32, bw * *n as f32 / total, 6. * s, 3. * s, th().teal, 1.);
            cc.text(&format!("{n} · {:.0} %", *w as f32 * 100. / *n as f32), f.small, th().muted, rect(self.px(84.) + bw as i32 + self.px(8.), ry, self.px(90.), self.px(20.)), L);
        }
        let sx = third + self.px(12.);
        self.card_bg(cc, rect(sx, y, third, ch));
        self.head(cc, "Séries", rect(sx + self.px(14.), y + self.px(12.), third, self.px(16.)));
        let (cur, best) = crate::insights::streaks(&p.games);
        let plural = |n: i32| if n > 1 { "s" } else { "" };
        let (txt, col) = if cur > 0 { (format!("{cur} victoire{} d'affilée", plural(cur)), th().green) } else if cur < 0 { (format!("{} défaite{} d'affilée", -cur, plural(-cur)), th().red) } else { ("Pas encore de partie".to_string(), th().muted) };
        cc.text(&txt, f.big, col, rect(sx + self.px(14.), y + self.px(40.), third - self.px(28.), self.px(26.)), L);
        cc.text(&format!("Meilleure série de victoires : {best}"), f.small, th().muted, rect(sx + self.px(14.), y + self.px(70.), third - self.px(28.), self.px(20.)), L);
        // The last ten results, newest on the left; a letter in each, so color is not the only cue.
        for (i, g) in p.games.iter().take(10).enumerate() {
            let (bx, by) = (sx + self.px(14.) + i as i32 * self.px(24.), y + self.px(104.));
            let c = if g.win { th().blue } else { th().red };
            cc.rrect(bx as f32, by as f32, 20. * s, 20. * s, 4. * s, c, 1.);
            cc.text(match (g.win, crate::i18n::english()) { (true, false) => "V", (false, false) => "D", (true, true) => "W", (false, true) => "L" }, f.tiny, ink_on(c), rect(bx, by, self.px(20.), self.px(20.)), C);
        }
        let hx = 2 * (third + self.px(12.));
        self.card_bg(cc, rect(hx, y, third, ch));
        self.head(cc, "Meilleures heures", rect(hx + self.px(14.), y + self.px(12.), third, self.px(16.)));
        let hours = crate::insights::hours(&p.games, crate::insights::local_bias());
        let top_i = hours.iter().enumerate().filter(|h| h.1 .1 >= 2).max_by(|a, b| (a.1 .2 as f32 / a.1 .1 as f32).total_cmp(&(b.1 .2 as f32 / b.1 .1 as f32))).map(|h| h.0);
        for (i, (label, n, w)) in hours.iter().enumerate() {
            let ry = y + self.px(40.) + i as i32 * self.px(26.);
            cc.text(label, if Some(i) == top_i { f.bold } else { f.small }, th().ink, rect(hx + self.px(14.), ry, self.px(160.), self.px(20.)), L);
            let (t, c) = if *n == 0 { ("-".to_string(), th().muted) } else { (format!("{n} · {:.0} %", *w as f32 * 100. / *n as f32), wr_color(*w as f32 / *n as f32)) };
            cc.text(&t, f.small, c, RECT { left: hx, top: ry, right: hx + third - self.px(14.), bottom: ry + self.px(20.) }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
        }
        y += ch + self.px(12.);
        if own { y = self.friends_rank(cc, st, everything, y); }
        // Charts: CS/min and KDA per game, oldest to newest; win rate by champion.
        let chrono: Vec<&crate::library::GameRow> = p.games.iter().rev().collect();
        let cs_series: Vec<f32> = chrono.iter().map(|g| g.cs as f32 / (g.duration as f32 / 60.).max(1.)).collect();
        let kda_series: Vec<f32> = chrono.iter().map(|g| (g.k + g.a) as f32 / g.d.max(1) as f32).collect();
        let ch = self.px(160.);
        let third = (cc.w - 2 * self.px(12.)) / 3;
        self.line_chart(cc, 0, y, third, ch, "CS/min par partie", &cs_series, th().teal);
        self.line_chart(cc, third + self.px(12.), y, third, ch, "KDA par partie", &kda_series, th().blue);
        let wx = 2 * (third + self.px(12.));
        self.card_bg(cc, rect(wx, y, third, ch));
        self.head(cc, "Victoires par champion", rect(wx + self.px(14.), y + self.px(12.), third, self.px(16.)));
        let mut by_champ: Vec<(u32, usize, usize)> = Vec::new();
        for g in &p.games { match by_champ.iter_mut().find(|c| c.0 == g.champ) { Some(c) => { c.1 += 1; c.2 += g.win as usize; } None => by_champ.push((g.champ, 1, g.win as usize)) } }
        by_champ.sort_by(|a, b| b.1.cmp(&a.1));
        let mut ry = y + self.px(36.);
        for (key, n, w) in by_champ.iter().take(5) {
            let wr = *w as f32 / *n as f32;
            if let Some(c) = d.champ_by_key(*key) { pic(cc, imgs, ver, &Icon::Champ(c.id.clone()), wx + self.px(14.), ry, self.px(20.), 10. * s, 1.); }
            let bx = wx + self.px(42.);
            let bw = (third - self.px(110.)) as f32;
            cc.rrect(bx as f32, (ry + self.px(7.)) as f32, bw, 6. * s, 3. * s, th().ink, LINE_A);
            cc.rrect(bx as f32, (ry + self.px(7.)) as f32, (bw * wr).max(4. * s), 6. * s, 3. * s, wr_color(wr), 1.);
            cc.text(&format!("{:.0} % · {n}", wr * 100.), f.tiny, th().muted, rect(bx + bw as i32 + self.px(6.), ry, self.px(60.), self.px(20.)), L);
            ry += self.px(24.);
        }
        y += ch + self.px(12.);

        // Your champions.
        let mut champs: Vec<(u32, Vec<&crate::library::GameRow>)> = Vec::new();
        for g in &p.games { match champs.iter_mut().find(|c| c.0 == g.champ) { Some(c) => c.1.push(g), None => champs.push((g.champ, vec![g])) } }
        champs.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
        let rows_n = champs.len().min(8) as i32;
        let table_h = self.px(40.) + rows_n * self.px(44.);
        self.card_bg(cc, rect(0, y, cc.w, table_h));
        self.head(cc, &format!("Tes champions ({} dernières parties)", p.games.len()), rect(self.px(16.), y + self.px(12.), cc.w, self.px(16.)));
        let cols = [self.px(16.), self.px(220.), self.px(320.), self.px(410.), self.px(570.), self.px(680.), self.px(810.)];
        let mut ry = y + self.px(36.);
        for (key, games) in champs.iter().take(8) {
            let (n, wr, kda, cs, deaths, _) = crate::recap::averages(games);
            if let Some(c) = d.champ_by_key(*key) {
                pic(cc, imgs, ver, &Icon::Champ(c.id.clone()), cols[0], ry + self.px(4.), self.px(34.), 8. * s, 1.);
                cc.text(&c.name, f.bold, th().ink, rect(cols[0] + self.px(44.), ry, self.px(180.), self.px(42.)), L);
                self.hc(rect(cols[0], ry, self.px(220.), self.px(42.)), Act::Champ(*key));
            }
            cc.text(&format!("{n} parties"), f.small, th().muted, rect(cols[1], ry, self.px(110.), self.px(42.)), L);
            cc.text(&pct(wr), f.bold, wr_color(wr), rect(cols[2], ry, self.px(110.), self.px(42.)), L);
            cc.text(&format!("KDA {:.2} · {:.1} morts", kda, deaths).replace('.', ","), f.small, th().ink, rect(cols[3], ry, self.px(130.), self.px(42.)), L);
            cc.text(&format!("{:.1} CS/min", cs).replace('.', ","), f.small, th().ink, rect(cols[4], ry, self.px(110.), self.px(42.)), L);
            let mins = games.iter().map(|g| g.duration as f32 / 60.).sum::<f32>().max(1.);
            cc.text(&format!("{} dégâts/min", thousands((games.iter().map(|g| g.dmg).sum::<u32>() as f32 / mins) as u32)), f.small, th().ink, rect(cols[5], ry, self.px(130.), self.px(42.)), L);
            let notes: Vec<u32> = games.iter().filter(|g| crate::insights::rift(g)).map(|g| crate::recap::game_score(g, &tier)).collect();
            if !notes.is_empty() { cc.text(&format!("note {}", notes.iter().sum::<u32>() / notes.len() as u32), f.small, th().muted, rect(cols[6], ry, self.px(110.), self.px(42.)), L); }
            ry += self.px(44.);
        }
        y += table_h + self.px(12.);

        // The games; a click opens one.
        cc.text("Historique · clique une partie pour voir les 10 joueurs", f.tiny, th().muted, rect(0, y, cc.w, self.px(16.)), L);
        y += self.px(22.);
        for g in &p.games { y += self.match_row(cc, st, &d, g, &tier, imgs, ver, y); }
        y
    }

    /// Several series on one scale, with a legend; values are samples in time order.
    fn multi_chart(&mut self, cc: &mut Canvas, x: i32, y: i32, w: i32, h: i32, title: &str, series: &[(&Vec<f32>, u32, &str)]) {
        let f = self.f;
        let s = self.scale;
        self.card_bg(cc, rect(x, y, w, h));
        self.head(cc, title, rect(x + self.px(14.), y + self.px(12.), w, self.px(16.)));
        let n = series.iter().map(|x| x.0.len()).max().unwrap_or(0);
        if n < 2 { cc.text("Le graphique se remplit pendant la partie (un point toutes les 30 s).", f.small, th().muted, RECT { left: x + self.px(14.), top: y + self.px(40.), right: x + w - self.px(14.), bottom: y + h }, DT_LEFT | DT_WORDBREAK); return; }
        // Bars, side by side per sample; values below zero (a gold deficit) hang under the axis.
        let hi = series.iter().flat_map(|x| x.0.iter()).fold(1f32, |m, &v| m.max(v));
        let lo = series.iter().flat_map(|x| x.0.iter()).fold(0f32, |m, &v| m.min(v));
        let (gx, gy, gw, gh) = ((x + self.px(14.)) as f32, (y + self.px(38.)) as f32, (w - self.px(28.)) as f32, (h - self.px(70.)) as f32);
        let zero = gy + gh * hi / (hi - lo);
        let slot = gw / n as f32;
        let bw = (slot * 0.8 / series.len() as f32).max(1.);
        for (k, (vals, color, _)) in series.iter().enumerate() {
            for (i, &v) in vals.iter().enumerate() {
                let bh = gh * v.abs() / (hi - lo);
                let bx = gx + slot * i as f32 + slot * 0.1 + bw * k as f32;
                cc.rrect(bx, if v >= 0. { zero - bh } else { zero }, bw, bh.max(1.), (bw / 3.).min(2. * s), *color, 1.);
            }
        }
        cc.rrect(gx, zero, gw, 1. * s, 0., th().ink, LINE_A);
        let mut lx = x + self.px(14.);
        for (vals, color, name) in series {
            cc.circle((lx + self.px(5.)) as f32, (y + h - self.px(17.)) as f32, 4. * s, *color, 1.);
            let label = format!("{name} {}", thousands(vals.last().copied().unwrap_or(0.) as u32));
            cc.text(&label, f.small, th().muted, rect(lx + self.px(14.), y + h - self.px(27.), self.px(170.), self.px(20.)), L);
            lx += self.px(14.) + draw::text_width(cc.dc, &label, f.small) + self.px(18.);
        }
    }

    /// A small line chart in a card: one point per game, the average as a faint line, the last value written.
    fn line_chart(&mut self, cc: &mut Canvas, x: i32, y: i32, w: i32, h: i32, title: &str, values: &[f32], color: u32) {
        let f = self.f;
        let s = self.scale;
        self.card_bg(cc, rect(x, y, w, h));
        self.head(cc, title, rect(x + self.px(14.), y + self.px(12.), w, self.px(16.)));
        if values.len() < 2 { cc.text("Pas assez de parties.", f.small, th().muted, rect(x + self.px(14.), y + self.px(40.), w, self.px(20.)), L); return; }
        // One bar per game from zero, the last one in full color, the average as a faint line.
        let hi = values.iter().fold(0.5f32, |m, &v| m.max(v));
        let (gx, gy, gw, gh) = ((x + self.px(14.)) as f32, (y + self.px(38.)) as f32, (w - self.px(28.)) as f32, (h - self.px(70.)) as f32);
        let slot = gw / values.len() as f32;
        for (i, &v) in values.iter().enumerate() {
            let bh = gh * v.max(0.) / hi;
            cc.rrect(gx + slot * i as f32 + slot * 0.15, gy + gh - bh, slot * 0.7, bh.max(1.), (slot * 0.2).min(3. * s), color, if i + 1 == values.len() { 1. } else { 0.55 });
        }
        let avg = values.iter().sum::<f32>() / values.len() as f32;
        cc.rrect(gx, gy + gh - gh * avg / hi, gw, 1. * s, 0., th().ink, 0.35);
        let fmt = |v: f32| format!("{v:.1}").replace('.', ",");
        cc.text(&format!("dernière {} · moyenne {}", fmt(values[values.len() - 1]), fmt(avg)), f.small, th().muted, rect(x + self.px(14.), y + h - self.px(26.), w - self.px(28.), self.px(18.)), L);
    }

    /// One finished game: both teams, all ten players.
    fn game_detail(&mut self, cc: &mut Canvas, st: &State, d: &Data, id: u64, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let f = self.f;
        let s = self.scale;
        let back = rect(0, top, self.px(200.), self.px(28.));
        cc.text("‹  Retour au profil", f.bold, th().teal, back, L);
        self.hc(back, Act::Back);
        let mut y = top + self.px(36.);
        let Some(lines) = st.game_details.get(&id).cloned() else {
            self.wants.push(Want::Game(id));
            cc.text(if st.loading.contains(&format!("game-{id}")) { "Lecture de la partie dans le client…" } else { "Ouvre le client League of Legends pour voir le détail de cette partie." }, f.body, th().muted, rect(0, y, cc.w, self.px(30.)), L);
            return y + self.px(30.);
        };
        // Gold over the game, by team, and the difference: from the client's timeline of this game.
        match st.timelines.get(&id) {
            Some(tl) => {
                let team_of: std::collections::HashMap<u32, u32> = lines.iter().map(|l| (l.pid, l.team)).collect();
                let sum = |team: u32| -> Vec<f32> { tl.iter().map(|(_, ps)| ps.iter().filter(|p| team_of.get(&p.0) == Some(&team)).map(|p| p.1 as f32).sum()).collect() };
                let (blue, red) = (sum(100), sum(200));
                let diff: Vec<f32> = blue.iter().zip(&red).map(|(b, r)| (b - r).abs()).collect();
                let half = (cc.w - self.px(12.)) / 2;
                let ch = self.px(170.);
                self.multi_chart(cc, 0, y, half, ch, "Or des équipes, minute par minute", &[(&blue, th().blue, "bleus"), (&red, th().red, "rouges")]);
                let lead = blue.last().zip(red.last()).map(|(b, r)| if b >= r { "avance des bleus" } else { "avance des rouges" }).unwrap_or("écart");
                self.multi_chart(cc, half + self.px(12.), y, half, ch, "Écart d'or", &[(&diff, th().gold, lead)]);
                y += ch + self.px(12.);
            }
            None => { self.wants.push(Want::Timeline(id)); }
        }
        let max_dmg = lines.iter().map(|l| l.dmg).max().unwrap_or(1).max(1);
        for team in [100, 200] {
            let players: Vec<&crate::library::Line> = lines.iter().filter(|l| l.team == team).collect();
            if players.is_empty() { continue; }
            let win = players[0].win;
            let h = self.px(40.) + players.len() as i32 * self.px(50.);
            self.card_bg(cc, rect(0, y, cc.w, h));
            cc.text(&format!("{} · {}", if team == 100 { "Équipe bleue" } else { "Équipe rouge" }, if win { "Victoire" } else { "Défaite" }), f.tiny, if win { th().blue } else { th().red }, rect(self.px(16.), y + self.px(12.), cc.w, self.px(16.)), L);
            let mut ry = y + self.px(36.);
            for l in players {
                if let Some(c) = d.champ_by_key(l.champ) { pic(cc, imgs, ver, &Icon::Champ(c.id.clone()), self.px(16.), ry + self.px(4.), self.px(38.), 8. * s, 1.); }
                for (i, sp) in l.spells.iter().enumerate() { if let Some(id) = d.spell_ids.get(sp) { pic(cc, imgs, ver, &Icon::Spell(id.clone()), self.px(58.), ry + self.px(4.) + i as i32 * self.px(20.), self.px(18.), 3. * s, 1.); } }
                cc.text(if l.name.is_empty() || st.settings.streamer { "Joueur" } else { &l.name }, f.bold, th().ink, rect(self.px(82.), ry + self.px(2.), self.px(150.), self.px(20.)), L);
                cc.text(&format!("{} / {} / {} · niv. {}", l.k, l.d, l.a, l.level), f.small, th().muted, rect(self.px(82.), ry + self.px(22.), self.px(150.), self.px(18.)), L);
                cc.text(&format!("{} CS · {} po · vision {}", l.cs, thousands(l.gold), l.vision), f.small, th().ink, rect(self.px(236.), ry, self.px(220.), self.px(44.)), L);
                let bw = self.px(110.) as f32;
                cc.rrect(self.px(460.) as f32, (ry + self.px(18.)) as f32, bw, 8. * s, 4. * s, th().ink, LINE_A);
                cc.rrect(self.px(460.) as f32, (ry + self.px(18.)) as f32, bw * l.dmg as f32 / max_dmg as f32, 8. * s, 4. * s, 0xE8843A, 1.);
                cc.text(&thousands(l.dmg), f.tiny, th().muted, rect(self.px(460.), ry + self.px(28.), self.px(110.), self.px(14.)), L);
                let slot = self.px(28.);
                let mut ix = cc.w - 7 * (slot + self.px(3.)) - self.px(12.);
                for &it in &l.items {
                    if it == 0 { cc.rrect(ix as f32, (ry + self.px(8.)) as f32, slot as f32, slot as f32, 5. * s, th().ink, SLOT_A); } else { pic(cc, imgs, ver, &Icon::Item(it), ix, ry + self.px(8.), slot, 5. * s, 1.); }
                    ix += slot + self.px(3.);
                }
                ry += self.px(50.);
            }
            y += h + self.px(12.);
        }
        y
    }

    // ---------- Friends ----------

    fn friends(&mut self, cc: &mut Canvas, st: &State, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let f = self.f;
        let s = self.scale;
        let Some(list) = st.friends.clone() else {
            self.wants.push(Want::Friends);
            self.card_bg(cc, rect(0, top, cc.w, self.px(90.)));
            cc.text("Ouvre le client League of Legends : tes amis et leurs stats apparaîtront ici.", f.body, th().muted, RECT { left: self.px(20.), top, right: cc.w - self.px(20.), bottom: top + self.px(90.) }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            return top + self.px(100.);
        };
        if let Some(fr) = self.friend.clone().and_then(|i| i.parse::<usize>().ok()).and_then(|i| list.get(i).cloned()) {
            let back = rect(0, top, self.px(200.), self.px(28.));
            cc.text(if self.game.is_some() { "‹  Retour au profil" } else { "‹  Tous tes amis" }, f.bold, th().teal, back, L);
            self.hc(back, Act::Back);
            return match st.friend_profiles.get(&fr.puuid).cloned() {
                Some(p) => self.profile_of(cc, st, &p, false, imgs, ver, top + self.px(36.)),
                None => {
                    self.wants.push(Want::FriendProfile(fr.puuid.clone()));
                    cc.text(&format!("Lecture du profil de {}…", fr.name), f.body, th().muted, rect(0, top + self.px(40.), cc.w, self.px(30.)), L);
                    top + self.px(80.)
                }
            };
        }
        if list.is_empty() { cc.text("Ta liste d'amis est vide.", f.body, th().muted, rect(0, top, cc.w, self.px(30.)), L); return top + self.px(30.); }
        cc.text("Clique un ami pour voir son rang, ses stats et ses parties.", f.small, th().muted, rect(0, top, cc.w, self.px(20.)), L);
        let y = top + self.px(28.);
        match &st.profile { Some(p) => self.want_games(st, p), None => self.wants.push(Want::Profile) }
        let (cols, gap) = (2, self.px(12.));
        let cw = (cc.w - gap) / cols;
        let rh = self.px(60.);
        for (i, fr) in list.iter().enumerate() {
            let (x, ry) = ((i as i32 % cols) * (cw + gap), y + (i as i32 / cols) * (rh + self.px(8.)));
            if ry + rh < 0 || ry > cc.h { continue; }
            self.card_bg(cc, rect(x, ry, cw, rh));
            let off = fr.status == "Hors ligne";
            pic(cc, imgs, ver, &Icon::Profile(fr.icon), x + self.px(12.), ry + self.px(10.), self.px(40.), 20. * s, if off { 0.45 } else { 1. });
            let shown = if st.settings.streamer { format!("Pote {}", i + 1) } else { fr.name.clone() };
            cc.text(&shown, f.bold, if off { th().muted } else { th().ink }, rect(x + self.px(62.), ry + self.px(10.), cw - self.px(70.), self.px(20.)), L);
            let col = match fr.status.as_str() { "En partie" | "En sélection" | "En file" => th().gold, "Hors ligne" => th().muted, "Absent" | "Mobile" => readable(0xD98A1C), _ => th().green };
            cc.circle((x + self.px(68.)) as f32, (ry + self.px(41.)) as f32, 4. * s, col, 1.);
            cc.text(&fr.status, f.small, col, rect(x + self.px(78.), ry + self.px(32.), cw - self.px(90.), self.px(18.)), L);
            // Games together in the last 20 (from their details, loaded once).
            if let Some(p) = &st.profile {
                let (n, w) = crate::insights::duo(&p.games, &st.game_details, &fr.name);
                if n > 0 { cc.text(&format!("Ensemble : {n} · {:.0} %", w as f32 * 100. / n as f32), f.small, th().ink, RECT { left: x, top: ry + self.px(32.), right: x + cw - self.px(14.), bottom: ry + self.px(50.) }, DT_RIGHT | DT_SINGLELINE | DT_VCENTER); }
            }
            self.hc(rect(x, ry, cw, rh), Act::Friend(i));
            // The star: a favorite friend gets a bubble when they start a game.
            let fav = st.settings.fav_friends.contains(&fr.puuid);
            let star = rect(x + cw - self.px(40.), ry + self.px(8.), self.px(30.), self.px(26.));
            cc.text(if fav { "\u{E735}" } else { "\u{E734}" }, f.icon, if fav { th().gold } else { th().muted }, star, C);
            self.hc(star, Act::FavFriend(i));
        }
        y + ((list.len() as i32 + cols - 1) / cols) * (rh + self.px(8.))
    }

    // ---------- Patch notes ----------

    fn patch(&mut self, cc: &mut Canvas, st: &State, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let f = self.f;
        let s = self.scale;
        let Some(((major, minor), entries)) = st.patch.clone() else {
            self.wants.push(Want::Patch);
            cc.text(if st.loading.contains("patch") { "Lecture des notes de patch…" } else { "Notes de patch indisponibles pour l'instant." }, f.body, th().muted, rect(0, top, cc.w, self.px(30.)), L);
            return top + self.px(40.);
        };
        let Some(d) = st.data.clone() else { return top };
        // The player's pool first: favorites and champions played lately.
        let pool = st.profile.as_ref().map(|p| crate::draft::pool(&d, &p.games, &st.settings.favorites)).unwrap_or_else(|| st.settings.favorites.clone());
        let mut list: Vec<&crate::library::PatchEntry> = entries.iter().collect();
        list.sort_by_key(|e| !e.champ.as_ref().map(|c| pool.contains(c)).unwrap_or(false));
        cc.text(&format!("Patch {major}.{minor} · {} changements · ta pool en premier", list.len()), f.small, th().muted, rect(0, top, cc.w, self.px(20.)), L);
        let mut y = top + self.px(28.);
        let tw = cc.w - self.px(100.);
        for e in list {
            let changes = e.changes.iter().take(10).cloned().collect::<Vec<_>>().join("\n");
            let ch_h = draw::measure(cc.dc, &e.context, f.small, tw);
            let cg_h = draw::measure(cc.dc, &changes, f.small, tw);
            let h = self.px(48.) + ch_h + cg_h + self.px(16.);
            if y + h >= 0 && y <= cc.h {
                self.card_bg(cc, rect(0, y, cc.w, h));
                let icon = e.champ.clone().map(Icon::Champ).or(e.item.map(Icon::Item));
                if let Some(ic) = icon { pic(cc, imgs, ver, &ic, self.px(16.), y + self.px(14.), self.px(56.), 10. * s, 1.); }
                cc.text(&e.title, f.big, th().ink, rect(self.px(84.), y + self.px(12.), self.px(400.), self.px(26.)), L);
                if e.champ.as_ref().map(|c| pool.contains(c)).unwrap_or(false) {
                    let bx = self.px(84.) + draw::text_width(cc.dc, &e.title, f.big) + self.px(12.);
                    cc.rrect(bx as f32, (y + self.px(16.)) as f32, self.px(70.) as f32, self.px(20.) as f32, 10. * s, th().teal, TINT_A);
                    cc.text("Ta pool", f.tiny, th().teal, rect(bx, y + self.px(16.), self.px(70.), self.px(20.)), C);
                }
                cc.text(&e.context, f.small, th().muted, RECT { left: self.px(84.), top: y + self.px(42.), right: self.px(84.) + tw, bottom: y + self.px(42.) + ch_h }, DT_LEFT | DT_WORDBREAK);
                cc.text(&changes, f.small, th().ink, RECT { left: self.px(84.), top: y + self.px(48.) + ch_h, right: self.px(84.) + tw, bottom: y + h }, DT_LEFT | DT_WORDBREAK);
            }
            y += h + self.px(10.);
        }
        y
    }

    // ---------- Quiz ----------

    fn rand(&mut self) -> u64 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 7; self.seed ^= self.seed << 17; self.seed }

    /// A new question: an item's price, a champion's title, or an item's recipe.
    fn new_question(&mut self, d: &Data) -> Option<Quiz> {
        let legend: Vec<(u32, &crate::data::Item)> = d.items.iter().filter(|(_, i)| i.shop && i.into.is_empty() && i.gold >= 2200).map(|(k, i)| (*k, i)).collect();
        let parts: Vec<(u32, &crate::data::Item)> = d.items.iter().filter(|(_, i)| i.shop && !i.into.is_empty()).map(|(k, i)| (*k, i)).collect();
        let champs: Vec<&crate::data::Champ> = d.champs.values().filter(|c| !c.title.is_empty()).collect();
        if legend.len() < 4 || parts.len() < 4 || champs.len() < 4 { return None; }
        let kind = self.rand() % 3;
        let mut q = match kind {
            0 => {
                let (id, it) = legend[(self.rand() % legend.len() as u64) as usize];
                let mut prices = vec![it.gold];
                while prices.len() < 4 { let g = legend[(self.rand() % legend.len() as u64) as usize].1.gold; let alt = if g == it.gold { it.gold + 100 * (1 + self.rand() % 4) as u32 } else { g }; if !prices.contains(&alt) { prices.push(alt); } }
                Quiz { q: format!("Combien coûte {} ?", it.name), icon: Some(Icon::Item(id)), options: prices.iter().map(|p| (format!("{} po", thousands(*p)), None)).collect(), answer: 0, picked: None }
            }
            1 => {
                let c = champs[(self.rand() % champs.len() as u64) as usize];
                let mut opts = vec![c];
                while opts.len() < 4 { let o = champs[(self.rand() % champs.len() as u64) as usize]; if !opts.iter().any(|x| x.id == o.id) { opts.push(o); } }
                Quiz { q: format!("Quel champion est « {} » ?", c.title), icon: None, options: opts.iter().map(|o| (o.name.clone(), Some(Icon::Champ(o.id.clone())))).collect(), answer: 0, picked: None }
            }
            _ => {
                let built: Vec<(u32, &crate::data::Item)> = d.items.iter().filter(|(_, i)| i.shop && !i.from.is_empty() && i.gold >= 1500).map(|(k, i)| (*k, i)).collect();
                let (id, it) = built[(self.rand() % built.len() as u64) as usize];
                let good = *it.from.iter().find(|f| d.items.get(f).map(|x| x.shop).unwrap_or(false))?;
                let mut opts = vec![good];
                let mut tries = 0;
                while opts.len() < 4 && tries < 200 { tries += 1; let o = parts[(self.rand() % parts.len() as u64) as usize].0; if !it.from.contains(&o) && !opts.contains(&o) { opts.push(o); } }
                Quiz { q: format!("Lequel de ces objets entre dans la recette de {} ?", it.name), icon: Some(Icon::Item(id)), options: opts.iter().map(|o| (d.item_name(*o), Some(Icon::Item(*o)))).collect(), answer: 0, picked: None }
            }
        };
        // Shuffle, keeping track of the right answer.
        for i in (1..q.options.len()).rev() { let j = (self.rand() % (i as u64 + 1)) as usize; q.options.swap(i, j); if q.answer == i { q.answer = j } else if q.answer == j { q.answer = i } }
        Some(q)
    }

    fn quiz(&mut self, cc: &mut Canvas, st: &State, imgs: &mut Images, ver: &str, top: i32) -> i32 {
        let f = self.f;
        let s = self.scale;
        let Some(d) = st.data.clone() else { return top };
        if self.quiz.is_none() { self.quiz = self.new_question(&d); }
        let Some(q) = self.quiz.clone() else { return top };
        let (good, total) = self.quiz_score;
        cc.text(&format!("Score : {good} / {total}{}", if total > 0 { format!(" · {}", pct(good as f32 / total as f32)) } else { String::new() }), f.bold, th().gold, rect(0, top, cc.w, self.px(22.)), L);
        let mut y = top + self.px(32.);
        let qh = self.px(96.);
        self.card_bg(cc, rect(0, y, cc.w, qh));
        let tx = if let Some(ic) = &q.icon { pic(cc, imgs, ver, ic, self.px(20.), y + self.px(16.), self.px(64.), 12. * s, 1.); self.px(100.) } else { self.px(20.) };
        cc.text(&q.q, f.big, th().ink, RECT { left: tx, top: y, right: cc.w - self.px(20.), bottom: y + qh }, L);
        y += qh + self.px(14.);
        let (bw, bh) = ((cc.w - self.px(12.)) / 2, self.px(64.));
        for (i, (label, icon)) in q.options.iter().enumerate() {
            let r = rect((i as i32 % 2) * (bw + self.px(12.)), y + (i as i32 / 2) * (bh + self.px(12.)), bw, bh);
            match q.picked { Some(_) if i == q.answer => self.tinted_card(cc, r, th().green, 0.22), Some(p) if p == i => self.tinted_card(cc, r, th().red, 0.22), _ => self.card_bg(cc, r) }
            let lx = if let Some(ic) = icon { pic(cc, imgs, ver, ic, r.left + self.px(14.), r.top + self.px(12.), self.px(40.), 8. * s, 1.); r.left + self.px(66.) } else { r.left + self.px(20.) };
            cc.text(label, f.bold, th().ink, RECT { left: lx, top: r.top, right: r.right - self.px(12.), bottom: r.bottom }, L);
            if q.picked.is_none() { self.hc(r, Act::QuizPick(i)); }
        }
        y += 2 * (bh + self.px(12.));
        if let Some(p) = q.picked {
            cc.text(if p == q.answer { "Bonne réponse !" } else { "Raté : la bonne réponse est en vert." }, f.bold, if p == q.answer { th().green } else { th().red }, rect(0, y, self.px(400.), self.px(36.)), L);
            self.button(cc, rect(cc.w - self.px(200.), y, self.px(200.), self.px(36.)), "Question suivante", Act::QuizNext);
            y += self.px(48.);
        }
        y
    }

    // ---------- Settings ----------

    fn settings(&mut self, cc: &mut Canvas, st: &State, top: i32) -> i32 {
        let f = self.f;
        let s = self.scale;
        let mut y = top;
        let rh = self.px(58.);
        self.card_bg(cc, rect(0, y, cc.w, rh * TOGGLES.len() as i32 + self.px(16.)));
        y += self.px(8.);
        for (i, (name, help)) in TOGGLES.iter().enumerate() {
            let on = toggle_value(st, i);
            let (sw, sh) = (self.px(40.), self.px(22.));
            let sx = cc.w - sw - self.px(22.);
            cc.text(name, f.bold, th().ink, rect(self.px(20.), y + self.px(8.), cc.w - self.px(100.), self.px(20.)), L);
            cc.text(help, f.small, th().muted, rect(self.px(20.), y + self.px(28.), cc.w - self.px(100.), self.px(20.)), L);
            cc.rrect(sx as f32, (y + self.px(17.)) as f32, sw as f32, sh as f32, sh as f32 / 2., if on { th().teal } else { th().off }, 1.);
            cc.circle(if on { sx + sw - sh / 2 } else { sx + sh / 2 } as f32, (y + self.px(17.) + sh / 2) as f32, sh as f32 / 2. - 3. * s, 0xFFFFFF, 1.);
            self.hc(rect(0, y, cc.w, rh), Act::Toggle(i));
            if i + 1 < TOGGLES.len() { cc.rrect(self.px(20.) as f32, (y + rh - 1) as f32, (cc.w - self.px(40.)) as f32, 1., 0., th().ink, LINE_A); }
            y += rh;
        }
        y += self.px(24.);
        // Choices: Flash key, bubbles, theme.
        let set = &st.settings;
        let current = [set.flash_f as u8, set.bubble_side, set.bubble_size, set.bubble_time, set.theme, set.text_size, set.open_with, set.build_rank, set.lang];
        let ch = self.px(16.) + CHOICES.len() as i32 * self.px(46.);
        self.card_bg(cc, rect(0, y, cc.w, ch));
        let mut cy = y + self.px(12.);
        for (id, label, values) in CHOICES {
            cc.text(label, f.bold, th().ink, rect(self.px(20.), cy, self.px(200.), self.px(30.)), L);
            let mut x = self.px(220.);
            for (v, name) in values.iter().enumerate() { x += self.chip(cc, x, cy + self.px(1.), name, current[id as usize] == v as u8, Act::Set(id, v as u8)); }
            cy += self.px(46.);
        }
        y += ch + self.px(24.);
        self.card_bg(cc, rect(0, y, cc.w, self.px(76.)));
        cc.text("Volume de la voix", f.bold, th().ink, rect(self.px(20.), y + self.px(12.), self.px(300.), self.px(20.)), L);
        cc.text(if st.settings.voice { "La voix est activée." } else { "La voix est désactivée : Blue ne parle pas." }, f.small, th().muted, rect(self.px(20.), y + self.px(36.), self.px(320.), self.px(20.)), L);
        let mut bx = cc.w - self.px(380.);
        for (t, a, bw) in [("−", Some(Act::VolDown), self.px(36.)), ("", None, self.px(76.)), ("+", Some(Act::VolUp), self.px(36.))] {
            let r = rect(bx, y + self.px(20.), bw, self.px(36.));
            let label = if a.is_none() { format!("{} %", st.settings.volume) } else { t.to_string() };
            cc.rrect(r.left as f32, r.top as f32, bw as f32, self.px(36.) as f32, 8. * s, th().ink, BUTTON_A);
            cc.text(&label, f.bold, th().ink, r, C);
            if let Some(a) = a { self.hc(r, a); }
            bx += bw + self.px(6.);
        }
        self.button(cc, rect(cc.w - self.px(196.), y + self.px(20.), self.px(176.), self.px(36.)), "Tester la voix", Act::Test);
        y += self.px(96.);
        if !st.info.is_empty() { cc.text(&st.info, f.small, th().teal, rect(0, y, cc.w, self.px(20.)), L); y += self.px(28.); }
        cc.text("Données : Riot Data Dragon et notes de patch, statistiques publiques OP.GG (Lolalytics en secours). Blue ne lit que les API officielles du client et de la partie : jamais la mémoire du jeu ni l'écran.", f.small, th().muted, RECT { left: 0, top: y, right: cc.w, bottom: y + self.px(40.) }, DT_LEFT | DT_WORDBREAK);
        y += self.px(52.);
        // Is League in a mode where the bubbles can show?
        let (wl, wc) = match st.league_window {
            Some(0) => ("League est en plein écran : les bulles ne peuvent pas s'afficher. Passe en « Plein écran fenêtré » (Paramètres du jeu > Vidéo).", th().red),
            Some(_) => ("League est en fenêtre ou en plein écran fenêtré : les bulles s'afficheront.", th().green),
            None => ("Mode d'affichage de League inconnu (lance le client pour le vérifier).", th().muted),
        };
        self.card_bg(cc, rect(0, y, cc.w, self.px(64.)));
        cc.text("Affichage de League", f.bold, th().ink, rect(self.px(20.), y + self.px(10.), self.px(400.), self.px(22.)), L);
        cc.text(wl, f.small, wc, rect(self.px(20.), y + self.px(34.), cc.w - self.px(40.), self.px(20.)), L);
        y += self.px(80.);
        // Feedback: a French form on GitHub, or a ready-made message for Discord.
        self.card_bg(cc, rect(0, y, cc.w, self.px(64.)));
        cc.text("Ton avis sur Blue", f.bold, th().ink, rect(self.px(20.), y + self.px(10.), self.px(400.), self.px(22.)), L);
        cc.text("Un bug, une idée, ce qui te plaît : chaque retour aide à améliorer Blue.", f.small, th().muted, rect(self.px(20.), y + self.px(34.), self.px(520.), self.px(20.)), L);
        self.button(cc, rect(cc.w - self.px(380.), y + self.px(14.), self.px(176.), self.px(36.)), "Copier pour Discord", Act::Feedback(1));
        self.button(cc, rect(cc.w - self.px(196.), y + self.px(14.), self.px(176.), self.px(36.)), "Donner mon avis", Act::Feedback(0));
        y += self.px(80.);
        // Version, and the update when one is out.
        self.card_bg(cc, rect(0, y, cc.w, self.px(64.)));
        cc.text(&format!("Blue {}", crate::install::VERSION), f.bold, th().ink, rect(self.px(20.), y + self.px(10.), self.px(300.), self.px(22.)), L);
        let (line, col) = match &st.update { Some(v) => (format!("La version {v} est disponible."), th().teal), None => ("Tu as la dernière version.".to_string(), th().muted) };
        cc.text(&line, f.small, col, rect(self.px(20.), y + self.px(34.), self.px(400.), self.px(20.)), L);
        if st.update.is_some() { self.button(cc, rect(cc.w - self.px(260.), y + self.px(14.), self.px(240.), self.px(36.)), "Télécharger la mise à jour", Act::Update); }
        y += self.px(80.);
        self.button(cc, rect(0, y, self.px(190.), self.px(36.)), "Rapport de bug (zip)", Act::BugReport);
        self.button(cc, rect(self.px(202.), y, self.px(150.), self.px(36.)), "Quitter Blue", Act::Quit);
        let r = rect(self.px(364.), y, self.px(150.), self.px(36.));
        cc.rrect(r.left as f32, r.top as f32, self.px(150.) as f32, self.px(36.) as f32, 8. * s, th().red, 0.16);
        cc.text("Désinstaller", f.bold, th().red, r, C);
        self.hc(r, Act::Uninstall);
        y += self.px(56.);
        // Riot's required notice for apps built on its games and APIs.
        let legal = "Blue n'est pas approuvé par Riot Games et ne reflète pas les opinions de Riot Games ni de quiconque officiellement impliqué dans la production ou la gestion des propriétés de Riot Games. Riot Games et toutes les propriétés associées sont des marques commerciales ou des marques déposées de Riot Games, Inc.";
        let lw = cc.w - self.px(16.);
        let lh = draw::measure(cc.dc, legal, f.small, lw);
        cc.text(legal, f.small, th().muted, rect(0, y, lw, lh + self.px(4.)), DT_LEFT | DT_WORDBREAK);
        y + lh + self.px(16.)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rank_names_and_colors_survive() {
        assert_eq!(super::tier_fr("GOLD"), "Or");
        assert_eq!(super::tier_fr("gold"), "Or");
        assert_ne!(super::tier_color("GOLD"), super::tier_color(""));
    }
    #[test]
    fn search_reads_names_as_people_type_them() {
        use super::{fold, matches};
        assert_eq!(matches("Kai'Sa", &fold("kaisa")), Some(0));
        assert_eq!(matches("Miss Fortune", "mf"), Some(1));
        assert_eq!(matches("Épée du roi déchu", &fold("ROI")), Some(2));
        assert_eq!(matches("Lame d'infini", &fold("d'infini")), Some(3));
        assert_eq!(matches("Garen", "x"), None);
    }
}
