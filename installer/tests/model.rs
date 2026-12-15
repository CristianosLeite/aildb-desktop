//! The model of an installation: fetched into its directory, named
//! in the settings of the window, kept by an installation over it,
//! and taken away with the rest. An installation is whole without it.
#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use aildb_installer::fetch::{self, Remote};
use aildb_installer::install::{self, Asked, Said};
use aildb_installer::manifest::Entry;
use aildb_installer::model::{self, Model};
use aildb_installer::payload::Payload;
use aildb_installer::system::{Env, Wanted};
use common::{Answer, payload, serve, sha256, tree};

fn settings(at: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(at).unwrap()).unwrap()
}

const BODY: &[u8] = b"a model of GGUF, as far as a test goes";

fn asked(top: &Path, model: Model) -> (Env, Asked, PathBuf) {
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
        model: Some(model),
        processor_model: None,
        settings: Some(home.join(".config/aildb/gui.json")),
        stop: Default::default(),
        agreed: aildb_installer::licences::Agreed::ALL,
        mcp: None,
    };
    (Env::of(&[("HOME", &home)]), asked, home)
}

/// The model for the processor, fetched from a server of the test.
fn offered(remote: Remote) -> model::Offered {
    model::Offered {
        remote,
        ..model::nomic()
    }
}

#[test]
fn a_model_fetched_and_kept() {
    let top = tempfile::tempdir().unwrap();
    let (url, requests, answer) = serve(BODY.to_vec(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(BODY),
        bytes: BODY.len() as u64,
    };
    let (env, a, home) = asked(top.path(), Model::Fetch(offered(remote)));
    // the window has settings already, which stay
    let at = a.settings.clone().unwrap();
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(
        &at,
        r#"{"theme":"light","targets":[{"path":"/x","pinned":true}]}"#,
    )
    .unwrap();

    let mut said = Vec::new();
    let done = install::install(&env, &a, &mut |s| said.push(s)).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert!(said.contains(&Said::Part("Fetching the model")));
    assert_eq!(
        said.last(),
        Some(&Said::Fetched {
            done: BODY.len() as u64,
            of: BODY.len() as u64
        })
    );
    let file = home.join(".local/share/aildb/models").join(model::FILE);
    assert_eq!(done.places.models, file.parent().unwrap());
    assert_eq!(fs::read(&file).unwrap(), BODY);
    assert!(!fetch::part(&file).exists());
    assert_eq!(
        settings(&at),
        serde_json::json!({
            "theme": "light",
            "targets": [{"path": "/x", "pinned": true}],
            "model": {
                "file": file.to_str().unwrap(),
                "document_prefix": "search_document: ",
                "query_prefix": "search_query: ",
                "name": "nomic-embed-text v1.5",
                "card": false,
            },
        })
    );
    assert!(!at.with_extension("json.tmp").exists());

    // an installation over it keeps the file, and asks no server
    *answer.lock().unwrap() = Answer::Missing;
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(fs::read(&file).unwrap(), BODY);
    assert_eq!(requests.lock().unwrap().len(), 1);

    // and with the installation the model goes: the settings of the
    // window are the user's and stay
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    let left: Vec<PathBuf> = tree(&home).into_iter().map(|(path, _)| path).collect();
    assert_eq!(
        left,
        [".config", ".config/aildb", ".config/aildb/gui.json"].map(PathBuf::from)
    );
}

#[test]
fn a_model_that_cannot_be_fetched() {
    let top = tempfile::tempdir().unwrap();
    let (url, _, _) = serve(BODY.to_vec(), Answer::Missing);
    let remote = Remote {
        url,
        sha256: sha256(BODY),
        bytes: BODY.len() as u64,
    };
    let (env, a, home) = asked(top.path(), Model::Fetch(offered(remote)));
    // the installation is made, and says what is missing
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1);
    assert!(
        done.notes[0].starts_with(
            "the model was not installed, and one is chosen in the window: cannot fetch http://"
        ),
        "{:?}",
        done.notes
    );
    assert!(home.join(".local/share/aildb/aildb").is_file());
    assert!(!a.settings.as_ref().unwrap().exists());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), []);

    // one whose fetch is stopped leaves what came, which goes with
    // the installation
    let top = tempfile::tempdir().unwrap();
    let big = vec![7u8; 1 << 20];
    let (url, _, _) = serve(big.clone(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&big),
        bytes: big.len() as u64,
    };
    let (env, a, home) = asked(top.path(), Model::Fetch(offered(remote)));
    let stop = a.stop.clone();
    let done = install::install(&env, &a, &mut |s| {
        if matches!(s, Said::Fetched { done, .. } if done > 0) {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(
        done.notes[0].ends_with("its fetch was stopped"),
        "{:?}",
        done.notes
    );
    let models = home.join(".local/share/aildb/models");
    assert!(fetch::part(&models.join(model::FILE)).is_file());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), []);
}

/// A GGUF file of the version 3 with no tensor, whose keys are
/// strings, but one that is a number of 32 bits.
fn gguf(keys: &[(&str, &str)]) -> Vec<u8> {
    let mut file = b"GGUF".to_vec();
    file.extend(3u32.to_le_bytes());
    file.extend(0u64.to_le_bytes());
    file.extend((keys.len() as u64 + 1).to_le_bytes());
    let text = |file: &mut Vec<u8>, text: &str| {
        file.extend((text.len() as u64).to_le_bytes());
        file.extend(text.as_bytes());
    };
    text(&mut file, "general.quantization_version");
    file.extend(4u32.to_le_bytes());
    file.extend(2u32.to_le_bytes());
    for (key, value) in keys {
        text(&mut file, key);
        file.extend(8u32.to_le_bytes());
        text(&mut file, value);
    }
    file
}

/// What a file says of itself, as the two files that are offered and
/// a model that generates say it.
#[test]
fn what_a_file_says_it_is() {
    let top = tempfile::tempdir().unwrap();
    let at = |name: &str, bytes: &[u8]| {
        let path = top.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    };
    let nomic = at(
        "a.gguf",
        &gguf(&[
            ("general.architecture", "nomic-bert"),
            ("general.name", "nomic-embed-text-v1.5"),
        ]),
    );
    let identity = model::identity(&nomic);
    assert_eq!(
        (identity.architecture.as_str(), identity.name.as_str()),
        ("nomic-bert", "nomic-embed-text-v1.5")
    );
    assert_eq!(
        identity.prefixes(),
        (model::DOCUMENT_PREFIX, model::QUERY_PREFIX)
    );
    let qwen = at(
        "b.gguf",
        &gguf(&[
            ("general.architecture", "qwen3"),
            ("general.type", "model"),
            ("general.name", "Qwen3 Embedding 0.6b"),
        ]),
    );
    assert_eq!(
        model::identity(&qwen).prefixes(),
        ("", model::CARD_QUERY_PREFIX)
    );
    // a model of the same architecture that generates text has none
    let generator = at(
        "c.gguf",
        &gguf(&[
            ("general.architecture", "qwen3"),
            ("general.name", "Qwen3 4B Instruct"),
        ]),
    );
    assert_eq!(model::identity(&generator).prefixes(), ("", ""));
    // and neither has what is no GGUF file, is cut short, or is gone
    let whole = gguf(&[("general.architecture", "nomic-bert")]);
    for other in [
        at("d.gguf", b"no model"),
        at("e.gguf", &whole[..whole.len() - 3]),
        top.path().join("gone.gguf"),
    ] {
        assert_eq!(model::identity(&other), model::Identity::default());
    }
}

#[test]
fn a_model_that_is_on_the_disk() {
    let top = tempfile::tempdir().unwrap();
    // the prefixes are those of the model that a file says it is,
    // whatever its name
    let nomic = top.path().join("renamed.gguf");
    let qwen = top.path().join("nomic-embed-text-by-its-name.gguf");
    let other = top.path().join("other.gguf");
    fs::write(
        &nomic,
        gguf(&[
            ("general.architecture", "nomic-bert"),
            ("general.name", "nomic-embed-text-v1.5"),
        ]),
    )
    .unwrap();
    fs::write(
        &qwen,
        gguf(&[
            ("general.architecture", "qwen3"),
            ("general.name", "Qwen3 Embedding 0.6b"),
        ]),
    )
    .unwrap();
    fs::write(&other, b"y").unwrap();
    for (file, document, query, name) in [
        (
            &nomic,
            "search_document: ",
            "search_query: ",
            Some("nomic-embed-text-v1.5"),
        ),
        (
            &qwen,
            "",
            model::CARD_QUERY_PREFIX,
            Some("Qwen3 Embedding 0.6b"),
        ),
        (&other, "", "", None),
    ] {
        let (env, a, _) = asked(top.path(), Model::File(file.clone()));
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert_eq!(done.notes, Vec::<String>::new());
        let named = &settings(a.settings.as_ref().unwrap())["model"];
        assert_eq!(named["file"], file.to_str().unwrap());
        assert_eq!(named["document_prefix"], document);
        assert_eq!(named["query_prefix"], query);
        // the name the file has, and nothing of a card: the file
        // was chosen by a person
        assert_eq!(named.get("name").and_then(|n| n.as_str()), name);
        assert!(named.get("card").is_none());
        // the file is the user's: it is nowhere in the manifest
        assert!(install::uninstall(&env, None).unwrap().is_empty());
        assert!(file.is_file());
    }
}

/// The file the installer names is the one its authors publish: its
/// address has the revision its SHA-256 was read at.
#[test]
fn the_model_that_is_offered() {
    for (offered, author) in [(model::nomic(), "nomic-ai"), (model::qwen3(), "Qwen")] {
        let remote = &offered.remote;
        assert!(
            remote
                .url
                .starts_with(&format!("https://huggingface.co/{author}/"))
        );
        assert!(remote.url.ends_with(&offered.file));
        assert!(!remote.url.contains("/main/") && !remote.url.contains(' '));
        assert_eq!(remote.sha256.len(), 64);
    }
    // the one for a card with a variant for a card, the other with
    // that of the processor
    assert_eq!(model::offered("cpu"), model::nomic());
    for variant in ["vulkan", "cuda", "metal"] {
        assert_eq!(model::offered(variant), model::qwen3());
    }
    assert!(model::qwen3().card && !model::nomic().card);
    assert_eq!(model::qwen3().document_prefix, "");
}

/// A model that is in the directory of the models already, and that
/// no installation fetched, is someone else's: it is never written,
/// and it stays when the installation is gone, whether its fetch
/// fails, or it is the model that would be fetched.
#[test]
fn a_model_that_was_there_is_left() {
    // another file under the name, and a fetch that cannot be made
    let top = tempfile::tempdir().unwrap();
    let (url, requests, _) = serve(BODY.to_vec(), Answer::Missing);
    let remote = Remote {
        url,
        sha256: sha256(BODY),
        bytes: BODY.len() as u64,
    };
    let (env, a, home) = asked(top.path(), Model::Fetch(offered(remote.clone())));
    let models = home.join(".local/share/aildb/models");
    let model = models.join(model::FILE);
    fs::create_dir_all(&models).unwrap();
    fs::write(&model, b"the model of a person").unwrap();
    let before = tree(&home);
    for _ in 0..2 {
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert_eq!(done.notes.len(), 1);
        assert!(
            done.notes[0].contains("is there already and is not the model that is fetched"),
            "{:?}",
            done.notes
        );
        assert!(!done.manifest.entries.contains(&Entry::Kept(model.clone())));
    }
    // nothing was asked of the server for it
    assert_eq!(requests.lock().unwrap().len(), 0);
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), before);

    // the same model: it is the one of the window, and still theirs
    fs::write(&model, BODY).unwrap();
    let before = tree(&home);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(
        settings(a.settings.as_ref().unwrap())["model"]["file"],
        model.to_str().unwrap()
    );
    assert_eq!(requests.lock().unwrap().len(), 0);
    fs::remove_file(a.settings.as_ref().unwrap()).unwrap();
    fs::remove_dir(a.settings.as_ref().unwrap().parent().unwrap()).unwrap();
    fs::remove_dir(home.join(".config")).unwrap();
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), before);

    // a part of a fetch that no installation began
    fs::remove_file(&model).unwrap();
    fs::write(fetch::part(&model), b"of a person").unwrap();
    let before = tree(&home);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(
        done.notes[0].contains("is no file of an installation of aildb"),
        "{:?}",
        done.notes
    );
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), before);

    // a fetch that fails lists no model: one that is put there
    // afterwards stays when the installation is gone
    fs::remove_file(fetch::part(&model)).unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes[0].contains("cannot fetch"), "{:?}", done.notes);
    fs::write(&model, b"put there afterwards").unwrap();
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&model).unwrap(), b"put there afterwards");
}

/// The model is fetched only into the directory of the models of the
/// installation: a name on the way that is a link by now leads to
/// files of someone else, which are neither written nor taken away.
#[test]
fn a_directory_of_the_models_that_is_a_link_by_now() {
    let top = tempfile::tempdir().unwrap();
    let (url, requests, _) = serve(BODY.to_vec(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(BODY),
        bytes: BODY.len() as u64,
    };
    let (env, a, home) = asked(top.path(), Model::Fetch(offered(remote)));
    let models = home.join(".local/share/aildb/models");
    install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(fs::read(models.join(model::FILE)).unwrap(), BODY);
    let fetched = requests.lock().unwrap().len();

    // the directory is moved aside, and its name leads to another
    // with a file of the name of the model
    let other = home.join("other");
    fs::create_dir(&other).unwrap();
    fs::create_dir(other.join("empty")).unwrap();
    fs::write(other.join(model::FILE), b"of a person").unwrap();
    fs::rename(&models, home.join("moved")).unwrap();
    std::os::unix::fs::symlink(&other, &models).unwrap();
    let of_a_person = tree(&other);

    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].contains("the model was not installed")
            && done.notes[0].contains("leads elsewhere"),
        "{:?}",
        done.notes
    );
    assert_eq!(requests.lock().unwrap().len(), fetched);
    assert_eq!(tree(&other), of_a_person);

    // the same for the name of the model alone
    fs::remove_file(&models).unwrap();
    fs::create_dir(&models).unwrap();
    std::os::unix::fs::symlink(other.join(model::FILE), models.join(model::FILE)).unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(
        done.notes.iter().any(|n| n.contains("leads elsewhere")),
        "{:?}",
        done.notes
    );
    assert_eq!(requests.lock().unwrap().len(), fetched);
    assert_eq!(tree(&other), of_a_person);

    // and the removal leaves the other directory as it is
    fs::remove_file(models.join(model::FILE)).unwrap();
    fs::remove_dir(&models).unwrap();
    std::os::unix::fs::symlink(&other, &models).unwrap();
    let _ = install::uninstall(&env, None).unwrap();
    assert_eq!(tree(&other), of_a_person);
    assert_eq!(
        fs::read(home.join("moved").join(model::FILE)).unwrap(),
        BODY
    );
}
