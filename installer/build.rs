//! What the build puts into the installer.
//!
//! The payloads: each file `<variant>.tar.gz` of the directory
//! `AILDB_PAYLOAD_DIR`. Without the variable it carries none, as in a
//! test, and a payload is then named by `--payload`.
//!
//! The file THIRD-PARTY: every crate that is compiled into the
//! executables an installation has, with its licence and the licence
//! files of its sources, as `cargo metadata` lists them for the
//! `Cargo.lock` of the build. It is written here so that it is never
//! written by hand; `src/licences.rs` says how it is read.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value as Json;

/// The variants an installer can carry; the others are fetched.
const CARRIED: [&str; 3] = ["cpu", "vulkan", "metal"];

/// The packages whose executables are installed, or do the
/// installing.
const ROOTS: [&str; 2] = ["aildb-desktop", "aildb-installer"];

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    std::fs::write(out.join("carried.rs"), carried())
        .expect("the directory of the build is written");
    std::fs::write(out.join("THIRD-PARTY"), third_party())
        .expect("the directory of the build is written");
}

fn carried() -> String {
    println!("cargo:rerun-if-env-changed=AILDB_PAYLOAD_DIR");
    // what `payload::cuda` and `licences::cuda` are compiled with
    for name in [
        "AILDB_CUDA_URL",
        "AILDB_CUDA_SHA256",
        "AILDB_CUDA_BYTES",
        "AILDB_CUDA_LICENCE",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let mut source = String::from("pub static CARRIED: &[(&str, &[u8])] = &[\n");
    if let Some(dir) = std::env::var_os("AILDB_PAYLOAD_DIR").filter(|d| !d.is_empty()) {
        let dir = PathBuf::from(dir);
        for variant in CARRIED {
            let file = dir.join(format!("{variant}.tar.gz"));
            println!("cargo:rerun-if-changed={}", file.display());
            if let Ok(file) = file.canonicalize() {
                // a path is written as a string of Rust, with its
                // quotes and its backslashes escaped
                let _ = writeln!(source, "    ({variant:?}, include_bytes!({file:?})),");
            }
        }
    }
    source.push_str("];\n");
    // the licence of the libraries of CUDA, where the build names
    // the file of the toolkit that has it
    let licence = std::env::var_os("AILDB_CUDA_LICENCE")
        .filter(|f| !f.is_empty())
        .and_then(|f| PathBuf::from(f).canonicalize().ok());
    match licence {
        Some(file) => {
            println!("cargo:rerun-if-changed={}", file.display());
            let _ = writeln!(
                source,
                "pub static CUDA_LICENCE: Option<&str> = Some(include_str!({file:?}));"
            );
        }
        None => source.push_str("pub static CUDA_LICENCE: Option<&str> = None;\n"),
    }
    source
}

/// The licence files at the top of the sources of a crate, by their
/// names.
fn licence_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_uppercase())
                .unwrap_or_default();
            [
                "LICENSE",
                "LICENCE",
                "COPYING",
                "NOTICE",
                "UNLICENSE",
                "COPYRIGHT",
            ]
            .iter()
            .any(|start| name.starts_with(start))
        })
        .collect();
    files.sort();
    files
}

fn third_party() -> String {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let top = manifest
        .parent()
        .expect("the installer is in the workspace");
    println!(
        "cargo:rerun-if-changed={}",
        top.join("Cargo.lock").display()
    );
    let cargo = std::env::var_os("CARGO").expect("cargo sets CARGO");
    let target = std::env::var("TARGET").expect("cargo sets TARGET");
    // without the network where the crates are there already, as on
    // a machine that builds and tests; a build that begins with
    // nothing has only the crates of its own system, and the list
    // is of the sources of them all
    let metadata = |offline: bool| {
        Command::new(&cargo)
            .args(["metadata", "--format-version", "1", "--locked"])
            .args(offline.then_some("--offline"))
            .args(["--filter-platform", &target])
            .current_dir(top)
            .output()
            .expect("cargo metadata is run")
    };
    let mut ran = metadata(true);
    if !ran.status.success() {
        ran = metadata(false);
    }
    assert!(
        ran.status.success(),
        "cargo metadata: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let meta: Json = serde_json::from_slice(&ran.stdout).expect("cargo metadata prints JSON");
    let packages: HashMap<&str, &Json> = meta["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .filter_map(|p| Some((p["id"].as_str()?, p)))
        .collect();
    let nodes: HashMap<&str, &Json> = meta["resolve"]["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .filter_map(|n| Some((n["id"].as_str()?, n)))
        .collect();
    // what is compiled into an executable: the roots and what they
    // depend on as a library, for the system that is built for; what
    // only a test or a build script uses is in none
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut next: Vec<&str> = packages
        .iter()
        .filter(|(_, p)| ROOTS.contains(&p["name"].as_str().unwrap_or("")))
        .map(|(id, _)| *id)
        .collect();
    while let Some(id) = next.pop() {
        if !seen.insert(id) {
            continue;
        }
        for dep in nodes[id]["deps"].as_array().into_iter().flatten() {
            let linked = dep["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|k| k["kind"].is_null());
            if let (true, Some(to)) = (linked, dep["pkg"].as_str()) {
                next.push(to);
            }
        }
    }
    // (name, version) -> (licence, where it is from, its texts)
    let mut crates: BTreeMap<(String, String), (String, String, Vec<usize>)> = BTreeMap::new();
    let mut texts: Vec<(String, String)> = Vec::new();
    let mut known: HashMap<String, usize> = HashMap::new();
    for id in seen {
        let p = packages[id];
        let text = |name: &str| p[name].as_str().unwrap_or("").to_string();
        let dir = Path::new(p["manifest_path"].as_str().expect("a manifest"))
            .parent()
            .expect("a manifest is in a directory")
            .to_path_buf();
        let mut files = licence_files(&dir);
        if let Some(file) = p["license_file"].as_str() {
            let file = dir.join(file);
            if !files.contains(&file) {
                files.push(file);
            }
        }
        if text("name") == "llama-cpp-sys-2" {
            // llama.cpp, which that crate carries and compiles, and
            // what llama.cpp carries with a licence of its own
            files.push(dir.join("llama.cpp").join("LICENSE"));
            let vendor = dir.join("llama.cpp").join("vendor");
            for inner in std::fs::read_dir(vendor).into_iter().flatten().flatten() {
                files.extend(licence_files(&inner.path()));
            }
        }
        let mut ids = Vec::new();
        for file in files {
            let Ok(body) = std::fs::read_to_string(&file) else {
                continue;
            };
            let body = body.replace("\r\n", "\n").trim_end().to_string();
            let label = file
                .strip_prefix(&dir)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/");
            let at = *known.entry(body.clone()).or_insert_with(|| {
                texts.push((label, body));
                texts.len()
            });
            if !ids.contains(&at) {
                ids.push(at);
            }
        }
        let from = match text("repository") {
            r if r.is_empty() => text("homepage"),
            r => r,
        };
        crates.insert(
            (text("name"), text("version")),
            (text("license"), from, ids),
        );
    }
    let mut all = String::from(
        "Third-party code in the executables of aildb\n\
         \n\
         The executables aildb, aildb-desktop and aildb-installer have in them the\n\
         code of the crates below, each under its own licence, and of the Rust\n\
         standard library (MIT OR Apache-2.0, https://github.com/rust-lang/rust).\n\
         This file is written when the installer is built, from the Cargo.lock of\n\
         that build: for each crate its licence as its manifest says it, where it\n\
         is from, and the numbers of the licence files of its sources, whose texts\n\
         follow the list. A crate with no number has no such file in its sources.\n\
         llama.cpp is compiled from the sources that llama-cpp-sys-2 carries, and\n\
         its licence files are among those of that crate.\n\n",
    );
    for ((name, version), (licence, from, ids)) in &crates {
        let ids: Vec<String> = ids.iter().map(usize::to_string).collect();
        let _ = writeln!(all, "==== crate {name} {version}");
        let _ = writeln!(all, "licence: {licence}");
        let _ = writeln!(all, "source: {from}");
        let _ = writeln!(all, "texts: {}", ids.join(" "));
    }
    for (number, (label, body)) in texts.iter().enumerate() {
        let _ = writeln!(all, "\n==== text {} {label}\n{body}", number + 1);
    }
    all
}
