//! An update on Linux, given to the system's own package manager. The updater's way is `dpkg -i` and `rpm -U`: neither brings what
//! a new version asks for, `rpm -U` does not go back to an older one, and from Fedora 45 on it takes no package without the
//! distribution's kind of signature (2026-12-27, seen in the check of the packages). `dnf` and `apt-get` take a file the user
//! hands them, as they did at the first install. The download's own signature was checked before it comes here.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::path::Path;
use std::process::Command;

use tauri::utils::config::BundleType;

/// The command for a package of `kind`, with where it stands on the way back to an older version.
fn command(kind: &BundleType, older: bool) -> Option<Vec<&'static str>> {
    match (kind, older) {
        (BundleType::Deb, false) => Some(vec!["apt-get", "install", "-y"]),
        (BundleType::Deb, true) => Some(vec!["apt-get", "install", "-y", "--allow-downgrades"]),
        (BundleType::Rpm, false) => Some(vec!["dnf", "install", "-y"]),
        (BundleType::Rpm, true) => Some(vec!["dnf", "downgrade", "-y"]),
        _ => None,
    }
}

/// `None` when this system has no such package manager (the updater then does it its own way); what the user has to know otherwise.
pub fn install(bytes: &[u8], older: bool) -> Option<Result<(), String>> {
    let kind = tauri::utils::platform::bundle_type()?;
    let command = command(&kind, older)?;
    let program = ["/usr/bin", "/bin", "/usr/sbin"].iter().map(|d| Path::new(d).join(command[0])).find(|p| p.exists())?;
    Some(run(bytes, &program, &command[1..], if matches!(kind, BundleType::Deb) { "deb" } else { "rpm" }))
}

fn run(bytes: &[u8], program: &Path, args: &[&str], ending: &str) -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("hubdeck-update-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(format!("hubdeck.{ending}"));
    let done = std::fs::write(&file, bytes).map_err(|e| format!("{}: {e}", file.display())).and_then(|()| as_root(program, args, &file));
    let _ = std::fs::remove_dir_all(&dir);
    done
}

/// Asks for the password in the desktop's own window; where there is none, `sudo` that needs no password.
fn as_root(program: &Path, args: &[&str], file: &Path) -> Result<(), String> {
    let mut said = String::new();
    for asker in [&["pkexec"][..], &["sudo", "-n"][..]] {
        match Command::new(asker[0]).args(&asker[1..]).arg(program).args(args).arg(file).output() {
            Ok(out) if out.status.success() => {
                log::info!("the package is in, through {} and {}", asker[0], program.display());
                return Ok(());
            }
            // closed by the user: not asked again
            Ok(out) if asker[0] == "pkexec" && out.status.code() == Some(126) => return Err("The update was not installed: no password was given.".into()),
            Ok(out) => {
                let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
                log::warn!("{} {}: {}: {}", asker[0], program.display(), out.status, text.trim());
                said = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().trim().to_string();
            }
            Err(e) => log::info!("{}: {e}", asker[0]),
        }
    }
    Err(format!("The update was not installed. {said}").trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_goes_to_the_manager_it_came_through() {
        assert_eq!(command(&BundleType::Deb, false).unwrap(), ["apt-get", "install", "-y"]);
        assert_eq!(command(&BundleType::Deb, true).unwrap().last(), Some(&"--allow-downgrades"));
        assert_eq!(command(&BundleType::Rpm, false).unwrap(), ["dnf", "install", "-y"]);
        assert_eq!(command(&BundleType::Rpm, true).unwrap()[1], "downgrade");
        assert!(command(&BundleType::AppImage, false).is_none());
    }
}
