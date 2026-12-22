//! Builds, runes, spells, skill order and matchups per champion, role and rank, from OP.GG's public JSON.
//! shortcut: undocumented endpoint, may change without notice; if it breaks, add Lolalytics or U.GG as a second source (docs/research-sites.md).
use crate::net::cached_json;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Runes { pub primary: u32, pub sub: u32, pub perks: Vec<u32> }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Matchup { pub key: u32, pub games: u32, pub win_rate: f32 }

#[derive(Clone, Debug, Default)]
pub struct Build {
    pub champ: String,
    pub win_rate: f32,
    pub games: u32,
    pub starters: Vec<u32>,
    pub core: Vec<u32>,
    pub boots: Option<u32>,
    pub spells: Vec<u32>,
    pub runes: Option<Runes>,
    pub max_order: Vec<String>,
    pub matchups: Vec<Matchup>,
    /// Items players finish with after the core, most played first; and the skill to level at each level (Q, W, E, R).
    pub late: Vec<u32>,
    pub skill_order: Vec<String>,
    /// Alternatives, most played first: rune pages and core builds, each with (games, win rate).
    pub rune_pages: Vec<(Runes, u32, f32)>,
    pub cores: Vec<(Vec<u32>, u32, f32)>,
    /// Every purchase path OP.GG knows (about 15), in buying order: items, games, win rate. What the shop plan follows when the player leaves the main one.
    pub routes: Vec<(Vec<u32>, u32, f32)>,
    /// The role this champion is mostly played in, in OP.GG's spelling ("MID"), to guess an enemy's lane in champion select.
    pub main_position: String,
}

/// The role name OP.GG uses, from either API's spelling (LCU "middle"/"utility", Live "MIDDLE"/"UTILITY").
pub fn opgg_position(p: &str) -> &'static str {
    match p.to_ascii_lowercase().as_str() {
        "top" => "top", "jungle" => "jungle", "middle" | "mid" => "mid", "bottom" | "adc" => "adc", "utility" | "support" => "support", _ => "",
    }
}

/// Builds, runes and matchups always come from Emerald and above: the player's choice, for builds that work.
pub const BUILD_TIER: &str = "emerald_plus";

/// The tier the build stats come from: Emerald+ (0), the player's own (1) or the one above it (2). Unranked players get all ranks.
pub fn build_tier(choice: u8, my_tier: &str) -> String {
    const ORDER: [&str; 8] = ["iron", "bronze", "silver", "gold", "platinum", "emerald", "diamond", "master_plus"];
    let mine = opgg_tier(my_tier);
    match choice {
        1 => mine.to_string(),
        2 => ORDER.iter().position(|t| *t == mine).map(|i| ORDER[(i + 1).min(ORDER.len() - 1)]).unwrap_or("all").to_string(),
        _ => BUILD_TIER.to_string(),
    }
}

/// How the tier reads in the window.
pub fn tier_label(t: &str) -> &'static str {
    match t { "emerald_plus" => "Émeraude+", "iron" => "Fer", "bronze" => "Bronze", "silver" => "Argent", "gold" => "Or", "platinum" => "Platine", "emerald" => "Émeraude", "diamond" => "Diamant", "master_plus" => "Master+", _ => "tous rangs" }
}

/// The rank filter OP.GG accepts, from the LCU's solo queue tier ("GOLD"); unranked players get every rank.
pub fn opgg_tier(t: &str) -> &'static str {
    match t.to_ascii_uppercase().as_str() {
        "IRON" => "iron", "BRONZE" => "bronze", "SILVER" => "silver", "GOLD" => "gold", "PLATINUM" => "platinum",
        "EMERALD" => "emerald", "DIAMOND" => "diamond", "MASTER" | "GRANDMASTER" | "CHALLENGER" | "MASTER_PLUS" => "master_plus", "EMERALD_PLUS" => "emerald_plus", _ => "all",
    }
}

fn ids(v: &Value) -> Vec<u32> { v["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u32)).collect()).unwrap_or_default() }

pub fn parse(v: &Value, champ: &str) -> Option<Build> {
    let d = &v["data"];
    let first = |k: &str| d[k].as_array().and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
    let stats = &d["summary"]["average_stats"];
    let r = first("runes");
    let list = |x: &Value| x.as_array().map(|a| a.iter().filter_map(|n| n.as_u64().map(|n| n as u32)).collect::<Vec<_>>()).unwrap_or_default();
    let runes = r["primary_page_id"].as_u64().map(|p| Runes {
        primary: p as u32,
        sub: r["secondary_page_id"].as_u64().unwrap_or(0) as u32,
        perks: [list(&r["primary_rune_ids"]), list(&r["secondary_rune_ids"]), list(&r["stat_mod_ids"])].concat(),
    });
    let strs = |x: &Value| x.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let matchups = d["counters"].as_array().map(|a| a.iter().filter_map(|c| {
        let games = c["play"].as_u64()? as u32;
        Some(Matchup { key: c["champion_id"].as_u64()? as u32, games, win_rate: c["win"].as_u64()? as f32 / games.max(1) as f32 })
    }).collect()).unwrap_or_default();
    let routes: Vec<(Vec<u32>, u32, f32)> = d["core_items"].as_array().map(|a| a.iter().filter_map(|c| {
            let games = c["play"].as_u64()? as u32;
            Some((ids(c), games, c["win"].as_u64().unwrap_or(0) as f32 / games.max(1) as f32))
        }).collect()).unwrap_or_default();
    Some(Build {
        champ: champ.into(),
        win_rate: stats["win_rate"].as_f64().unwrap_or(0.) as f32,
        games: stats["play"].as_u64().unwrap_or(0) as u32,
        starters: ids(&first("starter_items")),
        core: ids(&first("core_items")),
        boots: ids(&first("boots")).first().copied(),
        spells: ids(&first("summoner_spells")),
        runes,
        max_order: strs(&first("skill_masteries")["ids"]),
        matchups,
        main_position: d["summary"]["positions"][0]["name"].as_str().unwrap_or("").to_string(),
        rune_pages: d["runes"].as_array().map(|a| a.iter().take(3).filter_map(|r| {
            let games = r["play"].as_u64()? as u32;
            Some((Runes { primary: r["primary_page_id"].as_u64()? as u32, sub: r["secondary_page_id"].as_u64().unwrap_or(0) as u32, perks: [list(&r["primary_rune_ids"]), list(&r["secondary_rune_ids"]), list(&r["stat_mod_ids"])].concat() }, games, r["win"].as_u64().unwrap_or(0) as f32 / games.max(1) as f32))
        }).collect()).unwrap_or_default(),
        late: d["last_items"].as_array().map(|a| a.iter().flat_map(ids).fold(Vec::new(), |mut v: Vec<u32>, i| { if !v.contains(&i) { v.push(i) } v })).unwrap_or_default(),
        skill_order: strs(&first("skills")["order"]),
        cores: routes.iter().take(3).cloned().collect(),
        routes,
    })
}

/// champ is Data Dragon's id ("MissFortune"); OP.GG wants it lowercased. Lolalytics answers when OP.GG does not.
pub fn fetch(champ: &str, position: &str, tier: &str, patch: &str) -> Option<Build> {
    let (c, p, t) = (champ.to_ascii_lowercase(), opgg_position(position), opgg_tier(tier));
    let p = if p.is_empty() { "mid" } else { p };
    let url = format!("https://lol-api-champion.op.gg/api/global/champions/ranked/{c}/{p}?tier={t}");
    cached_json(&format!("opgg-{c}-{p}-{t}-{patch}.json"), &url, Duration::from_secs(86_400)).and_then(|v| parse(&v, champ)).filter(|b| !b.core.is_empty())
        .or_else(|| fetch_lolalytics(champ, p, t, patch))
}

/// ARAM: one build per champion (no roles), from OP.GG's ARAM statistics.
pub fn fetch_aram(champ: &str, patch: &str) -> Option<Build> {
    let c = champ.to_ascii_lowercase();
    let v = cached_json(&format!("opgg-aram-{c}-{patch}.json"), &format!("https://lol-api-champion.op.gg/api/global/champions/aram/{c}/none?tier=all"), Duration::from_secs(86_400))?;
    parse(&v, champ).filter(|b| !b.core.is_empty())
}

/// Arena: the most winning items and augments, by augment rarity (silver, gold, prismatic).
#[derive(Clone, Debug, Default)]
pub struct Arena { pub items: Vec<u32>, pub prism: Vec<u32>, pub boots: Option<u32>, pub augments: Vec<(u8, Vec<(Augment, f32)>)> }
#[derive(Clone, Debug, Default)]
pub struct Augment { pub name: String, pub icon: String }

/// Arena items carry a 22xxxx id for a shop item xxxx; prismatic items keep theirs.
fn arena_item(id: u64) -> u32 { if (220_000..230_000).contains(&id) { (id - 220_000) as u32 } else { id as u32 } }

pub fn fetch_arena(champ_key: u32, patch: &str) -> Option<Arena> {
    let v = cached_json(&format!("opgg-arena-{champ_key}-{patch}.json"), &format!("https://lol-api-champion.op.gg/api/global/champions/arena/{champ_key}?tier=all"), Duration::from_secs(86_400))?;
    let names = cached_json("cherry-augments-fr.json", "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/fr_fr/v1/cherry-augments.json", Duration::from_secs(7 * 86_400)).unwrap_or_default();
    Some(parse_arena(&v["data"], &names)).filter(|a| !a.items.is_empty())
}

pub fn parse_arena(d: &Value, names: &Value) -> Arena {
    let ids = |k: &str, n: usize| -> Vec<u32> {
        let mut out = Vec::new();
        for e in d[k].as_array().into_iter().flatten() { for i in e["ids"].as_array().into_iter().flatten().filter_map(|x| x.as_u64()) { let i = arena_item(i); if !out.contains(&i) { out.push(i); } } if out.len() >= n { break; } }
        out.truncate(n);
        out
    };
    let lookup = |id: u64| -> Augment {
        let a = names.as_array().into_iter().flatten().find(|a| a["id"].as_u64() == Some(id));
        let icon = a.and_then(|a| a["augmentSmallIconPath"].as_str()).map(|p| format!("https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/{}", p.trim_start_matches("/lol-game-data/assets/").to_lowercase())).unwrap_or_default();
        Augment { name: a.and_then(|a| a["nameTRA"].as_str()).unwrap_or("").to_string(), icon }
    };
    let augments = d["augment_group"].as_array().into_iter().flatten().map(|g| {
        let mut list: Vec<(Augment, f32)> = g["augments"].as_array().into_iter().flatten().filter(|a| a["play"].as_u64().unwrap_or(0) >= 100)
            .map(|a| (lookup(a["id"].as_u64().unwrap_or(0)), a["win_rate"].as_f64().unwrap_or(0.) as f32)).filter(|a| !a.0.name.is_empty()).collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        list.truncate(4);
        (g["rarity"].as_u64().unwrap_or(0) as u8, list)
    }).collect();
    Arena { items: ids("core_items", 3).into_iter().chain(ids("last_items", 6)).fold(Vec::new(), |mut v, i| { if !v.contains(&i) && v.len() < 6 { v.push(i); } v }), prism: ids("prism_items", 3), boots: ids("boots", 1).first().copied(), augments }
}

/// The same champion and role from Lolalytics alone, to compare with OP.GG.
pub fn lolalytics(champ: &str, position: &str, tier: &str, patch: &str) -> Option<Build> {
    let p = opgg_position(position);
    fetch_lolalytics(champ, if p.is_empty() { "mid" } else { p }, opgg_tier(tier), patch)
}

/// Second source: Lolalytics' public JSON. Fewer fields (no matchups), same build.
fn fetch_lolalytics(champ: &str, position: &str, tier: &str, patch: &str) -> Option<Build> {
    let lane = match position { "mid" => "middle", "adc" => "bottom", other => other };
    let c = champ.to_ascii_lowercase();
    let url = format!("https://a1.lolalytics.com/mega/?ep=build-full&p=d&v=1&patch=30&tier={tier}&queue=420&region=all&c={c}&lane={lane}");
    let v = cached_json(&format!("lola-{c}-{lane}-{tier}-{patch}.json"), &url, Duration::from_secs(86_400))?;
    parse_lolalytics(&v, champ)
}

pub fn parse_lolalytics(v: &Value, champ: &str) -> Option<Build> {
    let pick = &v["summary"]["pick"];
    let nums = |x: &Value| x.as_array().map(|a| a.iter().filter_map(|n| n.as_u64().map(|n| n as u32)).collect::<Vec<_>>()).unwrap_or_default();
    let set = &pick["runes"]["set"];
    let (pri, sec, m) = (nums(&set["pri"]), nums(&set["sec"]), nums(&set["mod"]));
    // A rune's tree is its id rounded to the hundred (8008 -> 8000); 9xxx runes belong to Precision.
    let tree = |id: u32| if id >= 9000 { 8000 } else { id / 100 * 100 };
    let runes = pri.first().map(|&k| Runes { primary: tree(k), sub: sec.first().map(|&s| tree(s)).unwrap_or(0), perks: [pri.clone(), sec.clone(), m].concat() });
    let core = nums(&pick["items"]["core"]["set"]);
    if core.is_empty() { return None; }
    Some(Build {
        champ: champ.into(),
        win_rate: v["header"]["wr"].as_f64().unwrap_or(0.) as f32 / 100.,
        games: v["n"].as_u64().unwrap_or(0) as u32,
        starters: nums(&pick["items"]["start"]["set"]),
        boots: v["boots"][0][0].as_u64().map(|b| b as u32).filter(|&b| b != 1001 && b != 9999),
        spells: nums(&pick["sums"]["ids"]),
        max_order: pick["skillpriority"]["id"].as_str().unwrap_or("").chars().map(|c| c.to_string()).collect(),
        // Skill order as digits 1-4 (Q W E R), one per level.
        skill_order: pick["skillorder"]["id"].as_u64().map(|n| n.to_string().chars().filter_map(|c| match c { '1' => Some("Q"), '2' => Some("W"), '3' => Some("E"), '4' => Some("R"), _ => None }.map(str::to_string)).collect()).unwrap_or_default(),
        late: ["item4", "item5"].iter().flat_map(|k| pick["items"][*k].as_array().cloned().unwrap_or_default()).filter_map(|x| x["id"].as_u64().map(|i| i as u32)).collect(),
        cores: vec![(core.clone(), pick["items"]["core"]["n"].as_u64().unwrap_or(0) as u32, pick["items"]["core"]["wr"].as_f64().unwrap_or(0.) as f32 / 100.)],
        routes: Vec::new(),
        rune_pages: runes.clone().map(|r| vec![(r, 0, 0.)]).unwrap_or_default(),
        runes, core,
        main_position: v["header"]["defaultLane"].as_str().map(|l| match l { "middle" => "MID", "bottom" => "ADC", "support" => "SUPPORT", "jungle" => "JUNGLE", _ => "TOP" }).unwrap_or("").into(),
        matchups: Vec::new(),
    })
}

/// Champions that win most alongside this one, by their role: (champion key, position, games, win rate).
pub fn synergies(champ: &str, position: &str, tier: &str) -> Option<Vec<(u32, String, u32, f32)>> {
    let (c, p, t) = (champ.to_ascii_lowercase(), opgg_position(position), opgg_tier(tier));
    let v = cached_json(&format!("opgg-syn-{c}-{p}-{t}.json"), &format!("https://lol-api-champion.op.gg/api/global/champions/ranked/{c}/{p}/synergies?tier={t}"), Duration::from_secs(86_400))?;
    Some(v["data"].as_array()?.iter().filter_map(|s| {
        let games = s["play"].as_u64()? as u32;
        Some((s["synergy_champion_id"].as_u64()? as u32, s["synergy_position"].as_str()?.to_string(), games, s["win_rate"].as_f64()? as f32))
    }).collect())
}

impl Build {
    /// Matchups with enough games to mean something, worst first for this champion.
    pub fn reliable(&self) -> Vec<Matchup> {
        let floor = (self.matchups.iter().map(|m| m.games).max().unwrap_or(0) / 20).max(30);
        let mut m: Vec<Matchup> = self.matchups.iter().filter(|m| m.games >= floor).cloned().collect();
        m.sort_by(|a, b| a.win_rate.total_cmp(&b.win_rate));
        m
    }
    pub fn against(&self, key: u32) -> Option<&Matchup> { self.matchups.iter().find(|m| m.key == key) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn build_tier_follows_the_setting() {
        assert_eq!(super::build_tier(0, "GOLD"), "emerald_plus");
        assert_eq!(super::build_tier(1, "GOLD"), "gold");
        assert_eq!(super::build_tier(2, "GOLD"), "platinum");
        assert_eq!(super::build_tier(2, ""), "all");
    }
    #[test]
    fn parses_opgg() {
        let v: Value = serde_json::from_str(include_str!("../tests/opgg_ahri_mid.json")).unwrap();
        let b = parse(&v, "Ahri").unwrap();
        assert_eq!(b.core.len(), 3);
        assert_eq!(b.spells.len(), 2);
        assert_eq!(b.runes.as_ref().unwrap().perks.len(), 9);
        assert_eq!(b.max_order.len(), 3);
        assert!(b.late.len() >= 5 && b.skill_order.len() == 15, "{:?} {:?}", b.late, b.skill_order);
        assert!(b.rune_pages.len() >= 2 && b.cores.len() == 3 && b.cores[0].0 == b.core, "alternatives come in order, the first is the main build");
        let r = b.reliable();
        assert!(r.len() > 5 && r[0].win_rate <= r[r.len() - 1].win_rate);
        assert_eq!(opgg_position("UTILITY"), "support");
        let l: Value = serde_json::from_str(include_str!("../tests/lolalytics_jinx_bottom.json")).unwrap();
        let lb = parse_lolalytics(&l, "Jinx").unwrap();
        assert!(lb.core.len() == 3 && lb.spells.len() == 2 && lb.max_order.len() == 3 && lb.main_position == "ADC");
        let r = lb.runes.unwrap();
        assert!(r.primary == 8000 && r.sub == 8200 && r.perks.len() == 9, "{r:?}");
        assert_eq!(opgg_tier("GRANDMASTER"), "master_plus");
    }
}
