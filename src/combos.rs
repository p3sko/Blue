//! What stays on screen during a game: the skill order level by level, and three combos of the champion.
//! The combos are common ones, written by hand (no public source lists them all): a trade, an all-in, the longest one.
//! Letters: Q W E R the abilities (a repeated one is its next cast), A a basic attack, F Flash. Form changes are written R.

pub fn of(champ: &str) -> Option<[&'static str; 3]> {
    let line = TABLE.lines().find(|l| l.split(' ').next() == Some(champ))?;
    let mut p = line.split(' ').skip(1);
    Some([p.next()?, p.next()?, p.next()?])
}

/// The ability (0 to 3 for Q W E R) to take at each of the 18 levels: the build's order, then whatever is not full, the ability it maxes first.
pub fn levels(order: &[String]) -> Vec<usize> {
    let mut out: Vec<usize> = order.iter().filter_map(|k| "QWER".find(k.as_str())).take(18).collect();
    if out.is_empty() { return out; }
    let count = |out: &[usize], k: usize| out.iter().filter(|&&x| x == k).count();
    let mut rest = [0, 1, 2];
    rest.sort_by_key(|&k| std::cmp::Reverse(count(&out, k)));
    while out.len() < 18 {
        let r = [6, 11, 16].iter().filter(|&&l| out.len() + 1 >= l).count();
        match if count(&out, 3) < r { Some(3) } else { rest.iter().copied().find(|&k| count(&out, k) < 5) } { Some(k) => out.push(k), None => break }
    }
    out
}

const TABLE: &str = "Aatrox WQA WQEAQAQ RWQEAQAQA
Ahri EQA EWQAA REWQRAR
Akali QA EAEQA REAQEWAQR
Akshan QAA EQAA EQAAR
Alistar WQA QWEA FQWEAR
Ambessa QAQA EAQAQA REAQAWQA
Amumu QAE QAEAW QRWEQA
Anivia QQE RWQQE REQQEA
Annie QA WQA FRWQA
Aphelios QA AQWQA RAQWQA
Ashe WAA AWAQA RAWQA
AurelionSol EQ REQ WQERQ
Aurora QEQ WQEQA RQEQWA
Azir WQA WQEA WEQRA
Bard QAA AQA RQAA
Belveth QWA QWAQAAE RQWAQAE
Blitzcrank QEA QEAR WEAQR
Brand WE EQW RWEQA
Braum QWA QAAA RQAWAA
Briar QA QWAAWE RQWAAWE
Caitlyn EQA WAQA WEAQAR
Camille QAW EEQAWQA EERQAWQA
Cassiopeia QEE QWEEE QREWEE
Chogath QWA QWEAA QWEAAR
Corki QAR EQAR WEQARR
Darius AWQ EAWQA EAWAQAR
Diana QAA QEAWA QERWAA
DrMundo QEA QWEA RQWEAW
Draven QAA QEAWA QQEAWAR
Ekko EAQA WEAQA WEAQAR
Elise EQW EWQRQWA FEWQRQWA
Evelynn WEQQ WEAQQQ WEAQQQR
Ezreal WQA WEAQA WEQARA
Fiddlesticks QE QEW RQEW
Fiora QA QAEA RQAEAQA
Fizz WQA WQAE RWQAE
Galio QEA EQAW REQAWA
Gangplank EQ EEQ REEQA
Garen QAE QAEAW QAEAR
Gnar QAA EQAA EWRQA
Gragas WEAQ QWEAQ QWEAQR
Graves AQEA AQEAWA AQEARA
Gwen EAQ EAAQA REAAQRWAR
Hecarim QQ EAQWQ REAQWQ
Heimerdinger EW QEWA QERWA
Hwei EQQQ EEQEQQ EEQERQQ
Illaoi EWA EQWA ERWAQA
Irelia EEQA EEQAWA REEQAWAQ
Ivern EQA QEAA RQEA
Janna WAQ EWQA QWREA
JarvanIV EQA EQAWA EQRAWA
Jax QWA EQAWAE REQAWAE
Jayce EQ EQRQAE EQWAARQWAE
Jhin QAW EWAQA AQEWR
Jinx WAA EWAA EWQAAR
KSante QAQ EQAWQA REQAWQA
Kaisa AQW WAQAA WRAQAEA
Kalista QAAE AAQAE AQAERA
Karma QA WQE WRQEA
Karthus QQ WEQQ WEQQQR
Kassadin QWA EQWA REQWAR
Katarina QEA QEWAEA QEWAERQ
Kayle QEA QEAAW QEAARW
Kayn WQ WQQA WQQARA
Kennen QWA EQWA ERWQA
Khazix QAW EQAWQ REQAWRQA
Kindred QAA EQAAA EQWAAAR
Kled QAWA EQAAEA REQAAEA
KogMaw QEA EWQAA EQWAAR
Leblanc WQW QRWE WQREA
LeeSin QQAE QAAQEAEA QQWRA
Leona EQA WEQAA REWQAA
Lillia EQQ EQWQA EQRWQA
Lissandra QQ EEWQ EEWRQA
Locke QAA QEAWA RQEAWA
Lucian QA EAQAWA EAQAWAR
Lulu EQA WEQA EQAWR
Lux EA QEEA QEREA
Malphite QA QEWA REWAQ
Malzahar EQ QWE WEQR
Maokai QA WQA RWQEA
MasterYi QEA EQAWA RQEAWAQA
Mel QA EQA EQAR
Milio QWA QEWA RWEQA
MissFortune QA EQAWA EQAR
MonkeyKing QEA EAQAW EAQARWR
Mordekaiser EQA EQAWA REQAWQ
Morgana QWA QWAE FRQWEA
Naafiri QQ EQQA RWQQEA
Nami EWA QWEA RQEWA
Nasus EQA WEQA RWEQA
Nautilus QAE QAWEA RQAWEA
Neeko EQA WEQA RWEQA
Nidalee WQ QRWQE EQRWQAE
Nilah QA EQAWA EQRAEA
Nocturne QA QEAWA RQEAWA
Nunu EQA WEEEQ WEEERQ
Olaf QAE QWAEA RQWAEQA
Orianna QW QWEA QRWEA
Ornn QWA QEWAA RRQEWA
Pantheon WAQ WAQEA RWAQEA
Poppy QA EQA EQAR
Pyke QA QEA EQARR
Qiyana QAWQ EAQWQA EQRWQA
Quinn EAQA EAQAWA REAQAA
Rakan WQA WEQA REWQEA
Rammus QEA QEWA QREWA
RekSai QAAE WQWAQAE WQWAQAER
Rell QEA WEQA WREQA
Renata QAE QQEWA RQEAW
Renekton EWAQE EAWAQAE REAWAQAE
Rengar EQAW QEWAQA RQAEWAQ
Riven EWQA EWAQAQAQA ERWAQAQAQAR
Rumble QEE EQEAW REQEA
Ryze QEQ EWQEQ QEWQEQ
Samira QA AEQAWA AEAQAWR
Sejuani WAE QWAE RQAWAE
Senna QA WQA WAQAR
Seraphine EQ EQWQ REQWA
Sett QAA EQAAW REQAAW
Shaco QAE WQAEA QAERAA
Shen QAA EQAAA EFQAWAA
Shyvana EWA EWQAQ REWQAQAQ
Singed QE QWE RQWEA
Sion EQA EWQA REWQAW
Sivir AWA AQAWA RQAWAA
Skarner QAAQ EQAAQ EQARAQ
Smolder QA WQA EQWQAR
Sona QA QEQA RQWEA
Soraka QA QEA QEAWR
Swain EEQ EEWQA EEWQARR
Sylas QAWA EEAQAWA EEAWAQARA
Syndra QEQ QEWQ QEWQRA
TahmKench QAA WAQAQA WAQAAR
Taliyah QA EWQ EWQAQ
Talon WQA RWQAA FWRQAA
Taric EAQA EAQAAW REAQAWA
Teemo QA WQAA RQAWA
Thresh EAQA QQEA QQREWA
Tristana EA EQAAA WEQAAR
Trundle QA EQAWA REQAWA
Tryndamere EA WEAA EAWAREA
TwistedFate WAQ EWAQA RWAQA
Twitch WAAE QAWAE QRAWAE
Udyr QAA EAQAA RAEAQAA
Urgot EAWA QEWA QEWARR
Varus EQA AAEQ RAAEWQ
Vayne AQA AQAE RAQAEQA
Veigar QW EWQ EWQRA
Velkoz QW EQW EQWR
Vex EQ EWQA RREWQA
Vi QAEA QAEAEA QAERAEA
Viego WAQA EWAQAA WAQAAR
Viktor QA EQA WREQA
Vladimir QE EQW REQWQ
Volibear QAWA EQAWAW REQAWAW
Warwick QA QEAAE RQEAAQ
Xayah AQAE WAQAAE WQAARE
Xerath EQ EWQ EWQR
XinZhao WQA WEQAAA WEQAAAR
Yasuo EQA EQEQA QQEQRA
Yone QWA EQAWAE EQQRWQAE
Yorick EQA WEQA REWQA
Yunara WA QWAA RWEQAA
Yuumi QAW WQE WRQE
Zaahen QAQA EQAWQA WEQAQAR
Zac QAW EWQAW EWRQAW
Zed WEQ WEQWA RWEQAWA
Zeri WQ EQWQA REQWQQA
Ziggs QA EQA WEQAR
Zilean QWQ EQWQ EFQWQ
Zoe QQA EQQA EQRQWA
Zyra WEQ WWEQA RWWEQA";

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_line_is_a_champion_and_three_combos() {
        for l in TABLE.lines() {
            let p: Vec<&str> = l.split(' ').collect();
            assert!(p.len() == 4 && p[1..].iter().all(|c| (2..=11).contains(&c.len()) && c.chars().all(|x| "QWERAF".contains(x))), "{l}");
        }
        assert_eq!(of("Annie"), Some(["QA", "WQA", "FRWQA"]));
        assert_eq!(of("Nobody"), None);
    }
    #[test]
    fn levels_fill_up_to_eighteen() {
        let o: Vec<String> = "QWEQQRQWQWRWWEE".chars().map(String::from).collect();
        let l = levels(&o);
        assert_eq!(l.len(), 18);
        assert_eq!([0, 1, 2, 3].map(|k| l.iter().filter(|&&x| x == k).count()), [5, 5, 5, 3]);
        assert_eq!(l[15], 3);
        assert!(levels(&[]).is_empty());
    }
}
