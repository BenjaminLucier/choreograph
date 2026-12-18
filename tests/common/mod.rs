#![allow(dead_code, reason = "each test binary uses some of these")]
//! What the black-box test binaries share.

use std::path::Path;
use std::process::Command;

/// `choreography` in `dir`, with no `CHOREOGRAPHY_*` settings leaking in from the environment.
pub fn choreography(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_choreography"));
    for (key, _) in std::env::vars() {
        if key.starts_with("CHOREOGRAPHY_") || key == "RUST_LOG" {
            command.env_remove(key);
        }
    }
    command.current_dir(dir);
    command
}
