//! The record that a fixture behind `#[cfg(windows)]` ran to its end
//! (docs/08-testing.md, "A gated-out test is absent, not failing").
//!
//! Each fixture's last statement writes its name to the file `LEDGER_VAR`
//! names. CI then runs one ungated check per test binary, which lists that
//! binary's own fixtures and fails unless every one is recorded.

use std::collections::BTreeSet;

/// Where each fixture records that it reached its end.
pub(crate) const LEDGER_VAR: &str = "ANCHOR_CONPTY_LEDGER";

/// Records `module::fixture` as having run to completion. Call it last.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn completed(module: &str, fixture: &str) {
    use std::io::Write;
    let Some(path) = std::env::var_os(LEDGER_VAR) else {
        return;
    };
    let mut ledger = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .expect("opening the fixture ledger");
    writeln!(ledger, "{module}::{fixture}").expect("writing the fixture ledger");
}

/// The fixtures of `module` this binary contains, by its own `--list`, so the
/// expected set cannot drift from the real one the way a hand-kept list would.
fn listed_fixtures(module: &str) -> BTreeSet<String> {
    let out = std::process::Command::new(std::env::current_exe().expect("this test binary"))
        .args(["--list", "--format", "terse"])
        .output()
        .expect("listing this binary's own tests");
    let prefix = format!("{module}::");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.strip_suffix(": test"))
        .filter(|name| name.starts_with(&prefix))
        .map(str::to_string)
        .collect()
}

/// Fails unless every fixture of `module` this binary lists is in the ledger
/// -- and fails outright when there are none, which is what a build that gated
/// them out looks like.
pub(crate) fn assert_every_fixture_completed(module: &str) {
    let listed = listed_fixtures(module);
    assert!(
        !listed.is_empty(),
        "no {module} fixture is compiled into this binary (cfg(windows) = {}): what it \
         covers is untested",
        cfg!(windows)
    );
    let path = std::env::var_os(LEDGER_VAR)
        .unwrap_or_else(|| panic!("{LEDGER_VAR} is unset; there is no ledger to check"));
    let ledger = std::fs::read_to_string(&path).unwrap_or_default();
    let ran: BTreeSet<String> = ledger.lines().map(str::to_string).collect();
    let missing: Vec<_> = listed.difference(&ran).collect();
    assert!(
        missing.is_empty(),
        "listed but never ran to completion: {missing:?}. A fixture that was skipped, \
         returned early, or does not call `completed` is not coverage"
    );
    eprintln!("{} {module} fixtures ran to completion", listed.len());
}
