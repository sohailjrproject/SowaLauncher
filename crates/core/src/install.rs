//! Self-install (Windows): copy the exe(s) to
//! %LocalAppData%\Programs\Sowa, create Desktop + Start Menu shortcuts,
//! register an uninstall entry. `--uninstall` removes everything.
//! No separate installer exe / workflow change needed.

use std::path::PathBuf;
use std::process::Stdio;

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


pub fn install_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("Programs").join("Sowa");
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile)
            .join("AppData")
            .join("Local")
            .join("Programs")
            .join("Sowa");
    }
    PathBuf::from("Sowa")
}

pub fn is_installed() -> bool {
    match std::env::current_exe() {
        Ok(exe) => {
            exe.starts_with(install_dir())
                || exe.parent().map(|d| d.join("sowa-installed.txt").exists()).unwrap_or(false)
        }
        Err(_) => false,
    }
}

/// Marker file written into the install folder (lets a custom install
/// location still count as installed).
pub fn marker_contents(version: &str) -> String {
    format!("Sowa {version}\nInstalled by the Sowa setup wizard.\n")
}

/// Refuse dangerous install targets: relative paths, drive roots,
/// Windows/system folders, and the user's profile/Downloads/Desktop/
/// Documents roots (uninstall must never be able to wipe those).
pub fn validate_install_dir(dir: &std::path::Path) -> Result<(), String> {
    if !dir.is_absolute() {
        return Err("Install folder must be a full path like C:\\Users\\You\\AppData\\Local\\Programs\\Sowa.".into());
    }
    let text = dir.to_string_lossy().replace('/', "\\");
    let lower = text.to_ascii_lowercase();
    if lower.contains('"') || lower.contains('%') {
        return Err("Install folder can't contain quotes or %.".into());
    }
    let parts: Vec<&str> = lower.split('\\').filter(|p| !p.is_empty()).collect();
    if parts.len() < 3 {
        return Err("Pick a folder inside your user folder, not a drive root.".into());
    }
    for bad in ["\\windows", "\\system32", "\\program files", "\\programdata"] {
        if lower.contains(bad) {
            return Err("Sowa installs per-user - pick a folder in your user profile instead.".into());
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let prof = profile.to_ascii_lowercase();
        for root in ["", "\\downloads", "\\desktop", "\\documents", "\\pictures"] {
            if lower == format!("{prof}{root}") {
                return Err("Pick a Sowa folder, not your Downloads/Desktop/Documents folder itself.".into());
            }
        }
    }
    Ok(())
}

#[cfg_attr(not(windows), allow(dead_code))]
fn valid_exe_name(name: &str) -> bool {
    name == "Sowa.exe" || name == "SowaStudios.exe"
}

/// Absolute path to a Windows system helper (no PATH/CWD search order).
#[cfg(windows)]
fn system_tool(rel: &str) -> PathBuf {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    PathBuf::from(root).join("System32").join(rel)
}

pub fn installed_exe(exe_name: &str) -> PathBuf {
    install_dir().join(exe_name)
}

/// True if this process was launched with --uninstall.
pub fn wants_uninstall() -> bool {
    std::env::args().any(|a| a == "--uninstall")
}

#[cfg(windows)]
fn make_shortcut(target: &std::path::Path, link: &std::path::Path) {
    // Single-quote escape for PowerShell ('' = literal quote).
    let esc = |p: &std::path::Path| p.display().to_string().replace('\'', "''");
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
        esc(link),
        esc(target),
        esc(target.parent().unwrap_or(target))
    );
    let mut cmd = std::process::Command::new(system_tool(r"WindowsPowerShell\v1.0\powershell.exe"));
    cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
    quiet(&mut cmd);
    let _ = cmd.status();
}

#[cfg(windows)]
fn reg_add(name: &str, value: &str) {
    let mut cmd = std::process::Command::new(system_tool("reg.exe"));
    cmd.args([
            "add",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sowa",
            "/v",
            name,
            "/t",
            "REG_SZ",
            "/d",
            value,
            "/f",
        ]);
    quiet(&mut cmd);
    let _ = cmd.status();
}

/// Install this exe (and the sibling app if it sits next to it).
/// `self_name`/`sibling_name`: "Sowa.exe" / "SowaStudios.exe" or swapped.
/// On success returns the installed path of this app; caller launches it
/// and exits.
pub fn install_self(self_name: &str, sibling_name: &str) -> Result<PathBuf, String> {
    install_to(&install_dir(), self_name, sibling_name)
}

/// Install into a chosen folder (setup wizard location step).
pub fn install_to(dir: &std::path::Path, self_name: &str, sibling_name: &str) -> Result<PathBuf, String> {
    #[cfg(not(windows))]
    {
        let _ = (dir, self_name, sibling_name);
        return Err("Install is Windows-only. On this OS just keep the exe where you like.".into());
    }
    #[cfg(windows)]
    {
        if !valid_exe_name(self_name) || !valid_exe_name(sibling_name) {
            return Err("Unexpected app file name.".into());
        }
        validate_install_dir(dir)?;
        let current = std::env::current_exe().map_err(|e| e.to_string())?;
        let dir = dir.to_path_buf();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let dest = dir.join(self_name);
        if current != dest {
            std::fs::copy(&current, &dest).map_err(|e| e.to_string())?;
        }
        // Sibling app next to the current exe? Install it too.
        if let Some(parent) = current.parent() {
            let sibling = parent.join(sibling_name);
            if sibling.exists() {
                let _ = std::fs::copy(&sibling, dir.join(sibling_name));
            }
        }
        // Shortcuts: Desktop + Start Menu (both apps that are installed).
        let profile = std::env::var("USERPROFILE").unwrap_or_default();
        let appdata = std::env::var("APPDATA").unwrap_or_default();
        for (exe, label) in [
            ("Sowa.exe", "Sowa"),
            ("SowaStudios.exe", "Sowa Studios"),
        ] {
            let target = dir.join(exe);
            if target.exists() {
                make_shortcut(
                    &target,
                    &PathBuf::from(&profile)
                        .join("Desktop")
                        .join(format!("{label}.lnk")),
                );
                make_shortcut(
                    &target,
                    &PathBuf::from(&appdata)
                        .join(r"Microsoft\Windows\Start Menu\Programs")
                        .join(format!("{label}.lnk")),
                );
            }
        }
        // Uninstall registration (Installed Apps entry).
        let _ = std::fs::write(dir.join("sowa-installed.txt"), marker_contents(env!("CARGO_PKG_VERSION")));
        reg_add("DisplayName", "Sowa");
        reg_add("Publisher", "sohailjrproject");
        reg_add("InstallLocation", &dir.display().to_string());
        reg_add("DisplayVersion", env!("CARGO_PKG_VERSION"));
        reg_add("DisplayIcon", &format!("{},0", dir.join("Sowa.exe").display()));
        reg_add("URLInfoAbout", "https://github.com/sohailjrproject/SowaLauncher");
        reg_add(
            "UninstallString",
            &format!("\"{}\" --uninstall", dir.join("Sowa.exe").display()),
        );
        // EstimatedSize (KB) + no modify/repair buttons, like real installers.
        let mut cmd = std::process::Command::new(system_tool("reg.exe"));
        cmd.args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sowa",
                  "/v", "EstimatedSize", "/t", "REG_DWORD", "/d", "9000", "/f"]);
        quiet(&mut cmd);
        let _ = cmd.status();
        for v in ["NoModify", "NoRepair"] {
            let mut cmd = std::process::Command::new(system_tool("reg.exe"));
            cmd.args(["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sowa",
                      "/v", v, "/t", "REG_DWORD", "/d", "1", "/f"]);
            quiet(&mut cmd);
            let _ = cmd.status();
        }
        Ok(dest)
    }
}

/// (Re)create Desktop + Start Menu shortcuts for installed apps.
pub fn ensure_shortcuts() {
    #[cfg(windows)]
    {
        let dir = install_dir();
        let profile = std::env::var("USERPROFILE").unwrap_or_default();
        let appdata = std::env::var("APPDATA").unwrap_or_default();
        for (exe, label) in [("Sowa.exe", "Sowa"), ("SowaStudios.exe", "Sowa Studios")] {
            let target = dir.join(exe);
            if target.exists() {
                make_shortcut(&target, &PathBuf::from(&profile).join("Desktop").join(format!("{label}.lnk")));
                make_shortcut(
                    &target,
                    &PathBuf::from(&appdata)
                        .join(r"Microsoft\Windows\Start Menu\Programs")
                        .join(format!("{label}.lnk")),
                );
            }
        }
    }
}

pub fn launch(path: &std::path::Path) {
    let mut cmd = std::process::Command::new(path);
    quiet(&mut cmd);
    let _ = cmd.spawn();
}

/// Remove shortcuts, registry entry and the install folder (via batch,
/// since a running exe can't delete itself). Caller exits after.
pub fn uninstall() {
    #[cfg(windows)]
    {
        let profile = std::env::var("USERPROFILE").unwrap_or_default();
        let appdata = std::env::var("APPDATA").unwrap_or_default();
        for label in ["Sowa", "Sowa Studios"] {
            let _ = std::fs::remove_file(
                PathBuf::from(&profile)
                    .join("Desktop")
                    .join(format!("{label}.lnk")),
            );
            let _ = std::fs::remove_file(
                PathBuf::from(&appdata)
                    .join(r"Microsoft\Windows\Start Menu\Programs")
                    .join(format!("{label}.lnk")),
            );
        }
        let mut cmd = std::process::Command::new(system_tool("reg.exe"));
        cmd.args([
                "delete",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sowa",
                "/f",
            ]);
        quiet(&mut cmd);
        let _ = cmd.status();
        // Only ever delete Sowa's own known files, and only from a
        // folder that carries our install marker. Never recursive:
        // a portable copy in Downloads must not wipe Downloads.
        let dir = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(install_dir);
        if !dir.join("sowa-installed.txt").exists() || validate_install_dir(&dir).is_err() {
            return;
        }
        if dir.to_string_lossy().contains('"') || dir.to_string_lossy().contains('%') {
            return;
        }
        // Session token goes too (don't leave a logged-in account behind).
        let _ = std::fs::remove_file(crate::model::sowa_dir().join("session.json"));
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let bat = std::env::temp_dir().join(format!("sowa-uninstall-{nonce:x}-{}.bat", std::process::id()));
        let d = dir.display();
        let script = format!(
            "@echo off\r\nping 127.0.0.1 -n 3 >nul\r\ndel /q \"{d}\\Sowa.exe\" \"{d}\\SowaStudios.exe\" \"{d}\\sowa-installed.txt\" >nul 2>&1\r\nrmdir \"{d}\" >nul 2>&1\r\ndel \"%~f0\"\r\n"
        );
        if std::fs::write(&bat, script).is_ok() {
            let mut cmd = std::process::Command::new(system_tool("cmd.exe"));
            cmd.args(["/C", "start", "/min", "", bat.to_str().unwrap_or("")]);
            quiet(&mut cmd);
            let _ = cmd.spawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker() {
        assert!(marker_contents("0.5.0").contains("0.5.0"));
    }

    #[test]
    fn install_paths() {
        let dir = install_dir();
        assert!(dir.ends_with("Sowa"));
        assert!(installed_exe("Sowa.exe").ends_with("Sowa.exe"));
        assert!(!wants_uninstall());
    }
}
