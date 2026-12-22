//! The League client's local API (LCU): champion select, the player's rank, and importing rune pages and item sets.
//! Only the player's own data and what champion select already shows are read; nothing hidden is ever asked for.
use crate::builds::Build;
use crate::net::local;
use serde_json::{json, Value};
use std::path::PathBuf;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;

pub struct Lcu { port: String, auth: String }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChampSelect { pub mode: String, pub my_champ: u32, pub locked: bool, pub position: String, pub allies: Vec<(u32, String)>, pub enemies: Vec<u32>, pub mates: Vec<Mate> }

/// A teammate in champion select (never an opponent: those stay hidden).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mate { pub puuid: String, pub name: String, pub position: String, pub champ: u32 }

fn b64(s: &str) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let b = s.as_bytes();
    let mut o = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { o.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
    }
    o
}

/// League's display mode from Config/game.cfg: 0 full screen, 1 windowed, 2 borderless. Blue's bubbles need 1 or 2.
pub fn window_mode() -> Option<u8> {
    let dir = client_dir().unwrap_or_else(|| PathBuf::from(r"C:\Riot Games\League of Legends"));
    parse_window_mode(&std::fs::read_to_string(dir.join("Config").join("game.cfg")).ok()?)
}

fn parse_window_mode(cfg: &str) -> Option<u8> {
    cfg.lines().find_map(|l| l.trim().strip_prefix("WindowMode=")).and_then(|v| v.trim().parse().ok())
}

/// The folder of the running LeagueClientUx.exe, wherever League is installed.
fn client_dir() -> Option<PathBuf> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = None;
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let name = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0)]);
            if name.eq_ignore_ascii_case("LeagueClientUx.exe") {
                if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID) {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                        found = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])).parent().map(|p| p.to_path_buf());
                    }
                    let _ = CloseHandle(h);
                }
                break;
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}

impl Lcu {
    /// None when the client is closed. The lockfile reads "name:pid:port:password:protocol".
    pub fn connect() -> Option<Lcu> {
        let dir = client_dir()?;
        let lock = std::fs::read_to_string(dir.join("lockfile")).ok()?;
        let f: Vec<&str> = lock.trim().split(':').collect();
        if f.len() < 5 { return None; }
        Some(Lcu { port: f[2].into(), auth: format!("Basic {}", b64(&format!("riot:{}", f[3]))) })
    }
    fn call(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
        let req = local().request(method, &format!("https://127.0.0.1:{}{path}", self.port)).set("Authorization", &self.auth);
        // The first read of a match history is fetched from Riot's servers and takes seconds; everything else answers at once.
        let req = if path.starts_with("/lol-match-history") { req.timeout(std::time::Duration::from_secs(30)) } else { req };
        let r = match body { Some(b) => req.send_json(b), None => req.call() };
        match r {
            Ok(r) => Ok(r.into_string().ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)),
            Err(ureq::Error::Status(code, r)) => Err(format!("{code} {}", r.into_string().unwrap_or_default())),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn get(&self, path: &str) -> Option<Value> { self.call("GET", path, None).ok() }

    pub fn phase(&self) -> String { self.get("/lol-gameflow/v1/gameflow-phase").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default() }

    /// Solo queue tier ("GOLD"), or "" when unranked.
    pub fn tier(&self) -> String {
        let v = self.get("/lol-ranked/v1/current-ranked-stats").unwrap_or_default();
        let t = v["queueMap"]["RANKED_SOLO_5x5"]["tier"].as_str().unwrap_or("");
        if t == "NONE" { String::new() } else { t.to_string() }
    }

    pub fn champ_select(&self) -> Option<ChampSelect> {
        let v = self.get("/lol-champ-select/v1/session")?;
        let me = v["localPlayerCellId"].as_i64()?;
        let mut cs = ChampSelect::default();
        for p in v["myTeam"].as_array()? {
            let champ = p["championId"].as_u64().unwrap_or(0) as u32;
            let intent = p["championPickIntent"].as_u64().unwrap_or(0) as u32;
            if p["cellId"].as_i64() == Some(me) {
                cs.my_champ = if champ != 0 { champ } else { intent };
                cs.position = p["assignedPosition"].as_str().unwrap_or("").to_string();
            } else {
                let puuid = p["puuid"].as_str().unwrap_or("").to_string();
                if !puuid.is_empty() {
                    let name = match (p["gameName"].as_str(), p["tagLine"].as_str()) { (Some(n), Some(t)) if !n.is_empty() => format!("{n}#{t}"), _ => String::new() };
                    cs.mates.push(Mate { puuid, name, position: p["assignedPosition"].as_str().unwrap_or("").to_string(), champ: if champ != 0 { champ } else { intent } });
                }
            }
            if p["cellId"].as_i64() != Some(me) && (champ != 0 || intent != 0) { cs.allies.push((if champ != 0 { champ } else { intent }, p["assignedPosition"].as_str().unwrap_or("").to_string())); }
        }
        // Locked once a completed pick action of ours exists.
        cs.locked = v["actions"].as_array().map(|g| g.iter().flat_map(|a| a.as_array().cloned().unwrap_or_default()).any(|a| a["actorCellId"].as_i64() == Some(me) && a["type"] == "pick" && a["completed"] == true)).unwrap_or(false);
        // The game mode (CLASSIC, ARAM...): builds differ per mode.
        cs.mode = self.get("/lol-gameflow/v1/session").and_then(|g| g["gameData"]["queue"]["gameMode"].as_str().map(str::to_string)).unwrap_or_else(|| "CLASSIC".into());
        cs.enemies = v["theirTeam"].as_array()?.iter().filter_map(|p| p["championId"].as_u64().map(|c| c as u32)).filter(|&c| c != 0).collect();
        Some(cs)
    }

    /// Replaces Blue's own rune page (never one of the player's) with the build's, and makes it current.
    /// Returns the page that was in use before, so the import can be undone.
    pub fn import_runes(&self, b: &Build, page: usize, title: &str) -> Result<Option<u64>, String> {
        let r = b.rune_pages.get(page).map(|p| &p.0).or(b.runes.as_ref()).ok_or("pas de runes pour ce champion")?;
        let prev = self.get("/lol-perks/v1/currentpage").filter(|p| !p["name"].as_str().unwrap_or("").starts_with("Blue")).and_then(|p| p["id"].as_u64());
        let pages = self.call("GET", "/lol-perks/v1/pages", None)?;
        for p in pages.as_array().into_iter().flatten() {
            let name = p["name"].as_str().unwrap_or("");
            if (name.starts_with("Blue") || name.starts_with("Bloppy")) && p["isDeletable"] == true {
                self.call("DELETE", &format!("/lol-perks/v1/pages/{}", p["id"]), None)?;
            }
        }
        let page = json!({ "name": title, "primaryStyleId": r.primary, "subStyleId": r.sub, "selectedPerkIds": r.perks, "current": true });
        self.call("POST", "/lol-perks/v1/pages", Some(page)).map(|_| prev).map_err(|e| if e.contains("Max pages") || e.starts_with("400") { "toutes tes pages de runes sont prises : renomme-en une « Blue » pour qu'il l'utilise".into() } else { e })
    }

    /// Sets the summoner spells, Flash on the key the player chose (D = first slot, F = second).
    pub fn import_spells(&self, b: &Build, flash_f: bool) -> Result<(), String> {
        let mut s = b.spells.clone();
        if s.len() != 2 { return Err("pas de sorts pour ce champion".into()); }
        if let Some(i) = s.iter().position(|&x| x == 4) { let want = if flash_f { 1 } else { 0 }; s.swap(i, want); }
        self.call("PATCH", "/lol-champ-select/v1/session/my-selection", Some(json!({ "spell1Id": s[0], "spell2Id": s[1] }))).map(|_| ())
    }

    /// Puts the build in the shop's recommended tab, as an item set only Blue edits.
    pub fn import_items(&self, b: &Build, champ_key: u32, title: &str) -> Result<(), String> {
        let sid = self.get("/lol-summoner/v1/current-summoner").and_then(|v| v["summonerId"].as_u64()).ok_or("joueur introuvable")?;
        let path = format!("/lol-item-sets/v1/item-sets/{sid}/sets");
        let mut sets = self.call("GET", &path, None)?;
        let item = |id: &u32| json!({ "id": id.to_string(), "count": 1 });
        let block = |name: &str, ids: &[u32]| json!({ "type": name, "items": ids.iter().map(item).collect::<Vec<_>>() });
        let mut blocks = vec![block("Départ", &b.starters), block("Build principal", &b.core)];
        // The other most played builds, as extra blocks to pick from in the shop.
        for (i, (core, _, wr)) in b.cores.iter().enumerate().skip(1) { blocks.push(block(&format!("Build {} ({:.0} % de victoires)", i + 1, wr * 100.), core)); }
        if let Some(boots) = b.boots { blocks.insert(1, block("Bottes", &[boots])); }
        let set = json!({ "title": title, "associatedChampions": [champ_key], "associatedMaps": [11], "blocks": blocks, "map": "any", "mode": "any", "preferredItemSlots": [], "sortrank": 0, "startedFrom": "blank", "type": "custom", "uid": format!("blue-{champ_key}") });
        let list = sets["itemSets"].as_array_mut().ok_or("format des sets inattendu")?;
        list.retain(|s| { let t = s["title"].as_str().unwrap_or(""); !(t.starts_with("Blue") || t.starts_with("Bloppy")) });
        list.insert(0, set);
        self.call("PUT", &path, Some(sets)).map(|_| ())
    }

    /// Takes back what Blue imported: its rune page (the previous one comes back) and its item set.
    pub fn undo_import(&self, prev_page: Option<u64>) -> Result<(), String> {
        for p in self.call("GET", "/lol-perks/v1/pages", None)?.as_array().into_iter().flatten() {
            if p["name"].as_str().unwrap_or("").starts_with("Blue") && p["isDeletable"] == true { self.call("DELETE", &format!("/lol-perks/v1/pages/{}", p["id"]), None)?; }
        }
        if let Some(id) = prev_page { let _ = self.call("PUT", "/lol-perks/v1/currentpage", Some(json!(id))); }
        let sid = self.get("/lol-summoner/v1/current-summoner").and_then(|v| v["summonerId"].as_u64()).ok_or("joueur introuvable")?;
        let path = format!("/lol-item-sets/v1/item-sets/{sid}/sets");
        let mut sets = self.call("GET", &path, None)?;
        if let Some(list) = sets["itemSets"].as_array_mut() { list.retain(|s| !s["title"].as_str().unwrap_or("").starts_with("Blue")); }
        self.call("PUT", &path, Some(sets)).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64() { assert_eq!(super::b64("riot:abc"), "cmlvdDphYmM="); assert_eq!(super::b64("ab"), "YWI="); }
    #[test]
    fn window_mode_from_game_cfg() { assert_eq!(super::parse_window_mode("[General]\nWidth=1920\nWindowMode=0\n"), Some(0)); assert_eq!(super::parse_window_mode("[General]\n"), None); }
}
