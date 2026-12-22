//! One read of the Live Client Data API (https://127.0.0.1:2999/liveclientdata/allgamedata), reduced to what Blue uses.
use serde_json::Value;

/// The internal id in rawChampionName: "game_character_displayname_Jinx" for most champions, "Character_Seraphine_Name" for some.
fn champ_id(raw: &str) -> Option<String> {
    let id = raw.strip_prefix("game_character_displayname_").or_else(|| raw.strip_prefix("Character_")?.strip_suffix("_Name"))?;
    // The one champion the game and Data Dragon spell differently.
    Some(if id == "FiddleSticks" { "Fiddlesticks".into() } else { id.to_string() })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    /// Internal champion id ("MissFortune"), taken from rawChampionName so the client language does not matter.
    pub champ: String,
    pub names: Vec<String>,
    pub team: String,
    pub position: String,
    pub level: u32,
    pub dead: bool,
    pub items: Vec<u32>,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub cs: u32,
    pub ward_score: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Event {
    pub id: u64,
    pub name: String,
    pub time: f32,
    pub killer: String,
    pub dragon: String,
    /// Who died, for kills.
    pub victim: String,
    /// "Win" or "Lose", on GameEnd.
    pub result: String,
    /// Which inhibitor fell ("Barracks_T1_L1": T1 is the blue side's, T2 the red side's).
    pub inhib: String,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub time: f32,
    pub mode: String,
    pub me: Option<usize>,
    pub gold: f32,
    /// The player's own level and skill points in Q, W, E, R.
    pub level: u32,
    pub skills: [u32; 4],
    pub players: Vec<Player>,
    pub events: Vec<Event>,
}

fn s(v: &Value, k: &str) -> String { v[k].as_str().unwrap_or("").to_string() }

impl Snapshot {
    pub fn parse(v: &Value) -> Option<Snapshot> {
        let time = v["gameData"]["gameTime"].as_f64()? as f32;
        let ap = &v["activePlayer"];
        let my_names: Vec<String> = ["riotId", "summonerName", "riotIdGameName"].iter().map(|k| s(ap, k)).filter(|n| !n.is_empty()).collect();
        let players: Vec<Player> = v["allPlayers"].as_array()?.iter().map(|p| {
            let champ = champ_id(&s(p, "rawChampionName")).unwrap_or_else(|| s(p, "championName"));
            let sc = &p["scores"];
            let u = |k: &str| sc[k].as_u64().unwrap_or(0) as u32;
            Player {
                champ,
                names: ["riotId", "summonerName", "riotIdGameName"].iter().map(|k| s(p, k)).filter(|n| !n.is_empty()).collect(),
                team: s(p, "team"),
                position: s(p, "position"),
                level: p["level"].as_u64().unwrap_or(1) as u32,
                dead: p["isDead"].as_bool().unwrap_or(false),
                items: p["items"].as_array().map(|a| a.iter().filter_map(|i| i["itemID"].as_u64().map(|x| x as u32)).collect()).unwrap_or_default(),
                kills: u("kills"), deaths: u("deaths"), assists: u("assists"), cs: u("creepScore"),
                ward_score: sc["wardScore"].as_f64().unwrap_or(0.) as f32,
            }
        }).collect();
        let me = players.iter().position(|p| p.names.iter().any(|n| my_names.contains(n)));
        let events = v["events"]["Events"].as_array().map(|a| a.iter().map(|e| Event {
            id: e["EventID"].as_u64().unwrap_or(0),
            name: s(e, "EventName"),
            time: e["EventTime"].as_f64().unwrap_or(0.) as f32,
            killer: s(e, "KillerName"),
            dragon: s(e, "DragonType"),
            inhib: s(e, "InhibKilled"),
            victim: s(e, "VictimName"),
            result: s(e, "Result"),
        }).collect()).unwrap_or_default();
        let skill = |k: &str| ap["abilities"][k]["abilityLevel"].as_u64().unwrap_or(0) as u32;
        Some(Snapshot { time, mode: s(&v["gameData"], "gameMode"), me, gold: ap["currentGold"].as_f64().unwrap_or(0.) as f32, level: ap["level"].as_u64().unwrap_or(1) as u32, skills: [skill("Q"), skill("W"), skill("E"), skill("R")], players, events })
    }
    /// The skill the plan levels at the player's level when a point is unspent: the first that is behind the plan.
    pub fn skill_to_level(&self, order: &[String]) -> Option<&'static str> {
        let spent: u32 = self.skills.iter().sum();
        if spent >= self.level || order.is_empty() { return None; }
        let keys = ["Q", "W", "E", "R"];
        let plan = &order[..(self.level as usize).min(order.len())];
        keys.iter().enumerate().find(|(i, k)| plan.iter().filter(|s| s.as_str() == **k).count() as u32 > self.skills[*i]).map(|(_, k)| *k)
    }
    pub fn my(&self) -> Option<&Player> { self.me.map(|i| &self.players[i]) }
    pub fn my_team(&self) -> &str { self.my().map(|p| p.team.as_str()).unwrap_or("ORDER") }
    pub fn enemies(&self) -> impl Iterator<Item = &Player> { let t = self.my_team().to_string(); self.players.iter().filter(move |p| p.team != t) }
    /// The team of whoever is named, as the events name killers by summoner or Riot id.
    pub fn team_of(&self, name: &str) -> Option<&str> {
        let short = name.split('#').next().unwrap_or(name);
        self.players.iter().find(|p| p.names.iter().any(|n| n == name || n.split('#').next() == Some(short))).map(|p| p.team.as_str())
    }
}

#[cfg(test)]
pub fn fixture() -> Value { serde_json::from_str(include_str!("../tests/allgamedata.json")).unwrap() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn champion_id_from_both_raw_names() {
        assert_eq!(champ_id("game_character_displayname_Jinx").as_deref(), Some("Jinx"));
        // Seen in a real game: without this the player was "Séraphine", unknown everywhere, so no build and no shop plan.
        assert_eq!(champ_id("Character_Seraphine_Name").as_deref(), Some("Seraphine"));
        assert_eq!(champ_id("Séraphine"), None);
    }
    #[test]
    fn parses_fixture() {
        let s = Snapshot::parse(&fixture()).unwrap();
        assert_eq!(s.players.len(), 10);
        let me = s.my().unwrap();
        assert_eq!(me.champ, "Jinx");
        assert_eq!(s.enemies().count(), 5);
        assert_eq!(s.team_of("Ennemi Jungle#EUW"), Some("CHAOS"));
        assert!(s.events.iter().any(|e| e.name == "DragonKill" && e.dragon == "Fire"));
        // Level 7 with Q2 W1 E1 R1 spent (5 of 7): the plan (Q W E Q Q R Q) wants a third Q first.
        let mut v = fixture();
        v["activePlayer"]["abilities"] = serde_json::json!({"Q": {"abilityLevel": 2}, "W": {"abilityLevel": 1}, "E": {"abilityLevel": 1}, "R": {"abilityLevel": 1}});
        let s = Snapshot::parse(&v).unwrap();
        let order: Vec<String> = ["Q", "W", "E", "Q", "Q", "R", "Q"].iter().map(|x| x.to_string()).collect();
        assert_eq!(s.skill_to_level(&order), Some("Q"));
    }
}
