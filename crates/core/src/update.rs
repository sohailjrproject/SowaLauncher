//! Auto-update: check GitHub latest release in a background thread,
//! download this app's exe, self-replace on Windows via a batch script.
//!
//! Version logic: release tags look like `sowa-v0.1.115` (workflow run
//! number). An update is offered when the tag differs from the tag stored
//! in Documents/Sowa/update-state.json (written after each update), or
//! when the tag's major.minor is newer than this build's version. First
//! run stores the current latest tag as a baseline (no prompt), so the
//! next release prompts. Manual "Check for updates" always offers the
//! latest release if its tag differs from the stored one.

use crate::model::sowa_dir;
use serde::{Deserialize, Serialize};
use std::process::Stdio;
use std::sync::mpsc::{channel, Receiver};

/// Run a helper command with no console window and no output
/// (reg.exe / powershell otherwise flash a black prompt and print
/// "The operation completed successfully.").
#[cfg_attr(not(windows), allow(dead_code))]
fn quiet(cmd: &mut std::process::Command) {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
}


pub const REPO: &str = "sohailjrproject/SowaLauncher";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub tag: String,
    pub name: String,
    pub assets: Vec<(String, String)>, // (file name, download url)
}

impl ReleaseInfo {
    pub fn asset_url(&self, exe_name: &str) -> Option<&str> {
        self.assets
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(exe_name))
            .map(|(_, u)| u.as_str())
    }
}

/// "sowa-v0.1.115" -> (0, 1, 115); "v1.2" -> (1, 2, 0)
pub fn parse_tag(tag: &str) -> Option<(u32, u32, u32)> {
    let t = tag.trim().trim_start_matches("sowa-").trim_start_matches('v');
    let mut parts = t.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next().unwrap_or("0").parse().ok()?;
    let patch: u32 = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn parse_version(v: &str) -> (u32, u32, u32) {
    parse_tag(v).unwrap_or((0, 0, 0))
}

/// Should we prompt for this release?
/// `stored_tag`: last tag we installed/baselined (None = first run).
/// `manual`: user pressed Check for updates.
pub fn update_available(tag: &str, stored_tag: Option<&str>, manual: bool) -> bool {
    let cur = parse_version(CURRENT_VERSION);
    if let Some((maj, min, _)) = parse_tag(tag) {
        if (maj, min) > (cur.0, cur.1) {
            return true;
        }
    }
    match stored_tag {
        None => manual, // first run: baseline silently unless manual check
        Some(s) => s != tag,
    }
}

#[derive(Serialize, Deserialize, Default)]
struct UpdateState {
    installed_tag: Option<String>,
}

fn state_path() -> std::path::PathBuf {
    sowa_dir().join("update-state.json")
}

pub fn stored_tag() -> Option<String> {
    let text = std::fs::read_to_string(state_path()).ok()?;
    serde_json::from_str::<UpdateState>(&text)
        .ok()
        .and_then(|s| s.installed_tag)
}

pub fn store_tag(tag: &str) {
    let _ = std::fs::create_dir_all(sowa_dir());
    let state = UpdateState {
        installed_tag: Some(tag.to_string()),
    };
    if let Ok(json) = serde_json::to_string_pretty(&state) {
        let _ = std::fs::write(state_path(), json);
    }
}

pub fn parse_release_json(json: &str) -> Option<ReleaseInfo> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let tag = v.get("tag_name")?.as_str()?.to_string();
    let name = v
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or(&tag)
        .to_string();
    let mut assets = Vec::new();
    if let Some(arr) = v.get("assets").and_then(|a| a.as_array()) {
        for a in arr {
            if let (Some(n), Some(u)) = (
                a.get("name").and_then(|x| x.as_str()),
                a.get("browser_download_url").and_then(|x| x.as_str()),
            ) {
                assets.push((n.to_string(), u.to_string()));
            }
        }
    }
    Some(ReleaseInfo { tag, name, assets })
}

fn fetch_latest() -> Option<ReleaseInfo> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = ureq::get(&url)
        .set("User-Agent", "Sowa-Updater")
        .set("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(8))
        .call()
        .ok()?;
    let body = resp.into_string().ok()?;
    parse_release_json(&body)
}

/// Spawn background check; poll the receiver each frame (non-blocking).
pub fn check_in_background() -> Receiver<Option<ReleaseInfo>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(fetch_latest());
    });
    rx
}

/// Download `url` to a temp file next to the current exe (or temp dir).
pub fn download_to_temp(url: &str, exe_name: &str) -> Result<std::path::PathBuf, String> {
    let resp = ureq::get(url)
        .set("User-Agent", "Sowa-Updater")
        .timeout(std::time::Duration::from_secs(120))
        .call()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    use std::io::Read;
    resp.into_reader()
        .take(64 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() < 100_000 {
        return Err("download looks too small".into());
    }
    let path = std::env::temp_dir().join(format!("{exe_name}.new"));
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Windows self-replace: batch waits for us to exit, copies the new exe
/// over the current one, relaunches, deletes itself. Returns Ok if the
/// script launched (caller should exit the app immediately).
pub fn apply_update(new_exe: &std::path::Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let current = std::env::current_exe().map_err(|e| e.to_string())?;
        // Writable check: try creating a probe file beside the exe.
        if let Some(dir) = current.parent() {
            let probe = dir.join(".sowa-update-probe");
            match std::fs::write(&probe, b"x") {
                Ok(_) => {
                    let _ = std::fs::remove_file(&probe);
                }
                Err(_) => {
                    return Err(format!(
                        "Can't write to {} — move the exe somewhere writable or download manually from GitHub Releases.",
                        dir.display()
                    ));
                }
            }
        }
        let bat = std::env::temp_dir().join("sowa-update.bat");
        let script = format!(
            "@echo off\r\nping 127.0.0.1 -n 3 >nul\r\ncopy /y \"{}\" \"{}\" >nul\r\nstart \"\" \"{}\"\r\ndel \"%~f0\"\r\n",
            new_exe.display(),
            current.display(),
            current.display()
        );
        std::fs::write(&bat, script).map_err(|e| e.to_string())?;
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", "start", "/min", "", bat.to_str().unwrap_or("")]);
        quiet(&mut cmd);
        cmd.spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = new_exe;
        Err("Auto-update self-replace is Windows-only; download the new exe from GitHub Releases.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_parsing() {
        assert_eq!(parse_tag("sowa-v0.1.115"), Some((0, 1, 115)));
        assert_eq!(parse_tag("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_tag("v2"), Some((2, 0, 0)));
        assert_eq!(parse_tag("garbage"), None);
    }

    #[test]
    fn update_logic() {
        // First run: silent baseline; manual check offers.
        assert!(!update_available("sowa-v0.1.115", None, false));
        assert!(update_available("sowa-v0.1.115", None, true));
        // Same tag stored: no update. Different tag: update.
        assert!(!update_available("sowa-v0.1.115", Some("sowa-v0.1.115"), false));
        assert!(update_available("sowa-v0.1.116", Some("sowa-v0.1.115"), false));
        // Newer major.minor than this build always prompts.
        assert!(update_available("sowa-v99.0.1", None, false));
    }

    #[test]
    fn release_json_assets() {
        let json = r#"{"tag_name":"sowa-v0.1.116","name":"Sowa v0.1.116","assets":[
            {"name":"Sowa.exe","browser_download_url":"https://example.com/Sowa.exe"},
            {"name":"SowaStudios.exe","browser_download_url":"https://example.com/SowaStudios.exe"}
        ]}"#;
        let r = parse_release_json(json).unwrap();
        assert_eq!(r.tag, "sowa-v0.1.116");
        assert_eq!(r.asset_url("Sowa.exe"), Some("https://example.com/Sowa.exe"));
        assert_eq!(r.asset_url("sowastudios.exe"), Some("https://example.com/SowaStudios.exe"));
        assert_eq!(r.asset_url("Nope.exe"), None);
    }
}
