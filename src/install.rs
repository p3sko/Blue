//! Friends download one Blue-Setup.exe: it shows the installer (setup.rs), copies itself to %LOCALAPPDATA%\Programs\Blue,
//! adds shortcuts and an entry in Windows' Apps & features, then runs from there. No admin rights.
//! The same exe updates an installed Blue (it closes the old one first), and checks GitHub for newer versions.
use std::path::PathBuf;
use std::process::Command;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const UNINSTALL: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Blue");
/// Where releases are published; the update check and the download link point here.
pub const REPO: &str = "p3sko/Blue";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn home() -> PathBuf { PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("Programs").join("Blue") }
pub fn exe() -> PathBuf { home().join("Blue.exe") }
pub fn download_url() -> String { format!("https://github.com/{REPO}/releases/latest/download/Blue-Setup.exe") }

fn hidden(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000)
}

fn shortcuts() -> [PathBuf; 2] {
    let appdata = PathBuf::from(std::env::var("APPDATA").unwrap_or_default());
    let desktop = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Desktop");
    [appdata.join(r"Microsoft\Windows\Start Menu\Programs\Blue.lnk"), desktop.join("Blue.lnk")]
}

/// True when this process should go on as Blue; false when it was the installer (installed and launched, or cancelled).
pub fn ensure_installed() -> bool {
    let me = std::env::current_exe().unwrap_or_default();
    // A developer build, or a copy someone wants portable, runs where it is.
    if cfg!(debug_assertions) || std::env::args().any(|a| a == "--portable") { return true; }
    if me.canonicalize().ok() == exe().canonicalize().ok() { return true; }
    if crate::setup::run() { let _ = Command::new(exe()).arg("--welcome").spawn(); }
    false
}

fn reg_str(key: PCWSTR, name: PCWSTR, value: &str) {
    let v: Vec<u16> = format!("{value}\0").encode_utf16().collect();
    unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, Some(v.as_ptr() as _), (v.len() * 2) as u32); }
}
fn reg_dword(key: PCWSTR, name: PCWSTR, value: u32) {
    unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some(&value as *const u32 as _), 4); }
}

/// Closes any Blue running from the install folder, so its exe can be replaced.
fn stop_installed() {
    let target = exe().canonicalize().ok();
    let me = std::process::id();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            if e.th32ProcessID != me {
                if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE, false, e.th32ProcessID) {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                        let path = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
                        if path.canonicalize().ok() == target && target.is_some() { let _ = TerminateProcess(h, 0); let _ = WaitForSingleObject(h, 3000); }
                    }
                    let _ = CloseHandle(h);
                }
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
}

/// Installs (or updates) Blue for this Windows user. The error is a sentence for the installer window.
pub fn install(startup: bool, desktop: bool) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    stop_installed();
    std::fs::create_dir_all(home()).map_err(|e| format!("Impossible de créer le dossier de Blue ({e})."))?;
    // The old exe can stay locked a moment after its process ends.
    let mut copied = Err(String::new());
    for _ in 0..10 {
        copied = std::fs::copy(&me, exe()).map(|_| ()).map_err(|e| format!("Impossible de copier Blue ({e}). Ferme Blue s'il est ouvert, puis réessaie."));
        if copied.is_ok() { break; }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    copied?;
    let [menu, desk] = shortcuts();
    let mut lnks = vec![menu];
    if desktop { lnks.push(desk); } else { let _ = std::fs::remove_file(desk); }
    for l in &lnks { if let Some(dir) = l.parent() { let _ = std::fs::create_dir_all(dir); } }
    let ps: String = lnks.iter().map(|lnk| format!("$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Description='Blue, compagnon League of Legends';$s.Save();",
        lnk.display().to_string().replace('\'', "''"), exe().display().to_string().replace('\'', "''"), home().display().to_string().replace('\'', "''"))).collect();
    let _ = hidden(Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &ps])).status();
    // Apps & features: name, icon, version, and the uninstall command.
    let exe_s = exe().display().to_string();
    reg_str(UNINSTALL, w!("DisplayName"), "Blue");
    reg_str(UNINSTALL, w!("DisplayIcon"), &exe_s);
    reg_str(UNINSTALL, w!("DisplayVersion"), VERSION);
    reg_str(UNINSTALL, w!("Publisher"), "Blue");
    reg_str(UNINSTALL, w!("InstallLocation"), &home().display().to_string());
    reg_str(UNINSTALL, w!("UninstallString"), &format!("\"{exe_s}\" --uninstall"));
    reg_str(UNINSTALL, w!("URLInfoAbout"), &format!("https://github.com/{REPO}"));
    reg_dword(UNINSTALL, w!("NoModify"), 1);
    reg_dword(UNINSTALL, w!("NoRepair"), 1);
    reg_dword(UNINSTALL, w!("EstimatedSize"), (std::fs::metadata(exe()).map(|m| m.len()).unwrap_or(0) / 1024) as u32);
    let mut s = crate::settings::Settings::load();
    s.startup = startup;
    s.save();
    set_startup(startup);
    Ok(())
}

pub fn set_startup(on: bool) {
    unsafe {
        if on {
            let value: Vec<u16> = format!("\"{}\" --startup\0", exe().display()).encode_utf16().collect();
            let bytes = std::slice::from_raw_parts(value.as_ptr() as *const u8, value.len() * 2);
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("Blue"), REG_SZ.0, Some(bytes.as_ptr() as _), bytes.len() as u32);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Blue"));
        }
        // The app's former name: its startup entry never comes back.
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Bloppy"));
    }
}

/// Removes the startup entry, shortcuts, the Apps & features entry, settings and cache, then the program folder once this process has exited.
pub fn uninstall() {
    stop_installed();
    set_startup(false);
    for lnk in shortcuts() { let _ = std::fs::remove_file(lnk); }
    unsafe { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, UNINSTALL); }
    let _ = std::fs::remove_dir_all(crate::net::dir());
    let script = format!("ping 127.0.0.1 -n 3 >nul & rmdir /s /q \"{}\"", home().display());
    let _ = hidden(Command::new("cmd.exe").args(["/c", &script])).spawn();
}

/// "1.2.10" as numbers, so 1.2.10 is newer than 1.2.9.
fn parse_version(v: &str) -> Vec<u32> { v.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect() }

/// The newest published version when it is newer than this one.
pub fn newer_release() -> Option<String> {
    let v = crate::net::web().get(&format!("https://api.github.com/repos/{REPO}/releases/latest")).call().ok()?.into_json::<serde_json::Value>().ok()?;
    let tag = v["tag_name"].as_str()?.trim_start_matches('v').to_string();
    (parse_version(&tag) > parse_version(VERSION)).then_some(tag)
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions_compare_as_numbers() {
        assert!(super::parse_version("v1.2.10") > super::parse_version("1.2.9"));
        assert!(super::parse_version("1.0.0") == super::parse_version("v1.0.0"));
    }
}
