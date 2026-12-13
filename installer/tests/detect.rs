//! The variant chosen for a machine: what an `aildb` and an
//! `nvidia-smi` say, which here are scripts, and what is taken for
//! each; and a variant for a card that has none to compute on, in
//! whose place the one of the processor is installed.
#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use aildb_installer::detect::{self, Device, Found};
use aildb_installer::install::{self, Asked};
use aildb_installer::payload::Payload;
use aildb_installer::system::{Env, Wanted};
use common::{CARD, PART, PROCESSOR, aildb, payload_of};

fn script(path: &Path, text: &[u8]) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn kept(dir: &Path, name: &str, bytes: &[u8]) -> Payload {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    Payload::File(path)
}

fn device(name: &str, kind: &str, description: &str, memory: u64) -> Device {
    Device {
        name: name.to_string(),
        kind: kind.to_string(),
        description: description.to_string(),
        memory,
    }
}

#[test]
fn the_devices_of_an_executable() {
    let top = tempfile::tempdir().unwrap();
    let at = top.path().join("aildb");
    script(&at, &aildb(&[PROCESSOR, CARD]));
    assert_eq!(
        detect::devices(&at).unwrap(),
        [
            device("CPU", "cpu", "A processor", 1024),
            device("Vulkan0", "gpu", "A card", 4096)
        ]
    );
    assert!(detect::check(top.path()).is_ok());

    // one that has the processor alone is no variant for a card
    script(&at, &aildb(&[PROCESSOR]));
    assert!(
        detect::check(top.path())
            .unwrap_err()
            .ends_with("lists no graphics card")
    );

    // one that fails says so with its first line, as one does that
    // finds no library of Vulkan
    script(
        &at,
        b"#!/bin/sh\necho 'libvulkan.so.1: cannot open' >&2\necho more >&2\nexit 127\n",
    );
    let why = detect::devices(&at).unwrap_err();
    assert!(why.ends_with(": libvulkan.so.1: cannot open"), "{why}");
    script(&at, b"#!/bin/sh\necho not json\n");
    assert!(
        detect::devices(&at)
            .unwrap_err()
            .ends_with("printed \"not json\"")
    );
    let why = detect::devices(&top.path().join("missing")).unwrap_err();
    assert!(why.contains("does not start"), "{why}");
}

#[test]
fn a_payload_tried_where_it_is() {
    let top = tempfile::tempdir().unwrap();
    let payload = kept(
        top.path(),
        "p.tar.gz",
        &payload_of(&aildb(&[PROCESSOR, PART])),
    );
    let found = detect::probe(&payload).unwrap().unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].kind, "igpu");
    // what was unpacked for it is gone
    let ours = format!("aildb-installer-{}-", std::process::id());
    let left = std::fs::read_dir(std::env::temp_dir())
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().starts_with(&ours));
    assert!(!left);
}

#[test]
fn the_cards_of_nvidia() {
    let top = tempfile::tempdir().unwrap();
    let env = Env::of(&[("PATH", top.path())]);
    assert_eq!(detect::nvidia(&env), Vec::<String>::new());
    script(
        &top.path().join("nvidia-smi"),
        b"#!/bin/sh\n[ \"$1\" = -L ] || exit 2\n\
          echo 'GPU 0: NVIDIA GeForce RTX 3050 Laptop GPU (UUID: GPU-4fd4)'\n\
          echo 'GPU 1: NVIDIA RTX A2000 (UUID: GPU-77aa)'\n",
    );
    assert_eq!(
        detect::nvidia(&env),
        ["NVIDIA GeForce RTX 3050 Laptop GPU", "NVIDIA RTX A2000"]
    );
    // a driver that does not answer has no card to give
    script(
        &top.path().join("nvidia-smi"),
        b"#!/bin/sh\necho 'NVIDIA-SMI has failed'\nexit 9\n",
    );
    assert_eq!(detect::nvidia(&env), Vec::<String>::new());
    assert_eq!(detect::nvidia(&Env::default()), Vec::<String>::new());
}

/// What is taken, and which variants work, for what was found.
fn taken(offered: &[&str], vulkan: Option<&[&str]>, nvidia: &[&str]) -> (Option<String>, String) {
    let top = tempfile::tempdir().unwrap();
    let at = top.path().join("aildb");
    let found = Found {
        offered: offered.iter().map(|v| v.to_string()).collect(),
        vulkan: vulkan.map(|lines| {
            script(&at, &aildb(lines));
            detect::devices(&at)
        }),
        nvidia: nvidia.iter().map(|c| c.to_string()).collect(),
    };
    let works: Vec<String> = found
        .choices()
        .into_iter()
        .filter(|c| c.works)
        .map(|c| c.variant)
        .collect();
    assert!(found.choices().iter().filter(|c| c.recommended).count() <= 1);
    (found.recommended(), works.join(" "))
}

#[test]
fn the_variant_that_is_taken() {
    let all = ["cpu", "vulkan", "cuda"];
    let some = |v: &str| Some(v.to_string());
    // a card of NVIDIA: CUDA before Vulkan
    assert_eq!(
        taken(&all, Some(&[PROCESSOR, CARD]), &["A card"]),
        (some("cuda"), "cuda vulkan cpu".to_string())
    );
    // a card of another maker
    assert_eq!(
        taken(&all, Some(&[PROCESSOR, CARD]), &[]),
        (some("vulkan"), "vulkan cpu".to_string())
    );
    // a card of NVIDIA and an installer that has no CUDA
    assert_eq!(
        taken(&["cpu", "vulkan"], Some(&[PROCESSOR, CARD]), &["A card"]),
        (some("vulkan"), "vulkan cpu".to_string())
    );
    // a card that is a part of the processor is offered, not taken
    assert_eq!(
        taken(&all, Some(&[PROCESSOR, PART]), &[]),
        (some("cpu"), "vulkan cpu".to_string())
    );
    // no card, and a Vulkan that was not tried
    assert_eq!(
        taken(&all, Some(&[PROCESSOR]), &[]),
        (some("cpu"), "cpu".to_string())
    );
    assert_eq!(taken(&all, None, &[]), (some("cpu"), "cpu".to_string()));
    // macOS has the one variant
    assert_eq!(
        taken(&["metal"], None, &[]),
        (some("metal"), "metal".to_string())
    );
    // an installer that carries nothing
    assert_eq!(taken(&[], None, &["A card"]), (None, String::new()));

    // why a variant does not work is said
    let found = Found {
        offered: vec!["vulkan".to_string(), "cuda".to_string()],
        vulkan: Some(Err("it does not start".to_string())),
        nvidia: Vec::new(),
    };
    let said: Vec<String> = found.choices().into_iter().map(|c| c.said).collect();
    assert_eq!(said, ["No card of NVIDIA was found", "it does not start"]);
}

fn asked(top: &Path, variant: &str, aildb_of_it: &[u8], fallback: bool) -> (Env, Asked, PathBuf) {
    let home = top.join("home");
    fs::create_dir_all(&home).unwrap();
    let env = Env::of(&[("HOME", &home)]);
    let asked = Asked {
        variant: variant.to_string(),
        payload: kept(top, "card.tar.gz", &payload_of(aildb_of_it)),
        dir: Some(home.join("aildb")),
        wanted: Wanted {
            path: false,
            shortcut: false,
            replace: false,
        },
        uninstaller: None,
        model: None,
        settings: None,
        stop: Default::default(),
        agreed: aildb_installer::licences::Agreed::ALL,
        mcp: None,
        fallback: fallback.then(|| kept(top, "cpu.tar.gz", &payload_of(&aildb(&[PROCESSOR])))),
    };
    (env, asked, home.join("aildb"))
}

#[cfg(target_os = "linux")]
#[test]
fn a_variant_that_has_no_card_here() {
    // it lists a card: it stays
    let top = tempfile::tempdir().unwrap();
    let (env, a, files) = asked(top.path(), "vulkan", &aildb(&[PROCESSOR, CARD]), true);
    let mut said = Vec::new();
    let done = install::install(&env, &a, &mut |s| common::part(&mut said, s)).unwrap();
    assert_eq!(done.manifest.variant, "vulkan");
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(
        said.last().unwrap(),
        "Asking the installed aildb for its devices"
    );
    assert_eq!(
        fs::read(files.join("aildb")).unwrap(),
        aildb(&[PROCESSOR, CARD])
    );

    // it does not start: the one of the processor is there in its
    // place, and the manifest and a note say so
    let top = tempfile::tempdir().unwrap();
    let fails = b"#!/bin/sh\necho 'no libvulkan.so.1' >&2\nexit 127\n";
    let (env, a, files) = asked(top.path(), "vulkan", fails, true);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.manifest.variant, "cpu");
    assert_eq!(done.notes.len(), 1);
    assert!(
        done.notes[0].starts_with(
            "the variant vulkan does not compute on a card here, and the one of the processor was installed: "
        ) && done.notes[0].ends_with(": no libvulkan.so.1"),
        "{:?}",
        done.notes
    );
    assert_eq!(fs::read(files.join("aildb")).unwrap(), aildb(&[PROCESSOR]));
    assert!(
        install::uninstall(&env, a.dir.as_deref())
            .unwrap()
            .is_empty()
    );
    assert_eq!(common::tree(&top.path().join("home")), []);

    // with no payload of the processor it stays, and the note says
    // what it is
    let top = tempfile::tempdir().unwrap();
    let (env, a, _) = asked(top.path(), "cuda", &aildb(&[PROCESSOR]), false);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.manifest.variant, "cuda");
    assert!(done.notes[0].starts_with("the variant cuda does not compute on a card here: "));

    // the variant of the processor is asked nothing
    let top = tempfile::tempdir().unwrap();
    let (env, a, _) = asked(top.path(), "cpu", b"#!/bin/sh\nexit 1\n", false);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
}
