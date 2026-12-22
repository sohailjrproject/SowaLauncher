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
        Ok(exe) => exe.starts_with(install_dir()),
        Err(_) => false,
    }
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
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
        link.display(),
        target.display(),
        target.parent().map(|p| p.display().to_string()).unwrap_or_default()
    );
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
    quiet(&mut cmd);
    let _ = cmd.status();
}

#[cfg(windows)]
fn reg_add(name: &str, value: &str) {
    let mut cmd = std::process::Command::new("reg");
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
    #[cfg(not(windows))]
    {
        let _ = (self_name, sibling_name);
        return Err("Install is Windows-only. On this OS just keep the exe where you like.".into());
    }
    #[cfg(windows)]
    {
        let current = std::env::current_exe().map_err(|e| e.to_string())?;
        let dir = install_dir();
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
        // Uninstall registration.
        reg_add("DisplayName", "Sowa");
        reg_add("Publisher", "sohailjrproject");
        reg_add("InstallLocation", &dir.display().to_string());
        reg_add("DisplayVersion", env!("CARGO_PKG_VERSION"));
        reg_add(
            "UninstallString",
            &format!("\"{}\" --uninstall", dest.display()),
        );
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
        let mut cmd = std::process::Command::new("reg");
        cmd.args([
                "delete",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sowa",
                "/f",
            ]);
        quiet(&mut cmd);
        let _ = cmd.status();
        let dir = install_dir();
        let bat = std::env::temp_dir().join("sowa-uninstall.bat");
        let script = format!(
            "@echo off\r\nping 127.0.0.1 -n 3 >nul\r\nrmdir /s /q \"{}\"\r\ndel \"%~f0\"\r\n",
            dir.display()
        );
        if std::fs::write(&bat, script).is_ok() {
            let mut cmd = std::process::Command::new("cmd");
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
    fn install_paths() {
        let dir = install_dir();
        assert!(dir.ends_with("Sowa"));
        assert!(installed_exe("Sowa.exe").ends_with("Sowa.exe"));
        assert!(!wants_uninstall());
    }
}
