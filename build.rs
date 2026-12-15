//! The revisions that the program says of itself (`versions` of
//! `src/lib.rs`): the one of these sources and the one of the engine.
//!
//! The first is `AILDB_DESKTOP_REVISION` where it is set, then what
//! the file `REVISION` beside this one says, which `tools/dist.sh`
//! writes into the sources it took out of git, and otherwise what
//! git says of the directory; the second is what
//! `Cargo.lock` has for the package `aildb`. Either is `unknown`
//! where it cannot be read: a build never fails for it.

use std::path::Path;
use std::process::Command;

fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string());
    let dir = Path::new(&dir);

    println!("cargo:rerun-if-env-changed=AILDB_DESKTOP_REVISION");
    println!("cargo:rerun-if-changed=Cargo.lock");
    // a commit moves the head, or the branch that the head names
    let head = dir.join(".git/HEAD");
    if head.is_file() {
        println!("cargo:rerun-if-changed={}", head.display());
        if let Ok(text) = std::fs::read_to_string(&head)
            && let Some(name) = text.trim().strip_prefix("ref: ")
        {
            println!(
                "cargo:rerun-if-changed={}",
                dir.join(".git").join(name).display()
            );
        }
    }

    println!("cargo:rerun-if-changed=REVISION");
    let given = std::env::var("AILDB_DESKTOP_REVISION")
        .ok()
        .or_else(|| std::fs::read_to_string(dir.join("REVISION")).ok())
        .filter(|r| !r.trim().is_empty());
    let of_git = || {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["rev-parse", "HEAD"])
            .output()
            .ok()?;
        let text = String::from_utf8(out.stdout).ok()?;
        (out.status.success() && !text.trim().is_empty()).then(|| text.trim().to_string())
    };
    let revision = short(&given.or_else(of_git).unwrap_or_default());
    println!("cargo:rustc-env=AILDB_DESKTOP_REVISION={revision}");

    let lock = std::fs::read_to_string(dir.join("Cargo.lock")).unwrap_or_default();
    println!(
        "cargo:rustc-env=AILDB_ENGINE_REVISION={}",
        short(&engine(&lock))
    );
}

/// The first twelve characters of a revision, or `unknown` for one
/// that is not a hexadecimal number.
fn short(revision: &str) -> String {
    let r = revision.trim();
    match r.len() >= 7 && r.chars().all(|c| c.is_ascii_hexdigit()) {
        true => r.chars().take(12).collect(),
        false => "unknown".to_string(),
    }
}

/// The revision of the package `aildb` in the text of `Cargo.lock`:
/// what follows the `#` of its `source`.
fn engine(lock: &str) -> String {
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() != "name = \"aildb\"" {
            continue;
        }
        for line in lines.by_ref() {
            if line.trim().is_empty() {
                break;
            }
            if let Some(source) = line.trim().strip_prefix("source = \"")
                && let Some((_, revision)) = source.trim_end_matches('"').rsplit_once('#')
            {
                return revision.to_string();
            }
        }
    }
    String::new()
}
