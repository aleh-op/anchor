//! anchord raises its own open-file limit (docs/07-lifecycle.md).
//!
//! Asked of a session: a child inherits the daemon's limit, so what
//! `ulimit -n` prints inside one is what the daemon is running with.

#![cfg(unix)]

use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use anchor::client::Client;
use serde_json::json;

struct Daemon {
    child: Child,
    dir: PathBuf,
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The soft limit a session sees under an anchord started after `ulimits`.
fn limit_under(tag: &str, ulimits: &str) -> String {
    // Short: a unix socket path is capped near 104 bytes.
    let dir = PathBuf::from(format!("/tmp/anchor-fd-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("run")).unwrap();
    let child = Command::new("/bin/sh")
        .args(["-c", &format!("{ulimits}; exec \"$0\"")])
        .arg(env!("CARGO_BIN_EXE_anchord"))
        .env("XDG_DATA_HOME", &dir)
        .env("XDG_RUNTIME_DIR", dir.join("run"))
        .env("ANCHOR_LOG", "warn")
        .spawn()
        .unwrap();
    let mut daemon = Daemon { child, dir };

    let deadline = Instant::now() + Duration::from_secs(60);
    let mut client = loop {
        if let Some(status) = daemon.child.try_wait().unwrap() {
            panic!("anchord exited before binding its socket: {status}");
        }
        if let Ok(client) = Client::connect(&daemon.dir.join("run/anchor.sock")) {
            break client;
        }
        assert!(Instant::now() < deadline, "anchord never bound its socket");
        std::thread::sleep(Duration::from_millis(25));
    };
    let created = client
        .call(
            "create",
            json!({ "spec": {
                "command": "/bin/sh", "args": ["-c", "ulimit -Sn"], "cwd": "/",
            }}),
        )
        .unwrap();
    loop {
        let log = client
            .call("log", json!({ "session": created["session"] }))
            .unwrap();
        let bytes: Vec<u8> = serde_json::from_value(log["bytes"].clone()).unwrap();
        if bytes.ends_with(b"\n") {
            return String::from_utf8(bytes).unwrap().trim().to_string();
        }
        assert!(Instant::now() < deadline, "the session printed nothing");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn launchds_default_is_raised() {
    assert_eq!(limit_under("soft", "ulimit -Sn 256"), "4096");
}

#[test]
fn a_lower_hard_limit_is_the_ceiling() {
    assert_eq!(
        limit_under("hard", "ulimit -Sn 256; ulimit -Hn 1000"),
        "1000"
    );
}

#[test]
fn a_higher_limit_is_kept() {
    assert_eq!(limit_under("high", "ulimit -Sn 5000"), "5000");
}
