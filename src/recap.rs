//! After the game and over time: the post-game recap, rank benchmarks, the week's progress, and the LP curve kept on disk.
use crate::game::Snapshot;
use crate::library::{GameRow, RankLine};

/// What an ordinary player of a rank does per game. shortcut: rounded from public coaching guides, not measured;
/// replace with Match-v5 averages per tier and role if precision matters.
#[derive(Clone, Copy, Debug)]
pub struct Bench { pub cs_min: f32, pub deaths: f32, pub kda: f32, pub vision_min: f32 }

pub fn bench(tier: &str) -> Bench {
    let (cs_min, deaths, kda, vision_min) = match tier.to_ascii_uppercase().as_str() {
        "IRON" | "BRONZE" => (5., 7., 2.0, 0.7), "SILVER" => (5.5, 6.5, 2.2, 0.8), "GOLD" | "" => (6., 6., 2.4, 0.9),
        "PLATINUM" => (6.5, 5.5, 2.6, 1.0), "EMERALD" => (7., 5.2, 2.8, 1.1), _ => (8., 5., 3.0, 1.2),
    };
    Bench { cs_min, deaths, kda, vision_min }
}

#[derive(Clone, Debug, Default)]
pub struct Recap { pub details: Vec<String>, pub score: u32, pub champ: String, pub win: Option<bool>, pub minutes: f32, pub k: u32, pub d: u32, pub a: u32, pub cs_min: f32, pub vision_min: f32, pub good: Vec<String>, pub work: Vec<String> }

/// The game just played, from its last snapshot, against the player's rank: one strong point and up to two things to work on.
fn fr(x: f32) -> String { format!("{x:.1}").replace('.', ",") }

pub fn recap(s: &Snapshot, tier: &str) -> Option<Recap> {
    let me = s.my()?;
    let minutes = (s.time / 60.).max(1.);
    let b = bench(tier);
    let win = s.events.iter().find(|e| e.name == "GameEnd").map(|e| e.result.eq_ignore_ascii_case("Win"));
    let laner = !matches!(me.position.as_str(), "JUNGLE" | "UTILITY");
    let cs_min = me.cs as f32 / minutes;
    let vision_min = me.ward_score / minutes;
    let deaths = me.deaths as f32 * 30. / minutes.max(15.);
    let kda = (me.kills + me.assists) as f32 / me.deaths.max(1) as f32;
    // Each stat as a ratio to the benchmark (above 1 is better), with what to say either way.
    let mut stats: Vec<(f32, String, String)> = vec![
        (b.deaths / deaths.max(0.5), format!("Peu de morts ({}), mieux que ton rang.", me.deaths), format!("{} morts : chaque mort en moins, c'est de l'or et de la pression gardés.", me.deaths)),
        (kda / b.kda, format!("KDA de {}, au-dessus de ton rang.", fr(kda)), format!("KDA de {} : choisir ses combats compte plus que les kills.", fr(kda))),
        (vision_min / b.vision_min, format!("Bonne vision ({}/min).", fr(vision_min)), format!("Vision {}/min (repère {}) : une balise de contrôle par retour en base aide beaucoup.", fr(vision_min), fr(b.vision_min))),
    ];
    if laner { stats.push((cs_min / b.cs_min, format!("Farm solide : {} CS/min.", fr(cs_min)), format!("{} CS/min (repère {}) : les sbires de fin de vague rapportent le plus.", fr(cs_min), fr(b.cs_min)))); }
    // A score out of 100: each stat against the rank (1.5× the benchmark is full marks), averaged.
    let score = (stats.iter().map(|s| (s.0 / 1.5).min(1.)).sum::<f32>() / stats.len() as f32 * 100.).round() as u32;
    stats.sort_by(|a, b| a.0.total_cmp(&b.0));
    let work = stats.iter().filter(|s| s.0 < 0.9).take(2).map(|s| s.2.clone()).collect();
    let good = stats.iter().rev().filter(|s| s.0 >= 1.05).take(1).map(|s| s.1.clone()).collect();
    // Details: share of the team's kills, and the lane opponent side by side (same role on the other team).
    let mut details = Vec::new();
    let team_kills: u32 = s.players.iter().filter(|p| p.team == me.team).map(|p| p.kills).sum();
    if team_kills > 0 { details.push(format!("Participation aux kills : {:.0} % ({} sur {}).", (me.kills + me.assists) as f32 * 100. / team_kills as f32, me.kills + me.assists, team_kills)); }
    if let Some(o) = s.enemies().find(|p| !me.position.is_empty() && p.position == me.position) {
        details.push(format!("Face à {} : {} CS contre {}, niveau {} contre {}, {}/{}/{} contre {}/{}/{}.", o.champ, me.cs, o.cs, me.level, o.level, me.kills, me.deaths, me.assists, o.kills, o.deaths, o.assists));
    }
    Some(Recap { details, score, champ: me.champ.clone(), win, minutes, k: me.kills, d: me.deaths, a: me.assists, cs_min, vision_min, good, work })
}

/// The recap's score out of 100 for a game of the history: deaths, KDA, vision and (for laners) CS, against the rank's benchmark.
pub fn game_score(g: &GameRow, tier: &str) -> u32 {
    let b = bench(tier);
    let minutes = (g.duration as f32 / 60.).max(1.);
    let deaths = g.d as f32 * 30. / minutes.max(15.);
    let kda = (g.k + g.a) as f32 / g.d.max(1) as f32;
    let mut ratios = vec![b.deaths / deaths.max(0.5), kda / b.kda, (g.vision as f32 / minutes) / b.vision_min];
    if !matches!(g.lane, "Jungle" | "Support") { ratios.push((g.cs as f32 / minutes) / b.cs_min); }
    (ratios.iter().map(|r| (r / 1.5).min(1.)).sum::<f32>() / ratios.len() as f32 * 100.).round() as u32
}

/// The average score of the last 7 days on Summoner's Rift, None without a game in that week.
pub fn week_score(games: &[GameRow], tier: &str, now_ms: u64) -> Option<u32> {
    let week: Vec<u32> = weeks(games, now_ms).0.iter().filter(|g| crate::insights::rift(g)).map(|g| game_score(g, tier)).collect();
    (!week.is_empty()).then(|| week.iter().sum::<u32>() / week.len() as u32)
}

/// Averages over games: (games, win rate, KDA, CS/min, deaths per game, vision/min).
pub fn averages(games: &[&GameRow]) -> (usize, f32, f32, f32, f32, f32) {
    let n = games.len();
    if n == 0 { return (0, 0., 0., 0., 0., 0.); }
    let wins = games.iter().filter(|g| g.win).count() as f32;
    let (k, d, a) = games.iter().fold((0, 0, 0), |t, g| (t.0 + g.k, t.1 + g.d, t.2 + g.a));
    let mins: f32 = games.iter().map(|g| g.duration as f32 / 60.).sum::<f32>().max(1.);
    let cs: u32 = games.iter().map(|g| g.cs).sum();
    let vision: u32 = games.iter().map(|g| g.vision).sum();
    (n, wins / n as f32, (k + a) as f32 / d.max(1) as f32, cs as f32 / mins, d as f32 / n as f32, vision as f32 / mins)
}

/// The stat furthest under the rank's benchmark over these games: (name, value, benchmark), None when all hold.
pub fn focus(games: &[&GameRow], tier: &str, farms: bool) -> Option<(&'static str, f32, f32)> {
    let (n, _, kda, cs, deaths, vision) = averages(games);
    let b = bench(tier);
    let mut l = vec![(b.deaths / deaths.max(0.5), ("Morts/partie", deaths, b.deaths)), (kda / b.kda, ("KDA", kda, b.kda)), (vision / b.vision_min, ("Vision/min", vision, b.vision_min))];
    if farms { l.push((cs / b.cs_min, ("CS/min", cs, b.cs_min))); }
    l.into_iter().filter(|x| n > 0 && x.0 < 0.95).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
}

/// The last 7 days against the 7 before, for the week's progress.
pub fn weeks(games: &[GameRow], now_ms: u64) -> (Vec<&GameRow>, Vec<&GameRow>) {
    let week = 7 * 86_400_000u64;
    let this: Vec<&GameRow> = games.iter().filter(|g| g.created_ms + week >= now_ms).collect();
    let last: Vec<&GameRow> = games.iter().filter(|g| g.created_ms + week < now_ms && g.created_ms + 2 * week >= now_ms).collect();
    (this, last)
}

/// One number per rank position, for the LP curve: 400 per tier, 100 per division, plus LP.
pub fn lp_score(tier: &str, division: &str, lp: i64) -> i64 {
    let tiers = ["IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND", "MASTER", "GRANDMASTER", "CHALLENGER"];
    let t = tiers.iter().position(|x| x.eq_ignore_ascii_case(tier)).unwrap_or(0) as i64;
    let d = match division { "I" => 3, "II" => 2, "III" => 1, _ => 0 };
    t * 400 + if t >= 7 { 0 } else { d * 100 } + lp
}

fn lp_file() -> std::path::PathBuf { crate::net::dir().join("lp.tsv") }

/// Adds the solo queue rank to the history when it changed since the last line.
pub fn record_lp(ranks: &[RankLine]) {
    let Some(r) = ranks.iter().find(|r| r.queue == "Solo/Duo" && !r.tier.is_empty()) else { return };
    let line = format!("{}\t{}\t{}", r.tier, r.division, r.lp);
    let text = std::fs::read_to_string(lp_file()).unwrap_or_default();
    if text.lines().last().map(|l| l.split_once('\t').map(|x| x.1) == Some(line.as_str())).unwrap_or(false) { return; }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(lp_file()) { let _ = writeln!(f, "{now}\t{line}"); }
}

/// The recorded history: (time ms, score, tier, division, LP).
pub fn lp_history() -> Vec<(u64, i64, String, String, i64)> {
    std::fs::read_to_string(lp_file()).unwrap_or_default().lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let lp = f.get(3)?.parse().ok()?;
        Some((f[0].parse().ok()?, lp_score(f[1], f[2], lp), f[1].to_string(), f[2].to_string(), lp))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::fixture;
    #[test]
    fn recap_names_strengths_and_work() {
        let mut v = fixture();
        v["gameData"]["gameTime"] = serde_json::json!(1500.);
        v["allPlayers"][3]["scores"] = serde_json::json!({"kills": 8, "deaths": 9, "assists": 4, "creepScore": 120, "wardScore": 5.0});
        v["events"]["Events"].as_array_mut().unwrap().push(serde_json::json!({"EventID": 99, "EventName": "GameEnd", "EventTime": 1500., "Result": "Lose"}));
        let r = recap(&crate::game::Snapshot::parse(&v).unwrap(), "GOLD").unwrap();
        assert_eq!(r.win, Some(false));
        assert!(r.score < 60, "a rough game scores low: {}", r.score);
        // Vision 0,2/min and 9 deaths are the two furthest from the Gold benchmark.
        assert!(r.work.len() == 2 && r.work[0].starts_with("Vision 0,2/min") && r.work[1].starts_with("9 morts"), "{:?}", r.work);
        assert!(r.work.iter().all(|w| w.ends_with('.')), "sentences keep their final period");
    }
    #[test]
    fn week_score_ranks_good_games_higher() {
        let g = |k, d, cs, vision, ago_days: u64| GameRow { k, d, a: 5, cs, vision, duration: 1800, created_ms: 30 * 86_400_000 - ago_days * 86_400_000, lane: "Mid", queue: 420, ..Default::default() };
        let now = 30 * 86_400_000;
        let good = vec![g(10, 1, 240, 30, 1)];
        let bad = vec![g(1, 9, 120, 8, 2)];
        assert!(week_score(&good, "GOLD", now).unwrap() > week_score(&bad, "GOLD", now).unwrap());
        // Older than a week: nothing to rank.
        assert_eq!(week_score(&[g(10, 1, 240, 30, 9)], "GOLD", now), None);
    }
    #[test]
    fn lp_scores_order_ranks() {
        assert!(lp_score("GOLD", "I", 99) < lp_score("PLATINUM", "IV", 0));
        assert_eq!(lp_score("SILVER", "II", 50), 2 * 400 + 200 + 50);
    }
}
