//! HTTP for the two local game APIs (self-signed certificates on 127.0.0.1) and for the public data sites, plus the on-disk cache.
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime};

/// Riot's local APIs use a self-signed certificate; only this agent skips the check, and only 127.0.0.1 is ever asked with it.
pub fn local() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| {
        let tls = native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).danger_accept_invalid_hostnames(true).build().unwrap();
        ureq::AgentBuilder::new().tls_connector(Arc::new(tls)).timeout(Duration::from_millis(1500)).build()
    })
}

pub fn web() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| {
        let tls = native_tls::TlsConnector::new().unwrap();
        ureq::AgentBuilder::new().tls_connector(Arc::new(tls)).timeout(Duration::from_secs(12)).user_agent(concat!("Mozilla/5.0 Blue/", env!("CARGO_PKG_VERSION"))).build()
    })
}

/// The app was called Bloppy: its settings, cache and LP history move to the new folder once.
pub fn migrate() {
    let base = PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into()));
    let (old, new) = (base.join("Bloppy"), base.join("Blue"));
    if old.exists() && !new.exists() { let _ = std::fs::rename(old, new); }
}

pub fn dir() -> PathBuf {
    let d = PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("Blue");
    let _ = std::fs::create_dir_all(d.join("cache"));
    d
}

/// A JSON document from the web, kept on disk for `max_age`; a stale copy is used when the network fails.
pub fn cached_json(name: &str, url: &str, max_age: Duration) -> Option<Value> {
    let path = dir().join("cache").join(name);
    let fresh = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|age| age < max_age).unwrap_or(false);
    let read = || std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok());
    if fresh { if let Some(v) = read() { return Some(v); } }
    match web().get(url).call().ok().and_then(|r| r.into_string().ok()) {
        Some(body) => {
            let v: Value = serde_json::from_str(&body).ok()?;
            let _ = std::fs::write(&path, body);
            Some(v)
        }
        None => read(),
    }
}
