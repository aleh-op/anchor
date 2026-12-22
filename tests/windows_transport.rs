//! The Windows transport fixtures, and the check that they ran.
//!
//! The fixtures are in `windows_transport/fixtures.rs`, behind a `cfg` on the
//! module rather than on this file: a file gated out whole has nothing left in
//! it to notice.

#[path = "support/ledger.rs"]
mod ledger;

#[cfg(windows)]
#[path = "windows_transport/fixtures.rs"]
mod transport;

/// As `every_conpty_fixture_ran_to_completion` in `pty_primitive_windows.rs`,
/// for the pipe, its DACL and the owner check.
#[test]
#[ignore = "reads the ledger the suite run wrote; CI runs it afterwards"]
fn every_transport_fixture_ran_to_completion() {
    ledger::assert_every_fixture_completed("transport");
}
