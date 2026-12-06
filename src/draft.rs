//! Champion select helpers: what each team composition leans on, ban ideas, the player's champion pool, and the build as text to share.
//! Everything reads as observations and options, never orders (Riot's rule on dictating decisions).
use crate::builds::Build;
use crate::data::Data;
use crate::library::{GameRow, TierRow};

/// Champions whose kit starts fights (hard engage), for the composition summary.
const ENGAGE: &[&str] = &["Leona", "Nautilus", "Malphite", "Amumu", "Sejuani", "Zac", "Rell", "Alistar", "Rakan", "JarvanIV", "Ornn", "Rammus", "Vi", "MonkeyKing", "Kennen", "Sion", "Maokai", "Thresh", "Blitzcrank", "Diana", "Lissandra", "Galio", "Hecarim", "Skarner", "Gragas", "Nocturne", "Kled", "Pyke", "Poppy", "Wukong", "Volibear", "Warwick", "Jax", "Shen"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Comp { pub magic: f32, pub frontline: u32, pub engage: Vec<String>, pub healers: u32, pub size: usize }

pub fn analyze(d: &Data, keys: &[u32]) -> Comp {
    let champs: Vec<_> = keys.iter().filter_map(|&k| d.champ_by_key(k)).collect();
    let n = champs.len().max(1) as f32;
    Comp {
        magic: champs.iter().map(|c| d.magic_share(&c.id)).sum::<f32>() / n,
        frontline: champs.iter().filter(|c| c.tags.iter().any(|t| t == "Tank") || (c.tags.first().map(|t| t == "Fighter").unwrap_or(false) && c.tags.iter().any(|t| t == "Tank"))).count() as u32,
        engage: champs.iter().filter(|c| ENGAGE.contains(&c.id.as_str())).map(|c| c.name.clone()).collect(),
        healers: champs.iter().filter(|c| crate::coach::HEALERS.contains(&c.id.as_str())).count() as u32,
        size: champs.len(),
    }
}

/// Short observations comparing the two compositions; empty until each side has at least 3 champions.
pub fn notes(ours: &Comp, theirs: &Comp) -> Vec<String> {
    let mut out = Vec::new();
    if ours.size < 3 || theirs.size < 3 { return out; }
    if theirs.magic >= 0.6 { out.push("Leurs dégâts sont surtout magiques : une résistance magique tôt rentabilise.".into()); }
    if theirs.magic <= 0.35 { out.push("Leurs dégâts sont surtout physiques : l'armure rentabilise.".into()); }
    if theirs.frontline == 0 { out.push("Pas de frontline en face : le poke et les combats en avançant leur font mal.".into()); }
    if ours.frontline == 0 { out.push("Ton équipe n'a pas de frontline : les combats longs risquent de tourner contre vous.".into()); }
    if ours.engage.is_empty() && theirs.engage.len() >= 2 { out.push("Ils ont plus d'engage : le contre-engage ou le jeu séparé sont des options.".into()); }
    if !ours.engage.is_empty() && theirs.engage.is_empty() { out.push("Vous avez l'engage : c'est vous qui choisissez quand le combat commence.".into()); }
    if theirs.healers >= 2 { out.push("Beaucoup de soins en face : de l'anti-soin vaudra son prix.".into()); }
    if ours.magic <= 0.25 { out.push("Ton équipe est très physique : l'armure adverse vous coûtera plus cher.".into()); }
    if ours.magic >= 0.75 { out.push("Ton équipe est très magique : la résistance magique adverse vous coûtera plus cher.".into()); }
    out
}

/// Strong picks to ban for this role and rank, leaving out champions already chosen.
pub fn bans(rows: &[TierRow], role: &str, taken: &[u32]) -> Vec<TierRow> {
    let mut r: Vec<TierRow> = rows.iter().filter(|r| r.position == role && !taken.contains(&r.key)).cloned().collect();
    // High tier first; among equals, the ones that win most often while being picked a lot.
    r.sort_by(|a, b| a.tier.cmp(&b.tier).then((b.win * b.pick.sqrt()).total_cmp(&(a.win * a.pick.sqrt()))));
    r.truncate(5);
    r
}

/// The player's pool: favorites first, then champions played at least twice lately, most played first. Data Dragon ids.
pub fn pool(d: &Data, games: &[GameRow], favorites: &[String]) -> Vec<String> {
    let mut count: Vec<(u32, usize)> = Vec::new();
    for g in games { match count.iter_mut().find(|c| c.0 == g.champ) { Some(c) => c.1 += 1, None => count.push((g.champ, 1)) } }
    count.sort_by(|a, b| b.1.cmp(&a.1));
    let mut out: Vec<String> = favorites.iter().filter(|f| d.champs.contains_key(*f)).cloned().collect();
    for (k, n) in count { if n >= 2 { if let Some(c) = d.champ_by_key(k) { if !out.contains(&c.id) { out.push(c.id.clone()); } } } }
    out.truncate(6);
    out
}

/// The build as plain text, ready to paste in Discord.
pub fn share_text(d: &Data, champ: &str, role: &str, rank: &str, b: &Build) -> String {
    let items = |ids: &[u32], sep: &str| ids.iter().map(|&i| d.item_name(i)).collect::<Vec<_>>().join(sep);
    // Only the number takes a decimal comma: champion names keep their dots ("Dr. Mundo").
    let wr = format!("{:.1}", b.win_rate * 100.).replace('.', ",");
    let mut t = format!("**{champ}** {}{} · {wr} % de victoires\n", role.to_uppercase(), if rank.is_empty() { String::new() } else { format!(" ({rank})") });
    if let Some(r) = &b.runes { t += &format!("Runes : {} · {}\n", d.rune_name(r.perks.first().copied().unwrap_or(r.primary)), d.rune_name(r.sub)); }
    if !b.spells.is_empty() { t += &format!("Sorts : {}\n", b.spells.iter().map(|&s| d.spell_name(s)).collect::<Vec<_>>().join(" + ")); }
    if !b.starters.is_empty() { t += &format!("Départ : {}\n", items(&b.starters, ", ")); }
    if !b.core.is_empty() { t += &format!("Build : {}\n", items(&b.core, " > ")); }
    if let Some(bo) = b.boots { t += &format!("Bottes : {}\n", d.item_name(bo)); }
    if !b.max_order.is_empty() { t += &format!("Compétences : {} (R dès que possible)\n", b.max_order.join(" > ")); }
    t + "— via Blue"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::sample;
    #[test]
    fn comp_notes_and_bans() {
        let d = sample();
        // Theirs: Vladimir, Soraka, Ahri (magic, healers, no tank); ours: Jinx, Caitlyn, Garen.
        let theirs = analyze(&d, &[8, 16, 103]);
        let ours = analyze(&d, &[222, 51, 86]);
        assert!(theirs.magic > 0.6 && theirs.healers == 2 && theirs.frontline == 0);
        let n = notes(&ours, &theirs);
        assert!(n.iter().any(|l| l.contains("magiques")) && n.iter().any(|l| l.contains("Pas de frontline")) && n.iter().any(|l| l.contains("anti-soin")), "{n:?}");
        let rows = vec![TierRow { key: 1, position: "MID".into(), tier: 2, ..Default::default() }, TierRow { key: 2, position: "MID".into(), tier: 0, ..Default::default() }, TierRow { key: 3, position: "TOP".into(), tier: 0, ..Default::default() }, TierRow { key: 4, position: "MID".into(), tier: 0, ..Default::default() }];
        let b = bans(&rows, "MID", &[4]);
        assert_eq!(b.iter().map(|r| r.key).collect::<Vec<_>>(), vec![2, 1]);
    }
}
