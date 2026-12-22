//! Static game data from Riot's Data Dragon, in French: champion names, classes and damage leanings, item names and prices.
use crate::net::cached_json;
use std::collections::HashMap;
use std::time::Duration;

const DAY: Duration = Duration::from_secs(86_400);

#[derive(Clone, Debug, Default)]
pub struct Champ { pub id: String, pub key: u32, pub name: String, pub title: String, pub tags: Vec<String>, pub attack: f32, pub magic: f32 }

#[derive(Clone, Debug, Default)]
pub struct Item { pub name: String, pub gold: u32, pub tags: Vec<String>, pub desc: String, pub from: Vec<u32>, pub into: Vec<u32>, pub shop: bool }

#[derive(Default)]
pub struct Data {
    pub version: String,
    pub champs: HashMap<String, Champ>,
    pub by_key: HashMap<u32, String>,
    pub items: HashMap<u32, Item>,
    /// Rune trees and runes, and summoner spells, by numeric id.
    pub runes: HashMap<u32, String>,
    pub spells: HashMap<u32, String>,
    /// Picture ids: rune icon paths, and spell image ids ("SummonerFlash").
    pub rune_icons: HashMap<u32, String>,
    pub spell_ids: HashMap<u32, String>,
    /// For tooltips: (name, description) by rune icon path and by summoner spell image id.
    pub rune_info: HashMap<String, (String, String)>,
    pub spell_info: HashMap<String, (String, String)>,
}

impl Data {
    pub fn load() -> Option<Data> {
        let versions = cached_json("versions.json", "https://ddragon.leagueoflegends.com/api/versions.json", DAY)?;
        let version = versions[0].as_str()?.to_string();
        let loc = crate::i18n::ddragon_locale();
        let base = format!("https://ddragon.leagueoflegends.com/cdn/{version}/data/{loc}");
        let ch = cached_json(&format!("champion-{loc}-{version}.json"), &format!("{base}/champion.json"), DAY * 30)?;
        let it = cached_json(&format!("item-{loc}-{version}.json"), &format!("{base}/item.json"), DAY * 30)?;
        let mut d = Data { version, ..Default::default() };
        for (id, c) in ch["data"].as_object()? {
            let key: u32 = c["key"].as_str().and_then(|k| k.parse().ok()).unwrap_or(0);
            let tags = c["tags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let f = |k: &str| c["info"][k].as_f64().unwrap_or(0.) as f32;
            d.by_key.insert(key, id.clone());
            d.champs.insert(id.clone(), Champ { id: id.clone(), key, name: c["name"].as_str().unwrap_or(id).to_string(), title: c["title"].as_str().unwrap_or("").to_string(), tags, attack: f("attack"), magic: f("magic") });
        }
        for (id, i) in it["data"].as_object()? {
            let Ok(id) = id.parse::<u32>() else { continue };
            let tags = i["tags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let list = |k: &str| i[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().and_then(|s| s.parse().ok())).collect()).unwrap_or_default();
            // In the Summoner's Rift shop: purchasable, on map 11, and not a mode-only copy (those ids run past 100000).
            let shop = i["gold"]["purchasable"].as_bool().unwrap_or(false) && i["maps"]["11"].as_bool().unwrap_or(false) && id < 100_000 && i["inStore"].as_bool() != Some(false);
            // Items that transform by themselves (Seraph's from Archangel's) name their origin apart.
            let mut from: Vec<u32> = list("from");
            if from.is_empty() { from.extend(i["specialRecipe"].as_u64().map(|x| x as u32)); }
            d.items.insert(id, Item { name: i["name"].as_str().unwrap_or("?").to_string(), gold: i["gold"]["total"].as_u64().unwrap_or(0) as u32, tags, desc: crate::library::strip_html(i["description"].as_str().unwrap_or("")), from, into: list("into"), shop });
        }
        // Names only: a missing file leaves ids shown as numbers, never blocks the rest.
        if let Some(rr) = cached_json(&format!("runes-{loc}-{}.json", d.version), &format!("{base}/runesReforged.json"), DAY * 30) {
            for tree in rr.as_array().into_iter().flatten() {
                let mut put = |r: &serde_json::Value| {
                    if let (Some(id), Some(n)) = (r["id"].as_u64(), r["name"].as_str()) { d.runes.insert(id as u32, n.to_string()); }
                    if let (Some(id), Some(i)) = (r["id"].as_u64(), r["icon"].as_str()) { d.rune_icons.insert(id as u32, i.to_string()); }
                    if let (Some(i), Some(n)) = (r["icon"].as_str(), r["name"].as_str()) { d.rune_info.insert(i.to_string(), (n.to_string(), crate::library::strip_html(r["shortDesc"].as_str().unwrap_or("")))); }
                };
                put(tree);
                for slot in tree["slots"].as_array().into_iter().flatten() { for r in slot["runes"].as_array().into_iter().flatten() { put(r); } }
            }
        }
        if let Some(sp) = cached_json(&format!("summoner-{loc}-{}.json", d.version), &format!("{base}/summoner.json"), DAY * 30) {
            for s in sp["data"].as_object().into_iter().flatten().map(|(_, s)| s) {
                if let (Some(k), Some(n)) = (s["key"].as_str().and_then(|k| k.parse().ok()), s["name"].as_str()) {
                    d.spells.insert(k, n.to_string());
                    if let Some(id) = s["id"].as_str() {
                        d.spell_ids.insert(k, id.to_string());
                        d.spell_info.insert(id.to_string(), (n.to_string(), crate::library::strip_html(s["description"].as_str().unwrap_or(""))));
                    }
                }
            }
        }
        Some(d)
    }
    pub fn champ_name(&self, id: &str) -> String { self.champs.get(id).map(|c| c.name.clone()).unwrap_or_else(|| id.to_string()) }
    pub fn champ_by_key(&self, key: u32) -> Option<&Champ> { self.by_key.get(&key).and_then(|id| self.champs.get(id)) }
    pub fn item_name(&self, id: u32) -> String { self.items.get(&id).map(|i| i.name.clone()).unwrap_or_else(|| format!("objet {id}")) }
    pub fn rune_name(&self, id: u32) -> String { self.runes.get(&id).cloned().unwrap_or_else(|| id.to_string()) }
    pub fn spell_name(&self, id: u32) -> String { self.spells.get(&id).cloned().unwrap_or_else(|| id.to_string()) }
    /// How magic a champion's damage is, 0 (all physical) to 1 (all magic), from Riot's own ratings.
    pub fn magic_share(&self, id: &str) -> f32 {
        self.champs.get(id).map(|c| if c.attack + c.magic > 0. { c.magic / (c.attack + c.magic) } else { 0.5 }).unwrap_or(0.5)
    }
}

#[cfg(test)]
pub fn sample() -> Data {
    let mut d = Data { version: "test".into(), ..Default::default() };
    let mut champ = |id: &str, key: u32, tags: &[&str], attack: f32, magic: f32| {
        d.by_key.insert(key, id.into());
        d.champs.insert(id.into(), Champ { id: id.into(), key, name: id.into(), title: String::new(), tags: tags.iter().map(|t| t.to_string()).collect(), attack, magic });
    };
    champ("Jinx", 222, &["Marksman"], 9., 4.); champ("Garen", 86, &["Fighter", "Tank"], 7., 1.); champ("LeeSin", 64, &["Fighter", "Assassin"], 8., 3.);
    champ("Ahri", 103, &["Mage", "Assassin"], 3., 8.); champ("Thresh", 412, &["Support", "Tank"], 5., 6.); champ("Aatrox", 266, &["Fighter"], 8., 3.);
    champ("Warwick", 19, &["Fighter", "Tank"], 9., 3.); champ("Vladimir", 8, &["Mage"], 2., 8.); champ("Caitlyn", 51, &["Marksman"], 8., 2.); champ("Soraka", 16, &["Support", "Mage"], 2., 7.);
    for (id, name, gold, tags) in [(3033, "Rappel mortel", 3000, "Damage,ArmorPenetration"), (3123, "Marque du bourreau", 800, "Damage"), (3140, "Ceinture de mercure", 1300, "SpellBlock"),
        (3036, "Salutations de Dominik", 3300, "ArmorPenetration"), (3031, "Lame d'infini", 3450, "Damage"), (3075, "Cotte épineuse", 2450, "Armor"), (3065, "Visage spirituel", 2700, "SpellBlock"), (1055, "Lame de Doran", 450, "Damage")] {
        d.items.insert(id, Item { name: name.into(), gold, tags: tags.split(',').map(str::to_string).collect(), shop: true, ..Default::default() });
    }
    d
}
