//! The executable of the installer started with arguments: what it
//! prints and its status, and an installation without a window.

mod common;

use std::path::Path;
use std::process::Command;

fn run(home: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let done = Command::new(env!("CARGO_BIN_EXE_aildb-installer"))
        .args(args)
        .env_clear()
        .env("HOME", home)
        // no command of the machine is found, so that what the
        // installer says of it is the same on every machine
        .env("PATH", home.join(".local/bin"))
        .output()
        .unwrap();
    (
        done.status.code(),
        String::from_utf8(done.stdout).unwrap(),
        String::from_utf8(done.stderr).unwrap(),
    )
}

const USAGE: &str = "\
Usage: aildb-installer [--uninstall]
       aildb-installer --silent --accept-licences [--variant NAME] [--payload FILE]
                       [--dir DIRECTORY] [--no-path] [--no-shortcut] [--replace]
                       [--no-model | --model FILE] [--mcp DIRECTORY]
       aildb-installer --licences
       aildb-installer --uninstall --silent [--dir DIRECTORY]
       aildb-installer --detect
       aildb-installer --version
";

#[test]
fn the_version_and_the_usage() {
    let top = tempfile::tempdir().unwrap();
    let version = format!("aildb-installer {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        assert_eq!(
            run(top.path(), &[flag]),
            (Some(0), version.clone(), String::new())
        );
    }
    assert_eq!(
        run(top.path(), &["--help"]),
        (Some(0), USAGE.to_string(), String::new())
    );
    for args in [
        &["--version", "x"][..],
        &["install"],
        &["--silent", "--dir"],
        &["--silent", "--other"],
        // the window is opened by no argument, and by the removal
        // alone
        &["--no-model"],
        &["--uninstall", "--replace"],
    ] {
        assert_eq!(
            run(top.path(), args),
            (Some(2), String::new(), USAGE.to_string()),
            "{args:?}"
        );
    }
    // an executable of a test carries no payload
    assert_eq!(
        run(top.path(), &["--silent", "--accept-licences"]),
        (
            Some(2),
            String::new(),
            "aildb-installer: this installer carries no payload: name one with --payload\n"
                .to_string()
        )
    );
    // and so it has nothing to choose from
    assert_eq!(
        run(top.path(), &["--detect"]),
        (Some(0), String::new(), String::new())
    );
    assert_eq!(
        run(
            top.path(),
            &["--silent", "--accept-licences", "--variant", "cuda"]
        ),
        (
            Some(2),
            String::new(),
            "aildb-installer: this installer has no variant cuda: it has none\n".to_string()
        )
    );
    assert_eq!(std::fs::read_dir(top.path()).unwrap().count(), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn installed_and_uninstalled_without_a_window() {
    let top = tempfile::tempdir().unwrap();
    let home = top.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let payload = top.path().join("p.tar.gz");
    std::fs::write(&payload, common::payload()).unwrap();
    let files = home.join(".local/share/aildb");

    let (status, out, err) = run(
        &home,
        &[
            "--silent",
            "--accept-licences",
            "--variant",
            "vulkan",
            "--payload",
            payload.to_str().unwrap(),
            // nothing is fetched by a test
            "--no-model",
        ],
    );
    assert_eq!(
        (status, out, err),
        (
            Some(0),
            format!(
                "aildb {} (vulkan) is installed in {}\n",
                env!("CARGO_PKG_VERSION"),
                files.display()
            ),
            String::new()
        )
    );
    // the installer is its own uninstaller, and beside the manifest
    // it needs no directory named
    let uninstaller = files.join("aildb-installer");
    assert_eq!(
        std::fs::read(&uninstaller).unwrap(),
        std::fs::read(env!("CARGO_BIN_EXE_aildb-installer")).unwrap()
    );
    let done = Command::new(&uninstaller)
        .args(["--uninstall", "--silent"])
        .env_clear()
        // another home, where nothing is installed
        .env("HOME", top.path())
        .output()
        .unwrap();
    assert_eq!(
        (done.status.code(), String::from_utf8(done.stdout).unwrap()),
        (Some(0), "aildb is uninstalled\n".to_string())
    );
    assert_eq!(common::tree(&home), []);

    let (status, out, err) = run(&home, &["--uninstall", "--silent"]);
    assert_eq!(
        (status, out, err),
        (
            Some(3),
            String::new(),
            format!(
                "aildb-installer: nothing is installed in {}\n",
                files.display()
            )
        )
    );
}
