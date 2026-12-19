//! The model of an installation: fetched into its directory, named
//! in the settings of the window, kept by an installation over it,
//! and taken away with the rest. An installation is whole without it.
#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use aildb_installer::fetch::{self, Remote};
use aildb_installer::install::{self, Asked, Said};
use aildb_installer::manifest::{Entry, Left, Manifest};
use aildb_installer::model::{self, Model};
use aildb_installer::payload::Payload;
use aildb_installer::system::{self, Env, Wanted};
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
        speech: None,
        processor_speech: None,
        drop_old_models: false,
        stop: Default::default(),
        agreed: aildb_installer::licences::Agreed::ALL,
        mcp: None,
    };
    (Env::of(&[("HOME", &home)]), asked, home)
}

/// The part of the file `name` of a model while it is fetched, for
/// the file with these bytes.
fn part_of(models: &Path, name: &str, body: &[u8]) -> PathBuf {
    model::part(models, name, &sha256(body))
}

/// Where the file `name` of a model is kept, for the file with
/// these bytes.
fn file_of(models: &Path, name: &str, body: &[u8]) -> PathBuf {
    model::place(models, name, &sha256(body))
}

/// Whether the directory of the parts has no file in it.
fn no_part(models: &Path) -> bool {
    fs::read_dir(models.join(model::FETCHING)).map_or(true, |mut all| all.next().is_none())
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
    // the settings are written once the file is whole, and was
    // read for its sum
    assert_eq!(
        said[said.len() - 3..],
        [
            Said::Fetched {
                done: BODY.len() as u64,
                of: BODY.len() as u64
            },
            Said::Read(file_of(
                &home.join(".local/share/aildb/models"),
                model::FILE,
                BODY
            )),
            Said::Part(install::NAMING)
        ]
    );
    // under a name that is of its revision
    let models = home.join(".local/share/aildb/models");
    let file = file_of(&models, model::FILE, BODY);
    assert_eq!(file, models.join(&sha256(BODY)[..12]).join(model::FILE));
    assert_eq!(done.places.models, models);
    assert_eq!(fs::read(&file).unwrap(), BODY);
    assert!(no_part(&done.places.models));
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
        done.notes[0].contains("its fetch was stopped; what came of the fetch is kept in "),
        "{:?}",
        done.notes
    );
    let models = home.join(".local/share/aildb/models");
    assert!(part_of(&models, model::FILE, &big).is_file());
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
    for (offered, author) in [
        (model::nomic(), "nomic-ai"),
        (model::qwen3(), "Qwen"),
        (model::pictures(), "gorse-io"),
    ] {
        for (file, remote) in offered.files() {
            assert!(
                remote
                    .url
                    .starts_with(&format!("https://huggingface.co/{author}/"))
            );
            assert!(remote.url.ends_with(&format!("/{file}")));
            assert!(!remote.url.contains("/main/") && !remote.url.contains(' '));
            assert_eq!(remote.sha256.len(), 64);
        }
    }
    // the model of texts is one file, and the one that embeds
    // pictures two, the second its projector
    assert_eq!(model::nomic().files().len(), 1);
    let pictures = model::pictures();
    let files: Vec<&str> = pictures.files().iter().map(|(file, _)| *file).collect();
    assert_eq!(files, [model::PICTURE_FILE, model::PICTURE_PROJECTOR]);
    // it is no model for a card that another takes the place of, and
    // no variant offers it of itself
    assert!(!pictures.card);
    assert_eq!(
        (
            pictures.document_prefix.as_str(),
            pictures.query_prefix.as_str()
        ),
        ("", "")
    );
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
    let model = file_of(&models, model::FILE, BODY);
    fs::create_dir_all(model.parent().unwrap()).unwrap();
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

    // and so is the model under its name alone, where an installer
    // of before kept it and a person may have put it
    fs::remove_file(&model).unwrap();
    fs::remove_dir(model.parent().unwrap()).unwrap();
    let alone = models.join(model::FILE);
    fs::write(&alone, BODY).unwrap();
    let before = tree(&home);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(
        settings(a.settings.as_ref().unwrap())["model"]["file"],
        alone.to_str().unwrap()
    );
    assert_eq!(requests.lock().unwrap().len(), 0);
    assert!(!done.manifest.entries.contains(&Entry::Kept(alone.clone())));
    fs::remove_file(a.settings.as_ref().unwrap()).unwrap();
    fs::remove_dir(a.settings.as_ref().unwrap().parent().unwrap()).unwrap();
    fs::remove_dir(home.join(".config")).unwrap();
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), before);
    // another file under the name alone is not the model, and is
    // not in the way: the model is asked of its server
    fs::write(&alone, b"another file of a person").unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes[0].contains("cannot fetch"), "{:?}", done.notes);
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&alone).unwrap(), b"another file of a person");
    fs::remove_file(&alone).unwrap();
    requests.lock().unwrap().clear();
    fs::create_dir(model.parent().unwrap()).unwrap();
    fs::write(&model, BODY).unwrap();

    // a part of a fetch that no installation began
    fs::remove_file(&model).unwrap();
    let part = part_of(&models, model::FILE, BODY);
    fs::create_dir(part.parent().unwrap()).unwrap();
    fs::write(&part, b"of a person").unwrap();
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
    fs::remove_file(&part).unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes[0].contains("cannot fetch"), "{:?}", done.notes);
    fs::create_dir_all(model.parent().unwrap()).unwrap();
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
    let file = file_of(&models, model::FILE, BODY);
    let revision = file.parent().unwrap();
    assert_eq!(fs::read(&file).unwrap(), BODY);
    let fetched = requests.lock().unwrap().len();

    // the directory is moved aside, and its name leads to another
    // with a file of the name of the model
    let other = home.join("other");
    fs::create_dir(&other).unwrap();
    fs::create_dir(other.join("empty")).unwrap();
    fs::write(other.join(model::FILE), b"of a person").unwrap();
    fs::create_dir(other.join(revision.file_name().unwrap())).unwrap();
    fs::write(
        other.join(revision.file_name().unwrap()).join(model::FILE),
        b"of a person too",
    )
    .unwrap();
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
    fs::create_dir(revision).unwrap();
    std::os::unix::fs::symlink(other.join(model::FILE), &file).unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(
        done.notes.iter().any(|n| n.contains("leads elsewhere")),
        "{:?}",
        done.notes
    );
    assert_eq!(requests.lock().unwrap().len(), fetched);
    assert_eq!(tree(&other), of_a_person);

    // and for the name of the directory of its revision
    fs::remove_file(&file).unwrap();
    fs::remove_dir(revision).unwrap();
    std::os::unix::fs::symlink(other.join("empty"), revision).unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(
        done.notes.iter().any(|n| n.contains("leads elsewhere")),
        "{:?}",
        done.notes
    );
    assert_eq!(requests.lock().unwrap().len(), fetched);
    assert_eq!(tree(&other), of_a_person);

    // and the removal leaves the other directory as it is
    fs::remove_file(revision).unwrap();
    fs::remove_dir(&models).unwrap();
    std::os::unix::fs::symlink(&other, &models).unwrap();
    let _ = install::uninstall(&env, None).unwrap();
    assert_eq!(tree(&other), of_a_person);
    assert_eq!(
        fs::read(file_of(&home.join("moved"), model::FILE, BODY)).unwrap(),
        BODY
    );
}

/// What is fetched for a model is said from the sizes of its files.
#[test]
fn the_size_of_what_is_fetched() {
    for (bytes, said) in [
        (0, "less than 1 MB"),
        (999_999, "less than 1 MB"),
        (1_000_000, "about 1 MB"),
        (84_106_624, "about 84 MB"),
        (99_400_000, "about 99 MB"),
        (100_000_000, "about 0.1 GB"),
        (639_150_592, "about 0.6 GB"),
        (1_926_805_856, "about 1.9 GB"),
        (12_000_000_000, "about 12.0 GB"),
    ] {
        assert_eq!(model::about(bytes), said, "{bytes}");
    }
    // the models as they are offered: the sum of the two files of
    // the one that embeds pictures
    assert_eq!(model::nomic().size(), "about 84 MB");
    assert_eq!(model::qwen3().size(), "about 0.6 GB");
    let pictures = model::pictures();
    assert_eq!(
        pictures
            .files()
            .iter()
            .map(|(_, remote)| remote.bytes)
            .sum::<u64>(),
        1_107_410_656 + 819_395_200
    );
    assert_eq!(pictures.size(), "about 1.9 GB, in two files");
    // another size of a file is another text
    let smaller = model::Offered {
        projector: Some((
            model::PICTURE_PROJECTOR.to_string(),
            Remote {
                bytes: 92_589_344,
                ..model::picture_projector_remote()
            },
        )),
        ..model::pictures()
    };
    assert_eq!(smaller.size(), "about 1.2 GB, in two files");
    // a size that is not known is not made up
    let unknown = model::Offered {
        remote: Remote {
            bytes: 0,
            ..model::remote()
        },
        ..model::nomic()
    };
    assert_eq!(unknown.size(), "of a size that is not known");
    // the command line says it before it fetches, and in its help
    assert_eq!(
        model::fetched_line(&pictures.name, &pictures.size()),
        "the model Qwen3-VL-Embedding-2B is fetched: about 1.9 GB, in two files"
    );
    assert_eq!(
        model::fetched_line(&model::nomic().name, &model::nomic().size()),
        "the model nomic-embed-text v1.5 is fetched: about 84 MB"
    );
}

const PICTURES: &[u8] = b"a model that embeds pictures too";
const PROJECTOR: &[u8] = b"and the projector of that model";

/// The model that embeds pictures, its two files on servers of the
/// test, with what each server was asked and how it answers.
fn pictures(projector: &[u8]) -> (model::Offered, [common::Served; 2]) {
    let first = serve(PICTURES.to_vec(), Answer::File);
    let second = serve(projector.to_vec(), Answer::File);
    let remote = |served: &common::Served, body: &[u8]| Remote {
        url: served.0.clone(),
        sha256: sha256(body),
        bytes: body.len() as u64,
    };
    let offered = model::Offered {
        remote: remote(&first, PICTURES),
        projector: Some((
            model::PICTURE_PROJECTOR.to_string(),
            remote(&second, PROJECTOR),
        )),
        ..model::pictures()
    };
    (offered, [first, second])
}

#[test]
fn a_model_of_two_files_fetched_and_kept() {
    let top = tempfile::tempdir().unwrap();
    let (offered, [first, second]) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    // nothing is fetched, nor written, before its licence is agreed
    // to
    let not_yet = Asked {
        agreed: aildb_installer::licences::Agreed {
            model: false,
            ..aildb_installer::licences::Agreed::ALL
        },
        ..a.clone()
    };
    let refused = install::install(&env, &not_yet, &mut |_| {}).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "nothing is installed before these are agreed to: the licence of the model"
    );
    assert_eq!(tree(&home), []);
    assert_eq!(first.1.lock().unwrap().len(), 0);
    let mut parts = Vec::new();
    let done = install::install(&env, &a, &mut |s| common::part(&mut parts, s)).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(
        parts[parts.len() - 3..],
        [
            "Fetching the model",
            "Fetching the projector of the model",
            "Naming the model in the settings"
        ]
    );
    let models = home.join(".local/share/aildb/models");
    let (file, projector) = (
        file_of(&models, model::PICTURE_FILE, PICTURES),
        file_of(&models, model::PICTURE_PROJECTOR, PROJECTOR),
    );
    assert_eq!(fs::read(&file).unwrap(), PICTURES);
    assert_eq!(fs::read(&projector).unwrap(), PROJECTOR);
    assert!(no_part(&models));
    for path in [&file, &projector] {
        assert!(done.manifest.entries.contains(&Entry::Kept(path.clone())));
    }
    // the window is told both, and that the model was chosen for
    // neither a card nor the processor
    let at = a.settings.clone().unwrap();
    assert_eq!(
        settings(&at),
        serde_json::json!({
            "model": {
                "file": file.to_str().unwrap(),
                "document_prefix": "",
                "query_prefix": "",
                "name": "Qwen3-VL-Embedding-2B",
                "projector": projector.to_str().unwrap(),
            },
        })
    );

    // an installation over it keeps both files, and asks no server
    *first.2.lock().unwrap() = Answer::Missing;
    *second.2.lock().unwrap() = Answer::Missing;
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(fs::read(&projector).unwrap(), PROJECTOR);
    assert_eq!(
        (
            first.1.lock().unwrap().len(),
            second.1.lock().unwrap().len()
        ),
        (1, 1)
    );

    // and with the installation both go
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    let left: Vec<PathBuf> = tree(&home).into_iter().map(|(path, _)| path).collect();
    assert_eq!(
        left,
        [".config", ".config/aildb", ".config/aildb/gui.json"].map(PathBuf::from)
    );
}

/// A model whose second file is not the one that is expected, or is
/// not fetched, is as a model that was not fetched: the window is
/// told none, the first file stays for the next installation, and
/// all of it goes with the installation.
#[test]
fn a_projector_that_is_not_fetched_leaves_no_model() {
    let top = tempfile::tempdir().unwrap();
    // the server has other bytes than the sum says
    let (offered, [first, second]) = pictures(b"the projector of another model");
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1);
    assert!(
        done.notes[0].starts_with("the model was not installed, and one is chosen in the window: ")
            && done.notes[0].contains("is not the file that is expected: its SHA-256 is"),
        "{:?}",
        done.notes
    );
    let models = home.join(".local/share/aildb/models");
    let (file, projector) = (
        file_of(&models, model::PICTURE_FILE, PICTURES),
        file_of(&models, model::PICTURE_PROJECTOR, PROJECTOR),
    );
    assert!(home.join(".local/share/aildb/aildb").is_file());
    assert!(!a.settings.as_ref().unwrap().exists());
    // what came of the projector is gone, and the model is there
    assert_eq!(fs::read(&file).unwrap(), PICTURES);
    assert!(!projector.exists() && no_part(&models));
    assert!(done.manifest.entries.contains(&Entry::Kept(file.clone())));

    // the next installation fetches the projector alone
    let (again, [_, good]) = pictures(PROJECTOR);
    let again = Asked {
        model: Some(Model::Fetch(model::Offered {
            remote: a_remote(&a),
            ..again
        })),
        ..a.clone()
    };
    let done = install::install(&env, &again, &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(fs::read(&projector).unwrap(), PROJECTOR);
    assert_eq!(
        (
            first.1.lock().unwrap().len(),
            second.1.lock().unwrap().len(),
            good.1.lock().unwrap().len()
        ),
        (1, 1, 1)
    );
    assert_eq!(
        settings(a.settings.as_ref().unwrap())["model"]["projector"],
        projector.to_str().unwrap()
    );
    fs::remove_file(a.settings.as_ref().unwrap()).unwrap();
    fs::remove_dir(a.settings.as_ref().unwrap().parent().unwrap()).unwrap();
    fs::remove_dir(home.join(".config")).unwrap();
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), []);

    // a projector whose fetch is stopped leaves what came of it
    // beside the model, and a removal takes both away
    let top = tempfile::tempdir().unwrap();
    let big = vec![7u8; 1 << 20];
    let (offered, _) = pictures(PROJECTOR);
    let (url, _, _) = serve(big.clone(), Answer::File);
    let offered = model::Offered {
        projector: Some((
            model::PICTURE_PROJECTOR.to_string(),
            Remote {
                url,
                sha256: sha256(&big),
                bytes: big.len() as u64,
            },
        )),
        ..offered
    };
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let stop = a.stop.clone();
    let mut projector = false;
    let done = install::install(&env, &a, &mut |s| {
        projector |= s == Said::Part("Fetching the projector of the model");
        if projector && matches!(s, Said::Fetched { done, .. } if done > 0) {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(
        done.notes[0].contains("its fetch was stopped; what came of the fetch is kept in "),
        "{:?}",
        done.notes
    );
    let models = home.join(".local/share/aildb/models");
    assert!(file_of(&models, model::PICTURE_FILE, PICTURES).is_file());
    assert!(part_of(&models, model::PICTURE_PROJECTOR, &big).is_file());
    assert!(!a.settings.as_ref().unwrap().exists());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), []);

    // a file of someone else under the name of the projector: nothing
    // is fetched, of the model either
    let top = tempfile::tempdir().unwrap();
    let (offered, [first, second]) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let models = home.join(".local/share/aildb/models");
    let projector = file_of(&models, model::PICTURE_PROJECTOR, PROJECTOR);
    fs::create_dir_all(projector.parent().unwrap()).unwrap();
    fs::write(&projector, b"of a person").unwrap();
    let before = tree(&home);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(
        done.notes[0].contains("is there already and is not the model that is fetched"),
        "{:?}",
        done.notes
    );
    assert_eq!(
        (
            first.1.lock().unwrap().len(),
            second.1.lock().unwrap().len()
        ),
        (0, 0)
    );
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), before);
}

/// What is under the name of the projector when its turn comes is
/// what counts, and not what was there before the model was fetched,
/// which takes minutes: a file that someone put there by then stays
/// as it is and is no file of the installation, and one of someone
/// else that is gone by then is fetched.
#[test]
fn a_projector_that_is_another_when_its_turn_comes() {
    let fetching = |s: &Said| matches!(s, Said::Fetched { .. });
    let models = |home: &Path| home.join(".local/share/aildb/models");

    // another file is put under its name while the model is fetched
    let top = tempfile::tempdir().unwrap();
    let (offered, [first, second]) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let projector = file_of(&models(&home), model::PICTURE_PROJECTOR, PROJECTOR);
    let mut put = false;
    let done = install::install(&env, &a, &mut |s| {
        if fetching(&s) && !put {
            put = true;
            fs::create_dir_all(projector.parent().unwrap()).unwrap();
            fs::write(&projector, b"of a person").unwrap();
        }
    })
    .unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].starts_with("the model was not installed, and one is chosen in the window: ")
            && done.notes[0].contains("is there already and is not the model that is fetched"),
        "{:?}",
        done.notes
    );
    assert_eq!(
        (
            first.1.lock().unwrap().len(),
            second.1.lock().unwrap().len()
        ),
        (1, 0)
    );
    assert_eq!(fs::read(&projector).unwrap(), b"of a person");
    assert!(
        !done
            .manifest
            .entries
            .contains(&Entry::Kept(projector.clone()))
    );
    assert!(!a.settings.as_ref().unwrap().exists());
    install::uninstall(&env, None).unwrap();
    assert_eq!(fs::read(&projector).unwrap(), b"of a person");
    assert!(!file_of(&models(&home), model::PICTURE_FILE, PICTURES).exists());

    // and while the projector itself is fetched: the file that was
    // fetched does not take the name
    let top = tempfile::tempdir().unwrap();
    let (offered, [_, second]) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let projector = file_of(&models(&home), model::PICTURE_PROJECTOR, PROJECTOR);
    let mut its_turn = false;
    let done = install::install(&env, &a, &mut |s| {
        its_turn |= s == Said::Part("Fetching the projector of the model");
        if its_turn && fetching(&s) {
            fs::write(&projector, b"of a person").unwrap();
        }
    })
    .unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].contains("is there already and is no file that was fetched here"),
        "{:?}",
        done.notes
    );
    assert_eq!(second.1.lock().unwrap().len(), 1);
    assert_eq!(fs::read(&projector).unwrap(), b"of a person");
    assert!(
        !done
            .manifest
            .entries
            .contains(&Entry::Kept(projector.clone()))
    );
    assert!(!a.settings.as_ref().unwrap().exists());
    install::uninstall(&env, None).unwrap();
    assert_eq!(fs::read(&projector).unwrap(), b"of a person");
    assert!(no_part(&models(&home)));

    // the projector of someone else, which is the one of the model,
    // is moved away while the model is fetched: it is fetched then,
    // and the window is told of a file that is there
    let top = tempfile::tempdir().unwrap();
    let (offered, [first, second]) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let projector = file_of(&models(&home), model::PICTURE_PROJECTOR, PROJECTOR);
    fs::create_dir_all(projector.parent().unwrap()).unwrap();
    fs::write(&projector, PROJECTOR).unwrap();
    let away = top.path().join("away");
    let mut moved = false;
    let done = install::install(&env, &a, &mut |s| {
        if fetching(&s) && !moved {
            moved = true;
            fs::rename(&projector, &away).unwrap();
        }
    })
    .unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(
        (
            first.1.lock().unwrap().len(),
            second.1.lock().unwrap().len()
        ),
        (1, 1)
    );
    assert_eq!(fs::read(&projector).unwrap(), PROJECTOR);
    assert!(
        done.manifest
            .entries
            .contains(&Entry::Kept(projector.clone()))
    );
    assert_eq!(
        settings(a.settings.as_ref().unwrap())["model"]["projector"],
        projector.to_str().unwrap()
    );

    // and one that is moved away once its turn has come and gone, by
    // the end of the fetch of nothing: the window is told no model
    // whose projector is not there
    let top = tempfile::tempdir().unwrap();
    let (offered, _) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let (file, projector) = (
        file_of(&models(&home), model::PICTURE_FILE, PICTURES),
        file_of(&models(&home), model::PICTURE_PROJECTOR, PROJECTOR),
    );
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::create_dir_all(projector.parent().unwrap()).unwrap();
    fs::write(&file, PICTURES).unwrap();
    fs::write(&projector, PROJECTOR).unwrap();
    // both files are there, so nothing is fetched and no part of a
    // fetch is said: its turn has gone when it is read the second
    // time, for the last look
    let mut reads = 0;
    let done = install::install(&env, &a, &mut |s| {
        if s == Said::Read(file.clone()) {
            reads += 1;
            if reads == 2 {
                fs::rename(&file, top.path().join("away")).unwrap();
            }
        }
    })
    .unwrap();
    assert_eq!(reads, 2);
    assert!(
        done.notes[0].contains("is not the file of the model any more"),
        "{:?}",
        done.notes
    );
    assert!(!a.settings.as_ref().unwrap().exists());
}

/// A file of the model that this installation fetched and that is
/// another file, or gone, by the time the model is whole is no file
/// of the installation any more: the manifest that is saved does not
/// list it, and a removal leaves what has its name. The files that
/// are still the ones that were fetched stay listed.
#[test]
fn a_model_that_is_another_once_it_was_fetched_is_not_listed() {
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let saved = |home: &Path| {
        Manifest::load(&home.join(".local/share/aildb").join(Manifest::NAME))
            .unwrap()
            .entries
    };

    // another file is put under the name of the model while the
    // projector is fetched
    let top = tempfile::tempdir().unwrap();
    let (offered, _) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let (file, projector) = (
        file_of(&models(&home), model::PICTURE_FILE, PICTURES),
        file_of(&models(&home), model::PICTURE_PROJECTOR, PROJECTOR),
    );
    let away = top.path().join("away");
    let done = install::install(&env, &a, &mut |s| {
        if s == Said::Part(install::FETCHING[1]) {
            fs::rename(&file, &away).unwrap();
            fs::write(&file, b"of a person").unwrap();
        }
    })
    .unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].contains("is not the file of the model any more: it was left as it is"),
        "{:?}",
        done.notes
    );
    assert!(!a.settings.as_ref().unwrap().exists());
    assert_eq!(fs::read(&away).unwrap(), PICTURES);
    // the projector is the one that was fetched, and stays listed
    assert_eq!(fs::read(&projector).unwrap(), PROJECTOR);
    for entries in [&done.manifest.entries, &saved(&home)] {
        assert!(!entries.contains(&Entry::Kept(file.clone())));
        assert!(entries.contains(&Entry::Kept(projector.clone())));
    }
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&file).unwrap(), b"of a person");
    assert!(!projector.exists());

    // the same, and the projector is not fetched either: the error
    // is the one of the projector, and the model is not listed
    let top = tempfile::tempdir().unwrap();
    let (offered, [_, second]) = pictures(PROJECTOR);
    *second.2.lock().unwrap() = Answer::Missing;
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let file = file_of(&models(&home), model::PICTURE_FILE, PICTURES);
    let done = install::install(&env, &a, &mut |s| {
        if s == Said::Part(install::FETCHING[1]) {
            fs::write(&file, b"of a person").unwrap();
        }
    })
    .unwrap();
    assert!(done.notes[0].contains("status 404"), "{:?}", done.notes);
    assert!(!saved(&home).contains(&Entry::Kept(file.clone())));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&file).unwrap(), b"of a person");

    // a model that is gone by then is not listed, so that a file
    // that someone puts under its name later is not taken away
    let top = tempfile::tempdir().unwrap();
    let (offered, _) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let file = file_of(&models(&home), model::PICTURE_FILE, PICTURES);
    let done = install::install(&env, &a, &mut |s| {
        if s == Said::Part(install::FETCHING[1]) {
            fs::remove_file(&file).unwrap();
        }
    })
    .unwrap();
    assert!(
        done.notes[0].contains("is not the file of the model any more"),
        "{:?}",
        done.notes
    );
    assert!(!saved(&home).contains(&Entry::Kept(file.clone())));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, b"of a person").unwrap();
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&file).unwrap(), b"of a person");

    // the model of an installation before, which this one did not
    // fetch, is held to the same: another file under its name is not
    // listed by the installation over it
    let top = tempfile::tempdir().unwrap();
    let (offered, [_, second]) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let file = file_of(&models(&home), model::PICTURE_FILE, PICTURES);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert!(saved(&home).contains(&Entry::Kept(file.clone())));
    *second.2.lock().unwrap() = Answer::Missing;
    fs::remove_file(file_of(&models(&home), model::PICTURE_PROJECTOR, PROJECTOR)).unwrap();
    let done = install::install(&env, &a, &mut |s| {
        if s == Said::Part(install::FETCHING[1]) {
            fs::write(&file, b"of a person").unwrap();
        }
    })
    .unwrap();
    assert!(done.notes[0].contains("status 404"), "{:?}", done.notes);
    assert!(!saved(&home).contains(&Entry::Kept(file.clone())));
    install::uninstall(&env, None).unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"of a person");
}

/// A fetch that leaves no part lists none: where the server has no
/// such file, or other bytes than the sum says, the name of the part
/// is not in the manifest that is saved, and a file that someone
/// puts under it later stays when the installation goes. The part of
/// a fetch that was stopped is listed, and goes with it.
#[test]
fn a_fetch_that_leaves_no_part_lists_none() {
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let saved = |home: &Path| {
        Manifest::load(&home.join(".local/share/aildb").join(Manifest::NAME))
            .unwrap()
            .entries
    };
    // what an installation leaves of a model whose fetch failed so:
    // `fetched` is the files of it that came before the one that did
    let left =
        |a: &Asked, env: &Env, home: &Path, failed: (&str, &[u8]), fetched: &[&str], why: &str| {
            let (failed, body) = failed;
            let done = install::install(env, a, &mut |_| {}).unwrap();
            assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
            assert!(done.notes[0].contains(why), "{:?}", done.notes);
            assert!(!a.settings.as_ref().unwrap().exists());
            let part = part_of(&models(home), failed, body);
            assert!(!part.exists());
            for entries in [&done.manifest.entries, &saved(home)] {
                assert!(!entries.contains(&Entry::Kept(part.clone())), "{why}");
                assert!(!entries.contains(&Entry::Kept(file_of(&models(home), failed, body))));
                for name in fetched {
                    assert!(entries.contains(&Entry::Kept(file_of(&models(home), name, PICTURES))));
                }
            }
            // a fetch of someone else under that name, begun later
            fs::create_dir_all(part.parent().unwrap()).unwrap();
            fs::write(&part, b"of a person").unwrap();
            assert!(install::uninstall(env, None).unwrap().is_empty());
            assert_eq!(fs::read(&part).unwrap(), b"of a person");
            for name in fetched {
                assert!(!file_of(&models(home), name, PICTURES).exists());
            }
        };

    // the one file of a model of texts
    for (answer, why) in [
        (Answer::Missing, "status 404"),
        (Answer::File, "is not the file that is expected"),
    ] {
        let top = tempfile::tempdir().unwrap();
        let (url, _, _) = serve(b"other bytes than the sum says".to_vec(), answer);
        let remote = Remote {
            url,
            sha256: sha256(BODY),
            bytes: BODY.len() as u64,
        };
        let (env, a, home) = asked(top.path(), Model::Fetch(offered(remote)));
        left(&a, &env, &home, (model::FILE, BODY), &[], why);
    }

    // the projector, after a model that was fetched
    for (answer, projector, why) in [
        (Answer::Missing, PROJECTOR, "status 404"),
        (
            Answer::File,
            &b"the projector of another model"[..],
            "is not the file that is expected",
        ),
    ] {
        let top = tempfile::tempdir().unwrap();
        let (offered, [_, second]) = pictures(projector);
        *second.2.lock().unwrap() = answer;
        let (env, a, home) = asked(top.path(), Model::Fetch(offered));
        left(
            &a,
            &env,
            &home,
            (model::PICTURE_PROJECTOR, PROJECTOR),
            &[model::PICTURE_FILE],
            why,
        );
    }

    // a fetch that was stopped leaves its part, which is listed and
    // goes with the installation
    let top = tempfile::tempdir().unwrap();
    let big = vec![7u8; 1 << 20];
    let (offered, _) = pictures(PROJECTOR);
    let (url, _, answer) = serve(big.clone(), Answer::File);
    let offered = model::Offered {
        projector: Some((
            model::PICTURE_PROJECTOR.to_string(),
            Remote {
                url,
                sha256: sha256(&big),
                bytes: big.len() as u64,
            },
        )),
        ..offered
    };
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let stop = a.stop.clone();
    let mut projector = false;
    let done = install::install(&env, &a, &mut |s| {
        projector |= s == Said::Part(install::FETCHING[1]);
        if projector && matches!(s, Said::Fetched { done, .. } if done > 0) {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(
        done.notes[0].contains("its fetch was stopped; what came of the fetch is kept in "),
        "{:?}",
        done.notes
    );
    let part = part_of(&models(&home), model::PICTURE_PROJECTOR, &big);
    assert!(part.is_file());
    assert!(saved(&home).contains(&Entry::Kept(part.clone())));
    // and stays listed when the server then has no such file: what
    // came before is there, and is of this installation
    stop.store(false, std::sync::atomic::Ordering::Relaxed);
    *answer.lock().unwrap() = Answer::Missing;
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes[0].contains("status 404"), "{:?}", done.notes);
    assert!(part.is_file());
    assert!(saved(&home).contains(&Entry::Kept(part.clone())));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), []);
}

/// A part that no installation listed is made by the fetch, and
/// only where no file has its name: one that someone puts there
/// while the server takes its time to answer is theirs. It is not
/// written over, not listed, and no removal takes it away.
#[test]
fn a_part_that_is_put_there_before_the_first_byte_is_left() {
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let saved = |home: &Path| {
        Manifest::load(&home.join(".local/share/aildb").join(Manifest::NAME))
            .unwrap()
            .entries
    };
    // the installation, with the answer of `server` held back until
    // a file of someone else is under the name of the part
    let run = |env: &Env, a: &Asked, home: &Path, server: &common::Served, of: (&str, &[u8])| {
        let (name, body) = of;
        let part = part_of(&models(home), name, body);
        let held = server.2.lock().unwrap();
        let done = std::thread::scope(|scope| {
            let installing = scope.spawn(|| install::install(env, a, &mut |_| {}).unwrap());
            while server.1.lock().unwrap().is_empty() {
                assert!(!installing.is_finished());
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(!part.exists());
            fs::write(&part, b"of a person").unwrap();
            drop(held);
            installing.join().unwrap()
        });
        assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
        assert!(
            done.notes[0].contains("is there already and is no file that was fetched here"),
            "{:?}",
            done.notes
        );
        assert_eq!(fs::read(&part).unwrap(), b"of a person");
        assert!(!file_of(&models(home), name, body).exists());
        assert!(!a.settings.as_ref().unwrap().exists());
        for entries in [&done.manifest.entries, &saved(home)] {
            assert!(!entries.contains(&Entry::Kept(part.clone())));
            assert!(!entries.contains(&Entry::Kept(file_of(&models(home), name, body))));
        }
        assert_eq!(server.1.lock().unwrap().len(), 1);
        assert!(install::uninstall(env, None).unwrap().is_empty());
        assert_eq!(fs::read(&part).unwrap(), b"of a person");
    };

    // the one file of a model of texts
    let top = tempfile::tempdir().unwrap();
    let server = serve(BODY.to_vec(), Answer::File);
    let remote = Remote {
        url: server.0.clone(),
        sha256: sha256(BODY),
        bytes: BODY.len() as u64,
    };
    let (env, a, home) = asked(top.path(), Model::Fetch(offered(remote)));
    run(&env, &a, &home, &server, (model::FILE, BODY));

    // the projector, after a model that was fetched and goes with
    // the installation
    let top = tempfile::tempdir().unwrap();
    let (offered, [_, second]) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    run(
        &env,
        &a,
        &home,
        &second,
        (model::PICTURE_PROJECTOR, PROJECTOR),
    );
    assert!(!file_of(&models(&home), model::PICTURE_FILE, PICTURES).exists());
}

/// A fetch that is stopped leaves its part to the installation only
/// while the name of the part is the one of the file it wrote: where
/// that file was moved away, or another was put under its name, the
/// manifest lists no part, and what has the name later stays.
#[test]
fn a_part_that_was_moved_when_its_fetch_is_stopped_is_not_listed() {
    let models = |home: &Path| home.join(".local/share/aildb/models");
    for replaced in [false, true] {
        let top = tempfile::tempdir().unwrap();
        let big = vec![7u8; 1 << 20];
        let (offered, _) = pictures(PROJECTOR);
        let (url, _, _) = serve(big.clone(), Answer::File);
        let offered = model::Offered {
            projector: Some((
                model::PICTURE_PROJECTOR.to_string(),
                Remote {
                    url,
                    sha256: sha256(&big),
                    bytes: big.len() as u64,
                },
            )),
            ..offered
        };
        let (env, a, home) = asked(top.path(), Model::Fetch(offered));
        let part = part_of(&models(&home), model::PICTURE_PROJECTOR, &big);
        let aside = top.path().join("aside");
        let stop = a.stop.clone();
        let (mut projector, mut moved) = (false, false);
        let done = install::install(&env, &a, &mut |s| {
            projector |= s == Said::Part(install::FETCHING[1]);
            if projector && !moved && matches!(s, Said::Fetched { done, .. } if done > 0) {
                moved = true;
                fs::rename(&part, &aside).unwrap();
                if replaced {
                    fs::write(&part, b"of a person").unwrap();
                }
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        })
        .unwrap();
        assert!(moved);
        assert!(
            done.notes[0].ends_with("its fetch was stopped"),
            "{:?}",
            done.notes
        );
        let saved = Manifest::load(&home.join(".local/share/aildb").join(Manifest::NAME))
            .unwrap()
            .entries;
        for entries in [&done.manifest.entries, &saved] {
            assert!(!entries.contains(&Entry::Kept(part.clone())), "{replaced}");
            assert!(entries.contains(&Entry::Kept(file_of(
                &models(&home),
                model::PICTURE_FILE,
                PICTURES
            ))));
        }
        // a fetch of someone else under that name, then or later
        fs::create_dir_all(part.parent().unwrap()).unwrap();
        fs::write(&part, b"of a person").unwrap();
        assert!(install::uninstall(&env, None).unwrap().is_empty());
        assert_eq!(fs::read(&part).unwrap(), b"of a person");
        assert!(aside.is_file());
        assert!(!file_of(&models(&home), model::PICTURE_FILE, PICTURES).exists());
    }
}

/// A file of a model that cannot be read when the model is not
/// installed is no file of the installation any more, and a note
/// names it: it may be the file that was fetched, and no removal
/// takes it away.
#[cfg(unix)]
#[test]
fn a_model_that_cannot_be_read_is_named_when_it_is_released() {
    use std::os::unix::fs::PermissionsExt;
    let top = tempfile::tempdir().unwrap();
    let (offered, [_, second]) = pictures(PROJECTOR);
    *second.2.lock().unwrap() = Answer::Missing;
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let file = file_of(
        &home.join(".local/share/aildb/models"),
        model::PICTURE_FILE,
        PICTURES,
    );
    let mode = |mode: u32| fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
    let mut readable = true;
    let done = install::install(&env, &a, &mut |s| {
        if s == Said::Part(install::FETCHING[1]) {
            mode(0o000);
            // who may read every file is not told apart here
            readable = fs::read(&file).is_ok();
        }
    })
    .unwrap();
    mode(0o644);
    if readable {
        return;
    }
    assert_eq!(done.notes.len(), 2, "{:?}", done.notes);
    assert!(
        done.notes[0].starts_with(&format!(
            "{} cannot be read and is no file of this installation any more, so a removal leaves it where it is",
            file.display()
        )),
        "{:?}",
        done.notes
    );
    assert!(done.notes[1].contains("status 404"), "{:?}", done.notes);
    assert!(!done.manifest.entries.contains(&Entry::Kept(file.clone())));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&file).unwrap(), PICTURES);
}

/// The manifest keeps the SHA-256 of a model that was fetched, and
/// the file is taken away, by a removal or by an installation that
/// has another revision in its place, only while it has that sum:
/// one that was changed since stays, is listed no more, and a line
/// names it. No installation writes over it, since the file of
/// another revision has another name. A manifest of before, which
/// has no sum, is read: its model is taken away where it is a model
/// that the installer offers, and stays otherwise.
#[test]
fn a_model_that_was_changed_since_it_was_installed_stays() {
    const EDITED: &[u8] = b"a model of GGUF, and a line of a person";
    const NEXT: &[u8] = b"another revision of that model";
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let file = |home: &Path| file_of(&models(home), model::FILE, BODY);
    let next = |home: &Path| file_of(&models(home), model::FILE, NEXT);
    let remote_of = |url: &str, body: &[u8]| Remote {
        url: url.to_string(),
        sha256: sha256(body),
        bytes: body.len() as u64,
    };
    // an installation of the model, and what its server was asked
    let installed = |top: &Path| {
        let server = serve(BODY.to_vec(), Answer::File);
        let (env, a, home) = asked(top, Model::Fetch(offered(remote_of(&server.0, BODY))));
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert!(done.notes.is_empty(), "{:?}", done.notes);
        let saved = Manifest::load(&at(&home)).unwrap();
        assert_eq!(saved.sums.get(&file(&home)), Some(&sha256(BODY)));
        assert_eq!(saved.sums.len(), 1);
        (env, a, home, server)
    };
    // a manifest as an installer of before wrote it
    let before = |home: &Path| {
        let mut json = settings(&at(home));
        json.as_object_mut().unwrap().remove("sums").unwrap();
        fs::write(at(home), format!("{json:#}\n")).unwrap();
    };
    let stays = |left: &[String], home: &Path| {
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(
            left[0].starts_with(&format!(
                "{} is not the file that was installed any more",
                file(home).display()
            )),
            "{left:?}"
        );
    };
    let left_by = |done: &install::Done, home: &Path| {
        assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
        assert!(
            done.notes[0].contains(&format!(
                "{} is not the file that was installed any more",
                file(home).display()
            )) && done.notes[0].contains("Move it away"),
            "{:?}",
            done.notes
        );
        assert!(!done.manifest.entries.contains(&Entry::Kept(file(home))));
        let saved = Manifest::load(&at(home)).unwrap();
        assert!(!saved.entries.contains(&Entry::Kept(file(home))));
        assert!(saved.sums.is_empty());
        assert_eq!(fs::read(file(home)).unwrap(), EDITED);
        assert!(no_part(&models(home)));
    };
    // what an installation of the next revision leaves of a file of
    // the one before that was changed: the file, with a note, and
    // the next revision installed beside it
    let beside = |done: &install::Done, home: &Path| {
        assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
        assert!(
            done.notes[0].starts_with(&format!(
                "{} is not the file that an installation left any more",
                file(home).display()
            )),
            "{:?}",
            done.notes
        );
        assert_eq!(fs::read(file(home)).unwrap(), EDITED);
        assert_eq!(fs::read(next(home)).unwrap(), NEXT);
        let saved = Manifest::load(&at(home)).unwrap();
        assert!(!saved.entries.contains(&Entry::Kept(file(home))));
        assert_eq!(saved.sums.get(&next(home)), Some(&sha256(NEXT)));
        assert_eq!(saved.sums.len(), 1);
        assert_eq!(
            settings(&home.join(".config/aildb/gui.json"))["model"]["file"],
            next(home).to_str().unwrap()
        );
    };

    // changed, and removed: it stays
    let top = tempfile::tempdir().unwrap();
    let (env, _, home, _) = installed(top.path());
    fs::write(file(&home), EDITED).unwrap();
    stays(&install::uninstall(&env, None).unwrap(), &home);
    assert_eq!(fs::read(file(&home)).unwrap(), EDITED);

    // as it was: it goes, and an installation over it keeps it and
    // fetches nothing
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, server) = installed(top.path());
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(server.1.lock().unwrap().len(), 1);
    assert_eq!(done.manifest.sums.get(&file(&home)), Some(&sha256(BODY)));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!home.join(".local/share/aildb").exists());

    // changed, and the same model installed over it: the name is
    // the one of that model, and it is not written over, nor is the
    // server asked; the removal leaves it
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, home, server) = installed(top.path());
    fs::write(file(&home), EDITED).unwrap();
    let other = serve(BODY.to_vec(), Answer::File);
    a.model = Some(Model::Fetch(offered(remote_of(&other.0, BODY))));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    left_by(&done, &home);
    assert_eq!(server.1.lock().unwrap().len(), 1);
    assert!(other.1.lock().unwrap().is_empty());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(file(&home)).unwrap(), EDITED);

    // changed, and another revision installed: that one is fetched
    // beside it, and the file that was changed stays through this
    // installation and the removal
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, home, _) = installed(top.path());
    fs::write(file(&home), EDITED).unwrap();
    let other = serve(NEXT.to_vec(), Answer::File);
    a.drop_old_models = true;
    a.model = Some(Model::Fetch(offered(remote_of(&other.0, NEXT))));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    beside(&done, &home);
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(file(&home)).unwrap(), EDITED);
    assert!(!next(&home).exists());

    // as it was, and another revision is installed: that one is
    // fetched under its own name, the settings name it, and the one
    // before goes with the directory of its revision
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, home, _) = installed(top.path());
    let other = serve(NEXT.to_vec(), Answer::File);
    a.drop_old_models = true;
    a.model = Some(Model::Fetch(offered(remote_of(&other.0, NEXT))));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(fs::read(next(&home)).unwrap(), NEXT);
    assert!(!file(&home).parent().unwrap().exists());
    let saved = Manifest::load(&at(&home)).unwrap();
    assert_eq!(saved.sums.get(&next(&home)), Some(&sha256(NEXT)));
    assert_eq!(saved.sums.len(), 1);
    assert!(!saved.entries.contains(&Entry::Kept(file(&home))));
    assert_eq!(
        settings(&home.join(".config/aildb/gui.json"))["model"]["file"],
        next(&home).to_str().unwrap()
    );
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!home.join(".local/share/aildb").exists());
    // and the same when the file is changed while the other is
    // fetched: it stays, beside the one that was fetched
    let (env, mut a, home, _) = installed(&top.path().join("while"));
    let other = serve(NEXT.to_vec(), Answer::File);
    a.drop_old_models = true;
    a.model = Some(Model::Fetch(offered(remote_of(&other.0, NEXT))));
    let mut changed = false;
    let done = install::install(&env, &a, &mut |s| {
        if !changed && matches!(s, Said::Fetched { done, .. } if done > 0) {
            changed = true;
            fs::write(file(&home), EDITED).unwrap();
        }
    })
    .unwrap();
    assert!(changed);
    beside(&done, &home);
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(file(&home)).unwrap(), EDITED);
    assert!(no_part(&models(&home)) && !next(&home).exists());

    // a manifest of before, whose model is one that is offered: it
    // goes with the installation
    let top = tempfile::tempdir().unwrap();
    let (env, _, home, _) = installed(top.path());
    before(&home);
    assert!(Manifest::load(&at(&home)).unwrap().sums.is_empty());
    assert!(
        install::uninstall_knowing(&env, None, &[sha256(BODY)])
            .unwrap()
            .is_empty()
    );
    assert!(!home.join(".local/share/aildb").exists());
    // and whose model is another file: it stays, as it does with
    // the sums that the installer has
    for knowing in [true, false] {
        let top = tempfile::tempdir().unwrap();
        let (env, _, home, _) = installed(top.path());
        before(&home);
        fs::write(file(&home), EDITED).unwrap();
        let left = match knowing {
            true => install::uninstall_knowing(&env, None, &[sha256(BODY)]),
            false => install::uninstall(&env, None),
        };
        stays(&left.unwrap(), &home);
        assert_eq!(fs::read(file(&home)).unwrap(), EDITED);
    }
    // an installation over a manifest of before keeps the model that
    // is the one it fetches, with its sum from then on, and leaves
    // one that is another
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, server) = installed(top.path());
    before(&home);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(server.1.lock().unwrap().len(), 1);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert_eq!(saved.sums.get(&file(&home)), Some(&sha256(BODY)));
    before(&home);
    fs::write(file(&home), EDITED).unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    left_by(&done, &home);
    assert_eq!(server.1.lock().unwrap().len(), 1);
}

/// The part that a stopped fetch left is known again by the next
/// installation and by a removal, by what the manifest says it
/// begins with: the part as it was left is gone on with from where
/// it ended, and is taken away with the installation. A file that
/// someone put under its name since the installation returned is
/// neither gone on with nor taken away, and is listed no more.
#[test]
fn a_part_that_is_another_file_since_the_installation_returned() {
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let big: Vec<u8> = (0..(1u32 << 20)).map(|i| (i % 249) as u8).collect();
    // the model of pictures installed up to a part of its projector
    let stopped = |top: &Path| {
        let (offered, _) = pictures(PROJECTOR);
        let server = serve(big.clone(), Answer::File);
        let offered = model::Offered {
            projector: Some((
                model::PICTURE_PROJECTOR.to_string(),
                Remote {
                    url: server.0.clone(),
                    sha256: sha256(&big),
                    bytes: big.len() as u64,
                },
            )),
            ..offered
        };
        let (env, a, home) = asked(top, Model::Fetch(offered));
        let stop = a.stop.clone();
        let mut projector = false;
        let done = install::install(&env, &a, &mut |s| {
            projector |= s == Said::Part(install::FETCHING[1]);
            if projector && matches!(s, Said::Fetched { done, .. } if done > 0) {
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        })
        .unwrap();
        assert!(
            done.notes[0].contains("its fetch was stopped; what came of the fetch is kept in "),
            "{:?}",
            done.notes
        );
        let part = part_of(&models(&home), model::PICTURE_PROJECTOR, &big);
        let left = fs::read(&part).unwrap();
        assert!(!left.is_empty() && left.len() < big.len());
        assert_eq!(left, big[..left.len()]);
        // the manifest has the part, and the whole of what is left
        let saved = Manifest::load(&at(&home)).unwrap();
        assert!(saved.entries.contains(&Entry::Kept(part.clone())));
        assert_eq!(
            saved.parts.get(&part),
            Some(&Left {
                bytes: left.len() as u64,
                sha256: sha256(&left),
                whole: true,
            })
        );
        assert!(saved.own_part(&part));
        a.stop.store(false, std::sync::atomic::Ordering::Relaxed);
        (env, a, home, server, part, left.len())
    };
    let another = |part: &Path, aside: &Path| {
        fs::rename(part, aside).unwrap();
        fs::write(part, b"a fetch of a person, under that name").unwrap();
    };
    let theirs = |part: &Path| {
        assert_eq!(
            fs::read(part).unwrap(),
            b"a fetch of a person, under that name"
        );
    };

    // as it was left: the next installation goes on from its length
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, server, part, length) = stopped(top.path());
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(
        server.1.lock().unwrap().last().unwrap(),
        &format!("{length}-")
    );
    let projector = file_of(&models(&home), model::PICTURE_PROJECTOR, &big);
    assert_eq!(fs::read(&projector).unwrap(), big);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(saved.parts.is_empty());
    assert!(!saved.entries.contains(&Entry::Kept(part.clone())));
    assert_eq!(saved.sums.get(&projector), Some(&sha256(&big)));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!home.join(".local/share/aildb").exists());

    // as it was left: a removal takes it away
    let top = tempfile::tempdir().unwrap();
    let (env, _, home, _, part, _) = stopped(top.path());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!part.exists());
    assert!(!home.join(".local/share/aildb").exists());

    // another file under its name: a removal leaves it, with a line
    let top = tempfile::tempdir().unwrap();
    let (env, _, _, _, part, _) = stopped(top.path());
    another(&part, &top.path().join("aside"));
    let left = install::uninstall(&env, None).unwrap();
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(
        left[0].starts_with(&format!(
            "{} is not the part of a file that an installation left any more",
            part.display()
        )),
        "{left:?}"
    );
    theirs(&part);

    // and the next installation does not go on with it: the server
    // is not asked, the part is listed no more, and no removal
    // takes it away
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, server, part, _) = stopped(top.path());
    another(&part, &top.path().join("aside"));
    let requests = server.1.lock().unwrap().len();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].contains("is not the part of a file that an installation left any more"),
        "{:?}",
        done.notes
    );
    assert_eq!(server.1.lock().unwrap().len(), requests);
    theirs(&part);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(!saved.entries.contains(&Entry::Kept(part.clone())));
    assert!(saved.parts.is_empty());
    assert!(saved.entries.contains(&Entry::Kept(file_of(
        &models(&home),
        model::PICTURE_FILE,
        PICTURES
    ))));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    theirs(&part);
    assert!(!file_of(&models(&home), model::PICTURE_FILE, PICTURES).exists());

    // a part that a manifest of before lists, which says nothing of
    // it, is no one's to go on with or to take away
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, server, part, _) = stopped(top.path());
    let mut json = settings(&at(&home));
    json.as_object_mut().unwrap().remove("parts").unwrap();
    fs::write(at(&home), format!("{json:#}\n")).unwrap();
    let was = fs::read(&part).unwrap();
    let requests = server.1.lock().unwrap().len();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].contains("is not the part of a file that an installation left any more"),
        "{:?}",
        done.notes
    );
    assert_eq!(server.1.lock().unwrap().len(), requests);
    assert_eq!(fs::read(&part).unwrap(), was);
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&part).unwrap(), was);
}

/// A name under a directory: a file with its bytes, a link with
/// where it goes, or a directory.
type Name = (PathBuf, Option<Vec<u8>>, Option<PathBuf>);

/// Every name under a directory.
fn kept(top: &Path) -> Vec<Name> {
    let mut all = Vec::new();
    let mut dirs = vec![top.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let kind = fs::symlink_metadata(&path).unwrap();
            if kind.is_symlink() {
                all.push((path.clone(), None, Some(fs::read_link(&path).unwrap())));
            } else if kind.is_dir() {
                all.push((path.clone(), None, None));
                dirs.push(path);
            } else {
                all.push((path.clone(), Some(fs::read(&path).unwrap()), None));
            }
        }
    }
    all.sort();
    all
}

/// The directory `top` made what `kept` said of it: what an
/// installer that was ended at that moment left.
fn put_back(top: &Path, kept: &[Name]) {
    use std::os::unix::fs::PermissionsExt;
    fs::remove_dir_all(top).unwrap();
    fs::create_dir(top).unwrap();
    for (path, bytes, link) in kept {
        match (bytes, link) {
            (Some(bytes), _) => {
                fs::write(path, bytes).unwrap();
                fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
            }
            (None, Some(to)) => std::os::unix::fs::symlink(to, path).unwrap(),
            (None, None) => fs::create_dir(path).unwrap(),
        }
    }
}

/// A revision of a model is fetched beside the one that is
/// installed, under names of its own, and the settings are written
/// once, when every file of it is there: a revision that cannot be
/// fetched, and an installer that is ended while it fetches one,
/// leave the settings naming the model that was installed, whose
/// files are as they were, and never one file of each revision. The
/// next installation ends what was begun, and takes the files of
/// the revision before away.
#[test]
fn a_revision_that_is_not_whole_leaves_the_one_that_was_installed() {
    const NEXT_MODEL: &[u8] = b"the next revision of the model of pictures";
    const NEXT_PROJECTOR: &[u8] = b"and the next revision of its projector";
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let remote_of = |served: &common::Served, body: &[u8]| Remote {
        url: served.0.clone(),
        sha256: sha256(body),
        bytes: body.len() as u64,
    };
    let listed = |home: &Path, name: &str, body: &[u8]| {
        let file = file_of(&models(home), name, body);
        let saved = Manifest::load(&at(home)).unwrap();
        assert!(saved.entries.contains(&Entry::Kept(file.clone())), "{name}");
        assert_eq!(saved.sums.get(&file), Some(&sha256(body)), "{name}");
        assert_eq!(fs::read(&file).unwrap(), body, "{name}");
    };
    // the settings name these two files, which are there
    let named = |home: &Path, bodies: [&[u8]; 2]| {
        let model = settings(&home.join(".config/aildb/gui.json"))["model"].clone();
        let files = [
            file_of(&models(home), model::PICTURE_FILE, bodies[0]),
            file_of(&models(home), model::PICTURE_PROJECTOR, bodies[1]),
        ];
        assert_eq!(model["file"], files[0].to_str().unwrap());
        assert_eq!(model["projector"], files[1].to_str().unwrap());
        assert_eq!(fs::read(&files[0]).unwrap(), bodies[0]);
        assert_eq!(fs::read(&files[1]).unwrap(), bodies[1]);
    };
    let was: [&[u8]; 2] = [PICTURES, PROJECTOR];
    let names = [model::PICTURE_FILE, model::PICTURE_PROJECTOR];
    // the model of pictures installed, and the next revision of it
    // asked for: which of the two files have another revision
    let begun = |top: &Path, model: bool, projector: bool| {
        let (first, _) = pictures(PROJECTOR);
        let (env, mut a, home) = asked(top, Model::Fetch(first.clone()));
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert!(done.notes.is_empty(), "{:?}", done.notes);
        named(&home, was);
        let bodies: [&[u8]; 2] = [
            if model { NEXT_MODEL } else { PICTURES },
            if projector { NEXT_PROJECTOR } else { PROJECTOR },
        ];
        let servers = [
            serve(bodies[0].to_vec(), Answer::File),
            serve(bodies[1].to_vec(), Answer::File),
        ];
        a.drop_old_models = true;
        a.model = Some(Model::Fetch(model::Offered {
            remote: remote_of(&servers[0], bodies[0]),
            projector: Some((
                model::PICTURE_PROJECTOR.to_string(),
                remote_of(&servers[1], bodies[1]),
            )),
            ..first
        }));
        (env, a, home, bodies, servers)
    };
    // the next revision whole: the settings name it, and nothing is
    // left of the files of the one before that it has others for
    let whole = |env: &Env, home: &Path, bodies: [&[u8]; 2], case: &str| {
        listed(home, names[0], bodies[0]);
        listed(home, names[1], bodies[1]);
        named(home, bodies);
        let saved = Manifest::load(&at(home)).unwrap();
        assert_eq!(saved.sums.len(), 2, "{case}");
        for at in 0..2 {
            let before = file_of(&models(home), names[at], was[at]);
            assert_eq!(before.exists(), bodies[at] == was[at], "{case}");
            assert_eq!(
                before.parent().unwrap().exists(),
                bodies[at] == was[at],
                "{case}"
            );
        }
        assert!(no_part(&models(home)));
        assert!(install::uninstall(env, None).unwrap().is_empty());
        assert!(!home.join(".local/share/aildb").exists(), "{case}");
    };

    // a server that has not the file at first
    for (model, projector, fails) in [
        (false, true, 1),
        (true, true, 0),
        (true, true, 1),
        (true, false, 0),
    ] {
        let case = format!("{model} {projector} {fails}");
        let top = tempfile::tempdir().unwrap();
        let (env, a, home, bodies, servers) = begun(top.path(), model, projector);
        *servers[fails].2.lock().unwrap() = Answer::Missing;
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert_eq!(done.notes.len(), 1, "{case}: {:?}", done.notes);
        assert!(
            done.notes[0].starts_with("the model was not installed"),
            "{case}: {:?}",
            done.notes
        );
        assert_eq!(
            servers[fails].1.lock().unwrap().len(),
            1,
            "{case}: {:?}",
            done.notes
        );
        // the model that was installed is as it was, in the
        // manifest and in the settings, whichever file came
        listed(&home, names[0], was[0]);
        listed(&home, names[1], was[1]);
        named(&home, was);
        // and the file of the next revision that came before the
        // one that did not is kept for the next time
        if fails == 1 && model {
            listed(&home, names[0], NEXT_MODEL);
        }

        // the server has it now: it is asked again, and the pair is
        // the next revision, with its sums
        *servers[fails].2.lock().unwrap() = Answer::File;
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert!(done.notes.is_empty(), "{case}: {:?}", done.notes);
        assert_eq!(servers[fails].1.lock().unwrap().len(), 2, "{case}");
        // a file that has no other revision is not fetched at all
        let other = usize::from(bodies[1 - fails] != was[1 - fails]);
        assert_eq!(servers[1 - fails].1.lock().unwrap().len(), other, "{case}");
        whole(&env, &home, bodies, &case);
    }

    // an installer that is ended: when the fetch of the projector
    // begins, with the model of the next revision there, while the
    // projector comes, and when both files are there and the
    // settings are still to be written. What is in the directory of
    // the person at that moment is put back once the installation
    // returned
    for (when, asked_again) in [
        (Said::Part(install::FETCHING[1]), [1, 2]),
        (Said::Fetched { done: 0, of: 0 }, [1, 2]),
        (Said::Part(install::NAMING), [1, 1]),
    ] {
        let case = format!("{when:?}");
        let top = tempfile::tempdir().unwrap();
        let (env, a, home, bodies, servers) = begun(top.path(), true, true);
        let (mut projector, mut then) = (false, None);
        let done = install::install(&env, &a, &mut |s| {
            projector |= s == Said::Part(install::FETCHING[1]);
            let now = match (&when, &s) {
                (Said::Fetched { .. }, Said::Fetched { .. }) => projector,
                (when, s) => when == s,
            };
            if now && then.is_none() {
                then = Some(kept(&home));
            }
        })
        .unwrap();
        assert!(done.notes.is_empty(), "{case}: {:?}", done.notes);
        put_back(&home, &then.unwrap());
        // the settings name the model that was installed, which is
        // whole
        named(&home, was);
        listed(&home, names[0], was[0]);
        listed(&home, names[1], was[1]);
        assert_eq!(
            fs::read(file_of(&models(&home), names[0], NEXT_MODEL)).unwrap(),
            NEXT_MODEL,
            "{case}"
        );
        // and the next installation ends it: a file that is there
        // is not fetched again. The servers count what the two
        // installations asked
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert!(done.notes.is_empty(), "{case}: {:?}", done.notes);
        assert_eq!(
            [
                servers[0].1.lock().unwrap().len(),
                servers[1].1.lock().unwrap().len()
            ],
            asked_again,
            "{case}"
        );
        whole(&env, &home, bodies, &case);
    }

    // and a model of one file
    let top = tempfile::tempdir().unwrap();
    let file = |home: &Path, body: &[u8]| file_of(&models(home), model::FILE, body);
    let server = serve(BODY.to_vec(), Answer::File);
    let (env, mut a, home) = asked(top.path(), Model::Fetch(offered(remote_of(&server, BODY))));
    install::install(&env, &a, &mut |_| {}).unwrap();
    let next = serve(NEXT_MODEL.to_vec(), Answer::Missing);
    a.drop_old_models = true;
    a.model = Some(Model::Fetch(offered(remote_of(&next, NEXT_MODEL))));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    listed(&home, model::FILE, BODY);
    let gui = home.join(".config/aildb/gui.json");
    assert_eq!(
        settings(&gui)["model"]["file"],
        file(&home, BODY).to_str().unwrap()
    );
    *next.2.lock().unwrap() = Answer::File;
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(next.1.lock().unwrap().len(), 2);
    listed(&home, model::FILE, NEXT_MODEL);
    assert!(!file(&home, BODY).exists());
    assert_eq!(
        settings(&gui)["model"]["file"],
        file(&home, NEXT_MODEL).to_str().unwrap()
    );
}

/// A model that an installer of before 2026-12-16 fetched is under
/// its name alone in the directory of the models. One that is the
/// model that is asked for is kept where it is: nothing is fetched,
/// and nothing is moved. Another revision is fetched under its own
/// name, and the file of before goes once the settings name the
/// other, while it has the sum that the manifest kept of it; one
/// that was changed stays, with a note.
#[test]
fn a_model_under_its_name_alone_of_an_installer_of_before() {
    const EDITED: &[u8] = b"a model of GGUF, and a line of a person";
    const NEXT: &[u8] = b"another revision of that model";
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let alone = |home: &Path| models(home).join(model::FILE);
    let gui = |home: &Path| home.join(".config/aildb/gui.json");
    let remote_of = |url: &str, body: &[u8]| Remote {
        url: url.to_string(),
        sha256: sha256(body),
        bytes: body.len() as u64,
    };
    // an installation whose model is under its name alone, in the
    // manifest and in the settings
    let of_before = |top: &Path| {
        let server = serve(BODY.to_vec(), Answer::File);
        let (env, a, home) = asked(top, Model::Fetch(offered(remote_of(&server.0, BODY))));
        install::install(&env, &a, &mut |_| {}).unwrap();
        let now = file_of(&models(&home), model::FILE, BODY);
        fs::rename(&now, alone(&home)).unwrap();
        fs::remove_dir(now.parent().unwrap()).unwrap();
        for file in [at(&home), gui(&home)] {
            let text = fs::read_to_string(&file).unwrap();
            assert!(text.contains(now.to_str().unwrap()));
            fs::write(
                &file,
                text.replace(now.to_str().unwrap(), alone(&home).to_str().unwrap()),
            )
            .unwrap();
        }
        let saved = Manifest::load(&at(&home)).unwrap();
        assert!(saved.entries.contains(&Entry::Kept(alone(&home))));
        assert_eq!(saved.sums.get(&alone(&home)), Some(&sha256(BODY)));
        (env, a, home, server)
    };

    // the same model: kept where it is
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, server) = of_before(top.path());
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(server.1.lock().unwrap().len(), 1);
    assert_eq!(fs::read(alone(&home)).unwrap(), BODY);
    assert!(!file_of(&models(&home), model::FILE, BODY).exists());
    assert_eq!(
        settings(&gui(&home))["model"]["file"],
        alone(&home).to_str().unwrap()
    );
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(saved.entries.contains(&Entry::Kept(alone(&home))));
    assert_eq!(saved.sums.get(&alone(&home)), Some(&sha256(BODY)));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!home.join(".local/share/aildb").exists());

    // another revision: fetched under its own name, and the one of
    // before goes once the settings name the other
    for edited in [false, true] {
        let top = tempfile::tempdir().unwrap();
        let (env, mut a, home, _) = of_before(top.path());
        if edited {
            fs::write(alone(&home), EDITED).unwrap();
        }
        let other = serve(NEXT.to_vec(), Answer::File);
        a.drop_old_models = true;
        a.model = Some(Model::Fetch(offered(remote_of(&other.0, NEXT))));
        let mut then = None;
        let done = install::install(&env, &a, &mut |s| {
            if s == Said::Part(install::NAMING) {
                // not before the settings name the other
                then = Some(fs::read(alone(&home)).unwrap());
            }
        })
        .unwrap();
        assert_eq!(then.unwrap(), if edited { EDITED } else { BODY });
        let next = file_of(&models(&home), model::FILE, NEXT);
        assert_eq!(fs::read(&next).unwrap(), NEXT);
        assert_eq!(
            settings(&gui(&home))["model"]["file"],
            next.to_str().unwrap()
        );
        let saved = Manifest::load(&at(&home)).unwrap();
        assert!(!saved.entries.contains(&Entry::Kept(alone(&home))));
        assert_eq!(saved.sums.len(), 1);
        match edited {
            false => {
                assert!(done.notes.is_empty(), "{:?}", done.notes);
                assert!(!alone(&home).exists());
            }
            true => {
                assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
                assert!(
                    done.notes[0].starts_with(&format!(
                        "{} is not the file that an installation left any more",
                        alone(&home).display()
                    )),
                    "{:?}",
                    done.notes
                );
                assert_eq!(fs::read(alone(&home)).unwrap(), EDITED);
            }
        }
        assert!(install::uninstall(&env, None).unwrap().is_empty());
        assert_eq!(alone(&home).exists(), edited);
        assert!(!next.exists());
    }
}

/// An index names the path of the model it was made with, and a
/// refresh of it reads that file. So the path that an installation
/// uses stays the path: a copy of the model under the other name,
/// its name alone or the one of its revision, changes nothing, and
/// is not taken for the model nor taken away. And the files of the
/// revision that was installed stay when another is installed,
/// listed still and named in a note with how much they are, until a
/// removal or an installation that is asked to drop them.
#[test]
fn the_path_of_a_model_that_an_index_was_made_with_stays() {
    const NEXT: &[u8] = b"another revision of that model";
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let alone = |home: &Path| models(home).join(model::FILE);
    let revision = |home: &Path| file_of(&models(home), model::FILE, BODY);
    let gui = |home: &Path| home.join(".config/aildb/gui.json");
    let remote_of = |url: &str, body: &[u8]| Remote {
        url: url.to_string(),
        sha256: sha256(body),
        bytes: body.len() as u64,
    };
    let installed = |top: &Path| {
        let server = serve(BODY.to_vec(), Answer::File);
        let (env, a, home) = asked(top, Model::Fetch(offered(remote_of(&server.0, BODY))));
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert!(done.notes.is_empty(), "{:?}", done.notes);
        (env, a, home, server)
    };
    // the settings and the manifest name this file, which is there
    // with the bytes of the model, and the other name is as it was
    let uses = |home: &Path, used: &Path, copy: &Path| {
        assert_eq!(
            settings(&gui(home))["model"]["file"],
            used.to_str().unwrap()
        );
        assert_eq!(fs::read(used).unwrap(), BODY);
        assert_eq!(fs::read(copy).unwrap(), BODY);
        let saved = Manifest::load(&at(home)).unwrap();
        assert!(saved.entries.contains(&Entry::Kept(used.to_path_buf())));
        assert!(!saved.entries.contains(&Entry::Kept(copy.to_path_buf())));
        assert_eq!(saved.sums.get(used), Some(&sha256(BODY)));
        assert_eq!(saved.sums.len(), 1);
    };

    // installed under the name of its revision, and a copy of the
    // same bytes put under the name alone: the same model installed
    // again is the file of the revision still
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, server) = installed(top.path());
    fs::write(alone(&home), BODY).unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(server.1.lock().unwrap().len(), 1);
    uses(&home, &revision(&home), &alone(&home));
    // and a removal leaves the copy, which is someone's
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!revision(&home).exists());
    assert_eq!(fs::read(alone(&home)).unwrap(), BODY);

    // installed under its name alone, as an installer of before did
    // it, and a copy put under the name of the revision: the model
    // is the file under the name alone still
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, server) = installed(top.path());
    fs::rename(revision(&home), alone(&home)).unwrap();
    for file in [at(&home), gui(&home)] {
        let text = fs::read_to_string(&file).unwrap();
        let (now, then) = (revision(&home), alone(&home));
        assert!(text.contains(now.to_str().unwrap()));
        fs::write(
            &file,
            text.replace(now.to_str().unwrap(), then.to_str().unwrap()),
        )
        .unwrap();
    }
    fs::write(revision(&home), BODY).unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(server.1.lock().unwrap().len(), 1);
    uses(&home, &alone(&home), &revision(&home));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!alone(&home).exists());
    assert_eq!(fs::read(revision(&home)).unwrap(), BODY);

    // another revision: the one that was installed stays where it
    // is, listed, and a note says so, how much it is and where
    const KEPT: &str = "1 file of this model that was installed before is kept, less than 1 MB as it is on the disk now, since an index that was made with it reads it where it is. A removal takes it away, and so does an installation with --drop-old-models, while it is the file that was installed; an index of it is then given its model again";
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, home, _) = installed(top.path());
    let other = serve(NEXT.to_vec(), Answer::File);
    a.model = Some(Model::Fetch(offered(remote_of(&other.0, NEXT))));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    let next = file_of(&models(&home), model::FILE, NEXT);
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert_eq!(
        done.notes[0],
        format!("{KEPT}: {}", revision(&home).display())
    );
    assert_eq!(
        settings(&gui(&home))["model"]["file"],
        next.to_str().unwrap()
    );
    assert_eq!(fs::read(revision(&home)).unwrap(), BODY);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert_eq!(saved.sums.get(&revision(&home)), Some(&sha256(BODY)));
    assert_eq!(saved.sums.get(&next), Some(&sha256(NEXT)));
    // installed again, it stays, and the note says so again, and
    // how much, without the path that the installation before said
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, [KEPT]);
    assert_eq!(fs::read(revision(&home)).unwrap(), BODY);
    assert_eq!(other.1.lock().unwrap().len(), 1);
    // and an installation that is asked to takes it away
    a.drop_old_models = true;
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert!(!revision(&home).parent().unwrap().exists());
    assert_eq!(fs::read(&next).unwrap(), NEXT);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert_eq!(saved.sums.len(), 1);
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!home.join(".local/share/aildb").exists());

    // without that, a removal takes both revisions away
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, home, _) = installed(top.path());
    let other = serve(NEXT.to_vec(), Answer::File);
    a.model = Some(Model::Fetch(offered(remote_of(&other.0, NEXT))));
    install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(revision(&home).exists());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!home.join(".local/share/aildb").exists());
}

/// A file of a model is a gigabyte, and to read it for its sum
/// takes seconds. An installation that finds the file there reads
/// it twice: once when it finds it, and once right before the
/// settings name it, whatever it knew of it until then. One that
/// fetches the file reads it once, before the settings, after the
/// read that the fetch made of what it wrote.
#[test]
fn a_file_of_a_model_that_is_there_is_read_twice() {
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let gui = |home: &Path| home.join(".config/aildb/gui.json");
    // what an installation said it read, in the order of the reads
    let reads = |env: &Env, a: &Asked| {
        let mut read = Vec::new();
        let done = install::install(env, a, &mut |s| {
            if let Said::Read(path) = s {
                read.push(path);
            }
        })
        .unwrap();
        assert!(done.notes.is_empty(), "{:?}", done.notes);
        read
    };

    // the model of two files: fetched, each file is read once
    let top = tempfile::tempdir().unwrap();
    let (offered, servers) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let files = [
        file_of(&models(&home), model::PICTURE_FILE, PICTURES),
        file_of(&models(&home), model::PICTURE_PROJECTOR, PROJECTOR),
    ];
    assert_eq!(reads(&env, &a), files);
    // and there under the names of their revisions, each twice: the
    // two when they are found, and the two before the settings
    assert_eq!(reads(&env, &a), [files.clone(), files.clone()].concat());
    assert_eq!(servers[0].1.lock().unwrap().len(), 1);
    assert_eq!(servers[1].1.lock().unwrap().len(), 1);

    // under their names alone, as an installer of before kept them:
    // twice as well
    let alone = [
        models(&home).join(model::PICTURE_FILE),
        models(&home).join(model::PICTURE_PROJECTOR),
    ];
    for (now, then) in files.iter().zip(&alone) {
        fs::rename(now, then).unwrap();
        fs::remove_dir(now.parent().unwrap()).unwrap();
        for file in [at(&home), gui(&home)] {
            let text = fs::read_to_string(&file).unwrap();
            assert!(text.contains(now.to_str().unwrap()));
            fs::write(
                &file,
                text.replace(now.to_str().unwrap(), then.to_str().unwrap()),
            )
            .unwrap();
        }
    }
    assert_eq!(reads(&env, &a), [alone.clone(), alone.clone()].concat());
    assert_eq!(
        settings(&gui(&home))["model"]["file"],
        alone[0].to_str().unwrap()
    );
    assert_eq!(servers[0].1.lock().unwrap().len(), 1);
    assert_eq!(servers[1].1.lock().unwrap().len(), 1);

    // a file that is another by the time the settings are to name
    // it is found so by the last read, whatever the first one said
    let mut changed = false;
    let done = install::install(&env, &a, &mut |s| {
        if matches!(s, Said::There { .. }) && !changed {
            changed = true;
            fs::write(&alone[0], b"another file by now").unwrap();
        }
    })
    .unwrap();
    assert!(changed);
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].contains("is not the file of the model any more"),
        "{:?}",
        done.notes
    );
    assert_eq!(fs::read(&alone[0]).unwrap(), b"another file by now");
}

/// A model is fetched only where the disk has room for what is
/// still to come of it, the files that are missing less what a part
/// has: with less, no server is asked, nothing is written, and the
/// note says how many bytes are needed and how many are free.
#[test]
fn a_model_that_the_disk_has_no_room_for_is_not_fetched() {
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    // more than any disk has
    const MUCH: u64 = 1 << 62;
    let refused = |done: &install::Done, needed: u64, home: &Path| {
        assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
        let free = aildb_installer::system::room(&models(home)).unwrap();
        // the room that is free is asked a moment later here
        let said = &done.notes[0];
        assert!(
            said.starts_with(&format!(
                "the model was not installed, and one is chosen in the window: {needed} bytes are still to be fetched to {}, and ",
                models(home).display()
            )) && said.contains(
                " bytes are free on its disk, of which 33554432 are left free: nothing was fetched. Make room, and it is fetched"
            ),
            "{said}"
        );
        let told: u64 = said
            .split(" bytes are free")
            .next()
            .and_then(|before| before.rsplit(' ').next())
            .unwrap()
            .parse()
            .unwrap();
        assert!(told.abs_diff(free) < 1 << 30, "{told} {free}");
    };

    // a model of two files, the second of which is too much: neither
    // server is asked, and the installation is whole without a model
    let top = tempfile::tempdir().unwrap();
    let (offered, servers) = pictures(PROJECTOR);
    let (name, projector) = offered.projector.clone().unwrap();
    let offered = model::Offered {
        projector: Some((
            name,
            Remote {
                bytes: MUCH,
                ..projector
            },
        )),
        ..offered
    };
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let done = install::install(&env, &a, &mut |s| {
        assert!(!matches!(s, Said::Fetched { .. }), "{s:?}");
    })
    .unwrap();
    refused(&done, PICTURES.len() as u64 + MUCH, &home);
    assert!(servers[0].1.lock().unwrap().is_empty());
    assert!(servers[1].1.lock().unwrap().is_empty());
    assert!(no_part(&models(&home)));
    assert!(!home.join(".config/aildb/gui.json").exists());
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(saved.sums.is_empty() && saved.parts.is_empty());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!home.join(".local/share/aildb").exists());

    // what a part has is not needed again
    let top = tempfile::tempdir().unwrap();
    let big: Vec<u8> = (0..(1u32 << 20)).map(|i| (i % 249) as u8).collect();
    let (offered, server) = with_projector(&big);
    let (env, mut a, home) = asked(top.path(), Model::Fetch(offered.clone()));
    let stop = a.stop.clone();
    let mut projector = false;
    install::install(&env, &a, &mut |s| {
        projector |= s == Said::Part(install::FETCHING[1]);
        if projector && matches!(s, Said::Fetched { done, .. } if done > 0) {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap();
    stop.store(false, std::sync::atomic::Ordering::Relaxed);
    let part = part_of(&models(&home), model::PICTURE_PROJECTOR, &big);
    let have = fs::metadata(&part).unwrap().len();
    assert!(have > 0);
    let (name, projector) = offered.projector.clone().unwrap();
    a.model = Some(Model::Fetch(model::Offered {
        projector: Some((
            name,
            Remote {
                bytes: MUCH,
                ..projector
            },
        )),
        ..offered
    }));
    let requests = server.1.lock().unwrap().len();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    // the model is there, so only the rest of the projector is
    refused(&done, MUCH - have, &home);
    assert_eq!(server.1.lock().unwrap().len(), requests);
    // and the part is as it was, listed still, for when there is room
    assert_eq!(fs::metadata(&part).unwrap().len(), have);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(saved.entries.contains(&Entry::Kept(part.clone())));
    assert!(saved.own_part(&part));
}

/// The model of pictures whose projector is these bytes, on servers
/// of the test, and the server of the projector.
fn with_projector(body: &[u8]) -> (model::Offered, common::Served) {
    let (offered, _) = pictures(PROJECTOR);
    let server = serve(body.to_vec(), Answer::File);
    let offered = model::Offered {
        projector: Some((
            model::PICTURE_PROJECTOR.to_string(),
            Remote {
                url: server.0.clone(),
                sha256: sha256(body),
                bytes: body.len() as u64,
            },
        )),
        ..offered
    };
    (offered, server)
}

/// A part that a fetch left with no byte, because it was stopped
/// before the first came, is that part only while it has none: what
/// the manifest says of it is said of no file that has a byte. Such
/// a file under its name is someone's, which a removal leaves and
/// the next installation neither goes on with nor takes away.
#[test]
fn a_part_that_was_left_with_no_byte_is_no_other_file() {
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let big = vec![7u8; 1 << 20];
    // the model of pictures installed up to a part of its projector
    // that has no byte
    let stopped = |top: &Path| {
        let (offered, server) = with_projector(&big);
        let (env, a, home) = asked(top, Model::Fetch(offered));
        let stop = a.stop.clone();
        let mut projector = false;
        let done = install::install(&env, &a, &mut |s| {
            projector |= s == Said::Part(install::FETCHING[1]);
            if projector && matches!(s, Said::Fetched { done: 0, .. }) {
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        })
        .unwrap();
        assert!(
            done.notes[0].ends_with("its fetch was stopped"),
            "{:?}",
            done.notes
        );
        let part = part_of(&models(&home), model::PICTURE_PROJECTOR, &big);
        assert_eq!(fs::read(&part).unwrap(), b"");
        let saved = Manifest::load(&at(&home)).unwrap();
        assert!(saved.entries.contains(&Entry::Kept(part.clone())));
        assert_eq!(
            saved.parts.get(&part),
            Some(&Left {
                bytes: 0,
                sha256: sha256(b""),
                whole: true,
            })
        );
        a.stop.store(false, std::sync::atomic::Ordering::Relaxed);
        (env, a, home, server, part)
    };
    const THEIRS: &[u8] = b"a fetch of a person, under that name";

    // as it was left: a removal takes it away, and the next
    // installation goes on with it
    let top = tempfile::tempdir().unwrap();
    let (env, _, home, _, _) = stopped(top.path());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), []);
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, _, part) = stopped(top.path());
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert!(!part.exists());
    assert_eq!(
        fs::read(file_of(&models(&home), model::PICTURE_PROJECTOR, &big)).unwrap(),
        big
    );

    // a file with bytes under its name: a removal leaves it
    let top = tempfile::tempdir().unwrap();
    let (env, _, _, _, part) = stopped(top.path());
    fs::rename(&part, top.path().join("aside")).unwrap();
    fs::write(&part, THEIRS).unwrap();
    let left = install::uninstall(&env, None).unwrap();
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(
        left[0].starts_with(&format!(
            "{} is not the part of a file that an installation left any more",
            part.display()
        )),
        "{left:?}"
    );
    assert_eq!(fs::read(&part).unwrap(), THEIRS);

    // and the next installation neither adds to it nor takes it
    // away: no server is asked, and it is listed no more
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, server, part) = stopped(top.path());
    fs::rename(&part, top.path().join("aside")).unwrap();
    fs::write(&part, THEIRS).unwrap();
    let requests = server.1.lock().unwrap().len();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].contains("is not the part of a file that an installation left any more")
            && done.notes[0].contains("Move it away"),
        "{:?}",
        done.notes
    );
    assert_eq!(server.1.lock().unwrap().len(), requests);
    assert_eq!(fs::read(&part).unwrap(), THEIRS);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(!saved.entries.contains(&Entry::Kept(part.clone())));
    assert!(saved.parts.is_empty());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&part).unwrap(), THEIRS);
}

/// An installer that is ended while it fetches leaves a manifest
/// that knows only what the part began with. In the directory of the
/// parts, where no other program writes, the next installation goes
/// on with the part from its length, and the file takes its name
/// only with the sum that is expected. Beside the file of a model,
/// where an installer of before 2026-12-16 kept its part, a file
/// that begins so and goes on otherwise is someone's: it stays
/// through a removal and through an installation, which fetches the
/// model without it.
#[test]
fn a_part_of_an_installer_that_was_ended() {
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let big: Vec<u8> = (0..(1u32 << 20)).map(|i| (i % 249) as u8).collect();

    // the manifest and the part as they are while the third block of
    // the projector is on its way, put back once the installation
    // returned: what an installer that was ended then leaves
    let top = tempfile::tempdir().unwrap();
    let (offered, server) = with_projector(&big);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let part = part_of(&models(&home), model::PICTURE_PROJECTOR, &big);
    let stop = a.stop.clone();
    let (mut projector, mut then) = (false, None);
    install::install(&env, &a, &mut |s| {
        projector |= s == Said::Part(install::FETCHING[1]);
        if projector && then.is_none() && matches!(s, Said::Fetched { done, .. } if done >= 3 << 16)
        {
            then = Some((fs::read(at(&home)).unwrap(), fs::read(&part).unwrap()));
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap();
    let (manifest, left) = then.unwrap();
    fs::write(at(&home), manifest).unwrap();
    fs::write(&part, &left).unwrap();
    stop.store(false, std::sync::atomic::Ordering::Relaxed);
    let saved = Manifest::load(&at(&home)).unwrap();
    let said = saved.parts.get(&part).unwrap();
    assert!(!said.whole && said.bytes > 0 && said.bytes < left.len() as u64);
    assert_eq!(said.sha256, sha256(&big[..said.bytes as usize]));
    assert!(saved.own_part(&part));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(
        server.1.lock().unwrap().last().unwrap(),
        &format!("{}-", left.len())
    );
    let projector = file_of(&models(&home), model::PICTURE_PROJECTOR, &big);
    assert_eq!(fs::read(&projector).unwrap(), big);
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(
        tree(&home)
            .iter()
            .filter(|(path, _)| path.starts_with(".local"))
            .count(),
        0
    );

    // a manifest that lists a part beside the projector, with what
    // it began with, as an installer of 2026-12-16 wrote it, and
    // under that name a file that begins so and goes on otherwise
    let beside = |top: &Path| {
        let (offered, server) = with_projector(&big);
        *server.2.lock().unwrap() = Answer::Missing;
        let (env, a, home) = asked(top, Model::Fetch(offered));
        install::install(&env, &a, &mut |_| {}).unwrap();
        let part = fetch::part(&models(&home).join(model::PICTURE_PROJECTOR));
        let mut theirs = big[..1 << 16].to_vec();
        theirs.extend(b"and then the fetch of a person");
        fs::write(&part, &theirs).unwrap();
        let mut manifest = Manifest::load(&at(&home)).unwrap();
        manifest.kept(&part).unwrap();
        manifest.save(&at(&home)).unwrap();
        let mut json = settings(&at(&home));
        json["parts"] = serde_json::json!({
            part.to_str().unwrap(): {"bytes": 1 << 16, "sha256": sha256(&big[..1 << 16])},
        });
        fs::write(at(&home), format!("{json:#}\n")).unwrap();
        *server.2.lock().unwrap() = Answer::File;
        (env, a, home, part, theirs)
    };
    // a removal leaves it, with a line
    let top = tempfile::tempdir().unwrap();
    let (env, _, _, part, theirs) = beside(top.path());
    let left = install::uninstall(&env, None).unwrap();
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(
        left[0].starts_with(&format!(
            "{} is not the part of a file that an installation left any more",
            part.display()
        )),
        "{left:?}"
    );
    assert_eq!(fs::read(&part).unwrap(), theirs);
    // and an installation leaves it, names it, lists it no more and
    // fetches the projector without it
    let top = tempfile::tempdir().unwrap();
    let (env, a, home, part, theirs) = beside(top.path());
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].starts_with(&format!(
            "{} is what an installer of before left of a fetch",
            part.display()
        )) && done.notes[0].contains("Move it away or remove it"),
        "{:?}",
        done.notes
    );
    assert_eq!(fs::read(&part).unwrap(), theirs);
    assert_eq!(
        fs::read(file_of(&models(&home), model::PICTURE_PROJECTOR, &big)).unwrap(),
        big
    );
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(!saved.entries.contains(&Entry::Kept(part.clone())));
    assert!(saved.parts.is_empty());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&part).unwrap(), theirs);
}

/// A part that an installation left and the next goes on with has
/// more bytes than the manifest said from the first that is added.
/// Before one is, the manifest says that the part begins with what
/// was left, and no more that it is the whole of it: an installer
/// that is ended while it adds to the part leaves one that the
/// installation after it knows again and goes on with.
#[test]
fn a_part_that_was_gone_on_with_by_an_installer_that_was_ended() {
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let big: Vec<u8> = (0..(1u32 << 20)).map(|i| (i % 249) as u8).collect();
    let top = tempfile::tempdir().unwrap();
    let (offered, server) = with_projector(&big);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let part = part_of(&models(&home), model::PICTURE_PROJECTOR, &big);
    let stop = a.stop.clone();

    // stopped once the first bytes of the projector are there
    let mut projector = false;
    let done = install::install(&env, &a, &mut |s| {
        projector |= s == Said::Part(install::FETCHING[1]);
        if projector && matches!(s, Said::Fetched { done, .. } if done > 0) {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(
        done.notes[0].contains("its fetch was stopped; what came of the fetch is kept in "),
        "{:?}",
        done.notes
    );
    let first = fs::read(&part).unwrap().len();
    assert!(first > 0 && first < big.len());
    let whole = Left {
        bytes: first as u64,
        sha256: sha256(&big[..first]),
        whole: true,
    };
    let saved = Manifest::load(&at(&home)).unwrap();
    assert_eq!(saved.parts.get(&part), Some(&whole));
    stop.store(false, std::sync::atomic::Ordering::Relaxed);

    // gone on with, and the manifest and the part as they are while
    // more bytes are added, put back once the installation returned:
    // what an installer that was ended then leaves
    let (mut projector, mut then) = (false, None);
    install::install(&env, &a, &mut |s| {
        projector |= s == Said::Part(install::FETCHING[1]);
        let more = matches!(s, Said::Fetched { done, .. } if done > first as u64 + (1 << 16));
        if projector && then.is_none() && more {
            then = Some((fs::read(at(&home)).unwrap(), fs::read(&part).unwrap()));
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap();
    assert_eq!(
        server.1.lock().unwrap().last().unwrap(),
        &format!("{first}-")
    );
    // an installation that returns says the whole of the part again
    let second = fs::read(&part).unwrap().len();
    let saved = Manifest::load(&at(&home)).unwrap();
    assert_eq!(
        saved.parts.get(&part),
        Some(&Left {
            bytes: second as u64,
            sha256: sha256(&big[..second]),
            whole: true,
        })
    );
    let (manifest, left) = then.unwrap();
    assert!(left.len() > first && left.len() < big.len());
    fs::write(at(&home), manifest).unwrap();
    fs::write(&part, &left).unwrap();
    stop.store(false, std::sync::atomic::Ordering::Relaxed);
    // the manifest says what the part began with, which is less than
    // it has, and the part is the installation's
    let saved = Manifest::load(&at(&home)).unwrap();
    assert_eq!(
        saved.parts.get(&part),
        Some(&Left {
            whole: false,
            ..whole
        })
    );
    assert!(saved.own_part(&part));

    // the installation after it goes on from where the part ends
    let requests = server.1.lock().unwrap().len();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(server.1.lock().unwrap().len(), requests + 1);
    assert_eq!(
        server.1.lock().unwrap().last().unwrap(),
        &format!("{}-", left.len())
    );
    let projector = file_of(&models(&home), model::PICTURE_PROJECTOR, &big);
    assert_eq!(fs::read(&projector).unwrap(), big);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(saved.parts.is_empty());
    assert_eq!(saved.sums.get(&projector), Some(&sha256(&big)));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert!(!home.join(".local/share/aildb").exists());
}

/// The first file of the model that an installation was asked for.
fn a_remote(asked: &Asked) -> Remote {
    match &asked.model {
        Some(Model::Fetch(offered)) => offered.remote.clone(),
        _ => panic!("no model is fetched"),
    }
}

/// A fetch that is stopped says where what came of it is kept and
/// how many bytes that is. What is asked to clean takes the part
/// away while it is the one that was left, lists it no more, and
/// the next installation fetches from the first byte; a file of
/// someone under the name of the part stays and is said; the file
/// of the model that is whole is not touched.
#[test]
fn a_part_that_a_fetch_left_is_named_and_is_taken_away_when_asked() {
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let big: Vec<u8> = (0..(1u32 << 20)).map(|i| (i % 249) as u8).collect();
    let top = tempfile::tempdir().unwrap();
    let (offered, server) = with_projector(&big);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let part = part_of(&models(&home), model::PICTURE_PROJECTOR, &big);
    let model = file_of(&models(&home), model::PICTURE_FILE, PICTURES);
    let stop = a.stop.clone();
    let stopped = || {
        stop.store(false, std::sync::atomic::Ordering::Relaxed);
        let mut projector = false;
        let done = install::install(&env, &a, &mut |s| {
            projector |= s == Said::Part(install::FETCHING[1]);
            if projector && matches!(s, Said::Fetched { done, .. } if done > 0) {
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        })
        .unwrap();
        stop.store(false, std::sync::atomic::Ordering::Relaxed);
        done
    };

    // stopped: the note names the part and its bytes
    let done = stopped();
    let left = fs::read(&part).unwrap().len();
    assert!(left > 0 && left < big.len());
    assert_eq!(
        done.notes,
        [format!(
            "the model was not installed, and one is chosen in the window: its fetch was stopped; what came of the fetch is kept in {}, {left} bytes, and the next installation goes on from it; aildb-installer --clean-cache takes it away",
            part.display()
        )]
    );

    // cleaned: the part goes, with its directory, and is listed no
    // more; the file that is whole stays, listed
    assert_eq!(
        install::clean(&env, None).unwrap(),
        [format!("removed {}, {left} bytes", part.display())]
    );
    assert!(!part.exists() && !part.parent().unwrap().exists());
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(!saved.entries.contains(&Entry::Kept(part.clone())));
    assert!(saved.parts.is_empty());
    assert!(
        !saved
            .entries
            .contains(&Entry::Directory(part.parent().unwrap().to_path_buf()))
    );
    assert!(model.is_file() && saved.entries.contains(&Entry::Kept(model.clone())));
    // nothing is left to clean
    assert_eq!(install::clean(&env, None).unwrap(), Vec::<String>::new());
    // and the next fetch of the projector begins at its first byte
    stopped();
    assert_eq!(server.1.lock().unwrap().last().unwrap(), "");

    // a file of someone under the name of the part: it stays, and
    // is no file of the installation any more
    let theirs = vec![7u8; fs::read(&part).unwrap().len()];
    fs::write(&part, &theirs).unwrap();
    assert_eq!(
        install::clean(&env, None).unwrap(),
        [format!(
            "left {}: it is not the part that an installation left any more, and is no file of this installation now",
            part.display()
        )]
    );
    assert_eq!(fs::read(&part).unwrap(), theirs);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(!saved.entries.contains(&Entry::Kept(part.clone())));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&part).unwrap(), theirs);

    // where nothing is installed there is nothing to clean
    let empty = tempfile::tempdir().unwrap();
    let nowhere = Env::of(&[("HOME", empty.path())]);
    assert_eq!(
        install::clean(&nowhere, None).unwrap(),
        Vec::<String>::new()
    );
    assert_eq!(fs::read_dir(empty.path()).unwrap().count(), 0);
}

/// The part that a fetch left in an installation whose directory
/// was named is said with a command that names the directory, as
/// one argument of a shell though it has a space in it: the command
/// takes that part away and leaves the part of the installation of
/// the system, which the command without a directory is of.
#[test]
fn the_command_that_takes_a_part_away_names_the_directory_that_was_named() {
    let big: Vec<u8> = (0..(1u32 << 20)).map(|i| (i % 249) as u8).collect();
    let top = tempfile::tempdir().unwrap();
    let (offered, _server) = with_projector(&big);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let named = top.path().join("other folder").join("it's here");
    let there = Asked {
        dir: Some(named.clone()),
        settings: Some(top.path().join("other.json")),
        ..a.clone()
    };
    // each installation is stopped while it fetches the projector
    let stopped = |a: &Asked| {
        let stop = a.stop.clone();
        let mut projector = false;
        let done = install::install(&env, a, &mut |s| {
            projector |= s == Said::Part(install::FETCHING[1]);
            if projector && matches!(s, Said::Fetched { done, .. } if done > 0) {
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        })
        .unwrap();
        stop.store(false, std::sync::atomic::Ordering::Relaxed);
        let part = part_of(&done.places.models, model::PICTURE_PROJECTOR, &big);
        assert!(fs::metadata(&part).unwrap().len() > 0);
        (done.notes, part)
    };
    let (of_system, part) = stopped(&a);
    assert_eq!(
        part,
        part_of(
            &home.join(".local/share/aildb/models"),
            model::PICTURE_PROJECTOR,
            &big
        )
    );
    assert!(
        of_system[0].ends_with("; aildb-installer --clean-cache takes it away"),
        "{of_system:?}"
    );
    let (notes, other) = stopped(&there);
    assert!(other.starts_with(fs::canonicalize(&named).unwrap()));
    let files = fs::canonicalize(&named).unwrap();
    let command = format!(
        "aildb-installer --clean-cache --dir '{}'",
        files.display().to_string().replace('\'', "'\\''")
    );
    assert!(
        notes[0].ends_with(&format!("; {command} takes it away")),
        "{notes:?}"
    );

    // the command as a shell reads it, from another directory
    let bin = top.path().join("bin");
    fs::create_dir(&bin).unwrap();
    std::os::unix::fs::symlink(
        env!("CARGO_BIN_EXE_aildb-installer"),
        bin.join("aildb-installer"),
    )
    .unwrap();
    let run = |command: &str| {
        let out = std::process::Command::new("sh")
            .args(["-c", command])
            .env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("HOME", &home)
            .current_dir(top.path())
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let left = fs::metadata(&other).unwrap().len();
    assert_eq!(
        run(&command),
        format!("removed {}, {left} bytes\n", other.display())
    );
    assert!(!other.exists() && part.is_file());
    // and the one without a directory is of the other installation
    let left = fs::metadata(&part).unwrap().len();
    assert_eq!(
        run("aildb-installer --clean-cache"),
        format!("removed {}, {left} bytes\n", part.display())
    );
    assert!(!part.exists());
}

/// The two files of a revision of a model of pictures that stay
/// when the next is installed are said in one note: how many and
/// about how much, and where, in the installation that made them
/// the files of before. The installation after it says the first
/// without the paths, and counts a file that was changed since as
/// it is on the disk.
#[test]
fn the_files_of_the_revision_before_are_said_once_with_their_paths() {
    const NEXT_MODEL: &[u8] = b"the next revision of the model of pictures";
    const NEXT_PROJECTOR: &[u8] = b"and the next revision of its projector";
    let models = |home: &Path| home.join(".local/share/aildb/models");
    let top = tempfile::tempdir().unwrap();
    let (offered, _servers) = pictures(PROJECTOR);
    let (env, mut a, home) = asked(top.path(), Model::Fetch(offered));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);

    let first = serve(NEXT_MODEL.to_vec(), Answer::File);
    let second = serve(NEXT_PROJECTOR.to_vec(), Answer::File);
    let remote = |served: &common::Served, body: &[u8]| Remote {
        url: served.0.clone(),
        sha256: sha256(body),
        bytes: body.len() as u64,
    };
    a.model = Some(Model::Fetch(model::Offered {
        remote: remote(&first, NEXT_MODEL),
        projector: Some((
            model::PICTURE_PROJECTOR.to_string(),
            remote(&second, NEXT_PROJECTOR),
        )),
        ..model::pictures()
    }));
    const KEPT: &str = "2 files of this model that were installed before are kept, less than 1 MB as they are on the disk now, since an index that was made with them reads them where they are. A removal takes them away, and so does an installation with --drop-old-models, each while it is the file that was installed; an index of them is then given its model again";
    let model = file_of(&models(&home), model::PICTURE_FILE, PICTURES);
    let projector = file_of(&models(&home), model::PICTURE_PROJECTOR, PROJECTOR);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(
        done.notes,
        [format!(
            "{KEPT}: {}, {}",
            model.display(),
            projector.display()
        )]
    );
    // again: the same files stay, and their paths are not said again
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, [KEPT]);
    // a file that was changed since is counted as it is, though an
    // installation that is asked to drop them leaves it
    fs::write(&model, vec![7u8; 2_000_000]).unwrap();
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, [KEPT.replace("less than 1 MB", "about 2 MB")]);
    a.drop_old_models = true;
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].starts_with(&format!(
            "{} is not the file that an installation left any more",
            model.display()
        )),
        "{:?}",
        done.notes
    );
    assert_eq!(fs::read(&model).unwrap(), vec![7u8; 2_000_000]);
    assert!(!projector.exists());
}

/// What an installation says it fetches is what is missing of the
/// model once the files that are there were read: the whole model
/// where none is, nothing where every file is, with the part named
/// for the reading that it does, and the one file that is missing by
/// its name. What a person is told before, by the manifest and the
/// length of each file, says the same.
#[test]
fn what_is_said_to_be_fetched_is_what_is_missing() {
    let top = tempfile::tempdir().unwrap();
    let (offered, servers) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered.clone()));
    let places = system::places(&env, None).unwrap();
    let models = home.join(".local/share/aildb/models");
    let projector = file_of(&models, model::PICTURE_PROJECTOR, PROJECTOR);
    // the parts and what is said of the model, without the bytes
    // and the reads
    let said = |a: &Asked| {
        let mut all = Vec::new();
        let done = install::install(&env, a, &mut |s| {
            if !matches!(s, Said::Fetched { .. } | Said::Read(_)) {
                all.push(s);
            }
        })
        .unwrap();
        assert!(done.notes.is_empty(), "{:?}", done.notes);
        let from = all
            .iter()
            .position(|s| {
                matches!(s, Said::Model { .. } | Said::There { .. })
                    || *s == Said::Part(install::CHECKING)
            })
            .unwrap();
        all.split_off(from)
    };
    let requests = || {
        (
            servers[0].1.lock().unwrap().len(),
            servers[1].1.lock().unwrap().len(),
        )
    };
    let name = "Qwen3-VL-Embedding-2B".to_string();

    // nothing is there: the model is fetched whole, and nothing is
    // checked before
    assert_eq!(install::there(&places, &offered), [false, false]);
    assert_eq!(
        said(&a),
        [
            Said::Model {
                name: name.clone(),
                size: offered.size(),
            },
            Said::Part(install::FETCHING[0]),
            Said::Part(install::FETCHING[1]),
            Said::Part(install::NAMING),
        ]
    );
    assert_eq!(requests(), (1, 1));

    // both files are there: they are read, nothing is fetched, and
    // no part of a fetch is said
    assert_eq!(install::there(&places, &offered), [true, true]);
    assert_eq!(
        said(&a),
        [
            Said::Part(install::CHECKING),
            Said::There { name: name.clone() },
            Said::Part(install::NAMING),
        ]
    );
    assert_eq!(requests(), (1, 1));
    assert_eq!(
        model::there_line(&name),
        "the model Qwen3-VL-Embedding-2B is installed already: nothing is fetched"
    );

    // the projector is gone: it alone is fetched, and is named
    fs::remove_file(&projector).unwrap();
    assert_eq!(install::there(&places, &offered), [true, false]);
    let size = "less than 1 MB, the file mmproj-Qwen3-VL-Embedding-2B-F16.gguf: its other \
                file is installed already";
    assert_eq!(offered.still(&[true, false]).as_deref(), Some(size));
    assert_eq!(
        said(&a),
        [
            Said::Part(install::CHECKING),
            Said::Model {
                name: name.clone(),
                size: size.to_string(),
            },
            Said::Part(install::FETCHING[0]),
            Said::Part(install::FETCHING[1]),
            Said::Part(install::NAMING),
        ]
    );
    assert_eq!(requests(), (1, 2));
    assert_eq!(
        model::fetched_line(&name, size),
        "the model Qwen3-VL-Embedding-2B is fetched: less than 1 MB, the file \
         mmproj-Qwen3-VL-Embedding-2B-F16.gguf: its other file is installed already"
    );

    // what is still fetched of a model, by the files that are there
    let whole = model::pictures();
    assert_eq!(whole.still(&[false, false]), Some(whole.size()));
    assert_eq!(whole.still(&[]), Some(whole.size()));
    assert_eq!(whole.still(&[true, true]), None);
    assert_eq!(
        whole.still(&[false, true]).as_deref(),
        Some(
            "about 1.1 GB, the file Qwen3-VL-Embedding-2B-Q4_K_M.gguf: its other file is \
             installed already"
        )
    );
    assert_eq!(model::nomic().still(&[true]), None);
    assert_eq!(
        model::nomic().still(&[false]).as_deref(),
        Some("about 84 MB")
    );

    // a file of the right length that the manifest does not list is
    // not said to be installed, nor one of another length that it
    // lists: the installation reads the first, and fetches the other
    let file = file_of(&models, model::PICTURE_FILE, PICTURES);
    fs::write(&file, &PICTURES[1..]).unwrap();
    assert_eq!(install::there(&places, &offered), [false, true]);
    fs::write(&file, PICTURES).unwrap();
    let other = system::places(&env, Some(&top.path().join("other"))).unwrap();
    assert_eq!(install::there(&other, &offered), [false, false]);
}
