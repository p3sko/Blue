//! English for players whose Windows is not in French. The code writes every text in French; it is translated when drawn,
//! measured or spoken, from the table in i18n_table.rs (`{}` in a French template marks a value, translated in turn).
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

static LANG: AtomicU8 = AtomicU8::new(0);

/// 0 French, 1 English.
pub fn set(lang: u8) { LANG.store(lang.min(1), Ordering::Relaxed) }
pub fn english() -> bool { LANG.load(Ordering::Relaxed) == 1 }

/// French when Windows is in French, English otherwise.
pub fn system_default() -> u8 {
    let lang = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    if lang & 0x3FF == 0x0C { 0 } else { 1 }
}

/// Data Dragon's locale and the language part of leagueoflegends.com addresses.
pub fn ddragon_locale() -> &'static str { if english() { "en_US" } else { "fr_FR" } }
pub fn web_locale() -> &'static str { if english() { "en-gb" } else { "fr-fr" } }

struct Tables { exact: HashMap<&'static str, &'static str>, templates: Vec<(Vec<&'static str>, &'static str)> }

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut exact = HashMap::new();
        let mut templates = Vec::new();
        for &(fr, en) in crate::i18n_table::EN {
            if fr.contains("{}") { templates.push((fr.split("{}").collect::<Vec<_>>(), en)); } else { exact.insert(fr, en); }
        }
        // The most specific template first: the one with the most fixed text.
        templates.sort_by_key(|(p, _)| std::cmp::Reverse(p.iter().map(|x| x.len()).sum::<usize>()));
        Tables { exact, templates }
    })
}

/// The values where `s` fits a template's fixed pieces, or None. An empty piece between two values gives the first one everything.
fn captures<'a>(s: &'a str, pieces: &[&str]) -> Option<Vec<&'a str>> {
    let (first, last) = (pieces[0], pieces[pieces.len() - 1]);
    if s.len() < first.len() + last.len() || !s.starts_with(first) || !s.ends_with(last) { return None; }
    let mut rest = &s[first.len()..s.len() - last.len()];
    let mut out = Vec::new();
    for p in &pieces[1..pieces.len() - 1] {
        if p.is_empty() { out.push(rest); rest = ""; continue; }
        let i = rest.find(p)?;
        out.push(&rest[..i]);
        rest = &rest[i + p.len()..];
    }
    out.push(rest);
    Some(out)
}

fn translate(s: &str, depth: u8) -> String {
    let t = tables();
    if s.trim().is_empty() { return s.to_string(); }
    if let Some(en) = t.exact.get(s) { return en.to_string(); }
    // Text over several lines: each line on its own.
    if s.contains('\n') { return s.split('\n').map(|l| translate(l, depth)).collect::<Vec<_>>().join("\n"); }
    if depth < 3 {
        for (pieces, en) in &t.templates {
            if let Some(caps) = captures(s, pieces) {
                let mut out = String::new();
                let mut vals = caps.into_iter().map(|c| translate(c, depth + 1));
                let mut parts = en.split("{}");
                if let Some(p) = parts.next() { out.push_str(p); }
                for p in parts { out.push_str(&vals.next().unwrap_or_default()); out.push_str(p); }
                return out;
            }
        }
    }
    s.to_string()
}

/// English number and percent typography: "52,3 %" becomes "52.3%".
fn numbers(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &ch) in c.iter().enumerate() {
        let digit = |j: usize| c.get(j).is_some_and(|x| x.is_ascii_digit());
        if ch == ',' && i > 0 && digit(i - 1) && digit(i + 1) { out.push('.'); continue; }
        if (ch == ' ' || ch == '\u{a0}' || ch == '\u{202f}') && c.get(i + 1) == Some(&'%') { continue; }
        out.push(ch);
    }
    out
}

/// The text to show or speak: unchanged in French, translated (and cached) in English.
pub fn tr(s: &str) -> Cow<'_, str> {
    if !english() || s.is_empty() { return Cow::Borrowed(s); }
    thread_local! { static CACHE: std::cell::RefCell<HashMap<String, String>> = std::cell::RefCell::new(HashMap::new()); }
    CACHE.with(|c| {
        if let Some(v) = c.borrow().get(s) { return Cow::Owned(v.clone()); }
        let v = numbers(&translate(s, 0));
        let mut c = c.borrow_mut();
        // shortcut: the cache only grows; texts with clocks change every second, so it is cleared past 5000 entries.
        if c.len() > 5000 { c.clear(); }
        c.insert(s.to_string(), v.clone());
        Cow::Owned(v)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn templates_capture_values_in_order() {
        assert_eq!(captures("12 po pour Lame", &["", " po pour ", ""]), Some(vec!["12", "Lame"]));
        assert_eq!(captures("autre chose", &["", " po pour ", ""]), None);
        assert_eq!(numbers("52,3 % · 1,5 Mo"), "52.3% · 1.5 Mo");
    }
}
