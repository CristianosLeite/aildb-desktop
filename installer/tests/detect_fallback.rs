//! A variant for a card that has none to compute on, in whose place
//! the one of the processor is installed.
#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use aildb_installer::fetch::Remote;
use aildb_installer::install::{self, Asked, Said};
use aildb_installer::manifest::Manifest;
use aildb_installer::model::{self, Model};
use aildb_installer::payload::Payload;
use aildb_installer::system::{Env, Wanted};
use common::{Answer, CARD, PROCESSOR, aildb, payload_of, serve, sha256};

fn kept(dir: &Path, name: &str, bytes: &[u8]) -> Payload {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    Payload::File(path)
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
        processor_model: None,
        settings: None,
        speech: None,
        processor_speech: None,
        drop_old_models: false,
        stop: Default::default(),
        agreed: aildb_installer::licences::Agreed::ALL,
        mcp: None,
        fallback: fallback.then(|| kept(top, "cpu.tar.gz", &payload_of(&aildb(&[PROCESSOR])))),
    };
    (env, asked, home.join("aildb"))
}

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

/// A variant that has no card here, over an installation that was
/// there: the one that was there stays until another is written
/// whole, also when the one of the processor cannot be.
#[test]
fn what_was_installed_stays_until_a_variant_is_chosen_and_written() {
    let top = tempfile::tempdir().unwrap();
    let home = top.path().join("home");
    let (env, first, files) = asked(top.path(), "cpu", &aildb(&[PROCESSOR]), false);
    install::install(&env, &first, &mut |_| {}).unwrap();
    let before = common::tree(&home);

    // no card, and a payload of the processor that is no archive
    let none = top.path().join("next");
    let (_, mut next, _) = asked(&none, "vulkan", &aildb(&[PROCESSOR]), true);
    next.dir = first.dir.clone();
    next.fallback = Some(kept(&none, "cpu.tar.gz", b"no archive"));
    let mut said = Vec::new();
    let failed = install::install(&env, &next, &mut |s| common::part(&mut said, s));
    assert!(failed.is_err());
    assert!(said.contains(&"Asking the installed aildb for its devices".to_string()));
    assert!(!said.contains(&"Removing the installation that was there".to_string()));
    assert_eq!(common::tree(&home), before);
    let manifest = Manifest::load(&files.join(Manifest::NAME)).unwrap();
    assert_eq!(manifest.variant, "cpu");

    // the variant is asked before the other installation goes: one
    // that is ended while it is asked leaves the other to be put back
    let (_, mut next, _) = asked(&none, "vulkan", &aildb(&[PROCESSOR, CARD]), true);
    next.dir = first.dir.clone();
    let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        install::install(&env, &next, &mut |said| {
            if said == Said::Part("Asking the installed aildb for its devices") {
                std::panic::resume_unwind(Box::new(()));
            }
        })
    }));
    assert!(ended.is_err());
    assert_ne!(common::tree(&home), before);
    let (found, left) = Manifest::open(&files.join(Manifest::NAME)).unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(found.variant, "cpu");
    assert_eq!(common::tree(&home), before);

    // with a payload of the processor that is whole, that one is
    // installed over what was there
    let (_, mut next, _) = asked(&none, "vulkan", &aildb(&[PROCESSOR]), true);
    next.dir = first.dir.clone();
    let done = install::install(&env, &next, &mut |_| {}).unwrap();
    assert_eq!(done.manifest.variant, "cpu");
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        install::uninstall(&env, first.dir.as_deref())
            .unwrap()
            .is_empty()
    );
    assert_eq!(common::tree(&home), []);
}

/// A variant that does not start, with no payload of the processor
/// to install in its place, as an installer that carries one variant
/// alone has none: the installation fails, and what was installed
/// stays.
#[test]
fn a_variant_that_does_not_start_and_nothing_to_install_in_its_place() {
    let top = tempfile::tempdir().unwrap();
    let home = top.path().join("home");
    let (env, first, files) = asked(top.path(), "cpu", &aildb(&[PROCESSOR]), false);
    install::install(&env, &first, &mut |_| {}).unwrap();
    let before = common::tree(&home);

    let fails = b"#!/bin/sh\necho 'no libvulkan.so.1' >&2\nexit 127\n";
    let none = top.path().join("next");
    let (_, mut next, _) = asked(&none, "metal", fails, false);
    next.dir = first.dir.clone();
    match install::install(&env, &next, &mut |_| {}) {
        Err(aildb::error::Error::Invalid(text)) => {
            assert!(
                text.starts_with("the variant metal does not start here")
                    && text.ends_with(": no libvulkan.so.1"),
                "{text}"
            );
        }
        other => panic!("{:?}", other.map(|done| done.notes)),
    }
    assert_eq!(common::tree(&home), before);
    assert_eq!(fs::read(files.join("aildb")).unwrap(), aildb(&[PROCESSOR]));

    // and where nothing was installed, nothing is
    assert!(
        install::uninstall(&env, first.dir.as_deref())
            .unwrap()
            .is_empty()
    );
    assert!(install::install(&env, &next, &mut |_| {}).is_err());
    assert_eq!(common::tree(&home), []);
}

/// The directory that is locked is the one that is written to the
/// end: a link that named it and leads elsewhere by the time the
/// variant of the processor is written changes nothing.
#[test]
fn the_directory_is_the_one_that_was_locked() {
    let top = tempfile::tempdir().unwrap();
    let home = top.path().join("home");
    let (env, mut first, _) = asked(top.path(), "cpu", &aildb(&[PROCESSOR]), false);
    fs::create_dir_all(home.join("a")).unwrap();
    fs::create_dir_all(home.join("b")).unwrap();
    std::os::unix::fs::symlink("a", home.join("alias")).unwrap();
    first.dir = Some(home.join("alias/aildb"));
    install::install(&env, &first, &mut |_| {}).unwrap();
    assert!(home.join("a/aildb/aildb").is_file());

    let none = top.path().join("next");
    let (_, mut next, _) = asked(&none, "vulkan", &aildb(&[PROCESSOR]), true);
    next.dir = first.dir.clone();
    let alias = home.join("alias");
    let done = install::install(&env, &next, &mut |said| {
        if said == Said::Part("Asking the installed aildb for its devices") {
            fs::remove_file(&alias).unwrap();
            std::os::unix::fs::symlink("b", &alias).unwrap();
        }
    })
    .unwrap();
    assert_eq!(done.manifest.variant, "cpu");
    assert_eq!(done.places.files, home.join("a/aildb"));
    assert_eq!(common::tree(&home.join("b")), []);
    assert!(!home.join("a/.aildb.lock").exists());
    let dir = home.join("a/aildb");
    assert!(install::uninstall(&env, Some(&dir)).unwrap().is_empty());
    assert_eq!(common::tree(&home.join("a")), []);
}

/// A model that a server of the test gives, with its requests.
fn served(
    of: model::Offered,
    body: &[u8],
) -> (Model, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let (url, requests, _) = serve(body.to_vec(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(body),
        bytes: body.len() as u64,
    };
    (Model::Fetch(model::Offered { remote, ..of }), requests)
}

fn settings(at: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(at).unwrap()).unwrap()
}

const OF_CARD: &[u8] = b"the model for a card, as far as a test goes";
const OF_PROCESSOR: &[u8] = b"the model for the processor, as far as a test goes";

#[test]
fn the_model_is_the_one_of_the_variant_that_stays() {
    let fails = b"#!/bin/sh\necho 'no libvulkan.so.1' >&2\nexit 127\n";

    // the variant for a card does not start, and the one of the
    // processor is installed: the model is the one of the processor,
    // by its file, its name and its prefixes, and the server of the
    // other is not asked
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, files) = asked(top.path(), "vulkan", fails, true);
    let (of_card, card_requests) = served(model::qwen3(), OF_CARD);
    let (of_processor, processor_requests) = served(model::nomic(), OF_PROCESSOR);
    let at = top.path().join("home/.config/aildb/gui.json");
    a.model = Some(of_card.clone());
    a.processor_model = Some(of_processor.clone());
    a.settings = Some(at.clone());
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.manifest.variant, "cpu");
    assert_eq!(
        Manifest::load(&files.join(Manifest::NAME)).unwrap().variant,
        "cpu"
    );
    assert_eq!(done.notes.len(), 2, "{:?}", done.notes);
    assert_eq!(
        done.notes[1],
        "the model Qwen3-Embedding-0.6B is the one for a card, and nomic-embed-text v1.5 was chosen in its place"
    );
    let models = &done.places.models;
    let file = model::place(models, model::FILE, &sha256(OF_PROCESSOR));
    assert_eq!(fs::read(&file).unwrap(), OF_PROCESSOR);
    assert!(!model::place(models, model::CARD_FILE, &sha256(OF_CARD)).exists());
    assert_eq!(card_requests.lock().unwrap().len(), 0);
    assert_eq!(processor_requests.lock().unwrap().len(), 1);
    assert_eq!(
        settings(&at),
        serde_json::json!({
            "model": {
                "file": file.to_str().unwrap(),
                "document_prefix": model::DOCUMENT_PREFIX,
                "query_prefix": model::QUERY_PREFIX,
                "name": "nomic-embed-text v1.5",
                "card": false,
            },
        })
    );

    // an installer that was given no model for the processor fetches
    // none, and says so: the window asks for one
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, _) = asked(top.path(), "vulkan", fails, true);
    let (of_card, card_requests) = served(model::qwen3(), OF_CARD);
    let at = top.path().join("home/.config/aildb/gui.json");
    a.model = Some(of_card);
    a.settings = Some(at.clone());
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.manifest.variant, "cpu");
    assert_eq!(
        done.notes[1],
        "the model Qwen3-Embedding-0.6B is the one for a card and was not fetched: one is chosen in the window"
    );
    assert_eq!(card_requests.lock().unwrap().len(), 0);
    assert!(!model::place(&done.places.models, model::CARD_FILE, &sha256(OF_CARD)).exists());
    assert!(!at.exists());

    // a file that was chosen is the model whatever the variant
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, _) = asked(top.path(), "vulkan", fails, true);
    let chosen = top.path().join("chosen.gguf");
    fs::write(&chosen, b"no model at all").unwrap();
    let at = top.path().join("home/.config/aildb/gui.json");
    a.model = Some(Model::File(chosen.clone()));
    a.processor_model = Some(of_processor);
    a.settings = Some(at.clone());
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.manifest.variant, "cpu");
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert_eq!(settings(&at)["model"]["file"], chosen.to_str().unwrap());
    assert_eq!(processor_requests.lock().unwrap().len(), 1);

    // and a variant that computes on a card has the model of a card
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, _) = asked(top.path(), "vulkan", &aildb(&[PROCESSOR, CARD]), true);
    let (of_card, card_requests) = served(model::qwen3(), OF_CARD);
    let at = top.path().join("home/.config/aildb/gui.json");
    a.model = Some(of_card);
    a.processor_model = Some(Model::Fetch(model::Offered {
        remote: Remote {
            url: "http://127.0.0.1:1/model".to_string(),
            ..model::remote()
        },
        ..model::nomic()
    }));
    a.settings = Some(at.clone());
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.manifest.variant, "vulkan");
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(
        fs::read(model::place(
            &done.places.models,
            model::CARD_FILE,
            &sha256(OF_CARD)
        ))
        .unwrap(),
        OF_CARD
    );
    assert_eq!(card_requests.lock().unwrap().len(), 1);
    let named = settings(&at);
    assert_eq!(named["model"]["name"], "Qwen3-Embedding-0.6B");
    assert_eq!(named["model"]["card"], true);
    assert_eq!(named["model"]["query_prefix"], model::CARD_QUERY_PREFIX);
    assert_eq!(named["model"]["document_prefix"], "");
}

#[test]
fn the_model_in_the_place_of_another_is_said_before_it_is_there() {
    let fails = b"#!/bin/sh\necho 'no libvulkan.so.1' >&2\nexit 127\n";
    let chosen = "the model Qwen3-Embedding-0.6B is the one for a card, and nomic-embed-text v1.5 was chosen in its place";

    // a file that is not the model is where the model goes: the note
    // says which model was chosen, and the next that it is not there
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, _) = asked(top.path(), "vulkan", fails, true);
    let (of_card, _) = served(model::qwen3(), OF_CARD);
    let (of_processor, processor_requests) = served(model::nomic(), OF_PROCESSOR);
    let at = top.path().join("home/.config/aildb/gui.json");
    a.model = Some(of_card.clone());
    a.processor_model = Some(of_processor.clone());
    a.settings = Some(at.clone());
    let models = top.path().join("home/aildb/models");
    let there = model::place(&models, model::FILE, &sha256(OF_PROCESSOR));
    fs::create_dir_all(there.parent().unwrap()).unwrap();
    fs::write(&there, b"of someone else").unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.places.models, models);
    assert_eq!(done.notes.len(), 3, "{:?}", done.notes);
    assert_eq!(done.notes[1], chosen);
    assert!(
        done.notes[2].starts_with("the model was not installed, and one is chosen in the window: "),
        "{}",
        done.notes[2]
    );
    assert!(
        !done.notes.iter().any(|n| n.contains("was fetched")),
        "{:?}",
        done.notes
    );
    assert_eq!(fs::read(&there).unwrap(), b"of someone else");
    assert_eq!(processor_requests.lock().unwrap().len(), 0);
    assert!(!at.exists());

    // a server that has no such file: the same two notes
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, _) = asked(top.path(), "vulkan", fails, true);
    let (url, requests, _) = serve(OF_PROCESSOR.to_vec(), Answer::Missing);
    a.model = Some(of_card.clone());
    a.processor_model = Some(Model::Fetch(model::Offered {
        remote: Remote {
            url,
            sha256: sha256(OF_PROCESSOR),
            bytes: OF_PROCESSOR.len() as u64,
        },
        ..model::nomic()
    }));
    let at = top.path().join("home/.config/aildb/gui.json");
    a.settings = Some(at.clone());
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 3, "{:?}", done.notes);
    assert_eq!(done.notes[1], chosen);
    assert!(done.notes[2].starts_with("the model was not installed"));
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert!(!at.exists());

    // the model is there already, with its bytes: it is the model,
    // no server is asked, and the note does not say that it was
    // fetched
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, _) = asked(top.path(), "vulkan", fails, true);
    let (of_processor, processor_requests) = served(model::nomic(), OF_PROCESSOR);
    a.model = Some(of_card);
    a.processor_model = Some(of_processor);
    let at = top.path().join("home/.config/aildb/gui.json");
    a.settings = Some(at.clone());
    let models = top.path().join("home/aildb/models");
    fs::create_dir_all(&models).unwrap();
    fs::write(models.join(model::FILE), OF_PROCESSOR).unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 2, "{:?}", done.notes);
    assert_eq!(done.notes[1], chosen);
    assert_eq!(processor_requests.lock().unwrap().len(), 0);
    assert_eq!(settings(&at)["model"]["name"], "nomic-embed-text v1.5");
    assert_eq!(
        settings(&at)["model"]["file"],
        models.join(model::FILE).to_str().unwrap()
    );
}
