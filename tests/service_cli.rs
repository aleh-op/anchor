//! `anchor service` end to end, against a stand-in service manager.
//!
//! `PATH` holds nothing but the stand-in and `HOME` is a temp directory, so
//! the user's own registration is out of reach.

#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

#[cfg(target_os = "macos")]
const UNIT_FILE: &str = "Library/LaunchAgents/dev.anchor.anchord.plist";
#[cfg(target_os = "linux")]
const UNIT_FILE: &str = ".config/systemd/user/anchord.service";

/// Records each call and keeps "loaded" as a file. Builtins only, but `rm`:
/// there is no `PATH` to find anything else on.
#[cfg(target_os = "macos")]
const MANAGER: (&str, &str) = (
    "launchctl",
    r#"#!/bin/sh
echo "$1" >> "$HOME/calls"
case "$1" in
    print) [ -e "$HOME/loaded" ] ;;
    bootstrap) [ ! -e "$HOME/loaded" ] && : > "$HOME/loaded" ;;
    bootout) /bin/rm "$HOME/loaded" ;;
esac
"#,
);
#[cfg(target_os = "linux")]
const MANAGER: (&str, &str) = (
    "systemctl",
    r#"#!/bin/sh
echo "$2" >> "$HOME/calls"
case "$2" in
    is-active) [ -e "$HOME/loaded" ] ;;
    enable) : > "$HOME/loaded" ;;
    disable) /bin/rm "$HOME/loaded" ;;
esac
"#,
);

struct Home(tempfile::TempDir);

impl Home {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let manager = bin.join(MANAGER.0);
        std::fs::write(&manager, MANAGER.1).unwrap();
        std::fs::set_permissions(&manager, std::fs::Permissions::from_mode(0o755)).unwrap();
        Self(home)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn service(&self, action: &str) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_anchor"))
            .args(["service", action])
            .env("HOME", self.0.path())
            .env("PATH", self.path("bin"))
            .output()
            .unwrap();
        assert!(out.status.success(), "service {action}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    /// The service manager calls made since the last time this was asked.
    fn calls(&self) -> Vec<String> {
        let calls = std::fs::read_to_string(self.path("calls")).unwrap_or_default();
        let _ = std::fs::remove_file(self.path("calls"));
        calls.lines().map(str::to_string).collect()
    }

    fn loaded(&self) -> bool {
        self.path("loaded").exists()
    }
}

const STOPS: [&str; 2] = ["bootout", "disable"];
const STARTS: [&str; 2] = ["bootstrap", "enable"];

#[test]
fn a_second_install_touches_nothing() {
    let home = Home::new();
    home.service("install");
    assert!(home.loaded() && home.path(UNIT_FILE).exists());
    home.calls();

    home.service("install");
    let calls = home.calls();
    assert!(
        !calls
            .iter()
            .any(|c| STOPS.contains(&&**c) || STARTS.contains(&&**c)),
        "an unchanged install acted on a loaded service: {calls:?}"
    );
}

/// `status` tells the user to run `install` again; that has to work.
#[test]
fn install_loads_a_registration_that_is_not_loaded() {
    let home = Home::new();
    home.service("install");
    std::fs::remove_file(home.path("loaded")).unwrap();
    assert!(home
        .service("status")
        .contains("run `anchor service install` again"));
    home.calls();

    home.service("install");
    assert!(home.loaded(), "the advice `status` gives did nothing");
    let calls = home.calls();
    assert!(
        !calls.iter().any(|c| STOPS.contains(&&**c)),
        "loading an unchanged registration stopped something: {calls:?}"
    );
}

#[test]
fn uninstall_leaves_nothing_behind() {
    let home = Home::new();
    home.service("install");
    home.service("uninstall");
    assert!(!home.loaded() && !home.path(UNIT_FILE).exists());
    assert!(home.service("status").contains("not installed"));
    assert!(home.service("uninstall").contains("nothing to remove"));
}
