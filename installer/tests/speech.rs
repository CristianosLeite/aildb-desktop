//! The model of speech of an installation: fetched beside the model,
//! kept and listed as the files of a model are, named in the
//! settings of the window with the model, and taken away with the
//! rest. An installation is whole without it.
#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use aildb_installer::fetch::Remote;
use aildb_installer::install::{self, Asked, Said};
use aildb_installer::licences::Agreed;
use aildb_installer::manifest::{Entry, Manifest};
use aildb_installer::model::{self, Model, Offered};
use aildb_installer::payload::Payload;
use aildb_installer::system::{Env, Wanted};
use common::{Answer, CARD, PROCESSOR, aildb, payload, payload_of, serve, sha256};

const MODEL: &[u8] = b"a model of GGUF, as far as a test goes";
const SPEECH: &[u8] = b"a model of speech for the processor";
const SPEECH_CARD: &[u8] = b"a model of speech for a graphics card";

fn settings(at: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(at).unwrap()).unwrap()
}

/// A file on a server of the test, and the answer of that server.
fn served(body: &[u8]) -> (Remote, std::sync::Arc<std::sync::Mutex<Answer>>) {
    let (url, _, answer) = serve(body.to_vec(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(body),
        bytes: body.len() as u64,
    };
    (remote, answer)
}

fn speech(body: &[u8]) -> Offered {
    Offered {
        remote: served(body).0,
        ..model::speech()
    }
}

fn asked(top: &Path, model: Option<Model>, speech: Option<Offered>) -> (Env, Asked, PathBuf) {
    let home = top.join("home");
    fs::create_dir_all(&home).unwrap();
    fs::write(top.join("p.tar.gz"), payload()).unwrap();
    let asked = Asked {
        variant: "cpu".to_string(),
        payload: Payload::File(top.join("p.tar.gz")),
        dir: None,
        wanted: Wanted {
            path: false,
            shortcut: false,
            replace: false,
        },
        uninstaller: None,
        fallback: None,
        model,
        processor_model: None,
        speech,
        processor_speech: None,
        settings: Some(home.join(".config/aildb/gui.json")),
        drop_old_models: false,
        stop: Default::default(),
        agreed: Agreed::ALL,
        mcp: None,
    };
    (Env::of(&[("HOME", &home)]), asked, home)
}

fn texts() -> Model {
    Model::Fetch(Offered {
        remote: served(MODEL).0,
        ..model::nomic()
    })
}

#[test]
fn a_model_of_speech_fetched_beside_the_model() {
    let top = tempfile::tempdir().unwrap();
    let (env, a, home) = asked(top.path(), Some(texts()), Some(speech(SPEECH)));
    let mut said = Vec::new();
    let done = install::install(&env, &a, &mut |s| said.push(s)).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());

    // after the model, each said before it is fetched
    let parts: Vec<&str> = said
        .iter()
        .filter_map(|s| match s {
            Said::Part(part) => Some(*part),
            _ => None,
        })
        .collect();
    let at = |part: &str| parts.iter().position(|p| *p == part).unwrap();
    assert!(at("Fetching the model") < at(install::NAMING));
    assert!(at(install::NAMING) < at("Fetching the model of speech"));
    assert!(at("Fetching the model of speech") < at(install::NAMING_SPEECH));
    assert!(said.contains(&Said::Model {
        name: "Whisper small".to_string(),
        size: "less than 1 MB".to_string()
    }));

    // under the name of its revision, as its authors name it, and
    // listed with its sum
    let models = home.join(".local/share/aildb/models");
    let file = model::place(&models, model::SPEECH_FILE, &sha256(SPEECH));
    assert_eq!(
        file,
        models.join(&sha256(SPEECH)[..12]).join("ggml-small.bin")
    );
    assert_eq!(fs::read(&file).unwrap(), SPEECH);
    let manifest = Manifest::load(&done.places.files.join(Manifest::NAME)).unwrap();
    assert!(manifest.entries.contains(&Entry::Kept(file.clone())));
    assert!(
        manifest
            .agreed
            .contains(&"the licence of the model of speech".to_string())
    );

    // the settings keep it with the model, which the Index view
    // offers of a new index
    let named = settings(a.settings.as_ref().unwrap());
    assert_eq!(named["model"]["speech_model"], file.to_str().unwrap());
    assert_eq!(named["model"]["name"], "nomic-embed-text v1.5");

    // an installation over it that fetches none keeps the file and
    // its name in the settings, whatever model it names
    let (_, again, _) = asked(top.path(), Some(texts()), None);
    let done = install::install(&env, &again, &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(
        settings(a.settings.as_ref().unwrap())["model"]["speech_model"],
        file.to_str().unwrap()
    );
    assert!(file.is_file());
    // and one that fetches it again fetches nothing
    let mut said = Vec::new();
    install::install(&env, &a, &mut |s| said.push(s)).unwrap();
    assert!(said.contains(&Said::There {
        name: "Whisper small".to_string()
    }));
    assert!(!said.contains(&Said::Part("Fetching the model of speech")));

    // a removal takes it away with the rest
    let left = install::uninstall(&env, None).unwrap();
    assert_eq!(left, Vec::<String>::new());
    assert!(!file.exists() && !models.exists());
}

#[test]
fn nothing_is_fetched_before_its_licence_is_agreed_to() {
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, home) = asked(top.path(), Some(texts()), Some(speech(SPEECH)));
    a.agreed.speech = false;
    let e = install::install(&env, &a, &mut |_| {}).unwrap_err();
    assert_eq!(
        e.to_string(),
        "nothing is installed before these are agreed to: the licence of the model of speech"
    );
    assert!(!home.join(".local/share/aildb").exists());
    // and it is not asked of an installation that fetches none
    a.speech = None;
    install::install(&env, &a, &mut |_| {}).unwrap();
}

#[test]
fn a_model_of_speech_that_is_not_fetched_is_a_note() {
    let top = tempfile::tempdir().unwrap();
    // its server has no such file: the installation is whole, with
    // its model, and says so
    let (remote, answer) = served(SPEECH);
    *answer.lock().unwrap() = Answer::Missing;
    let offered = Offered {
        remote,
        ..model::speech()
    };
    let (env, a, home) = asked(top.path(), Some(texts()), Some(offered));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].starts_with(
            "the model of speech was not installed, and one is named in the Index view of the \
             window: "
        ),
        "{}",
        done.notes[0]
    );
    let named = settings(a.settings.as_ref().unwrap());
    assert!(named["model"]["file"].is_string());
    assert!(named["model"]["speech_model"].is_null());
    assert!(home.join(".local/share/aildb/aildb").is_file());

    // without a model the settings have no place for it: the file is
    // fetched and listed, and the note says where it is
    let top = tempfile::tempdir().unwrap();
    let (env, a, home) = asked(top.path(), None, Some(speech(SPEECH)));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    let file = model::place(
        &home.join(".local/share/aildb/models"),
        model::SPEECH_FILE,
        &sha256(SPEECH),
    );
    assert_eq!(
        done.notes,
        [format!(
            "the model of speech was not installed, and one is named in the Index view of the \
             window: the settings name no model that it is kept with: it is {}",
            file.display()
        )]
    );
    assert_eq!(fs::read(&file).unwrap(), SPEECH);
    let manifest = Manifest::load(&done.places.files.join(Manifest::NAME)).unwrap();
    assert!(manifest.entries.contains(&Entry::Kept(file)));
}

#[test]
fn the_model_of_speech_of_a_card_is_not_fetched_for_the_processor() {
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, home) = asked(
        top.path(),
        Some(texts()),
        Some(Offered {
            remote: served(SPEECH_CARD).0,
            ..model::speech_card()
        }),
    );
    // a variant for a card whose aildb lists the processor alone
    fs::write(
        top.path().join("v.tar.gz"),
        payload_of(&aildb(&[PROCESSOR])),
    )
    .unwrap();
    a.variant = "vulkan".to_string();
    a.payload = Payload::File(top.path().join("v.tar.gz"));
    a.processor_speech = Some(speech(SPEECH));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(
        done.notes.contains(
            &"the model of speech Whisper large-v3-turbo is the one for a card, and Whisper \
              small was chosen in its place"
                .to_string()
        ),
        "{:?}",
        done.notes
    );
    let models = home.join(".local/share/aildb/models");
    let small = model::place(&models, model::SPEECH_FILE, &sha256(SPEECH));
    assert_eq!(
        settings(a.settings.as_ref().unwrap())["model"]["speech_model"],
        small.to_str().unwrap()
    );
    assert!(!model::place(&models, model::SPEECH_CARD_FILE, &sha256(SPEECH_CARD)).exists());

    // and where the card computes, the one for it is
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, home) = asked(
        top.path(),
        Some(texts()),
        Some(Offered {
            remote: served(SPEECH_CARD).0,
            ..model::speech_card()
        }),
    );
    fs::write(
        top.path().join("v.tar.gz"),
        payload_of(&aildb(&[PROCESSOR, CARD])),
    )
    .unwrap();
    a.variant = "vulkan".to_string();
    a.payload = Payload::File(top.path().join("v.tar.gz"));
    a.processor_speech = Some(speech(SPEECH));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    let models = home.join(".local/share/aildb/models");
    let large = model::place(&models, model::SPEECH_CARD_FILE, &sha256(SPEECH_CARD));
    assert_eq!(fs::read(&large).unwrap(), SPEECH_CARD);
    assert_eq!(
        settings(a.settings.as_ref().unwrap())["model"]["speech_model"],
        large.to_str().unwrap()
    );
}

/// The two files as they are published: their names, their sums and
/// their sizes, which the window says before it fetches one.
#[test]
fn the_models_of_speech_that_are_offered() {
    let (small, large) = (model::speech(), model::speech_card());
    assert_eq!((small.name.as_str(), small.card), ("Whisper small", false));
    assert_eq!(
        (large.name.as_str(), large.card),
        ("Whisper large-v3-turbo", true)
    );
    assert_eq!(small.file, "ggml-small.bin");
    assert_eq!(large.file, "ggml-large-v3-turbo-q5_0.bin");
    for offered in [&small, &large] {
        assert!(offered.remote.url.starts_with(
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/\
             5359861c739e955e79d9a303bcbc70fb988958b1/"
        ));
        assert!(offered.remote.url.ends_with(&offered.file));
        assert!(offered.projector.is_none());
        assert!(model::sums().contains(&offered.remote.sha256));
    }
    assert_eq!(
        (small.remote.bytes, large.remote.bytes),
        (487601967, 574041195)
    );
    assert_eq!(small.size(), "about 0.5 GB");
    assert_eq!(large.size(), "about 0.6 GB");
    assert_eq!(model::speech_offered("cpu"), small);
    assert_eq!(model::speech_offered("vulkan"), large);
    assert_eq!(model::speech_offered("cuda"), large);

    // its licence, with its text, among those that are printed
    let licence = aildb_installer::licences::speech_model();
    assert_eq!(licence.licence, "MIT");
    assert_eq!(
        licence.source,
        "https://huggingface.co/ggerganov/whisper.cpp"
    );
    assert!(licence.texts[0].1.contains("Copyright (c) 2022 OpenAI"));
    let all = aildb_installer::licences::all();
    assert!(all.contains("The models Whisper small and Whisper large-v3-turbo, by OpenAI"));
    assert!(all.contains("Copyright (c) 2022 OpenAI"));
}

/// A fetch of the model that a person ends is the end of the
/// fetches: the server of the model of speech is asked nothing, and
/// the note says that it was stopped and not that it failed.
#[test]
fn the_model_skipped_asks_nothing_of_the_server_of_speech() {
    use std::sync::atomic::Ordering;
    let top = tempfile::tempdir().unwrap();
    let (url, requests, _) = serve(SPEECH.to_vec(), Answer::File);
    let offered = Offered {
        remote: Remote {
            url,
            sha256: sha256(SPEECH),
            bytes: SPEECH.len() as u64,
        },
        ..model::speech()
    };
    let (env, a, home) = asked(top.path(), Some(texts()), Some(offered.clone()));
    let done = install::install(&env, &a, &mut |s| {
        if matches!(s, Said::Fetched { .. }) {
            a.stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap();
    assert_eq!(requests.lock().unwrap().len(), 0);
    assert_eq!(done.notes.len(), 2, "{:?}", done.notes);
    assert!(done.notes[0].starts_with("the model was not installed"));
    assert_eq!(done.notes[1], install::SPEECH_STOPPED);
    // the application is installed, and whole
    assert!(home.join(".local/share/aildb/aildb").is_file());

    // ended while the model of speech is fetched: its part stays
    // for the next time, and its server is asked no more
    let top = tempfile::tempdir().unwrap();
    let (env, a, home) = asked(top.path(), Some(texts()), Some(offered));
    let mut speech = false;
    let done = install::install(&env, &a, &mut |s| {
        speech |= s == Said::Part("Fetching the model of speech");
        if speech && matches!(s, Said::Fetched { done, .. } if done > 0) {
            a.stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap();
    assert_eq!(requests.lock().unwrap().len(), 1);
    let part = model::part(
        &home.join(".local/share/aildb/models"),
        model::SPEECH_FILE,
        &sha256(SPEECH),
    );
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].starts_with(&format!("{}; ", install::SPEECH_STOPPED)),
        "{}",
        done.notes[0]
    );
    assert!(done.notes[0].contains(&part.display().to_string()));
    assert!(part.is_file());
    // the model is there: it was fetched before the other was ended
    assert!(settings(a.settings.as_ref().unwrap())["model"]["file"].is_string());
}

/// The note of a model that was not fetched names the parts of that
/// model, and not the part that a fetch of the model of speech left.
#[test]
fn a_note_names_the_parts_of_its_own_model() {
    let top = tempfile::tempdir().unwrap();
    // a model of two megabytes, so that a server that cuts it short
    // leaves a part
    let long = vec![7u8; 1 << 21];
    let (remote, answer) = served(&long);
    *answer.lock().unwrap() = Answer::Cut(1 << 20);
    let speech = Offered {
        remote,
        ..model::speech()
    };
    let (env, a, home) = asked(top.path(), Some(texts()), Some(speech.clone()));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    let part = model::part(
        &home.join(".local/share/aildb/models"),
        model::SPEECH_FILE,
        &sha256(&long),
    );
    assert!(part.is_file() && fs::metadata(&part).unwrap().len() > 0);
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(done.notes[0].starts_with("the model of speech was not installed"));
    assert!(done.notes[0].contains(&part.display().to_string()));

    // the model fails next, with speech declined: its note says
    // nothing of that part, which is there still
    let (missing, gone) = served(MODEL);
    *gone.lock().unwrap() = Answer::Missing;
    let other = Model::Fetch(Offered {
        // another revision than the one that is installed
        remote: Remote {
            sha256: sha256(b"another revision"),
            ..missing
        },
        ..model::nomic()
    });
    let (_, declined, _) = asked(top.path(), Some(other.clone()), None);
    let done = install::install(&env, &declined, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(done.notes[0].starts_with("the model was not installed"));
    assert!(
        !done.notes[0].contains(&part.display().to_string()),
        "{}",
        done.notes[0]
    );
    assert!(part.is_file());

    // and with speech fetched to its end after it: the note of the
    // model names no part that is gone by then, and there is no
    // other note
    *answer.lock().unwrap() = Answer::File;
    let (_, retried, _) = asked(top.path(), Some(other), Some(speech));
    let done = install::install(&env, &retried, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(done.notes[0].starts_with("the model was not installed"));
    assert!(
        !done.notes[0].contains("ggml-small.bin"),
        "{}",
        done.notes[0]
    );
    assert!(!part.exists());
    let file = model::place(
        &home.join(".local/share/aildb/models"),
        model::SPEECH_FILE,
        &sha256(&long),
    );
    assert_eq!(fs::metadata(&file).unwrap().len(), 1 << 21);
}
