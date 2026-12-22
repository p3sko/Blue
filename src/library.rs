//! What the menu's pages browse outside a game: tier lists, champion abilities, the player's profile and match history.
//! Each is fetched on a short-lived thread when a page first needs it, then kept in the shared state.
use crate::lcu::Lcu;
use crate::net::cached_json;
use serde_json::Value;
use std::time::Duration;

const DAY: Duration = Duration::from_secs(86_400);

#[derive(Clone, Debug, Default)]
pub struct TierRow { pub key: u32, pub position: String, pub tier: u8, pub rank: u32, pub win: f32, pub pick: f32, pub ban: f32, pub games: u32 }

/// Every champion in every role it is played, for one rank filter ("gold", "all"...). Positions in OP.GG's spelling ("TOP").
pub fn tier_list(tier: &str) -> Option<Vec<TierRow>> {
    let v = cached_json(&format!("tier-{tier}.json"), &format!("https://lol-api-champion.op.gg/api/global/champions/ranked?tier={tier}"), DAY)?;
    let mut out = Vec::new();
    for c in v["data"].as_array()? {
        let key = c["id"].as_u64().unwrap_or(0) as u32;
        for p in c["positions"].as_array().into_iter().flatten() {
            let s = &p["stats"];
            // A champion counts in a role when at least 1 game in 10 of theirs is played there.
            if s["role_rate"].as_f64().unwrap_or(0.) < 0.1 { continue; }
            out.push(TierRow {
                key, position: p["name"].as_str().unwrap_or("").to_string(),
                tier: s["tier_data"]["tier"].as_u64().unwrap_or(5) as u8, rank: s["tier_data"]["rank"].as_u64().unwrap_or(999) as u32,
                win: s["win_rate"].as_f64().unwrap_or(0.) as f32, pick: s["pick_rate"].as_f64().unwrap_or(0.) as f32,
                ban: s["ban_rate"].as_f64().unwrap_or(0.) as f32, games: s["play"].as_u64().unwrap_or(0) as u32,
            });
        }
    }
    Some(out)
}

/// The ARAM tier list: one row per champion, position "ARAM".
pub fn tier_list_aram() -> Option<Vec<TierRow>> {
    let v = cached_json("tier-aram.json", "https://lol-api-champion.op.gg/api/global/champions/aram?tier=all", DAY)?;
    Some(v["data"].as_array()?.iter().map(|c| {
        let s = &c["average_stats"];
        TierRow { key: c["id"].as_u64().unwrap_or(0) as u32, position: "ARAM".into(), tier: s["tier_data"]["tier"].as_u64().unwrap_or(5) as u8, rank: s["tier_data"]["rank"].as_u64().unwrap_or(999) as u32,
            win: s["win_rate"].as_f64().unwrap_or(0.) as f32, pick: s["pick_rate"].as_f64().unwrap_or(0.) as f32, ban: s["ban_rate"].as_f64().unwrap_or(0.) as f32, games: s["play"].as_u64().unwrap_or(0) as u32 }
    }).collect())
}

#[derive(Clone, Debug, Default)]
pub struct Ability { pub key: &'static str, pub name: String, pub desc: String, pub cooldown: String, pub image: String }

#[derive(Clone, Debug, Default)]
pub struct ChampDetail { pub title: String, pub abilities: Vec<Ability> }

/// Riot's ability texts carry markup (<br>, <magicDamage>...): plain text for the menu.
pub fn strip_html(s: &str) -> String {
    let mut out = String::new();
    let mut tag = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => { in_tag = true; tag.clear(); }
            '>' if in_tag => { in_tag = false; if tag.starts_with("br") || tag.starts_with("/li") || tag.starts_with("li") { out.push('\n'); } }
            _ if in_tag => tag.push(c.to_ascii_lowercase()),
            _ => out.push(c),
        }
    }
    let lines: Vec<String> = out.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect();
    lines.join("\n")
}

pub fn champ_detail(version: &str, id: &str) -> Option<ChampDetail> {
    let v = cached_json(&format!("champ-{id}-{}-{version}.json", crate::i18n::ddragon_locale()), &format!("https://ddragon.leagueoflegends.com/cdn/{version}/data/{}/champion/{id}.json", crate::i18n::ddragon_locale()), DAY * 30)?;
    let c = &v["data"][id];
    let p = &c["passive"];
    let mut abilities = vec![Ability { key: "P", name: p["name"].as_str()?.into(), desc: strip_html(p["description"].as_str().unwrap_or("")), cooldown: String::new(), image: p["image"]["full"].as_str().unwrap_or("").trim_end_matches(".png").into() }];
    for (s, key) in c["spells"].as_array()?.iter().zip(["Q", "W", "E", "R"]) {
        abilities.push(Ability {
            key, name: s["name"].as_str().unwrap_or("").into(), desc: strip_html(s["description"].as_str().unwrap_or("")),
            cooldown: s["cooldownBurn"].as_str().unwrap_or("").into(), image: s["image"]["full"].as_str().unwrap_or("").trim_end_matches(".png").into(),
        });
    }
    Some(ChampDetail { title: c["title"].as_str().unwrap_or("").into(), abilities })
}

#[derive(Clone, Debug, Default)]
pub struct RankLine { /** The best rank of the season ("GOLD", "II"), own profile only. */ pub best: Option<(String, String)>, pub queue: String, pub tier: String, pub division: String, pub lp: i64, pub wins: u32, pub losses: u32 }

#[derive(Clone, Debug, Default)]
pub struct GameRow { pub lane: &'static str, pub id: u64, pub vision: u32, pub dmg: u32, pub gold: u32, pub champ: u32, pub win: bool, pub k: u32, pub d: u32, pub a: u32, pub cs: u32, pub items: Vec<u32>, pub spells: [u32; 2], pub duration: u32, pub created_ms: u64, pub queue: u32, pub level: u32,
    /// Surrendered before it started: it says nothing about anyone.
    pub remake: bool, pub taken: u32, pub objectives: u32, pub wards: u32, pub pinks: u32, pub first_blood: bool,
    /// Largest multikill (2 a double... 5 a penta), then how many of each from doubles to pentas.
    pub multi: u32, pub multis: [u32; 4],
    /// Keystone and second tree.
    pub runes: [u32; 2] }

#[derive(Clone, Debug, Default)]
pub struct Profile { pub name: String, pub level: u32, pub icon: u32, pub ranks: Vec<RankLine>, pub games: Vec<GameRow>, /** The three highest masteries (champion keys). */ pub mastery: Vec<u32> }

pub fn queue_name(q: u32) -> &'static str {
    match q { 420 => "Classée Solo/Duo", 440 => "Classée Flex", 400 => "Normale (draft)", 430 => "Normale", 450 => "ARAM", 2400 => "ARAM du chaos", 480 | 490 => "Partie rapide", 700 => "Clash", 870 | 880 | 890 => "Contre l'IA", 1700 | 1710 | 1750 => "Arena", 900 | 1010 | 1900 => "URF", 0 => "Personnalisée", _ => "Partie" }
}

/// The player's own profile, ranks and games, from the League client (open client needed).
pub fn profile(c: &Lcu) -> Option<Profile> {
    let me = c.get("/lol-summoner/v1/current-summoner")?;
    let name = match (me["gameName"].as_str(), me["tagLine"].as_str()) { (Some(n), Some(t)) => format!("{n}#{t}"), _ => me["displayName"].as_str().unwrap_or("?").to_string() };
    let mut p = Profile { name, level: me["summonerLevel"].as_u64().unwrap_or(0) as u32, icon: me["profileIconId"].as_u64().unwrap_or(0) as u32, ..Default::default() };
    let ranked = c.get("/lol-ranked/v1/current-ranked-stats").unwrap_or_default();
    for (q, label) in [("RANKED_SOLO_5x5", "Solo/Duo"), ("RANKED_FLEX_SR", "Flex")] {
        let r = &ranked["queueMap"][q];
        let tier = r["tier"].as_str().unwrap_or("");
        let best = r["highestTier"].as_str().filter(|t| !t.is_empty() && *t != "NONE").map(|t| (t.to_string(), r["highestDivision"].as_str().unwrap_or("").replace("NA", "")));
        p.ranks.push(RankLine { best, queue: label.into(), tier: if tier == "NONE" { String::new() } else { tier.into() }, division: r["division"].as_str().unwrap_or("").replace("NA", ""), lp: r["leaguePoints"].as_i64().unwrap_or(0), wins: r["wins"].as_u64().unwrap_or(0) as u32, losses: r["losses"].as_u64().unwrap_or(0) as u32 });
    }
    // No history means a failed read, tried again later: an empty profile would stay on screen for good.
    let puuid = me["puuid"].as_str().unwrap_or("");
    let h = c.get("/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex=49")?;
    p.games = parse_games(&archive(puuid, h));
    p.mastery = top_mastery(c, puuid);
    Some(p)
}

/// One player of a finished game, as the match history shows them.
#[derive(Clone, Debug, Default)]
pub struct Line { pub pid: u32, pub name: String, pub champ: u32, pub team: u32, pub win: bool, pub k: u32, pub d: u32, pub a: u32, pub cs: u32, pub gold: u32, pub dmg: u32, pub vision: u32, pub level: u32, pub items: Vec<u32>, pub spells: [u32; 2] }

/// All ten players of a game from the client (`/lol-match-history/v1/games/{id}`).
pub fn game_detail(c: &Lcu, id: u64) -> Option<Vec<Line>> { parse_detail(&c.get(&format!("/lol-match-history/v1/games/{id}"))?) }

pub fn parse_detail(g: &Value) -> Option<Vec<Line>> {
    let ids = g["participantIdentities"].as_array().cloned().unwrap_or_default();
    let lines: Vec<Line> = g["participants"].as_array()?.iter().map(|p| {
        let s = &p["stats"];
        let u = |k: &str| s[k].as_u64().unwrap_or(0) as u32;
        let who = ids.iter().find(|i| i["participantId"] == p["participantId"]).map(|i| &i["player"]);
        let name = who.and_then(|w| w["gameName"].as_str().filter(|n| !n.is_empty()).or(w["summonerName"].as_str())).unwrap_or("").to_string();
        Line {
            pid: p["participantId"].as_u64().unwrap_or(0) as u32, name, champ: p["championId"].as_u64().unwrap_or(0) as u32, team: p["teamId"].as_u64().unwrap_or(0) as u32, win: s["win"].as_bool().unwrap_or(false),
            k: u("kills"), d: u("deaths"), a: u("assists"), cs: u("totalMinionsKilled") + u("neutralMinionsKilled"), gold: u("goldEarned"),
            dmg: u("totalDamageDealtToChampions"), vision: u("visionScore"), level: u("champLevel"),
            items: (0..7).map(|i| u(&format!("item{i}"))).collect(), spells: [p["spell1Id"].as_u64().unwrap_or(0) as u32, p["spell2Id"].as_u64().unwrap_or(0) as u32],
        }
    }).collect();
    (!lines.is_empty()).then_some(lines)
}

/// The client only ever gives the range it was first asked for (20 games when its own profile page came first), so Blue keeps
/// every game it has seen: the history grows with use.
fn archive(puuid: &str, fresh: Value) -> Value {
    if puuid.is_empty() { return fresh; }
    let file = crate::net::dir().join(format!("history-{}.json", &puuid[..puuid.len().min(12)]));
    let kept: Value = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let all = merge_games(&kept, fresh, 300);
    // Written aside first: a crash halfway must not cost the archive.
    let tmp = file.with_extension("part");
    if all != kept && std::fs::write(&tmp, all.to_string()).is_ok() { let _ = std::fs::rename(&tmp, &file); }
    all
}

/// Both lists without doubles, newest first, at most `max`; other players' names are not kept.
fn merge_games(kept: &Value, mut fresh: Value, max: usize) -> Value {
    let mut all: Vec<Value> = fresh["games"]["games"].as_array_mut().map(std::mem::take).unwrap_or_default();
    for g in kept["games"]["games"].as_array().into_iter().flatten() { if !all.iter().any(|x| x["gameId"] == g["gameId"]) { all.push(g.clone()); } }
    all.sort_by_key(|g| std::cmp::Reverse(g["gameCreation"].as_u64()));
    all.truncate(max);
    for g in &mut all { if let Some(o) = g.as_object_mut() { o.remove("participantIdentities"); } }
    serde_json::json!({"games": {"games": all}})
}

pub fn parse_games(h: &Value) -> Vec<GameRow> {
    let mut games = h["games"]["games"].as_array().into_iter().flatten().filter_map(|g| {
        let part = g["participants"].as_array()?.first()?;
        let s = &part["stats"];
        let u = |k: &str| s[k].as_u64().unwrap_or(0) as u32;
        let secs = g["gameDuration"].as_u64().unwrap_or(0) as u32;
        Some(GameRow {
            remake: s["gameEndedInEarlySurrender"].as_bool().unwrap_or(false) || (1..300).contains(&secs),
            taken: u("totalDamageTaken"), objectives: u("damageDealtToObjectives"), wards: u("wardsPlaced"), pinks: u("visionWardsBoughtInGame"), first_blood: s["firstBloodKill"].as_bool().unwrap_or(false),
            multi: u("largestMultiKill"), multis: [u("doubleKills"), u("tripleKills"), u("quadraKills"), u("pentaKills")], runes: [u("perk0"), u("perkSubStyle")],
            lane: crate::insights::role_of(part["timeline"]["lane"].as_str().unwrap_or(""), part["timeline"]["role"].as_str().unwrap_or("")),
            id: g["gameId"].as_u64().unwrap_or(0), vision: u("visionScore"), dmg: u("totalDamageDealtToChampions"), gold: u("goldEarned"),
            champ: part["championId"].as_u64()? as u32, win: s["win"].as_bool().unwrap_or(false),
            k: u("kills"), d: u("deaths"), a: u("assists"), cs: u("totalMinionsKilled") + u("neutralMinionsKilled"), level: u("champLevel"),
            items: (0..7).map(|i| u(&format!("item{i}"))).collect(), spells: [part["spell1Id"].as_u64().unwrap_or(0) as u32, part["spell2Id"].as_u64().unwrap_or(0) as u32],
            duration: secs, created_ms: g["gameCreation"].as_u64().unwrap_or(0), queue: g["queueId"].as_u64().unwrap_or(0) as u32,
        })
    }).collect::<Vec<_>>();
    // Newest first, whatever order the client sends.
    games.sort_by(|a, b| b.created_ms.cmp(&a.created_ms));
    games
}

/// One entry of the patch notes: a champion or an item, why it changed, and the changes.
#[derive(Clone, Debug, Default)]
pub struct PatchEntry { pub title: String, pub champ: Option<String>, pub item: Option<u32>, pub context: String, pub changes: Vec<String> }

/// "16.23.1" (Data Dragon) is patch 26.23 in Riot's notes.
pub fn patch_name(version: &str) -> Option<(u32, u32)> {
    let mut p = version.split('.');
    Some((p.next()?.parse::<u32>().ok()? + 10, p.next()?.parse().ok()?))
}

/// The French patch notes of this version, or of the one before when they are not out yet.
pub fn patch_notes(version: &str) -> Option<((u32, u32), Vec<PatchEntry>)> {
    let (major, minor) = patch_name(version)?;
    for m in [minor, minor.saturating_sub(1)] {
        let name = format!("{major}-{m}");
        let path = crate::net::dir().join("cache").join(format!("patch-{}-{name}.html", crate::i18n::web_locale()));
        let html = std::fs::read_to_string(&path).ok().or_else(|| {
            let r = crate::net::web().get(&format!("https://www.leagueoflegends.com/{}/news/game-updates/league-of-legends-patch-{name}-notes", crate::i18n::web_locale())).call().ok()?;
            let body = r.into_string().ok()?;
            let _ = std::fs::write(&path, &body);
            Some(body)
        });
        if let Some(entries) = html.map(|h| parse_patch(&h)).filter(|e| !e.is_empty()) { return Some(((major, m), entries)); }
    }
    None
}

pub fn parse_patch(html: &str) -> Vec<PatchEntry> {
    let unescape = |s: &str| s.replace("&nbsp;", " ").replace("&#x27;", "'").replace("&#39;", "'").replace("&quot;", "\"").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">");
    let text = |s: &str| unescape(&strip_html(s));
    let starts: Vec<usize> = html.match_indices("<h3 class=\"change-title\"").map(|m| m.0).collect();
    let mut out = Vec::new();
    for (n, &s) in starts.iter().enumerate() {
        // Byte offsets moved back onto a character boundary: the page is full of accents.
        let fit = |mut i: usize| { while !html.is_char_boundary(i) { i -= 1; } i };
        let end = fit(starts.get(n + 1).copied().unwrap_or(html.len()).min(s + 20_000));
        let block = &html[s..end];
        // The picture just before the title says what it is: img/champion/Annie.png or img/item/3003.png.
        let before = &html[fit(s.saturating_sub(700))..s];
        let pick = |key: &str| before.rfind(key).map(|i| before[i + key.len()..].split('.').next().unwrap_or("").to_string());
        let champ = pick("img/champion/").filter(|c| !c.is_empty());
        let item = pick("img/item/").and_then(|i| i.parse().ok());
        let title = block.find("</h3>").map(|e| text(&block[..e])).unwrap_or_default();
        let context = block.find("<blockquote").and_then(|b| block[b..].find("</blockquote>").map(|e| text(&block[b..b + e]))).unwrap_or_default();
        let mut changes = Vec::new();
        let mut rest = block;
        while let Some(p) = rest.find(|c| c == '<').and_then(|_| { let h = rest.find("<h4"); let li = rest.find("<li"); match (h, li) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) } }) {
            let close = if rest[p..].starts_with("<h4") { "</h4>" } else { "</li>" };
            let Some(e) = rest[p..].find(close) else { break };
            let line = text(&rest[p..p + e]);
            if !line.is_empty() { changes.push(if close == "</h4>" { format!("▸ {line}") } else { line }); }
            rest = &rest[p + e + close.len()..];
        }
        if !title.is_empty() { out.push(PatchEntry { title, champ, item, context, changes }); }
    }
    out
}

/// One finished game minute by minute: (minute, [(participant id, total gold, CS)]).
pub type Timeline = Vec<(u32, Vec<(u32, u32, u32)>)>;

pub fn timeline(c: &Lcu, id: u64) -> Option<Timeline> { parse_timeline(&c.get(&format!("/lol-match-history/v1/game-timelines/{id}"))?) }

pub fn parse_timeline(v: &Value) -> Option<Timeline> {
    let frames = v["frames"].as_array()?;
    let out: Timeline = frames.iter().map(|f| {
        let minute = (f["timestamp"].as_u64().unwrap_or(0) / 60_000) as u32;
        let players = f["participantFrames"].as_object().map(|o| o.values().map(|p| {
            let u = |k: &str| p[k].as_u64().unwrap_or(0) as u32;
            (u("participantId"), u("totalGold"), u("minionsKilled") + u("jungleMinionsKilled"))
        }).collect()).unwrap_or_default();
        (minute, players)
    }).collect();
    (out.len() > 1).then_some(out)
}

/// "Name#TAG" in a URL query: everything but unreserved characters percent-encoded (UTF-8).
pub fn url_encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// One player of the running game, from the Riot ID the scoreboard shows: solo rank (None: unranked) and mastery points on the
/// champion they play. Answers at once; their results come apart (`form`), as a history takes seconds.
#[derive(Clone, Debug, Default)]
pub struct Scout { pub puuid: String, pub rank: Option<RankLine>, pub points: u64 }

/// (games, wins) over a player's last games on Summoner's Rift, then on the champion they play now. The client hides other
/// players' ranked losses (always 0), so their win rate can only come from these.
#[derive(Clone, Copy, Debug, Default)]
pub struct Form { pub all: (u32, u32), pub on: (u32, u32) }

/// None: not found (hidden name, client closed).
pub fn scout(c: &Lcu, riot_id: &str, champ: u32) -> Option<Scout> {
    let (name, tag) = riot_id.split_once('#')?;
    let s = c.get(&format!("/lol-summoner/v1/alias/lookup?gameName={}&tagLine={}", url_encode(name), url_encode(tag)))?;
    let puuid = s["puuid"].as_str()?;
    let r = c.get(&format!("/lol-ranked/v1/ranked-stats/{puuid}")).unwrap_or_default();
    let solo = &r["queueMap"]["RANKED_SOLO_5x5"];
    let tier = solo["tier"].as_str().unwrap_or("");
    let rank = (!tier.is_empty() && tier != "NONE").then(|| RankLine { best: None, queue: "Solo/Duo".into(), tier: tier.into(), division: solo["division"].as_str().unwrap_or("").replace("NA", ""), lp: solo["leaguePoints"].as_i64().unwrap_or(0), wins: solo["wins"].as_u64().unwrap_or(0) as u32, losses: solo["losses"].as_u64().unwrap_or(0) as u32 });
    let m = c.get(&format!("/lol-champion-mastery/v1/{puuid}/champion-mastery")).unwrap_or_default();
    let points = m.as_array().into_iter().flatten().find(|x| x["championId"].as_u64() == Some(champ as u64)).and_then(|x| x["championPoints"].as_u64()).unwrap_or(0);
    Some(Scout { puuid: puuid.into(), rank, points })
}

pub fn form(c: &Lcu, puuid: &str, champ: u32) -> Option<Form> {
    // One history at a time: asked together, Riot's servers make the ten of them time out.
    static GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = GATE.lock().unwrap_or_else(|e| e.into_inner());
    Some(form_of(&parse_games(&c.get(&format!("/lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex=49"))?), champ))
}

fn form_of(games: &[GameRow], champ: u32) -> Form {
    let count = |f: &dyn Fn(&GameRow) -> bool| { let l: Vec<&GameRow> = games.iter().filter(|g| crate::insights::rift(g) && f(g)).collect(); (l.len() as u32, l.iter().filter(|g| g.win).count() as u32) };
    Form { all: count(&|_| true), on: count(&|g| g.champ == champ) }
}

/// How used to their champion a player is, from mastery points (all time) and their last games (None: not read yet).
pub fn habit(points: u64, recent: Option<u32>) -> &'static str {
    match (points, recent.unwrap_or(0)) {
        (p, n) if p >= 100_000 || n >= 15 => "Main",
        (p, n) if p >= 30_000 || n >= 6 => "Habitué",
        (p, n) if p >= 6_000 || n >= 2 => "Occasionnel",
        (0, 0) => "1re fois",
        _ => "Débute",
    }
}

/// A teammate's rank and most played champions, read from the client.
#[derive(Clone, Debug, Default)]
pub struct Ally { pub name: String, pub rank: Option<RankLine>, pub mains: Vec<u32> }

pub fn ally(c: &Lcu, m: &crate::lcu::Mate) -> Option<Ally> {
    let mut a = Ally { name: m.name.clone(), ..Default::default() };
    if a.name.is_empty() {
        if let Some(s) = c.get(&format!("/lol-summoner/v2/summoners/puuid/{}", m.puuid)) {
            a.name = match (s["gameName"].as_str(), s["tagLine"].as_str()) { (Some(n), Some(t)) if !n.is_empty() => format!("{n}#{t}"), _ => s["displayName"].as_str().unwrap_or("").to_string() };
        }
    }
    let r = c.get(&format!("/lol-ranked/v1/ranked-stats/{}", m.puuid)).unwrap_or_default();
    let solo = &r["queueMap"]["RANKED_SOLO_5x5"];
    let tier = solo["tier"].as_str().unwrap_or("");
    if !tier.is_empty() && tier != "NONE" {
        a.rank = Some(RankLine { best: None, queue: "Solo/Duo".into(), tier: tier.into(), division: solo["division"].as_str().unwrap_or("").replace("NA", ""), lp: solo["leaguePoints"].as_i64().unwrap_or(0), wins: solo["wins"].as_u64().unwrap_or(0) as u32, losses: solo["losses"].as_u64().unwrap_or(0) as u32 });
    }
    a.mains = top_mastery(c, &m.puuid);
    Some(a)
}

/// The three champions with the most mastery points.
fn top_mastery(c: &Lcu, puuid: &str) -> Vec<u32> {
    let v = c.get(&format!("/lol-champion-mastery/v1/{puuid}/champion-mastery")).unwrap_or_default();
    let mut list: Vec<(u64, u32)> = v.as_array().into_iter().flatten().filter_map(|x| Some((x["championPoints"].as_u64()?, x["championId"].as_u64()? as u32))).collect();
    list.sort_by(|a, b| b.cmp(a));
    list.into_iter().take(3).map(|x| x.1).collect()
}

/// A friend from the client's friend list.
#[derive(Clone, Debug, Default)]
pub struct Friend { pub name: String, pub puuid: String, pub status: String, pub icon: u32 }

pub fn friends(c: &Lcu) -> Option<Vec<Friend>> {
    let v = c.get("/lol-chat/v1/friends")?;
    let mut list: Vec<Friend> = v.as_array()?.iter().filter_map(|f| {
        let name = match (f["gameName"].as_str(), f["gameTag"].as_str()) { (Some(n), Some(t)) if !n.is_empty() => format!("{n}#{t}"), _ => f["name"].as_str()?.to_string() };
        let status = match (f["availability"].as_str().unwrap_or("offline"), f["lol"]["gameStatus"].as_str().unwrap_or("")) {
            (_, "inGame") => "En partie", (_, "championSelect") => "En sélection", (_, "inQueue") => "En file", ("offline", _) => "Hors ligne", ("mobile", _) => "Mobile", ("away", _) => "Absent", _ => "En ligne",
        };
        Some(Friend { name, puuid: f["puuid"].as_str()?.to_string(), status: status.into(), icon: f["icon"].as_i64().unwrap_or(0).max(0) as u32 })
    }).collect();
    // Online friends first, then by name.
    list.sort_by(|a, b| (a.status == "Hors ligne").cmp(&(b.status == "Hors ligne")).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Some(list)
}

/// A friend's ranks and recent games, through the client (no Riot key needed).
pub fn friend_profile(c: &Lcu, f: &Friend) -> Option<Profile> {
    let mut p = Profile { name: f.name.clone(), icon: f.icon, ..Default::default() };
    if let Some(s) = c.get(&format!("/lol-summoner/v2/summoners/puuid/{}", f.puuid)) { p.level = s["summonerLevel"].as_u64().unwrap_or(0) as u32; p.icon = s["profileIconId"].as_u64().map(|i| i as u32).unwrap_or(p.icon); }
    let ranked = c.get(&format!("/lol-ranked/v1/ranked-stats/{}", f.puuid)).unwrap_or_default();
    for (q, label) in [("RANKED_SOLO_5x5", "Solo/Duo"), ("RANKED_FLEX_SR", "Flex")] {
        let r = &ranked["queueMap"][q];
        let tier = r["tier"].as_str().unwrap_or("");
        p.ranks.push(RankLine { best: None, queue: label.into(), tier: if tier == "NONE" { String::new() } else { tier.into() }, division: r["division"].as_str().unwrap_or("").replace("NA", ""), lp: r["leaguePoints"].as_i64().unwrap_or(0), wins: r["wins"].as_u64().unwrap_or(0) as u32, losses: r["losses"].as_u64().unwrap_or(0) as u32 });
    }
    p.games = parse_games(&c.get(&format!("/lol-match-history/v1/products/lol/{}/matches?begIndex=0&endIndex=19", f.puuid)).unwrap_or_default());
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_patch_notes() {
        // Accents right where the 700-byte look-back lands must not split a character.
        let tricky = format!("{}<h3 class=\"change-title\">Zed</h3>", "é".repeat(400));
        assert_eq!(parse_patch(&tricky).len(), 1);
        let e = parse_patch(include_str!("../tests/patch_sample.html"));
        let annie = e.iter().find(|x| x.title == "Annie").expect("Annie in 26.23");
        assert_eq!(annie.champ.as_deref(), Some("Annie"));
        assert!(annie.context.starts_with("Annie est un peu en difficulté") && annie.changes.iter().any(|c| c.contains("PV de Tibbers") && c.contains("⇒")), "{annie:?}");
        assert!(e.len() >= 13);
        assert_eq!(patch_name("16.23.1"), Some((26, 23)));
    }
    #[test]
    fn timeline_and_url_encoding() {
        let v = serde_json::json!({"frames": [{"timestamp": 0, "participantFrames": {"1": {"participantId": 1, "totalGold": 500}}}, {"timestamp": 60500, "participantFrames": {"1": {"participantId": 1, "totalGold": 1100, "minionsKilled": 8, "jungleMinionsKilled": 1}}}]});
        let t = parse_timeline(&v).unwrap();
        assert_eq!(t[1], (1, vec![(1, 1100, 9)]));
        assert_eq!(url_encode("Pote Un"), "Pote%20Un");
        assert_eq!(url_encode("Élan"), "%C3%89lan");
    }
    #[test]
    fn strips_riot_markup() {
        assert_eq!(strip_html("Inflige <magicDamage>40 dégâts</magicDamage>.<br><br>Puis  revient."), "Inflige 40 dégâts.\nPuis revient.");
    }
    #[test]
    fn parses_history() {
        let h = serde_json::json!({"games": {"games": [{"gameCreation": 1, "gameDuration": 1800, "queueId": 420, "participants": [{"championId": 222, "spell1Id": 4, "spell2Id": 7, "stats": {"win": true, "kills": 8, "deaths": 2, "assists": 5, "totalMinionsKilled": 200, "neutralMinionsKilled": 10, "item0": 3031, "champLevel": 16}}]}]}});
        let g = parse_games(&h);
        assert_eq!(g.len(), 1);
        assert!(g[0].win && g[0].cs == 210 && g[0].items[0] == 3031 && queue_name(g[0].queue) == "Classée Solo/Duo");
    }
    #[test]
    fn archive_keeps_what_the_client_no_longer_gives() {
        let g = |ids: &[u64]| serde_json::json!({"games": {"games": ids.iter().map(|i| serde_json::json!({"gameId": i, "gameCreation": i, "participantIdentities": [1]})).collect::<Vec<_>>()}});
        let ids = |v: Value| v["games"]["games"].as_array().unwrap().iter().map(|x| x["gameId"].as_u64().unwrap()).collect::<Vec<_>>();
        let m = merge_games(&g(&[3, 2, 1]), g(&[5, 4, 3]), 4);
        assert!(m["games"]["games"][0].get("participantIdentities").is_none());
        assert_eq!(ids(m), [5, 4, 3, 2]);
        assert_eq!(ids(merge_games(&Value::Null, g(&[1]), 4)), [1]);
    }
    #[test]
    fn form_counts_the_rift_only_and_habit_reads_points_or_games() {
        let g = |champ, win, queue| GameRow { champ, win, queue, ..Default::default() };
        let f = form_of(&[g(222, true, 420), g(222, false, 440), g(1, true, 400), g(222, true, 450)], 222);
        assert_eq!((f.all, f.on), ((3, 2), (2, 1)));
        assert_eq!([habit(150_000, None), habit(40_000, Some(0)), habit(500, Some(7)), habit(0, Some(0)), habit(900, None)], ["Main", "Habitué", "Habitué", "1re fois", "Débute"]);
    }
}
