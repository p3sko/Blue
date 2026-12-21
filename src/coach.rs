//! In-game advice, built only from what the player can already see (their own gold and score, visible enemy champions and items).
//! Riot's rule: highlight choices, never dictate them. So item advice always names options, and no line tells the player where to go.
use crate::data::Data;
use crate::game::Snapshot;
use crate::img::Icon;
use std::collections::HashSet;

/// Big heals or sustain that make anti-heal worth its gold.
pub const HEALERS: &[&str] = &["Soraka", "Yuumi", "Sona", "Nami", "Aatrox", "Vladimir", "DrMundo", "Warwick", "Sylas", "Swain", "Briar", "Fiddlesticks", "Illaoi", "Olaf", "Volibear", "Trundle", "Kayn", "Nidalee", "Seraphine", "Renata", "Milio", "Senna", "Samira", "Gwen", "Maokai", "Zac", "Sion", "Belveth"];
/// Suppressions and long hard CC that a cleanse item answers.
const SUPPRESS: &[&str] = &["Malzahar", "Warwick", "Skarner", "Urgot", "Mordekaiser", "Morgana", "Lissandra", "Leona", "Rammus"];
const ANTI_HEAL: &[u32] = &[3033, 3123, 3165, 3916, 6609, 3075, 3076];

#[derive(Clone, Debug, PartialEq)]
/// `urgent`: it matters right now (a power spike in lane), so it does not wait for a calm moment.
pub struct Tip { pub key: String, pub text: String, pub icons: Vec<Icon>, pub urgent: bool }

#[derive(Clone, Debug, Default)]
pub struct Profile { pub tier: String }

/// Advice waits for a calm moment: when the player is dead (the shop is open), or 90 s at most; one at a time, 20 s apart.
const HOLD_MAX: f32 = 90.;
const SPACING: f32 = 20.;
const URGENT_SPACING: f32 = 8.;

#[derive(Default)]
pub struct Coach {
    said: HashSet<String>,
    pending: Vec<(Tip, f32)>,
    last_out: Option<f32>,
    /// Deaths of the player, by killer champion.
    deaths_by: std::collections::HashMap<String, u32>,
    seen_events: u64,
    /// Items at the last look (a change means the player just shopped), and kills+assists at the last death (no change: deaths in a row).
    last_items: Vec<u32>,
    ka_at_death: Option<u32>,
}

/// Defensive answers by the player's class, against magic then physical damage.
fn defensive(class: &str, magic: bool) -> &'static [u32] {
    match (class, magic) {
        ("adc", true) => &[3139, 3140], ("adc", false) => &[3026, 3047],
        ("mage", true) => &[3102, 3111], ("mage", false) => &[3157, 3047],
        ("tank", true) => &[3065, 4401], ("tank", false) => &[3143, 3075],
        (_, true) => &[3156, 3111], (_, false) => &[6333, 3047],
    }
}

/// A finished legendary: no further upgrade, real price, not boots.
pub fn is_legendary(d: &Data, id: u32) -> bool {
    d.items.get(&id).map(|i| i.into.is_empty() && i.gold >= 2200 && !i.tags.iter().any(|t| t == "Boots")).unwrap_or(false)
}

fn class(d: &Data, champ: &str) -> &'static str {
    let tags = d.champs.get(champ).map(|c| c.tags.clone()).unwrap_or_default();
    let has = |t: &str| tags.iter().any(|x| x == t);
    if has("Marksman") { "adc" } else if has("Mage") { "mage" } else if has("Tank") || has("Support") { "tank" } else { "bruiser" }
}

/// CS per minute that is ordinary at a rank. shortcut: rounded from coaching guides that disagree (docs/research-sites.md D); replace with Match-v5 numbers per tier if precision matters.
pub fn cs_target(tier: &str) -> f32 {
    match tier.to_ascii_uppercase().as_str() { "IRON" | "BRONZE" => 5., "SILVER" => 5.5, "GOLD" => 6., "PLATINUM" => 6.5, "EMERALD" => 7., "" => 6., _ => 8. }
}

/// Pictures for the champions named, then the items offered.
fn icons(d: &Data, champs: &[String], items: &[u32]) -> Vec<Icon> {
    champs.iter().take(3).map(|c| Icon::Champ(c.clone())).chain(items.iter().filter(|i| d.items.contains_key(i)).map(|&i| Icon::Item(i))).collect()
}

fn names(d: &Data, ids: &[u32]) -> String {
    let n: Vec<String> = ids.iter().filter(|i| d.items.contains_key(i)).map(|&i| d.item_name(i)).collect();
    match n.len() { 0 => String::new(), 1 => n[0].clone(), _ => format!("{} ou {}", n[..n.len() - 1].join(", "), n[n.len() - 1]) }
}

impl Coach {
    fn once(&mut self, out: &mut Vec<Tip>, key: &str, text: String, icons: Vec<Icon>) {
        if !text.is_empty() && self.said.insert(key.to_string()) { out.push(Tip { key: key.into(), text, icons, urgent: false }); }
    }
    fn now(&mut self, out: &mut Vec<Tip>, key: &str, text: String, icons: Vec<Icon>) {
        if self.said.insert(key.to_string()) { out.push(Tip { key: key.into(), text, icons, urgent: true }); }
    }

    /// The advice to show now, at most one.
    pub fn tips(&mut self, s: &Snapshot, d: &Data, p: &Profile) -> Vec<Tip> {
        for t in self.fresh(s, d, p) { self.pending.push((t, s.time)); }
        let dead = s.my().map(|m| m.dead).unwrap_or(false);
        let since = self.last_out.map(|t| s.time - t).unwrap_or(f32::MAX);
        // Urgent first, a little apart; the rest wait for a calm moment and more room.
        let pick = self.pending.iter().position(|(t, _)| t.urgent && since >= URGENT_SPACING)
            .or_else(|| if since >= SPACING { self.pending.iter().position(|(_, at)| dead || s.time - at >= HOLD_MAX) } else { None });
        match pick {
            Some(i) => { self.last_out = Some(s.time); vec![self.pending.remove(i).0] }
            None => Vec::new(),
        }
    }

    fn fresh(&mut self, s: &Snapshot, d: &Data, p: &Profile) -> Vec<Tip> {
        let mut out = Vec::new();
        let Some(me) = s.my().cloned() else { return out };
        if s.mode != "CLASSIC" { return out; }
        let my_class = class(d, &me.champ);
        let enemies: Vec<_> = s.enemies().cloned().collect();
        let min = s.time / 60.;
        let owns = |ids: &[u32]| me.items.iter().any(|i| ids.contains(i));

        // Anti-heal, once their sustain is clear and before it is too late to matter.
        let healer_ids: Vec<String> = enemies.iter().filter(|e| HEALERS.contains(&e.champ.as_str())).map(|e| e.champ.clone()).collect();
        let healers: Vec<String> = healer_ids.iter().map(|c| d.champ_name(c)).collect();
        if min >= 6. && healers.len() >= 2 && !owns(ANTI_HEAL) {
            let opts: &[u32] = match my_class { "adc" => &[3123, 3033], "mage" => &[3916, 3165], "tank" => &[3076, 3075], _ => &[3123, 6609] };
            self.once(&mut out, "antiheal", format!("Beaucoup de soins en face ({}). Option anti-soin : {}.", healers.join(", "), names(d, opts)), icons(d, &healer_ids, opts));
        }

        // Their damage mix, for the defensive slot.
        if min >= 8. && enemies.len() == 5 {
            let magic: f32 = enemies.iter().map(|e| d.magic_share(&e.champ)).sum::<f32>() / 5.;
            if magic >= 0.58 { self.once(&mut out, "mixap", "Leurs dégâts sont surtout magiques : la résistance magique rentabilise mieux ton objet défensif.".into(), icons(d, &[], &[3065, 3102, 3111])); }
            if magic <= 0.32 { self.once(&mut out, "mixad", "Leurs dégâts sont surtout physiques : l'armure rentabilise mieux ton objet défensif.".into(), icons(d, &[], &[3075, 3047, 3157])); }
        }

        // Resistances they stack, read from the items the scoreboard shows.
        if min >= 15. {
            let count = |tag: &str| enemies.iter().flat_map(|e| e.items.iter()).filter(|i| d.items.get(i).map(|x| x.tags.iter().any(|t| t == tag)).unwrap_or(false)).count();
            if matches!(my_class, "adc" | "bruiser") && count("Armor") >= 5 {
                self.once(&mut out, "armorpen", format!("Ils empilent l'armure. Option pénétration : {}.", names(d, &[3036, 3033, 3071, 6694])), icons(d, &[], &[3036, 3033, 3071, 6694]));
            }
            if my_class == "mage" && count("SpellBlock") >= 5 { self.once(&mut out, "magicpen", format!("Ils empilent la résistance magique. Option : {}.", names(d, &[3135, 4645])), icons(d, &[], &[3135, 4645])); }
        }

        // A cleanse for carries facing suppressions.
        let locker_ids: Vec<String> = enemies.iter().filter(|e| SUPPRESS.contains(&e.champ.as_str())).map(|e| e.champ.clone()).collect();
        let lockers: Vec<String> = locker_ids.iter().map(|c| d.champ_name(c)).collect();
        if my_class == "adc" && min >= 12. && !lockers.is_empty() && !owns(&[3140, 3139, 6035]) {
            self.once(&mut out, "qss", format!("{} peut te verrouiller. Option : {}.", lockers.join(", "), names(d, &[3140, 3139])), icons(d, &locker_ids, &[3140, 3139]));
        }

        // Farm benchmarks for laners, against their own rank.
        let laner = !matches!(me.position.as_str(), "JUNGLE" | "UTILITY") && my_class != "tank";
        for mark in [10u32, 20] {
            if laner && min >= mark as f32 && min < mark as f32 + 1. {
                let rate = me.cs as f32 / min;
                let target = cs_target(&p.tier);
                let verdict = if rate >= target + 0.5 { "au-dessus du repère de ton rang" } else if rate >= target - 0.5 { "dans le repère de ton rang" } else { "sous le repère de ton rang" };
                let fr = |x: f32| format!("{x:.1}").replace('.', ",");
                self.once(&mut out, &format!("cs{mark}"), format!("{mark} min : {} sbires ({}/min), {verdict} ({}).", me.cs, fr(rate), fr(target)), vec![Icon::Champ(me.champ.clone())]);
            }
        }

        // Lane opponent's power spikes: level 6, and each finished legendary. Visible on the scoreboard.
        if let Some(opp) = enemies.iter().find(|e| !me.position.is_empty() && e.position == me.position) {
            let name = d.champ_name(&opp.champ);
            if opp.level >= 6 { self.now(&mut out, "opp6", format!("{name} est niveau 6 : son ultime est disponible."), vec![Icon::Champ(opp.champ.clone())]); }
            let done: Vec<u32> = opp.items.iter().copied().filter(|&i| is_legendary(d, i)).collect();
            if let Some(&last) = done.last() {
                let n = done.len();
                if n <= 2 { self.now(&mut out, &format!("oppitem{n}"), format!("{name} a terminé {} ({}{} objet).", d.item_name(last), n, if n == 1 { "er" } else { "e" }), vec![Icon::Champ(opp.champ.clone()), Icon::Item(last)]); }
            }
        }

        // The player's own power spikes: finished legendaries.
        let mine: Vec<u32> = me.items.iter().copied().filter(|&i| is_legendary(d, i)).collect();
        let spike = |n: usize| match n { 1 => "Premier objet terminé : ton champion vient de prendre un vrai palier.", 2 => "Deux objets terminés : c'est ton pic de puissance de milieu de partie.", _ => "Trois objets terminés : l'essentiel de ton build est là." };
        if (1..=3).contains(&mine.len()) { let n = mine.len(); self.once(&mut out, &format!("myitem{n}"), spike(n).into(), mine.iter().map(|&i| Icon::Item(i)).collect()); }

        // Death recap: the second death to the same champion gets a defensive option against their damage type.
        let mine_names = &me.names;
        let seen = self.seen_events;
        for e in s.events.iter().filter(|e| e.id >= seen) {
            if e.name == "ChampionKill" && mine_names.iter().any(|n| n == &e.victim || n.split('#').next() == Some(e.victim.as_str())) {
                if let Some(killer) = s.players.iter().find(|p| p.names.iter().any(|n| n == &e.killer || n.split('#').next() == Some(e.killer.as_str()))) {
                    let k = self.deaths_by.entry(killer.champ.clone()).or_default();
                    *k += 1;
                    if *k == 2 {
                        let magic = d.magic_share(&killer.champ) >= 0.5;
                        let opts = defensive(my_class, magic);
                        self.once(&mut out, &format!("death{}", killer.champ), format!("2e mort contre {} (dégâts surtout {}). Option défensive : {}.", d.champ_name(&killer.champ), if magic { "magiques" } else { "physiques" }, names(d, opts)), icons(d, &[killer.champ.clone()], opts));
                    }
                }
            }
        }
        self.seen_events = s.events.iter().map(|e| e.id + 1).max().unwrap_or(self.seen_events);

        // Gold gap with the lane opponent, on item value (all visible on the scoreboard), every 5 minutes from 8.
        let value = |items: &[u32]| items.iter().map(|i| d.items.get(i).map(|x| x.gold).unwrap_or(0) as i64).sum::<i64>();
        if let Some(opp) = enemies.iter().find(|e| !me.position.is_empty() && e.position == me.position) {
            let gap = value(&me.items) - value(&opp.items);
            let bucket = ((min - 8.) / 5.).floor();
            if min >= 8. && (min - 8.) % 5. < 1. && gap.abs() >= 800 {
                let who = d.champ_name(&opp.champ);
                let text = if gap > 0 { format!("{gap} po d'objets d'avance sur {who} : bon moment pour mettre la pression ou aider ailleurs.") } else { format!("{who} a {} po d'objets de plus que toi : jouer prudemment ou demander de l'aide sont des options.", -gap) };
                self.once(&mut out, &format!("gap{bucket}"), text, icons(d, &[opp.champ.clone()], &[]));
            }
        }
        // Control ward: right after shopping, without one, at most every 6 minutes.
        let shopped = !self.last_items.is_empty() && me.items.iter().any(|i| !self.last_items.contains(i));
        self.last_items = me.items.clone();
        if shopped && min >= 6. && !me.items.contains(&2055) {
            self.once(&mut out, &format!("ward{}", (min / 6.) as u32), "Pas de balise de contrôle sur toi : 75 po pour voir les objectifs, c'est souvent rentable.".into(), icons(d, &[], &[2055]));
        }
        // Two deaths in a row (no kill or assist in between): one tip to steady the game.
        let ka = me.kills + me.assists;
        if me.dead && self.said.insert(format!("dead{}", me.deaths)) {
            if self.ka_at_death == Some(ka) && me.deaths >= 2 {
                self.once(&mut out, &format!("streak{}", me.deaths), "Deux morts d'affilée : jouer plus près de ta tour ou attendre ton équipe quelques minutes sont des options.".into(), Vec::new());
            }
            self.ka_at_death = Some(ka);
        }
        // Farm dropping off at 15 and 25 minutes, for laners.
        for mark in [15u32, 25] {
            if laner && min >= mark as f32 && min < mark as f32 + 1. {
                let rate = me.cs as f32 / min;
                let target = cs_target(&p.tier);
                if rate < target * 0.85 {
                    let fr = |x: f32| format!("{x:.1}").replace('.', ",");
                    self.once(&mut out, &format!("farm{mark}"), format!("{} CS/min à {mark} min, sous le repère de ton rang ({}) : les vagues sur les côtés rapportent de l'or sans trop de risque.", fr(rate), fr(target)), Vec::new());
                }
            }
        }

        // Vision for supports.
        if me.position == "UTILITY" && min >= 15. && min < 16. && me.ward_score < 15. {
            self.once(&mut out, "vision", format!("Score de vision {:.0} à 15 min : une balise de contrôle de plus change souvent les objectifs.", me.ward_score), icons(d, &[], &[2055]));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::sample;
    use crate::game::fixture;
    fn at(t: f64, dead: bool) -> Snapshot {
        let mut v = fixture();
        v["gameData"]["gameTime"] = serde_json::json!(t);
        v["allPlayers"][3]["isDead"] = serde_json::json!(dead);
        // Everyone level 5 here, so the lane opponent's level-6 alert stays out of these tests.
        for p in v["allPlayers"].as_array_mut().unwrap() { p["level"] = serde_json::json!(5); }
        Snapshot::parse(&v).unwrap()
    }
    #[test]
    fn lane_spike_is_urgent_and_second_death_gets_a_defensive_option() {
        let (d, p) = (sample(), Profile { tier: "GOLD".into() });
        let mut v = fixture();
        v["gameData"]["gameTime"] = serde_json::json!(300.);
        v["allPlayers"][8]["level"] = serde_json::json!(6);
        let s = Snapshot::parse(&v).unwrap();
        let mut c = Coach::default();
        let t = c.tips(&s, &d, &p);
        assert!(t.len() == 1 && t[0].key == "opp6" && t[0].text.starts_with("Caitlyn est niveau 6"), "{t:?}");
        // Killed twice by Caitlyn (physical): an armor option for a marksman.
        let ev = v["events"]["Events"].as_array_mut().unwrap();
        for i in 0..2 { ev.push(serde_json::json!({"EventID": 30 + i, "EventName": "ChampionKill", "EventTime": 310. + i as f64, "KillerName": "Ennemi Adc#EUW", "VictimName": "Blue Tester#EUW"})); }
        v["allPlayers"][3]["isDead"] = serde_json::json!(true);
        v["gameData"]["gameTime"] = serde_json::json!(330.);
        let t = c.tips(&Snapshot::parse(&v).unwrap(), &d, &p);
        assert!(t.iter().any(|t| t.key == "deathCaitlyn" && t.text.contains("physiques")), "{t:?}");
    }
    #[test]
    fn advice_waits_for_a_calm_moment_then_comes_one_at_a_time() {
        let (d, p) = (sample(), Profile { tier: "GOLD".into() });
        let mut c = Coach::default();
        assert!(c.tips(&at(780., false), &d, &p).is_empty(), "alive and busy: held");
        let first = c.tips(&at(785., true), &d, &p);
        assert_eq!(first.len(), 1);
        assert!(first[0].key == "antiheal" && first[0].text.contains("Marque du bourreau ou Rappel mortel"), "{}", first[0].text);
        assert!(c.tips(&at(790., true), &d, &p).is_empty(), "20 s between two");
        assert_eq!(c.tips(&at(806., true), &d, &p)[0].key, "qss");
        // Held advice comes out on its own after 90 s even if the player never dies.
        let mut c = Coach::default();
        c.tips(&at(780., false), &d, &p);
        assert_eq!(c.tips(&at(871., false), &d, &p).len(), 1);
    }
    #[test]
    fn cs_benchmark_at_ten() {
        let s = at(600.5, true);
        let tips = Coach::default().fresh(&s, &sample(), &Profile { tier: "GOLD".into() });
        let cs = tips.iter().find(|t| t.key == "cs10").unwrap();
        assert!(cs.text.contains("55 sbires") && cs.text.contains("sous le repère"), "{}", cs.text);
    }
    #[test]
    fn two_deaths_in_a_row_and_farm_dropping() {
        let snap = |t: f64, deaths: u32, cs: u32| {
            let mut v = fixture();
            v["gameData"]["gameTime"] = serde_json::json!(t);
            for p in v["allPlayers"].as_array_mut().unwrap() { p["level"] = serde_json::json!(5); }
            v["allPlayers"][3]["isDead"] = serde_json::json!(true);
            v["allPlayers"][3]["scores"] = serde_json::json!({"kills": 1, "deaths": deaths, "assists": 1, "creepScore": cs, "wardScore": 10.0});
            Snapshot::parse(&v).unwrap()
        };
        let (d, p) = (sample(), Profile { tier: "GOLD".into() });
        let mut c = Coach::default();
        assert!(!c.fresh(&snap(400., 1, 60), &d, &p).iter().any(|t| t.key.starts_with("streak")));
        // Died again without a kill or assist in between.
        assert!(c.fresh(&snap(480., 2, 70), &d, &p).iter().any(|t| t.key == "streak2"));
        // 15 min with 60 CS is 4 CS/min, under 85 % of Gold's 6.
        assert!(Coach::default().fresh(&snap(905., 2, 60), &d, &p).iter().any(|t| t.key == "farm15"));
    }
}
