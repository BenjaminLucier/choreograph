#![allow(dead_code, reason = "each test binary uses some of these")]
//! What the black-box test binaries share.

use std::path::Path;
use std::process::Command;

/// `choreograph` in `dir`, with no `CHOREOGRAPH_*` settings leaking in from the environment.
pub fn choreograph(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_choreograph"));
    for (key, _) in std::env::vars() {
        if key.starts_with("CHOREOGRAPH_") || key == "RUST_LOG" {
            command.env_remove(key);
        }
    }
    command.current_dir(dir);
    command
}
