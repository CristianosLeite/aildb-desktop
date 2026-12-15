//! The variant chosen for a machine: what an `aildb` and an
//! `nvidia-smi` say, which here are scripts, and what is taken for
//! each.
#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use aildb_installer::detect::{self, Card, Device, Found};
use aildb_installer::payload::Payload;
use aildb_installer::system::Env;
use common::{CARD, PART, PROCESSOR, SMALL, aildb, payload_of};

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
            device("Vulkan0", "gpu", "A card", 4 << 30)
        ]
    );
    assert!(detect::check(top.path()).is_ok());

    // one that has the processor alone is no variant for a card
    script(&at, &aildb(&[PROCESSOR]));
    assert!(
        detect::check(top.path())
            .unwrap_err()
            .why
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

fn card(name: &str, memory: u64) -> Card {
    Card {
        name: name.to_string(),
        memory,
    }
}

#[test]
fn the_cards_of_nvidia() {
    let top = tempfile::tempdir().unwrap();
    let env = Env::of(&[("PATH", top.path())]);
    assert_eq!(detect::nvidia(&env), Vec::<Card>::new());
    // the name and the memory of each card, in MiB, and nothing else
    script(
        &top.path().join("nvidia-smi"),
        b"#!/bin/sh\n\
          [ \"$1\" = --query-gpu=name,memory.total ] || exit 2\n\
          [ \"$2\" = --format=csv,noheader,nounits ] || exit 2\n\
          echo 'NVIDIA GeForce RTX 3050 Laptop GPU, 4096'\n\
          echo 'NVIDIA GeForce MX110, 2048'\n\
          echo 'A card that says no memory, [N/A]'\n",
    );
    assert_eq!(
        detect::nvidia(&env),
        [
            card("NVIDIA GeForce RTX 3050 Laptop GPU", 4 << 30),
            card("NVIDIA GeForce MX110", 2 << 30),
            card("A card that says no memory", 0),
        ]
    );
    // a line that is no name and memory is of no card: a warning
    // before the answer is not a card that says no memory, which a
    // variant would be taken for
    script(
        &top.path().join("nvidia-smi"),
        b"#!/bin/sh\n\
          echo 'Warning: driver message'\n\
          echo 'NVIDIA GeForce MX110, 2048'\n\
          echo 'A card, much'\n\
          echo ', 4096'\n\
          echo\n",
    );
    let cards = detect::nvidia(&env);
    assert_eq!(cards, [card("NVIDIA GeForce MX110", 2 << 30)]);
    let all = ["cpu", "cuda"];
    let found = Found {
        offered: all.iter().map(|v| v.to_string()).collect(),
        vulkan: None,
        nvidia: cards,
    };
    assert_eq!(found.recommended().as_deref(), Some("cpu"));
    // and a warning alone is no card at all
    script(
        &top.path().join("nvidia-smi"),
        b"#!/bin/sh\necho 'Warning: driver message'\n",
    );
    assert_eq!(detect::nvidia(&env), Vec::<Card>::new());
    // a driver that does not answer has no card to give
    script(
        &top.path().join("nvidia-smi"),
        b"#!/bin/sh\necho 'NVIDIA-SMI has failed'\nexit 9\n",
    );
    assert_eq!(detect::nvidia(&env), Vec::<Card>::new());
    assert_eq!(detect::nvidia(&Env::default()), Vec::<Card>::new());
}

/// What is found of a machine: what its Vulkan lists and its cards of
/// NVIDIA, each with its memory in bytes.
fn found(offered: &[&str], vulkan: Option<&[&str]>, nvidia: &[(&str, u64)]) -> Found {
    let top = tempfile::tempdir().unwrap();
    let at = top.path().join("aildb");
    Found {
        offered: offered.iter().map(|v| v.to_string()).collect(),
        vulkan: vulkan.map(|lines| {
            script(&at, &aildb(lines));
            detect::devices(&at)
        }),
        nvidia: nvidia.iter().map(|(n, m)| card(n, *m)).collect(),
    }
}

/// What is taken, and which variants work, for what was found.
fn taken(
    offered: &[&str],
    vulkan: Option<&[&str]>,
    nvidia: &[(&str, u64)],
) -> (Option<String>, String) {
    let found = found(offered, vulkan, nvidia);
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
        taken(&all, Some(&[PROCESSOR, CARD]), &[("A card", 4 << 30)]),
        (some("cuda"), "cuda vulkan cpu".to_string())
    );
    // a card of another maker
    assert_eq!(
        taken(&all, Some(&[PROCESSOR, CARD]), &[]),
        (some("vulkan"), "vulkan cpu".to_string())
    );
    // a card of NVIDIA and an installer that has no CUDA
    assert_eq!(
        taken(
            &["cpu", "vulkan"],
            Some(&[PROCESSOR, CARD]),
            &[("A card", 4 << 30)]
        ),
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
    assert_eq!(
        taken(&[], None, &[("A card", 4 << 30)]),
        (None, String::new())
    );

    // why a variant does not work is said
    let found = Found {
        offered: vec!["vulkan".to_string(), "cuda".to_string()],
        vulkan: Some(Err("it does not start".to_string())),
        nvidia: Vec::new(),
    };
    let said: Vec<String> = found.choices().into_iter().map(|c| c.said).collect();
    assert_eq!(said, ["No card of NVIDIA was found", "it does not start"]);
}

#[test]
fn a_card_of_little_memory_is_offered_and_not_taken() {
    let all = ["cpu", "vulkan", "cuda"];
    let some = |v: &str| Some(v.to_string());
    const SAID: &str = "less than 4 GiB of memory";
    // a card of NVIDIA of 2 GiB: both variants for it work, and the
    // processor is taken
    let small = [("A small card", 2 << 30)];
    assert_eq!(
        taken(&all, Some(&[PROCESSOR, SMALL]), &small),
        (some("cpu"), "cuda vulkan cpu".to_string())
    );
    let said: Vec<String> = found(&all, Some(&[PROCESSOR, SMALL]), &small)
        .choices()
        .into_iter()
        .map(|c| c.said)
        .collect();
    assert_eq!(
        said,
        [
            format!("A small card ({SAID})"),
            format!("A small card ({SAID})"),
            "It works on every machine".to_string()
        ]
    );
    // one of another maker
    assert_eq!(
        taken(&all, Some(&[PROCESSOR, SMALL]), &[]),
        (some("cpu"), "vulkan cpu".to_string())
    );
    // one byte below the limit, and the limit itself
    assert!(!detect::enough(detect::CARD_MEMORY - 1));
    assert!(detect::enough(detect::CARD_MEMORY));
    assert_eq!(detect::CARD_MEMORY, 4294967296);
    // a small card beside one that is large enough: the large one is
    // what the variant is taken for, and the small one alone is said
    // to be small
    assert_eq!(
        taken(
            &all,
            Some(&[PROCESSOR, CARD]),
            &[("A small card", 2 << 30), ("A card", 4 << 30)]
        ),
        (some("cuda"), "cuda vulkan cpu".to_string())
    );
    let said = found(
        &["cuda"],
        None,
        &[("A small card", 2 << 30), ("A card", 4 << 30)],
    )
    .choices()
    .remove(0)
    .said;
    assert_eq!(said, format!("A small card ({SAID}), A card"));
    // the same of two cards that Vulkan lists, and beside a card
    // that does not say its memory
    let second = r#"{"name":"Vulkan1","kind":"gpu","backend":"Vulkan","description":"A card","memory":4294967296,"memory_free":0}"#;
    let silent = r#"{"name":"Vulkan1","kind":"gpu","backend":"Vulkan","description":"A silent card","memory":0,"memory_free":0}"#;
    let two = found(&all, Some(&[PROCESSOR, SMALL, second]), &[]);
    assert_eq!(two.recommended().as_deref(), Some("vulkan"));
    assert_eq!(
        two.choices()[1].said,
        format!("A small card ({SAID}), A card")
    );
    let two = found(
        &all,
        Some(&[PROCESSOR, SMALL, silent]),
        &[("A small card", 2 << 30), ("A silent card", 0)],
    );
    assert_eq!(two.recommended().as_deref(), Some("cuda"));
    let said: Vec<String> = two.choices().into_iter().take(2).map(|c| c.said).collect();
    let line = format!("A small card ({SAID}), A silent card");
    assert_eq!(said, [line.clone(), line]);
    // a small card of NVIDIA and a large one of another maker: the
    // line of CUDA says the memory of its card and not what is
    // taken, which is Vulkan and has its mark
    assert_eq!(
        taken(&all, Some(&[PROCESSOR, CARD]), &small),
        (some("vulkan"), "cuda vulkan cpu".to_string())
    );
    let said: Vec<(String, bool, String)> = found(&all, Some(&[PROCESSOR, CARD]), &small)
        .choices()
        .into_iter()
        .map(|c| (c.variant, c.recommended, c.said))
        .collect();
    let line =
        |variant: &str, taken: bool, said: &str| (variant.to_string(), taken, said.to_string());
    assert_eq!(
        said,
        [
            line("cuda", false, "A small card (less than 4 GiB of memory)"),
            line("vulkan", true, "A card"),
            line("cpu", false, "It works on every machine"),
        ]
    );
    assert!(said.iter().all(|(_, _, said)| !said.contains("is taken")));
    // a small card beside a part of the processor of more memory:
    // the line says of the small card alone that it is small, and
    // the processor is taken
    let part = r#"{"name":"Vulkan1","kind":"igpu","backend":"Vulkan","description":"A part of the processor","memory":8589934592,"memory_free":0}"#;
    let pair = found(&all, Some(&[PROCESSOR, SMALL, part]), &[]);
    assert_eq!(pair.recommended().as_deref(), Some("cpu"));
    assert_eq!(
        pair.choices()[1].said,
        format!("A small card ({SAID}), A part of the processor")
    );
    // and two small cards of NVIDIA, each
    let said = found(&["cuda"], None, &[("One", 2 << 30), ("Other", 1 << 30)])
        .choices()
        .remove(0)
        .said;
    assert_eq!(said, format!("One ({SAID}), Other ({SAID})"));
    // a card that does not say its memory is taken as before
    assert_eq!(
        taken(&all, None, &[("A card", 0)]),
        (some("cuda"), "cuda cpu".to_string())
    );
    let silent = r#"{"name":"Vulkan0","kind":"gpu","backend":"Vulkan","description":"A card","memory":0,"memory_free":0}"#;
    assert_eq!(
        taken(&all, Some(&[PROCESSOR, silent]), &[]),
        (some("vulkan"), "vulkan cpu".to_string())
    );
}
