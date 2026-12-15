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
    // this program and the engine in it, each with its version and
    // the revision of its sources
    let [this, engine] = aildb_desktop::versions();
    assert!(
        this.starts_with(&format!("aildb-desktop {} (", env!("CARGO_PKG_VERSION"))),
        "{this}"
    );
    assert!(
        engine.starts_with(&format!("engine aildb {} (", aildb::VERSION)),
        "{engine}"
    );
    // the revision of the engine is the one Cargo.lock has
    let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.lock")).unwrap();
    let revision = aildb_desktop::ENGINE_REVISION;
    assert!(lock.contains(&format!("#{revision}")), "{revision}");
    let version = format!("{this}\n{engine}\n");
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
