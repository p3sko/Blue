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
                    out.push(Objective { key: format!("inhib{}", e.id), label: if ours { "Ton inhibiteur".into() } else { "L'inhibiteur ennemi".into() }, at, ours: Some(ours) });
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
        out.push(Objective { key: format!("dragon{n}{elder}"), label: if elder { "Le Dragon Ancestral".into() } else { "Le Drake".into() }, at, ours: None });
    }
    if !grubs_dead && s.time < HERALD { out.push(Objective { key: "grubs".into(), label: "Les Larves du Néant".into(), at: GRUBS, ours: None }); }
    if !herald_dead && s.time < BARON { out.push(Objective { key: "herald".into(), label: "Le Héraut".into(), at: HERALD, ours: None }); }
    let baron = baron_dead.map(|t| t + BARON_RESPAWN).unwrap_or(BARON);
    out.push(Objective { key: format!("baron{baron}"), label: "Le Nashor".into(), at: baron, ours: None });
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// Remembers what was already said, so each warning comes once.
#[derive(Default)]
pub struct Announcer { said: HashSet<String> }

impl Announcer {
    /// Warnings due now: one, a minute before the spawn (the game itself shows the spawn). Inhibitors: 30 s before.
    pub fn due(&mut self, s: &Snapshot) -> Vec<String> {
        let mut out = Vec::new();
        // Soul point: the next drake decides the soul for the team at 3.
        let mine = s.my_team().to_string();
        let (mut us, mut them) = (0, 0);
        for e in s.events.iter().filter(|e| e.name == "DragonKill" && !e.dragon.eq_ignore_ascii_case("Elder")) {
            if s.team_of(&e.killer) == Some(mine.as_str()) { us += 1 } else { them += 1 }
        }
        if us == 3 && self.said.insert("soul-us".into()) { out.push("Vous êtes à l'âme : le prochain drake vous la donne.".into()); }
        if them == 3 && self.said.insert("soul-them".into()) { out.push("Ils sont à l'âme : le prochain drake la leur donne.".into()); }
        for o in upcoming(s) {
            let left = o.at - s.time;
            let lines: &[(f32, &str, &str)] = if o.ours.is_some() { &[(30., "soon", "revient dans 30 secondes.")] } else { &[(60., "soon", "apparaît dans une minute : bon moment pour poser de la vision.")] };
            for &(lead, tag, text) in lines {
                // Fire in a 15 s window after the moment, so a late join does not replay old warnings.
                if left <= lead && left > lead - 15. && self.said.insert(format!("{}{tag}", o.key)) {
                    // "Les Larves" is the one plural.
                    let text = if o.label.starts_with("Les ") { text.replace("apparaît", "apparaissent") } else { text.to_string() };
                    out.push(format!("{} {text}", o.label));
                }
            }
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
        let d = up.iter().find(|o| o.label == "Le Drake").unwrap();
        assert_eq!(d.at, 700.);
        assert!(up.iter().any(|o| o.label == "Le Nashor" && o.at == BARON));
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
        assert_eq!(a.due(&s), vec!["Le Dragon Ancestral apparaît dans une minute : bon moment pour poser de la vision.".to_string()]);
        assert!(a.due(&s).is_empty());
        // Their third drake (at 1000 s) put them at soul point.
        let mut v3 = fixture();
        let ev = v3["events"]["Events"].as_array_mut().unwrap();
        for i in 0..2 { ev.push(serde_json::json!({"EventID": 10 + i, "EventName": "DragonKill", "EventTime": 700. + 300. * i as f64, "DragonType": "Water", "KillerName": "Ennemi Jungle#EUW"})); }
        v3["gameData"]["gameTime"] = serde_json::json!(1010.);
        assert!(Announcer::default().due(&Snapshot::parse(&v3).unwrap()).iter().any(|l| l.starts_with("Ils sont à l'âme")));
    }
    #[test]
    fn inhib_warning_side() {
        let mut v = fixture();
        v["events"]["Events"].as_array_mut().unwrap().push(serde_json::json!({"EventID": 20, "EventName": "InhibKilled", "EventTime": 400., "InhibKilled": "Barracks_T1_L1"}));
        v["gameData"]["gameTime"] = serde_json::json!(675.);
        let s = Snapshot::parse(&v).unwrap();
        assert_eq!(Announcer::default().due(&s), vec!["Ton inhibiteur revient dans 30 secondes.".to_string()]);
    }
}
