//! The `choreograph` binary, the way a person runs it, in a temporary working directory.

use std::process::Command;

use assert_cmd::assert::OutputAssertExt;
use predicates::str::contains;

/// `choreograph` in `dir`, with no `CHOREOGRAPH_*` settings leaking in from the environment.
fn choreograph(dir: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_choreograph"));
    for (key, _) in std::env::vars() {
        if key.starts_with("CHOREOGRAPH_") || key == "RUST_LOG" {
            command.env_remove(key);
        }
    }
    command.current_dir(dir);
    command
}

#[test]
fn config_init_then_show_prints_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    choreograph(dir.path())
        .args(["config", "init"])
        .assert()
        .success();
    assert!(dir.path().join("choreograph.toml").exists());

    let shown = choreograph(dir.path())
        .args(["config", "show"])
        .output()
        .unwrap();
    assert!(shown.status.success());
    let shown = String::from_utf8(shown.stdout).unwrap();
    for line in [
        "addr = \"127.0.0.1:4790\"",
        "db = \"choreograph.db\"",
        "retention = \"7d\"",
        "log_format = \"pretty\"",
        "short_chars = 280",
        "per_member_burst = 50",
    ] {
        assert!(shown.contains(line), "missing `{line}` in:\n{shown}");
    }
}

#[test]
fn config_init_refuses_to_overwrite_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("choreograph.toml");
    std::fs::write(&path, "retention = \"1h\"\n").unwrap();
    choreograph(dir.path())
        .args(["config", "init"])
        .assert()
        .failure()
        .code(1)
        .stderr(contains("error: choreograph.toml already exists"));
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        "retention = \"1h\"\n"
    );
}

#[test]
fn config_show_reads_the_file_given_with_config() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("board.toml"), "retention = \"forever\"\n").unwrap();
    choreograph(dir.path())
        .args(["--config", "board.toml", "config", "show"])
        .assert()
        .success()
        .stdout(contains("retention = \"forever\""));
}

#[test]
fn a_member_command_says_it_isnt_built_yet_and_exits_1() {
    let dir = tempfile::tempdir().unwrap();
    choreograph(dir.path())
        .args(["member", "list"])
        .assert()
        .failure()
        .code(1)
        .stderr(contains("error: member list isn't built yet"));
}

#[test]
fn an_unknown_key_in_the_file_stops_the_command_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("choreograph.toml"), "retenshun = \"1h\"\n").unwrap();
    choreograph(dir.path())
        .args(["config", "show"])
        .assert()
        .failure()
        .code(1)
        .stderr(contains("retenshun"));
}
