//! Epic objective timers, computed only from what the game itself shows (spawn rules and visible kill events).
//! Timings: patch 26.1 notes and wiki, see docs/research-riot.md. Re-check them when a patch changes the map.
use crate::game::Snapshot;
use std::collections::HashSet;

pub const DRAGON_FIRST: f32 = 300.;
pub const DRAGON_RESPAWN: f32 = 300.;
pub const ELDER_RESPAWN: f32 = 360.;
pub const GRUBS: f32 = 480.;
pub const HERALD: f32 = 900.;
pub const BARON: f32 = 1200.;
pub const BARON_RESPAWN: f32 = 360.;
pub const INHIB_RESPAWN: f32 = 300.;
pub const BARON_BUFF: f32 = 180.;
/// A notice is given within this many seconds of its moment, or not at all.
const WINDOW: f32 = 15.;

#[derive(Clone, Debug, PartialEq)]
pub struct Objective {
    pub key: String,
    pub label: String,
    pub at: f32,
    /// Ours or theirs, for inhibitors; None for neutral monsters.
    pub ours: Option<bool>,
}

/// Every objective still to come, soonest first.
pub fn upcoming(s: &Snapshot) -> Vec<Objective> {
    let mut out = Vec::new();
    let mine = s.my_team().to_string();
    let mut drakes: [u32; 2] = [0, 0];
    let mut last_dragon: Option<(f32, bool)> = None;
    let (mut baron_dead, mut herald_dead, mut grubs_dead) = (None, false, false);
    for e in &s.events {
        match e.name.as_str() {
            "DragonKill" => {
                let elder = e.dragon.eq_ignore_ascii_case("Elder");
                if !elder {
                    let t = if s.team_of(&e.killer) == Some(mine.as_str()) { 0 } else { 1 };
                    drakes[t] += 1;
                }
                last_dragon = Some((e.time, elder));
            }
            "BaronKill" => baron_dead = Some(e.time),
            "HeraldKill" => herald_dead = true,
            "HordeKill" => grubs_dead = true,
            "InhibKilled" => {
                // Barracks_T1 belongs to ORDER (blue side), Barracks_T2 to CHAOS.
                let owner = if e.inhib.contains("_T1") { "ORDER" } else { "CHAOS" };
                let at = e.time + INHIB_RESPAWN;
                if at > s.time {
                    let ours = owner == mine;
                    out.push(Objective { key: format!("inhib{}", e.id), label: if ours { "Ton inhibiteur".into() } else { "Inhibiteur ennemi".into() }, at, ours: Some(ours) });
                }
            }
            _ => {}
        }
    }
    let soul = drakes.iter().any(|&n| n >= 4);
    let dragon = match last_dragon {
        None => Some((DRAGON_FIRST, false)),
        Some((t, elder)) if elder || soul => Some((t + ELDER_RESPAWN, true)),
        Some((t, _)) => Some((t + DRAGON_RESPAWN, false)),
    };
    if let Some((at, elder)) = dragon {
        let n = drakes[0] + drakes[1];
        out.push(Objective { key: format!("dragon{n}{elder}"), label: if elder { "Ancestral".into() } else { "Drake".into() }, at, ours: None });
    }
    if !grubs_dead && s.time < HERALD { out.push(Objective { key: "grubs".into(), label: "Larves".into(), at: GRUBS, ours: None }); }
    if !herald_dead && s.time < BARON { out.push(Objective { key: "herald".into(), label: "Héraut".into(), at: HERALD, ours: None }); }
    let baron = baron_dead.map(|t| t + BARON_RESPAWN).unwrap_or(BARON);
    out.push(Objective { key: format!("baron{baron}"), label: "Nashor".into(), at: baron, ours: None });
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// Remembers what was already said, so each notice comes once.
#[derive(Default)]
pub struct Announcer { said: HashSet<String> }

impl Announcer {
    /// The objective notices due now, facts only: a minute before a spawn (30 s for inhibitors) with the drake count, and at each
    /// drake or Baron taken, whose it is and when the next one comes.
    pub fn due(&mut self, s: &Snapshot) -> Vec<String> {
        let mut out = Vec::new();
        let mine = s.my_team().to_string();
        let up = upcoming(s);
        let (mut us, mut them) = (0, 0);
        for e in s.events.iter().filter(|e| matches!(e.name.as_str(), "DragonKill" | "BaronKill")) {
            let ours = s.team_of(&e.killer) == Some(mine.as_str());
            let elder = e.dragon.eq_ignore_ascii_case("Elder");
            let drake = e.name == "DragonKill" && !elder;
            if drake { if ours { us += 1 } else { them += 1 } }
            // Only fresh kills: joining late does not replay the game.
            if s.time - e.time > WINDOW || !self.said.insert(format!("kill{}", e.id)) { continue; }
            let side = if ours { "pour vous" } else { "pour eux" };
            out.push(if e.name == "BaronKill" {
                format!("Nashor {side}, buff jusqu'à {}. Prochain à {}.", clock(e.time + BARON_BUFF), clock(e.time + BARON_RESPAWN))
            } else if elder {
                format!("Ancestral {side}. Prochain à {}.", clock(e.time + ELDER_RESPAWN))
            } else if us.max(them) >= 4 {
                format!("Âme {side}. Ancestral à {}.", clock(e.time + ELDER_RESPAWN))
            } else {
                format!("Drake {side} : {us} à {them}. Prochain à {}.", clock(e.time + DRAGON_RESPAWN))
            });
        }
        for o in up {
            let left = o.at - s.time;
            let lead = if o.ours.is_some() { 30. } else { 60. };
            if left > lead || left <= lead - WINDOW || !self.said.insert(o.key.clone()) { continue; }
            out.push(match o.ours {
                Some(true) => "Ton inhibiteur revient dans 30 s.".into(),
                Some(false) => "Inhibiteur ennemi de retour dans 30 s.".into(),
                None if o.label != "Drake" => format!("{} dans 1 min.", o.label),
                None => match (us, them) {
                    (3, 3) => "Drake dans 1 min : âme pour l'équipe qui le prend.".into(),
                    (3, _) => "Drake dans 1 min : âme possible pour vous.".into(),
                    (_, 3) => "Drake dans 1 min : âme possible pour eux.".into(),
                    (0, 0) => "Drake dans 1 min.".into(),
                    _ => format!("Drake dans 1 min. Drakes : {us} à {them}."),
                },
            });
        }
        out
    }
}

pub fn clock(t: f32) -> String { let t = t.max(0.) as u32; format!("{}:{:02}", t / 60, t % 60) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::fixture;
    #[test]
    fn dragon_respawns_after_kill() {
        let s = Snapshot::parse(&fixture()).unwrap();
        let up = upcoming(&s);
        let d = up.iter().find(|o| o.label == "Drake").unwrap();
        assert_eq!(d.at, 700.);
        assert!(up.iter().any(|o| o.label == "Nashor" && o.at == BARON));
    }
    #[test]
    fn elder_after_soul_and_announces_once() {
        let mut v = fixture();
        let ev = v["events"]["Events"].as_array_mut().unwrap();
        for i in 0..3 { ev.push(serde_json::json!({"EventID": 10 + i, "EventName": "DragonKill", "EventTime": 700. + 300. * i as f64, "DragonType": "Water", "KillerName": "Ennemi Jungle#EUW"})); }
        // Fourth enemy drake at 1300 s gives them the soul: the Elder follows 6 min later.
        v["gameData"]["gameTime"] = serde_json::json!(1300. + 360. - 50.);
        let s = Snapshot::parse(&v).unwrap();
        assert!(upcoming(&s).iter().any(|o| o.label.contains("Ancestral") && o.at == 1660.));
        let mut a = Announcer::default();
        assert_eq!(a.due(&s), vec!["Ancestral dans 1 min.".to_string()]);
        assert!(a.due(&s).is_empty());
        // Their third drake (at 1000 s) put them at soul point.
        let mut v3 = fixture();
        let ev = v3["events"]["Events"].as_array_mut().unwrap();
        for i in 0..2 { ev.push(serde_json::json!({"EventID": 10 + i, "EventName": "DragonKill", "EventTime": 700. + 300. * i as f64, "DragonType": "Water", "KillerName": "Ennemi Jungle#EUW"})); }
        v3["gameData"]["gameTime"] = serde_json::json!(1010.);
        let mut a = Announcer::default();
        assert_eq!(a.due(&Snapshot::parse(&v3).unwrap()), vec!["Drake pour eux : 0 à 3. Prochain à 21:40.".to_string()]);
        v3["gameData"]["gameTime"] = serde_json::json!(1245.);
        assert_eq!(a.due(&Snapshot::parse(&v3).unwrap()), vec!["Drake dans 1 min : âme possible pour eux.".to_string()]);
    }
    #[test]
    fn inhib_warning_side() {
        let mut v = fixture();
        v["events"]["Events"].as_array_mut().unwrap().push(serde_json::json!({"EventID": 20, "EventName": "InhibKilled", "EventTime": 400., "InhibKilled": "Barracks_T1_L1"}));
        v["gameData"]["gameTime"] = serde_json::json!(675.);
        let s = Snapshot::parse(&v).unwrap();
        assert_eq!(Announcer::default().due(&s), vec!["Ton inhibiteur revient dans 30 s.".to_string()]);
    }
}
