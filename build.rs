//! Gives Blue.exe its icon (taken from Freyja), for Explorer, the tray and the startup list.
//! It compiles blue.rc with the Windows SDK's rc.exe and hands the result to the linker; no crate needed.
use std::path::PathBuf;

fn rc_exe() -> Option<PathBuf> {
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&kits).ok()?.flatten().map(|e| e.path().join(r"x64\rc.exe")).filter(|p| p.exists()).collect();
    versions.sort();
    versions.pop()
}

fn main() {
    println!("cargo:rerun-if-changed=blue.rc");
    println!("cargo:rerun-if-changed=assets/blue.ico");
    let Some(rc) = rc_exe() else { println!("cargo:warning=rc.exe not found: Blue.exe is built without its icon"); return };
    let res = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("blue.res");
    let ok = std::process::Command::new(rc).args(["/nologo", "/fo"]).arg(&res).arg("blue.rc").status().map(|s| s.success()).unwrap_or(false);
    if ok { println!("cargo:rustc-link-arg-bins={}", res.display()); } else { println!("cargo:warning=rc.exe failed: Blue.exe is built without its icon"); }
}
