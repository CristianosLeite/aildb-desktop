//! The executable started with an argument. Without one it opens the
//! window, which no test here does.

use std::process::Command;

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let done = Command::new(env!("CARGO_BIN_EXE_aildb-desktop"))
        .args(args)
        .output()
        .unwrap();
    (
        done.status.code(),
        String::from_utf8(done.stdout).unwrap(),
        String::from_utf8(done.stderr).unwrap(),
    )
}

#[test]
fn the_version_and_the_usage() {
    let version = format!("aildb-desktop {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        assert_eq!(run(&[flag]), (Some(0), version.clone(), String::new()));
    }
    let usage = "Usage: aildb-desktop [--version]\n".to_string();
    assert_eq!(run(&["--help"]), (Some(0), usage.clone(), String::new()));
    // it has no command: those are of aildb
    for args in [&["index"][..], &["--version", "x"], &["gui"]] {
        assert_eq!(run(args), (Some(2), String::new(), usage.clone()));
    }
}
