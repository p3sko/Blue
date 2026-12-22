//! The shop assistant: which item to aim for next, adapted to the enemy team, and what to buy right now with the gold in hand.
//! Riot's rule: options, not orders. The plan explains why each adapted item is there, so the player decides.
use crate::builds::Build;
use crate::data::Data;
use crate::game::Snapshot;

/// One item of the plan, with why it is there when it is not part of the usual build.
#[derive(Clone, Debug, PartialEq)]
pub struct Step { pub item: u32, pub why: Option<String> }

/// What to do at the shop now.
#[derive(Clone, Debug, PartialEq)]
pub struct Advice {
    pub target: u32,
    pub why: Option<String>,
    /// The target can be completed now (its remaining cost fits in the gold).
    pub finish: bool,
    /// Pieces to buy now toward the target (empty when finishing it, or when nothing fits yet).
    pub buy: Vec<u32>,
    pub cost: u32,
    /// Gold still needed for the cheapest missing piece, when nothing fits.
    pub short: u32,
    /// Remaining cost of the target with the pieces already owned.
    pub remaining: u32,
    pub after: Vec<u32>,
}

fn class(d: &Data, champ: &str) -> &'static str {
    let tags = d.champs.get(champ).map(|c| c.tags.clone()).unwrap_or_default();
    let has = |t: &str| tags.iter().any(|x| x == t);
    if has("Marksman") { "adc" } else if has("Mage") { "mage" } else if has("Tank") || has("Support") { "tank" } else { "bruiser" }
}

/// Sold for gold: in the shop, and not the free last step of a quest item (the support quest's, made from an item no one can buy).
fn buyable(d: &Data, id: u32) -> bool {
    d.items.get(&id).is_some_and(|x| x.shop && x.from.iter().all(|c| d.items.get(c).is_none_or(|c| c.shop)))
}
/// `item` is `part`, or was built from it.
fn made_of(d: &Data, item: u32, part: u32) -> bool {
    item == part || d.items.get(&item).is_some_and(|x| x.from.iter().any(|&c| made_of(d, c, part)))
}
/// Finished boots, upgraded ones included (some of those lose the "Boots" tag). 1001 is the plain pair everyone starts from.
fn boots(d: &Data, id: u32) -> bool {
    id != 1001 && d.items.get(&id).is_some_and(|x| x.tags.iter().any(|t| t == "Boots") || x.from.iter().any(|&c| boots(d, c)))
}
/// A step is behind the player once they own it, own something built from it (the Tear inside a Seraph's), or wear any finished boots.
pub fn done(d: &Data, owned: &[u32], step: u32) -> bool {
    owned.iter().any(|&o| made_of(d, o, step) || (boots(d, step) && boots(d, o)))
}

const ANTI_HEAL: &[u32] = &[3033, 3123, 3165, 3916, 6609, 3075, 3076];

/// The item plan for this game: the build's core, adapted boots, then answers to the enemy team, then the usual late items.
pub fn plan(d: &Data, s: &Snapshot, b: &Build) -> Vec<Step> {
    let Some(me) = s.my() else { return Vec::new() };
    let my_class = class(d, &me.champ);
    let enemies: Vec<_> = s.enemies().collect();
    let names = |ids: Vec<&str>| ids.join(", ");
    let magic = if enemies.is_empty() { 0.5 } else { enemies.iter().map(|e| d.magic_share(&e.champ)).sum::<f32>() / enemies.len() as f32 };
    let healers: Vec<&str> = enemies.iter().filter(|e| crate::coach::HEALERS.contains(&e.champ.as_str())).map(|e| e.champ.as_str()).collect();
    let mut steps: Vec<Step> = Vec::new();
    let push = |steps: &mut Vec<Step>, item: u32, why: Option<String>| {
        // An item that only appears by transforming (Seraph's, Muramana): what the player buys is the one it comes from.
        let item = d.items.get(&item).filter(|x| !x.shop && x.from.len() == 1).map(|x| x.from[0]).unwrap_or(item);
        if buyable(d, item) && !steps.iter().any(|x| x.item == item) { steps.push(Step { item, why }); }
    };
    // Boots: Mercury against magic-heavy teams, Steelcaps against physical ones (marksmen keep their attack-speed boots).
    let boots = match (my_class, magic) {
        ("adc", _) => b.boots.map(|x| (x, None)),
        (_, m) if m >= 0.6 => Some((3111, Some(format!("dégâts adverses {:.0} % magiques", m * 100.)))),
        (_, m) if m <= 0.35 => Some((3047, Some(format!("dégâts adverses {:.0} % physiques", (1. - m) * 100.)))),
        _ => b.boots.map(|x| (x, None)),
    };
    for (i, &c) in b.core.iter().enumerate() {
        push(&mut steps, c, None);
        // Boots after the first core item, the usual timing.
        if i == 0 { if let Some((bt, why)) = boots.clone() { push(&mut steps, bt, why); } }
    }
    if b.core.is_empty() { if let Some((bt, why)) = boots { push(&mut steps, bt, why); } }
    // Answers to the enemy team, right after the core.
    if healers.len() >= 2 && !steps.iter().any(|x| ANTI_HEAL.contains(&x.item)) {
        let item = match my_class { "adc" => 3033, "mage" => 3165, "tank" => 3075, _ => 6609 };
        let who: Vec<&str> = healers.iter().take(3).map(|c| d.champs.get(*c).map(|x| x.name.as_str()).unwrap_or(c)).collect();
        push(&mut steps, item, Some(format!("anti-soin contre {}", names(who))));
    }
    let lockers: Vec<&str> = enemies.iter().filter(|e| ["Malzahar", "Warwick", "Skarner", "Urgot", "Mordekaiser"].contains(&e.champ.as_str())).map(|e| e.champ.as_str()).collect();
    if my_class == "adc" && !lockers.is_empty() { push(&mut steps, 3139, Some(format!("nettoie la suppression de {}", lockers.iter().map(|c| d.champ_name(c)).collect::<Vec<_>>().join(", ")))); }
    let armor = enemies.iter().flat_map(|e| e.items.iter()).filter(|i| d.items.get(i).map(|x| x.tags.iter().any(|t| t == "Armor")).unwrap_or(false)).count();
    let mr = enemies.iter().flat_map(|e| e.items.iter()).filter(|i| d.items.get(i).map(|x| x.tags.iter().any(|t| t == "SpellBlock")).unwrap_or(false)).count();
    if matches!(my_class, "adc" | "bruiser") && armor >= 4 { push(&mut steps, if my_class == "adc" { 3036 } else { 3071 }, Some(format!("ils empilent l'armure ({armor} objets)"))); }
    if my_class == "mage" && mr >= 4 { push(&mut steps, 3135, Some(format!("ils empilent la résistance magique ({mr} objets)"))); }
    // Then what players of this champion usually finish with.
    // Finished items only: a component listed there is a build stopped halfway, and a part of a planned item is bought with it.
    for &i in &b.late {
        if d.items.get(&i).is_some_and(|x| x.into.is_empty()) && !steps.iter().any(|x| made_of(d, x.item, i)) { push(&mut steps, i, None); }
    }
    steps.truncate(8);
    steps
}

/// The items an owned set of items accounts for toward `target`: owned components are used once each.
fn remaining_cost(d: &Data, target: u32, pool: &mut Vec<u32>) -> u32 {
    if let Some(i) = pool.iter().position(|&x| x == target) { pool.remove(i); return 0; }
    let Some(it) = d.items.get(&target) else { return 0 };
    let parts: u32 = it.from.iter().map(|&c| d.items.get(&c).map(|x| x.gold).unwrap_or(0)).sum();
    let combine = it.gold.saturating_sub(parts);
    combine + it.from.iter().map(|&c| remaining_cost(d, c, pool)).sum::<u32>()
}

/// Components still missing for `target` (the highest-level ones not owned), given what is owned.
fn missing(d: &Data, target: u32, pool: &mut Vec<u32>, out: &mut Vec<u32>) {
    let Some(it) = d.items.get(&target) else { return };
    for &c in &it.from {
        if let Some(i) = pool.iter().position(|&x| x == c) { pool.remove(i); continue; }
        // A partly built component: buy its missing pieces rather than the whole thing.
        let sub_owned = d.items.get(&c).map(|x| x.from.iter().any(|s| pool.contains(s))).unwrap_or(false);
        if sub_owned { missing(d, c, pool, out) } else { out.push(c) }
    }
}

/// What to buy now: finish the next item if the gold allows, else the most expensive pieces that fit.
pub fn advise(d: &Data, plan: &[Step], owned: &[u32], gold: u32) -> Option<Advice> {
    let mut pool = owned.to_vec();
    // Steps already behind the player are skipped (and those items not counted as parts of the next one).
    let mut todo = plan.iter().filter(|st| { if let Some(i) = pool.iter().position(|&x| x == st.item) { pool.remove(i); } !done(d, owned, st.item) });
    let next = todo.next()?;
    let after: Vec<u32> = todo.take(3).map(|s| s.item).collect();
    let remaining = remaining_cost(d, next.item, &mut pool.clone());
    let mut a = Advice { target: next.item, why: next.why.clone(), finish: false, buy: Vec::new(), cost: 0, short: 0, remaining, after };
    if gold >= remaining { a.finish = true; a.cost = remaining; return Some(a); }
    let mut parts = Vec::new();
    missing(d, next.item, &mut pool.clone(), &mut parts);
    parts.sort_by_key(|p| std::cmp::Reverse(d.items.get(p).map(|x| x.gold).unwrap_or(0)));
    let mut left = gold;
    for p in &parts {
        let g = d.items.get(p).map(|x| x.gold).unwrap_or(u32::MAX);
        if g <= left { a.buy.push(*p); left -= g; a.cost += g; }
    }
    if a.buy.is_empty() { a.short = parts.iter().filter_map(|p| d.items.get(p).map(|x| x.gold)).min().unwrap_or(remaining).saturating_sub(gold); }
    Some(a)
}

/// The advice in one sentence, for a notice or the voice.
pub fn sentence(d: &Data, a: &Advice, gold: u32) -> String {
    let target = d.item_name(a.target);
    let why = a.why.as_ref().map(|w| format!(" ({w})")).unwrap_or_default();
    if a.finish { return format!("{gold} po : tu peux terminer {target}{why}."); }
    if a.buy.is_empty() { return format!("Prochain objet : {target}{why}. Encore {} po pour la pièce la moins chère.", a.short); }
    let parts: Vec<String> = a.buy.iter().map(|&i| d.item_name(i)).collect();
    format!("Achète {} ({} po) pour {target}{why}.", parts.join(" + "), a.cost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{sample, Item};
    use crate::game::fixture;
    fn data() -> Data {
        let mut d = sample();
        let mut add = |id: u32, name: &str, gold: u32, from: &[u32], tags: &str| {
            d.items.insert(id, Item { name: name.into(), gold, from: from.to_vec(), tags: tags.split(',').map(str::to_string).collect(), shop: true, ..Default::default() });
        };
        add(1037, "Pioche", 875, &[], "Damage");
        add(1038, "Épée", 1300, &[], "Damage");
        add(1018, "Cape", 600, &[], "CriticalStrike");
        add(3031, "Lame d'infini", 3450, &[1038, 1037, 1018], "Damage");
        add(3006, "Jambières", 1100, &[1001], "Boots");
        add(1001, "Bottes", 300, &[], "Boots");
        add(3123, "Marque du bourreau", 800, &[1036], "Damage");
        add(1036, "Épée longue", 350, &[], "Damage");
        add(3033, "Rappel mortel", 3000, &[3123, 1037], "Damage,ArmorPenetration");
        d
    }
    fn build() -> Build { Build { champ: "Jinx".into(), core: vec![3031], boots: Some(3006), late: vec![3036], ..Default::default() } }
    #[test]
    fn plan_adapts_to_healers_and_keeps_marksman_boots() {
        let (d, s) = (data(), Snapshot::parse(&fixture()).unwrap());
        let p = plan(&d, &s, &build());
        let items: Vec<u32> = p.iter().map(|x| x.item).collect();
        // Core, boots after it, anti-heal against Soraka, Warwick and others, then the late item.
        assert_eq!(items[..3], [3031, 3006, 3033]);
        assert!(p[2].why.as_ref().unwrap().starts_with("anti-soin contre"));
        assert!(items.contains(&3036));
    }
    #[test]
    fn advice_finishes_or_buys_the_biggest_pieces_that_fit() {
        let d = data();
        let p = vec![Step { item: 3031, why: None }];
        // Owning the pickaxe: 2 575 left; with 2 000 gold buy the sword (1 300) and the cloak (600).
        let a = advise(&d, &p, &[1037], 2000).unwrap();
        assert!(!a.finish && a.remaining == 3450 - 875);
        assert_eq!(a.buy, vec![1038, 1018]);
        assert_eq!(a.cost, 1900);
        let done = advise(&d, &p, &[1037, 1038, 1018], 700).unwrap();
        assert!(done.finish && done.remaining == 3450 - 875 - 1300 - 600);
        let poor = advise(&d, &p, &[], 100).unwrap();
        assert!(poor.buy.is_empty() && poor.short == 500);
        assert!(sentence(&d, &a, 2000).starts_with("Achète Épée + Cape (1900 po) pour Lame d'infini"));
    }
    #[test]
    fn plan_skips_what_cannot_be_bought_and_advice_what_is_behind() {
        let mut d = data();
        let mut add = |id: u32, gold: u32, from: &[u32], tags: &str, shop: bool| { d.items.insert(id, Item { name: id.to_string(), gold, from: from.to_vec(), tags: vec![tags.into()], shop, ..Default::default() }); };
        add(3867, 400, &[], "GoldPer", false);
        add(3870, 400, &[3867], "Vision", true);
        add(3070, 400, &[], "Mana", true);
        add(3003, 2900, &[3070], "Mana", true);
        add(3040, 2900, &[3003], "Mana", false);
        add(3172, 1100, &[3006], "NonbootsMovement", true);
        // The support quest's last step is picked for free: never a purchase.
        let b = Build { core: vec![3070, 3031], boots: Some(3006), late: vec![3870], ..build() };
        let p = plan(&d, &Snapshot::parse(&fixture()).unwrap(), &b);
        assert!(!p.iter().any(|s| s.item == 3870));
        // Builds list the Seraph's: the plan says the Archangel's, the one that is sold.
        let seraph = plan(&d, &Snapshot::parse(&fixture()).unwrap(), &Build { core: vec![3040], ..build() });
        assert_eq!(seraph[0].item, 3003);
        // The Tear went into the Seraph's and the boots were upgraded: next is the Infinity Edge.
        assert_eq!(advise(&d, &p, &[3040, 3172], 0).unwrap().target, 3031);
        // Other boots than the plan's are boots all the same; the plain pair is not.
        let boots_only = vec![Step { item: 3006, why: None }];
        assert!(advise(&d, &boots_only, &[3172], 0).is_none());
        assert!(advise(&d, &boots_only, &[1001], 0).is_some());
    }
}
