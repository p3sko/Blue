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

/// The bottom lane's finished quest moves the boots to a slot of their own, which the game's data leaves out
/// (RiotGames/developer-relations#1238): they look sold. This remembers them for the whole game, one per game.
#[derive(Default)]
pub struct Boots { worn: std::collections::HashMap<String, u32>, last: Option<(i64, Vec<u32>)> }

impl Boots {
    /// Puts the hidden boots back among their owner's items. `usual` is the build's pair, to settle between pairs of the same price.
    pub fn restore(&mut self, d: &Data, s: &mut Snapshot, usual: Option<u32>) {
        let gold = s.gold as i64;
        let price = |i: u32| d.items.get(&i).map(|x| x.gold).unwrap_or(0) as i64;
        let pair = |i: &u32| *i == 1001 || boots(d, *i);
        let mine = s.my().filter(|m| m.position == "BOTTOM").map(|m| (m.champ.clone() + &m.team, m.items.clone()));
        if let Some((key, now)) = &mine {
            let worth = |v: &[u32]| v.iter().map(|&i| price(i)).sum::<i64>();
            match &self.last {
                // Blue started late in the game: no boots at that point means hidden ones, better than asking for them until the end.
                None => if s.time >= 720. && worth(now) >= 3000 && !now.iter().any(pair) { self.worn.insert(key.clone(), usual.unwrap_or(3006)); },
                Some((had, before)) if !now.iter().any(pair) => {
                    let old = before.iter().copied().find(pair);
                    // Really sold (or undone): most of their price came back. The quest itself gives 300.
                    if old.is_some_and(|o| price(o) >= 700 && (gold - had) * 10 >= price(o) * 6) { self.worn.remove(key); }
                    // Bought straight into the hidden slot: gold left that no visible item explains. Not while something else was sold.
                    let kept = before.iter().all(|&b| price(b) <= 150 || pair(&b) || now.iter().any(|&n| made_of(d, n, b)));
                    let hole = had - gold - (worth(now) - worth(before));
                    let worn = self.worn.get(key).copied();
                    if old.is_none() && kept && worn.is_none_or(|w| w == 1001) {
                        let gap = |i: u32| (remaining_cost(d, i, &mut worn.into_iter().collect()) as i64 - hole).abs();
                        let new = d.items.keys().copied().filter(|i| pair(i) && Some(*i) != worn && buyable(d, *i) && gap(*i) <= 60).min_by_key(|&i| (Some(i) != usual, gap(i), i));
                        if let Some(i) = new { self.worn.insert(key.clone(), i); }
                    }
                }
                _ => {}
            }
            self.last = Some((gold, now.clone()));
        }
        for p in s.players.iter_mut().filter(|p| p.position == "BOTTOM") {
            let key = p.champ.clone() + &p.team;
            match p.items.iter().copied().find(pair) {
                Some(i) => { self.worn.insert(key, i); }
                // First, so that the ward is what a full row of seven leaves out.
                None => if let Some(&i) = self.worn.get(&key) { p.items.insert(0, i); },
            }
        }
    }
}

const ANTI_HEAL: &[u32] = &[3033, 3123, 3165, 3916, 6609, 3075, 3076];

/// The item to buy for `id`: some only appear by transforming (Seraph's, Muramana), and are bought as the one they come from.
fn sold(d: &Data, id: u32) -> u32 { d.items.get(&id).filter(|x| !x.shop && x.from.len() == 1).map(|x| x.from[0]).unwrap_or(id) }
/// Items the shop refuses together: two built from the same one of these parts (Last Whisper, Sheen, Tiamat, Tear, Blighting Jewel), or two Lifelines.
fn clash(d: &Data, a: u32, b: u32) -> bool {
    const PARTS: [u32; 5] = [3035, 3057, 3077, 3070, 4630];
    const LIFELINE: [u32; 3] = [3053, 3156, 6673];
    !made_of(d, a, b) && !made_of(d, b, a) && (PARTS.iter().any(|&p| made_of(d, a, p) && made_of(d, b, p)) || (LIFELINE.contains(&a) && LIFELINE.contains(&b)))
}
fn finished(d: &Data, id: u32) -> bool { d.items.get(&id).is_some_and(|x| x.into.is_empty() && x.gold >= 2000) && !boots(d, id) }
/// Gold already put into `id` through the owned pieces it is built from.
fn progress(d: &Data, id: u32, owned: &[u32]) -> u32 { d.items.get(&id).map(|x| x.gold.saturating_sub(remaining_cost(d, id, &mut owned.to_vec()))).unwrap_or(0) }

/// How much more gold must point elsewhere before the plan changes its mind: about one real component.
const DRIFT: u32 = 400;

/// The purchase path that fits what the player owns, and whether it left the main one. Among the paths of those who made the
/// same choices, in the same order when there are any, the one that wins most, small samples pulled toward 50 % so a lucky handful of games does not decide.
fn route(d: &Data, b: &Build, owned: &[u32]) -> (Vec<u32>, bool) {
    let score = |core: &[u32]| {
        let mut pool = owned.to_vec();
        core.iter().map(|&i| { let i = sold(d, i); let g = d.items.get(&i).map(|x| x.gold).unwrap_or(0); if done(d, owned, i) { g } else { g.saturating_sub(remaining_cost(d, i, &mut pool)) } }).sum::<u32>()
    };
    let main = score(&b.core);
    let lead = |r: &(Vec<u32>, u32, f32)| r.0.iter().take_while(|&&i| done(d, owned, sold(d, i))).count();
    let wr = |r: &(Vec<u32>, u32, f32)| (r.1 as f32 * r.2 + 100.) / (r.1 as f32 + 200.);
    b.routes.iter().filter(|r| r.1 >= 10).map(|r| (score(&r.0), r)).filter(|(s, _)| *s >= main + DRIFT)
        .max_by(|(s, a), (t, b)| s.cmp(t).then(lead(a).cmp(&lead(b))).then(wr(a).total_cmp(&wr(b)))).map(|(_, r)| (r.0.clone(), true)).unwrap_or((b.core.clone(), false))
}

/// Every item slot holds a finished item. Boots have their own slot at the bottom lane only.
pub fn full(d: &Data, me: &crate::game::Player) -> bool {
    let worn = me.items.iter().any(|&i| boots(d, i)) && me.position != "BOTTOM";
    me.items.iter().filter(|&&i| finished(d, i)).count() + worn as usize >= 6
}

/// The item plan for this game, what is left to buy: the core that fits the player's own purchases, adapted boots, answers to the
/// enemy team, then the usual late items. Whatever the player already started comes first. Empty once every slot is full.
pub fn plan(d: &Data, s: &Snapshot, b: &Build) -> Vec<Step> {
    let Some(me) = s.my() else { return Vec::new() };
    let my_class = class(d, &me.champ);
    let enemies: Vec<_> = s.enemies().collect();
    let names = |ids: Vec<&str>| ids.join(", ");
    let magic = if enemies.is_empty() { 0.5 } else { enemies.iter().map(|e| d.magic_share(&e.champ)).sum::<f32>() / enemies.len() as f32 };
    let healers: Vec<&str> = enemies.iter().filter(|e| crate::coach::HEALERS.contains(&e.champ.as_str())).map(|e| e.champ.as_str()).collect();
    let mut steps: Vec<Step> = Vec::new();
    let own = &me.items;
    if full(d, me) { return steps; }
    let push = |steps: &mut Vec<Step>, item: u32, why: Option<String>| {
        let item = sold(d, item);
        if buyable(d, item) && !done(d, own, item) && !steps.iter().any(|x| x.item == item || clash(d, x.item, item)) && !own.iter().any(|&o| clash(d, o, item)) { steps.push(Step { item, why }); }
    };
    let (core, left_main) = route(d, b, own);
    // Boots: Mercury against magic-heavy teams, Steelcaps against physical ones (marksmen keep their attack-speed boots).
    let shoes = match (my_class, magic) {
        ("adc", _) => b.boots.map(|x| (x, None)),
        (_, m) if m >= 0.6 => Some((3111, Some(format!("dégâts adverses {:.0} % magiques", m * 100.)))),
        (_, m) if m <= 0.35 => Some((3047, Some(format!("dégâts adverses {:.0} % physiques", (1. - m) * 100.)))),
        _ => b.boots.map(|x| (x, None)),
    };
    for (i, &c) in core.iter().enumerate() {
        push(&mut steps, c, None);
        // Boots after the first core item, the usual timing.
        if i == 0 { if let Some((bt, why)) = shoes.clone() { push(&mut steps, bt, why); } }
    }
    if core.is_empty() { if let Some((bt, why)) = shoes { push(&mut steps, bt, why); } }
    if left_main { if let Some(st) = steps.iter_mut().find(|x| core.iter().any(|&c| sold(d, c) == x.item)) { st.why.get_or_insert("meilleure suite avec tes achats".into()); } }
    // Answers to the enemy team, right after the core.
    if healers.len() >= 2 && !steps.iter().map(|x| &x.item).chain(own).any(|&x| ANTI_HEAL.iter().any(|&a| made_of(d, x, a))) {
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
    // What the player started comes before what was planned: the item with clearly more gold in it already, even one no usual build has.
    // A piece the path itself asks for early (the Tear) or a cheap anti-heal says nothing about finishing the item it ends up in.
    let loose: Vec<u32> = own.iter().copied().filter(|i| !core.contains(i) && !ANTI_HEAL.contains(i)).collect();
    let started = |id: u32| (progress(d, id, &loose), id);
    let first = steps.first().map(|x| started(x.item).0).unwrap_or(0);
    // At least a third paid; at equal gold, the plan's order decides.
    let known = steps.iter().rev().map(|x| started(x.item)).filter(|x| d.items.get(&x.1).is_some_and(|i| x.0 * 3 >= i.gold)).max_by_key(|x| x.0).filter(|x| x.0 >= first + DRIFT);
    let floor = known.map(|x| x.0).unwrap_or(first) + DRIFT;
    let other = d.items.iter().filter(|(&i, x)| finished(d, i) && buyable(d, i) && !done(d, own, i) && !own.iter().any(|&o| clash(d, o, i)) && progress(d, i, &loose) * 2 >= x.gold)
        .map(|(&i, _)| started(i)).max().filter(|x| x.0 >= floor && !steps.iter().any(|s| s.item == x.1));
    // A real component that fits nothing next says where the player is heading: the item it goes into, first the one this champion finishes most.
    let stray = || {
        let used = |i: u32| steps.first().is_some_and(|x| made_of(d, x.item, i));
        let piece = loose.iter().copied().filter(|&i| !used(i) && d.items.get(&i).is_some_and(|x| x.gold >= 700 && !x.into.is_empty()) && !boots(d, i)).max_by_key(|i| d.items[i].gold)?;
        if let Some(x) = steps.iter().find(|x| core.iter().any(|&c| sold(d, c) == x.item) && made_of(d, x.item, piece)) { return Some(started(x.item)); }
        let games = |id: u32| b.routes.iter().filter(|r| r.1 >= 10 && r.0.iter().any(|&i| sold(d, i) == id)).map(|r| r.1).sum::<u32>() + steps.iter().any(|x| x.item == id) as u32;
        // Nobody finishes it on this champion: then the one whose stats are closest to the usual build.
        let alike = |id: u32| d.items[&id].tags.iter().filter(|t| core.iter().any(|c| d.items.get(c).is_some_and(|x| x.tags.contains(t)))).count();
        d.items.keys().copied().filter(|&i| made_of(d, i, piece) && finished(d, i) && buyable(d, i) && !done(d, own, i) && !own.iter().any(|&o| clash(d, o, i)))
            .map(|i| (games(i), alike(i), i)).filter(|x| x.0 + x.1 as u32 > 0).max().map(|x| started(x.2))
    };
    if let Some((_, id)) = other.or(known).or_else(stray) {
        let why = steps.iter().position(|x| x.item == id).and_then(|i| steps.remove(i).why).unwrap_or_else(|| "déjà commencé".into());
        steps.retain(|x| !clash(d, x.item, id));
        steps.insert(0, Step { item: id, why: Some(why) });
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
pub fn sentence(d: &Data, a: &Advice) -> String {
    let target = d.item_name(a.target);
    let why = a.why.as_ref().map(|w| format!(" ({w})")).unwrap_or_default();
    if a.finish { return format!("Achetable : {target}, {} po{why}.", a.cost); }
    if a.buy.is_empty() { return format!("Prochain objet : {target}{why}. Il manque {} po.", a.short); }
    let parts: Vec<String> = a.buy.iter().map(|&i| d.item_name(i)).collect();
    format!("Achat : {}, {} po, vers {target}{why}.", parts.join(" + "), a.cost)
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
        assert!(sentence(&d, &a).starts_with("Achat : Épée + Cape, 1900 po, vers Lame d'infini"));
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
    fn mine(s: &mut Snapshot) -> &mut crate::game::Player { let c = s.my().unwrap().champ.clone(); let t = s.my().unwrap().team.clone(); s.players.iter_mut().find(|p| p.champ == c && p.team == t).unwrap() }
    /// The plan for a player who owns `items`, then the reason of its first step.
    fn with(d: &Data, b: &Build, items: &[u32]) -> (Vec<u32>, Option<String>) {
        let mut s = Snapshot::parse(&fixture()).unwrap();
        mine(&mut s).items = items.to_vec();
        let p = plan(d, &s, b);
        (p.iter().map(|x| x.item).collect(), p.first().and_then(|x| x.why.clone()))
    }
    #[test]
    fn plan_follows_the_player_off_the_main_path() {
        let mut d = data();
        let mut add = |id: u32, gold: u32, from: &[u32]| { d.items.insert(id, Item { name: id.to_string(), gold, from: from.to_vec(), tags: vec!["Damage".into()], shop: true, ..Default::default() }); };
        for id in [9001, 9002, 9003, 9004, 9005, 9006] { add(id, 3000, &[]); }
        add(3035, 1450, &[]);
        add(9007, 3300, &[3035]);
        add(9008, 3300, &[3035]);
        add(3070, 400, &[]);
        add(9009, 2900, &[3070]);
        // 9001 then 9002 is the usual path; those who open with 9003 win most with 9004, 9005 being a lucky handful of games.
        let b = Build { core: vec![9001, 9002], late: vec![], routes: vec![(vec![9001, 9002], 3000, 0.52), (vec![9003, 9005], 12, 0.9), (vec![9003, 9002], 400, 0.5), (vec![9003, 9004], 300, 0.57)], ..build() };
        assert_eq!(with(&d, &b, &[]).0[0], 9001);
        let (p, why) = with(&d, &b, &[9003]);
        assert_eq!(p[..2], [3006, 9004]);
        assert!(why.is_none() && !p.contains(&9003) && !p.contains(&9001));
        assert!(with(&d, &b, &[9003, 3006]).1.unwrap().contains("meilleure suite"));
        // An item no path has: the usual path goes on.
        assert_eq!(with(&d, &b, &[9006]).0[0], 9001);
        // Pieces of an item nobody plans: it is finished first.
        let (p, why) = with(&d, &b, &[1038, 1037]);
        assert_eq!((p[0], why.as_deref()), (3031, Some("déjà commencé")));
        // One real component is enough to follow: here a fourth of 9010, which nobody plans but whose stats are the build's, not 9011's.
        let mut lone = data();
        for (id, gold, from, into, tag) in [(9001, 3000, vec![], vec![], "Damage"), (9012, 800, vec![], vec![9010, 9011], "Armor"), (9010, 3200, vec![9012], vec![], "Damage"), (9011, 3300, vec![9012], vec![], "Health")] {
            lone.items.insert(id, Item { name: id.to_string(), gold, from, into, tags: vec![tag.into()], shop: true, ..Default::default() });
        }
        let usual = Build { core: vec![9001], ..build() };
        assert_eq!((with(&lone, &usual, &[9012]).0[0], with(&lone, &usual, &[]).0[0]), (9010, 9001));
        // A cheap anti-heal piece is not a wish to finish its item first.
        assert_eq!(with(&d, &Build { late: vec![3033], ..b.clone() }, &[3123]).0[0], 9001);
        // Two Last Whisper items cannot be owned together, and the Tear bought on purpose does not pull its item forward.
        let clashing = Build { core: vec![9001], late: vec![9008], ..build() };
        assert!(!with(&d, &clashing, &[9007]).0.contains(&9008));
        let tear = Build { core: vec![3070, 9001, 9009], ..build() };
        assert_eq!(with(&d, &tear, &[3070, 3006]).0[0], 9001);
        // Six finished items: nothing left to buy.
        assert!(with(&d, &b, &[9001, 9002, 9003, 9004, 9005, 9006]).0.is_empty());
    }
    #[test]
    fn boots_the_quest_hides_are_still_worn() {
        let mut d = data();
        d.items.insert(9001, Item { name: "Lame".into(), gold: 3000, tags: vec!["Damage".into()], shop: true, ..Default::default() });
        // What the player is seen wearing after each (time, gold, items the game lists).
        let run = |reads: &[(f32, f32, &[u32])]| {
            let mut b = Boots::default();
            reads.iter().map(|&(time, gold, items)| {
                let mut s = Snapshot::parse(&fixture()).unwrap();
                (s.time, s.gold) = (time, gold);
                let me = mine(&mut s);
                (me.position, me.items) = ("BOTTOM".into(), items.to_vec());
                b.restore(&d, &mut s, Some(3006));
                let worn = s.my().unwrap().items.iter().copied().find(|&i| i == 1001 || boots(&d, i));
                (worn, plan(&d, &s, &build()).iter().any(|x| x.item == 3006))
            }).last().unwrap()
        };
        // The quest ends (+300): still worn, and not offered again.
        assert_eq!(run(&[(900., 100., &[3006, 1037]), (901., 402., &[1037]), (990., 700., &[1037])]), (Some(3006), false));
        // Sold: 70 % of the price came back.
        assert_eq!(run(&[(900., 100., &[3006, 1037]), (901., 872., &[1037])]), (None, true));
        // Bought into the hidden slot, alone, with something else, or from the plain pair.
        assert_eq!(run(&[(900., 1500., &[1037]), (901., 402., &[1037])]), (Some(3006), false));
        assert_eq!(run(&[(900., 3000., &[1037]), (901., 602., &[1037, 1038])]), (Some(3006), false));
        assert_eq!(run(&[(900., 100., &[1001]), (901., 400., &[]), (950., 900., &[]), (951., 102., &[])]), (Some(3006), false));
        // A visible purchase, or an item sold for another, is not a pair of boots.
        assert_eq!(run(&[(900., 1500., &[]), (901., 202., &[1038])]), (None, true));
        assert_eq!(run(&[(500., 100., &[9001]), (501., 900., &[1038])]), (None, true));
        // Blue opened late in the game: no boots in sight means hidden ones; early, it means none.
        assert_eq!(run(&[(1500., 100., &[9001])]), (Some(3006), false));
        assert_eq!(run(&[(300., 100., &[1037])]), (None, true));
    }
}
