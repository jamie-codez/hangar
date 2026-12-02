//! Hangar Dev: a second Hangar beside the installed one, for trying changes
//! without touching it (`cargo xtask app-dev` builds `Hangar Dev.app`).
//!
//! It is the same binary; running from a bundle whose identifier is
//! `dev.hangar.app.dev` makes it Dev. Everything two Kiris would share gets
//! its own name: `~/.hangar-dev` (socket, settings, logs),
//! `~/Library/Application Support/Hangar Dev` (images, volumes, the VM's
//! disk), the `dev.hangar.daemon.dev` LaunchAgent, the `hangar-dev` docker and
//! kubectl contexts and `~/Hangar Dev` in Finder. It leaves to the installed
//! Hangar what there is one of on a Mac: `*.hangar.local`, the container-name
//! routers on ports 80 and 443, docker's default context, the shell PATH
//! and updates.
//!
//! A feature app (`cargo xtask app-dev builds` builds `Hangar Builds.app`,
//! identifier `dev.hangar.app.builds`) is a Hangar Dev of its own, for
//! trying one unreleased feature: every Dev name with `dev` swapped for the
//! feature's (`~/.kiri-builds`, the `kiri-builds` context, and so on).

// Some names serve only the Mac (the app, its LaunchAgent).
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::fmt;
use std::sync::OnceLock;

/// Hangar Dev.app's bundle identifier.
pub const DEV_APP_ID: &str = "dev.hangar.app.dev";

/// Whether this binary is Hangar Dev (or a feature app): it runs from a
/// bundle (directly, or through `~/.hangar-dev/bin/hangar`, a link into it)
/// whose identifier is `DEV_APP_ID`, or `dev.hangar.app.<feature>`.
pub fn dev() -> bool {
    flavor().is_some()
}

/// `Some("")` for Hangar Dev, `Some("builds")` for Hangar Builds, `None` for Hangar.
fn flavor() -> Option<&'static str> {
    static FLAVOR: OnceLock<Option<String>> = OnceLock::new();
    FLAVOR
        .get_or_init(|| {
            let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
            let plist = std::fs::read_to_string(exe.parent()?.parent()?.join("Info.plist")).ok()?;
            let id = plist.split("<key>CFBundleIdentifier</key>").nth(1)?.split("<string>").nth(1)?.split("</string>").next()?.trim();
            if id == DEV_APP_ID {
                return Some(String::new());
            }
            let f = id.strip_prefix("dev.hangar.app.")?;
            (!f.is_empty() && f.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())).then(|| f.to_owned())
        })
        .as_deref()
}

/// A Dev name made a feature's: `Hangar Dev` → `Hangar Builds`, `hangar-dev` →
/// `kiri-builds`, `dev.hangar.daemon.dev` → `dev.hangar.daemon.builds`.
fn featured(dev_name: &str, feature: &str) -> String {
    let title = feature[..1].to_ascii_uppercase() + &feature[1..];
    if let Some(head) = dev_name.strip_suffix(".dev") {
        return format!("{head}.{feature}");
    }
    dev_name.replacen(" Dev", &format!(" {title}"), 1).replacen("-dev", &format!("-{feature}"), 1)
}

/// A name with a Dev counterpart. Displays as the one this binary uses.
pub struct Name(pub &'static str, pub &'static str);

impl Name {
    pub fn get(&self) -> &'static str {
        match flavor() {
            None => self.0,
            Some("") => self.1,
            Some(f) => {
                static NAMES: std::sync::Mutex<Vec<(&str, &str)>> = std::sync::Mutex::new(Vec::new());
                let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
                if let Some((_, n)) = names.iter().find(|(d, _)| *d == self.1) {
                    return n;
                }
                let n: &'static str = Box::leak(featured(self.1, f).into_boxed_str());
                names.push((self.1, n));
                n
            }
        }
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.get())
    }
}

/// The app's name, as the window and Finder show it.
pub const APP: Name = Name("Hangar", "Hangar Dev");
/// Under HOME: the daemon's socket and state, the window's settings.
pub const STATE: Name = Name(".hangar", ".hangar-dev");
/// The docker context, and the kubectl one.
pub const CONTEXT: Name = Name("hangar", "hangar-dev");
pub const AGENT: Name = Name("dev.hangar.daemon", "dev.hangar.daemon.dev");
pub const APP_ID: Name = Name("dev.hangar.app", DEV_APP_ID);

/// Hangar Dev keeps its images, volumes and VM disk apart: `HANGAR_DATA_DIR`,
/// which `Store::default_root` reads, set before any thread starts.
pub fn init() {
    if dev() && std::env::var_os("HANGAR_DATA_DIR").is_none() {
        if let Some(home) = std::env::var_os("HOME") {
            // SAFETY: called first thing in main, before any other thread.
            unsafe { std::env::set_var("HANGAR_DATA_DIR", std::path::Path::new(&home).join("Library/Application Support").join(APP.get())) };
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_test_binary_is_not_dev() {
        assert!(!super::dev());
        assert_eq!((super::STATE.get(), super::CONTEXT.to_string()), (".hangar", "hangar".to_owned()));
    }

    #[test]
    fn a_feature_renames_every_dev_name() {
        use super::featured;
        assert_eq!(featured("Hangar Dev", "builds"), "Hangar Builds");
        assert_eq!(featured(".hangar-dev", "builds"), ".hangar-builds");
        assert_eq!(featured("hangar-dev", "builds"), "hangar-builds");
        assert_eq!(featured("hangar-dev-build", "builds"), "hangar-builds-build");
        assert_eq!(featured("dev.hangar.daemon.dev", "builds"), "dev.hangar.daemon.builds");
        assert_eq!(featured("dev.hangar.app.dev", "builds"), "dev.hangar.app.builds");
    }
}
