//! The player's choices, as plain key=value lines in %APPDATA%\Blue\settings.ini.
use crate::net::dir;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub voice: bool,
    pub volume: u16,
    pub overlay: bool,
    pub timers: bool,
    pub items: bool,
    pub coaching: bool,
    pub auto_runes: bool,
    pub auto_items: bool,
    pub startup: bool,
    /// Ctrl+Alt+B: everything in game goes quiet until pressed again; the menu still works.
    pub muted: bool,
    /// Ranked focus: in game, only objective timers; no advice at all.
    pub focus: bool,
    pub auto_spells: bool,
    /// Flash on F (true) or D (false), for importing summoner spells.
    pub flash_f: bool,
    /// Notices: side (0 right, 1 left), size (0 small, 1 normal, 2 large), how long (0 short, 1 normal, 2 long).
    pub bubble_side: u8,
    pub bubble_size: u8,
    pub bubble_time: u8,
    pub theme: u8,
    /// When the window opens: 0 at Windows start, 1 when the League client opens.
    pub open_with: u8,
    /// Build stats from: 0 Emerald+, 1 the player's rank, 2 the rank above.
    pub build_rank: u8,
    /// Hides Riot IDs and other players' ranks, for streams.
    pub streamer: bool,
    /// 0 French, 1 English; by default the language of Windows.
    pub lang: u8,
    /// 0 normal, 1 bigger (the window grows by 15 %).
    pub text_size: u8,
    /// Favorite champions (Data Dragon ids), shown first.
    pub favorites: Vec<String>,
    /// Friends (puuid) the player wants to hear about when they start a game.
    pub fav_friends: Vec<String>,
    pub sidebar_open: bool,
    /// At each level, which skill the build levels.
    pub skills: bool,
    /// The skill order and combos, on screen the whole game.
    pub spells: bool,
    /// Where the window was left, restored at the next start (None: centered).
    pub window: Option<(i32, i32)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { voice: false, volume: 80, overlay: true, timers: true, items: true, coaching: true, auto_runes: true, auto_items: true, startup: true, muted: false, focus: false, auto_spells: true, flash_f: true, bubble_side: 0, bubble_size: 1, bubble_time: 1, theme: 0, text_size: 0, open_with: 0, build_rank: 0, streamer: false, lang: crate::i18n::system_default(), favorites: Vec::new(), fav_friends: Vec::new(), sidebar_open: false, window: None, skills: true, spells: true }
    }
}

impl Settings {
    pub fn load() -> Settings { Settings::parse(&std::fs::read_to_string(dir().join("settings.ini")).unwrap_or_default()) }
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let b = v == "1" || v.eq_ignore_ascii_case("true");
            match k {
                "voice" => s.voice = b, "volume" => s.volume = v.parse().unwrap_or(80).min(100), "overlay" => s.overlay = b, "timers" => s.timers = b,
                "items" => s.items = b, "coaching" => s.coaching = b, "auto_runes" => s.auto_runes = b, "auto_items" => s.auto_items = b,
                "startup" => s.startup = b, "muted" => s.muted = b, "focus" => s.focus = b, "auto_spells" => s.auto_spells = b, "flash_f" => s.flash_f = b,
                "bubble_side" => s.bubble_side = v.parse::<u8>().unwrap_or(0).min(1), "bubble_size" => s.bubble_size = v.parse::<u8>().unwrap_or(1).min(2),
                "bubble_time" => s.bubble_time = v.parse::<u8>().unwrap_or(1).min(2), "theme" => s.theme = v.parse::<u8>().unwrap_or(0).min(2), "text_size" => s.text_size = v.parse::<u8>().unwrap_or(0).min(1), "open_with" => s.open_with = v.parse::<u8>().unwrap_or(0).min(1), "build_rank" => s.build_rank = v.parse::<u8>().unwrap_or(0).min(2), "streamer" => s.streamer = b, "lang" => s.lang = v.parse::<u8>().unwrap_or(0).min(1),
                "sidebar_open" => s.sidebar_open = b, "skills" => s.skills = b, "spells" => s.spells = b,
                "window" => s.window = v.split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?))),
                "favorites" => s.favorites = v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect(),
                "fav_friends" => s.fav_friends = v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect(), _ => {}
            }
        }
        s
    }
    pub fn save(&self) {
        let b = |x: bool| if x { 1 } else { 0 };
        let text = format!("voice={}\nvolume={}\noverlay={}\ntimers={}\nitems={}\ncoaching={}\nauto_runes={}\nauto_items={}\nstartup={}\nmuted={}\nfocus={}\nauto_spells={}\nflash_f={}\nbubble_side={}\nbubble_size={}\nbubble_time={}\ntheme={}\nfavorites={}\nsidebar_open={}\nwindow={}\nskills={}\nspells={}\ntext_size={}\nopen_with={}\nbuild_rank={}\nstreamer={}\nfav_friends={}\nlang={}\n",
            b(self.voice), self.volume, b(self.overlay), b(self.timers), b(self.items), b(self.coaching), b(self.auto_runes), b(self.auto_items), b(self.startup), b(self.muted),
            b(self.focus), b(self.auto_spells), b(self.flash_f), self.bubble_side, self.bubble_size, self.bubble_time, self.theme, self.favorites.join(","), b(self.sidebar_open), self.window.map(|(x, y)| format!("{x},{y}")).unwrap_or_default(), b(self.skills), b(self.spells), self.text_size, self.open_with, self.build_rank, b(self.streamer), self.fav_friends.join(","), self.lang);
        let _ = std::fs::write(dir().join("settings.ini"), text);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn round_trip_and_defaults() {
        let s = super::Settings::parse("voice=0\nvolume=250\njunk\n");
        assert!(!s.voice && s.volume == 100 && s.timers);
        assert!(!super::Settings::default().voice, "the voice is opt-in");
        let mut f = super::Settings::default();
        f.favorites = vec!["Jinx".into(), "Ahri".into()];
        f.theme = 2;
        f.bubble_side = 1;
        assert_eq!(super::Settings::parse("favorites=Jinx,Ahri\ntheme=2\nbubble_side=1"), f);
    }
}
