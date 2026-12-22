//! What the match history says beyond averages: roles played, streaks, best hours, record against a champion, games with a friend.
//! Pure functions over the client's history and game details, so they are tested without a client.
use crate::library::{GameRow, Line};
use std::collections::HashMap;

/// The client's lane and role ("BOTTOM", "DUO_SUPPORT") as the five roles players name.
pub fn role_of(lane: &str, role: &str) -> &'static str {
    match (lane, role) {
        ("TOP", _) => "Top",
        ("JUNGLE", _) => "Jungle",
        ("MIDDLE" | "MID", _) => "Mid",
        ("BOTTOM" | "BOT", r) if r.contains("SUPPORT") => "Support",
        ("BOTTOM" | "BOT", _) => "ADC",
        _ => "",
    }
}

/// A game on Summoner's Rift (ranked, normal, quickplay, Clash): ARAM and Arena numbers would skew CS, KDA and roles.
pub fn rift(g: &GameRow) -> bool { !g.remake && matches!(g.queue, 400 | 420 | 430 | 440 | 480 | 490 | 700) }

/// (role, games, wins), most played first; games without a known role are left out.
pub fn roles(games: &[GameRow]) -> Vec<(&'static str, u32, u32)> {
    let mut out: Vec<(&'static str, u32, u32)> = Vec::new();
    for g in games.iter().filter(|g| !g.lane.is_empty()) {
        match out.iter_mut().find(|r| r.0 == g.lane) { Some(r) => { r.1 += 1; r.2 += g.win as u32; } None => out.push((g.lane, 1, g.win as u32)) }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out
}

/// The games a filter of the profile keeps: 0 the Rift, 1 solo queue, 2 flex, 3 ARAM, 4 all. Remakes never count.
pub fn keep(g: &GameRow, filter: usize) -> bool {
    !g.remake && match filter { 0 => rift(g), 1 => g.queue == 420, 2 => g.queue == 440, 3 => matches!(g.queue, 450 | 2400), _ => true }
}

/// The player's share of their team's (kills, damage) in a game, once its ten players are known. They are the one with this champion and score.
pub fn share(g: &GameRow, lines: &[Line]) -> Option<(f32, f32)> {
    let me = lines.iter().find(|l| l.champ == g.champ && (l.k, l.d, l.a) == (g.k, g.d, g.a))?;
    let team = lines.iter().filter(|l| l.team == me.team);
    let (kills, dmg) = team.fold((0, 0), |t, l| (t.0 + l.k, t.1 + l.dmg));
    Some(((me.k + me.a) as f32 / kills.max(1) as f32, me.dmg as f32 / dmg.max(1) as f32))
}

/// The player's three mains (champion keys): the most played lately, topped up with the highest masteries.
pub fn mains(games: &[GameRow], mastery: &[u32]) -> Vec<u32> {
    let mut count: Vec<(u32, u32)> = Vec::new();
    for g in games { match count.iter_mut().find(|c| c.0 == g.champ) { Some(c) => c.1 += 1, None => count.push((g.champ, 1)) } }
    // Stable sort over newest-first games: on a tie, the one played last comes first.
    count.sort_by(|a, b| b.1.cmp(&a.1));
    let mut out: Vec<u32> = count.into_iter().map(|c| c.0).collect();
    for &m in mastery { if !out.contains(&m) { out.push(m); } }
    out.truncate(3);
    out
}

/// The current streak (positive: wins in a row, negative: losses) and the longest win streak. Games are newest first.
pub fn streaks(games: &[GameRow]) -> (i32, u32) {
    let current = match games.first() {
        Some(first) => { let n = games.iter().take_while(|g| g.win == first.win).count() as i32; if first.win { n } else { -n } }
        None => 0,
    };
    let (mut best, mut run) = (0, 0);
    for g in games { if g.win { run += 1; best = best.max(run); } else { run = 0; } }
    (current, best)
}

/// Games and wins by time of day (local time: `bias_min` minutes are added to UTC), morning, afternoon, evening, night.
pub fn hours(games: &[GameRow], bias_min: i64) -> [(&'static str, u32, u32); 4] {
    let mut out = [("Matin (6 h-12 h)", 0, 0), ("Après-midi (12 h-18 h)", 0, 0), ("Soir (18 h-0 h)", 0, 0), ("Nuit (0 h-6 h)", 0, 0)];
    for g in games.iter().filter(|g| g.created_ms > 0) {
        let minutes = (g.created_ms as i64 / 60_000 + bias_min).rem_euclid(1440);
        let i = match minutes / 60 { 6..=11 => 0, 12..=17 => 1, 18..=23 => 2, _ => 3 };
        out[i].1 += 1;
        out[i].2 += g.win as u32;
    }
    out
}

/// The player's line in a game's details: the one on the champion they played.
fn me<'a>(g: &GameRow, lines: &'a [Line]) -> Option<&'a Line> { lines.iter().find(|l| l.champ == g.champ) }

/// (games, wins) against `champ` (champion key) in the games whose details are known.
pub fn vs_champ(games: &[GameRow], details: &HashMap<u64, Vec<Line>>, champ: u32) -> (u32, u32) {
    let mut r = (0, 0);
    for g in games {
        let Some(lines) = details.get(&g.id) else { continue };
        let Some(m) = me(g, lines) else { continue };
        if lines.iter().any(|l| l.team != m.team && l.champ == champ) { r.0 += 1; r.1 += g.win as u32; }
    }
    r
}

/// (games, wins) played on the same team as a friend, found by their in-game name ("Pote" of "Pote#EUW").
pub fn duo(games: &[GameRow], details: &HashMap<u64, Vec<Line>>, friend: &str) -> (u32, u32) {
    let name = friend.split('#').next().unwrap_or(friend).to_lowercase();
    let mut r = (0, 0);
    for g in games {
        let Some(lines) = details.get(&g.id) else { continue };
        let Some(m) = me(g, lines) else { continue };
        if lines.iter().any(|l| l.team == m.team && l.champ != m.champ && l.name.to_lowercase() == name) { r.0 += 1; r.1 += g.win as u32; }
    }
    r
}

/// Minutes to add to UTC for local time, daylight saving included.
pub fn local_bias() -> i64 {
    use windows::Win32::System::Time::*;
    let mut tz = TIME_ZONE_INFORMATION::default();
    let id = unsafe { GetTimeZoneInformation(&mut tz) };
    -(tz.Bias as i64 + if id == 2 { tz.DaylightBias as i64 } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn g(id: u64, champ: u32, win: bool, lane: &'static str, created_ms: u64) -> GameRow { GameRow { id, champ, win, lane, created_ms, ..Default::default() } }
    fn line(champ: u32, team: u32, name: &str) -> Line { Line { champ, team, name: name.into(), ..Default::default() } }
    #[test]
    fn roles_streaks_and_hours() {
        assert_eq!(role_of("BOTTOM", "DUO_SUPPORT"), "Support");
        assert_eq!(role_of("BOTTOM", "DUO_CARRY"), "ADC");
        let games = vec![g(1, 222, true, "ADC", 0), g(2, 222, true, "ADC", 0), g(3, 51, false, "Mid", 0), g(4, 222, true, "ADC", 0), g(5, 222, true, "ADC", 0), g(6, 222, true, "ADC", 0)];
        assert_eq!(roles(&games), vec![("ADC", 5, 5), ("Mid", 1, 0)]);
        assert_eq!(streaks(&games), (2, 3));
        // 20:30 UTC is 21:30 in Paris in winter (+60 min): evening.
        let h = hours(&[g(1, 1, true, "", 20 * 3_600_000 + 30 * 60_000)], 60);
        assert_eq!((h[2].1, h[2].2), (1, 1));
    }
    #[test]
    fn mains_are_most_played_then_mastery() {
        let games = vec![g(1, 51, true, "", 0), g(2, 222, true, "", 0), g(3, 222, false, "", 0)];
        assert_eq!(mains(&games, &[222, 16, 99]), vec![222, 51, 16]);
        assert_eq!(mains(&[], &[]), Vec::<u32>::new());
    }
    #[test]
    fn matchups_and_duo_from_details() {
        let games = vec![g(1, 222, true, "ADC", 0), g(2, 222, false, "ADC", 0)];
        let mut d = HashMap::new();
        d.insert(1, vec![line(222, 100, "Moi"), line(412, 100, "Pote"), line(238, 200, "X")]);
        d.insert(2, vec![line(222, 200, "Moi"), line(238, 100, "Y"), line(412, 100, "Pote")]);
        assert_eq!(vs_champ(&games, &d, 238), (2, 1));
        // Game 2: Pote was on the other team, so only game 1 counts.
        assert_eq!(duo(&games, &d, "Pote#EUW"), (1, 1));
    }
    #[test]
    fn filters_drop_remakes_and_shares_count_the_team() {
        let g = GameRow { champ: 1, k: 3, d: 1, a: 2, queue: 420, ..Default::default() };
        assert!(keep(&g, 0) && keep(&g, 1) && !keep(&g, 3) && !keep(&GameRow { remake: true, ..g.clone() }, 4));
        let l = |champ, team, k, d, a, dmg| Line { champ, team, k, d, a, dmg, ..Default::default() };
        assert_eq!(share(&g, &[l(1, 100, 3, 1, 2, 300), l(2, 100, 7, 0, 0, 700), l(3, 200, 9, 9, 9, 999)]), Some((0.5, 0.3)));
        assert_eq!(share(&g, &[]), None);
    }
}
