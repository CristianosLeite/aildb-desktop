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

/// The part of the file `name` of a model while it is fetched, for
/// the file with these bytes.
fn part_of(models: &Path, name: &str, body: &[u8]) -> PathBuf {
    model::part(models, name, &sha256(body))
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
        done.notes[0].ends_with("its fetch was stopped"),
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
        parts[parts.len() - 2..],
        ["Fetching the model", "Fetching the projector of the model"]
    );
    let models = home.join(".local/share/aildb/models");
    let (file, projector) = (
        models.join(model::PICTURE_FILE),
        models.join(model::PICTURE_PROJECTOR),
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
        models.join(model::PICTURE_FILE),
        models.join(model::PICTURE_PROJECTOR),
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
        done.notes[0].ends_with("its fetch was stopped"),
        "{:?}",
        done.notes
    );
    let models = home.join(".local/share/aildb/models");
    assert!(models.join(model::PICTURE_FILE).is_file());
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
    fs::create_dir_all(&models).unwrap();
    fs::write(models.join(model::PICTURE_PROJECTOR), b"of a person").unwrap();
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
    let projector = models(&home).join(model::PICTURE_PROJECTOR);
    let mut put = false;
    let done = install::install(&env, &a, &mut |s| {
        if fetching(&s) && !put {
            put = true;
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
    assert!(!models(&home).join(model::PICTURE_FILE).exists());

    // and while the projector itself is fetched: the file that was
    // fetched does not take the name
    let top = tempfile::tempdir().unwrap();
    let (offered, [_, second]) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let projector = models(&home).join(model::PICTURE_PROJECTOR);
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
    let projector = models(&home).join(model::PICTURE_PROJECTOR);
    fs::create_dir_all(models(&home)).unwrap();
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
        models(&home).join(model::PICTURE_FILE),
        models(&home).join(model::PICTURE_PROJECTOR),
    );
    fs::create_dir_all(models(&home)).unwrap();
    fs::write(&file, PICTURES).unwrap();
    fs::write(&projector, PROJECTOR).unwrap();
    let done = install::install(&env, &a, &mut |s| {
        if s == Said::Part("Fetching the projector of the model") {
            fs::rename(&file, top.path().join("away")).unwrap();
        }
    })
    .unwrap();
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
        models(&home).join(model::PICTURE_FILE),
        models(&home).join(model::PICTURE_PROJECTOR),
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
    let file = models(&home).join(model::PICTURE_FILE);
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
    let file = models(&home).join(model::PICTURE_FILE);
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
    fs::write(&file, b"of a person").unwrap();
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&file).unwrap(), b"of a person");

    // the model of an installation before, which this one did not
    // fetch, is held to the same: another file under its name is not
    // listed by the installation over it
    let top = tempfile::tempdir().unwrap();
    let (offered, [_, second]) = pictures(PROJECTOR);
    let (env, a, home) = asked(top.path(), Model::Fetch(offered));
    let file = models(&home).join(model::PICTURE_FILE);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert!(saved(&home).contains(&Entry::Kept(file.clone())));
    *second.2.lock().unwrap() = Answer::Missing;
    fs::remove_file(models(&home).join(model::PICTURE_PROJECTOR)).unwrap();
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
                assert!(!entries.contains(&Entry::Kept(models(home).join(failed))));
                for name in fetched {
                    assert!(entries.contains(&Entry::Kept(models(home).join(name))));
                }
            }
            // a fetch of someone else under that name, begun later
            fs::create_dir_all(part.parent().unwrap()).unwrap();
            fs::write(&part, b"of a person").unwrap();
            assert!(install::uninstall(env, None).unwrap().is_empty());
            assert_eq!(fs::read(&part).unwrap(), b"of a person");
            for name in fetched {
                assert!(!models(home).join(name).exists());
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
        done.notes[0].ends_with("its fetch was stopped"),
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
        assert!(!models(home).join(name).exists());
        assert!(!a.settings.as_ref().unwrap().exists());
        for entries in [&done.manifest.entries, &saved(home)] {
            assert!(!entries.contains(&Entry::Kept(part.clone())));
            assert!(!entries.contains(&Entry::Kept(models(home).join(name))));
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
    assert!(!models(&home).join(model::PICTURE_FILE).exists());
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
            assert!(entries.contains(&Entry::Kept(models(&home).join(model::PICTURE_FILE))));
        }
        // a fetch of someone else under that name, then or later
        fs::create_dir_all(part.parent().unwrap()).unwrap();
        fs::write(&part, b"of a person").unwrap();
        assert!(install::uninstall(&env, None).unwrap().is_empty());
        assert_eq!(fs::read(&part).unwrap(), b"of a person");
        assert!(aside.is_file());
        assert!(!models(&home).join(model::PICTURE_FILE).exists());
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
    let file = home
        .join(".local/share/aildb/models")
        .join(model::PICTURE_FILE);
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
/// the file is taken away, or written over by a later installation,
/// only while it has that sum: one that was changed since stays,
/// is listed no more, and a line names it. A manifest of before,
/// which has no sum, is read: its model is taken away where it is a
/// model that the installer offers, and stays otherwise.
#[test]
fn a_model_that_was_changed_since_it_was_installed_stays() {
    const EDITED: &[u8] = b"a model of GGUF, and a line of a person";
    const NEXT: &[u8] = b"another revision of that model";
    let at = |home: &Path| home.join(".local/share/aildb").join(Manifest::NAME);
    let file = |home: &Path| home.join(".local/share/aildb/models").join(model::FILE);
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
            )),
            "{:?}",
            done.notes
        );
        assert!(!done.manifest.entries.contains(&Entry::Kept(file(home))));
        let saved = Manifest::load(&at(home)).unwrap();
        assert!(!saved.entries.contains(&Entry::Kept(file(home))));
        assert!(saved.sums.is_empty());
        assert_eq!(fs::read(file(home)).unwrap(), EDITED);
        assert!(no_part(file(home).parent().unwrap()));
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

    // changed, and installed over: it is not written over, by the
    // same model or by another revision of it, and the removal
    // leaves it
    for next in [BODY, NEXT] {
        let top = tempfile::tempdir().unwrap();
        let (env, mut a, home, server) = installed(top.path());
        fs::write(file(&home), EDITED).unwrap();
        let other = serve(next.to_vec(), Answer::File);
        a.model = Some(Model::Fetch(offered(remote_of(&other.0, next))));
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        left_by(&done, &home);
        assert_eq!(server.1.lock().unwrap().len(), 1);
        assert!(other.1.lock().unwrap().is_empty());
        assert!(install::uninstall(&env, None).unwrap().is_empty());
        assert_eq!(fs::read(file(&home)).unwrap(), EDITED);
    }

    // as it was, and another revision is installed over it: that
    // one is fetched and has the name, with its sum
    let top = tempfile::tempdir().unwrap();
    let (env, mut a, home, _) = installed(top.path());
    let other = serve(NEXT.to_vec(), Answer::File);
    a.model = Some(Model::Fetch(offered(remote_of(&other.0, NEXT))));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(fs::read(file(&home)).unwrap(), NEXT);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert_eq!(saved.sums.get(&file(&home)), Some(&sha256(NEXT)));
    // and the same when the file is changed while the other is
    // fetched: it stays, with what was fetched beside it
    let (env, mut a, home, _) = installed(&top.path().join("while"));
    let other = serve(NEXT.to_vec(), Answer::File);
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
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(
        done.notes[0].contains("is there already"),
        "{:?}",
        done.notes
    );
    assert_eq!(fs::read(file(&home)).unwrap(), EDITED);
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(!saved.entries.contains(&Entry::Kept(file(&home))));
    let part = part_of(file(&home).parent().unwrap(), model::FILE, NEXT);
    assert!(saved.entries.contains(&Entry::Kept(part.clone())));
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(file(&home)).unwrap(), EDITED);
    assert!(!part.exists());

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
            done.notes[0].ends_with("its fetch was stopped"),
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
    let projector = models(&home).join(model::PICTURE_PROJECTOR);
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
    assert!(
        saved
            .entries
            .contains(&Entry::Kept(models(&home).join(model::PICTURE_FILE)))
    );
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    theirs(&part);
    assert!(!models(&home).join(model::PICTURE_FILE).exists());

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

/// A revision of a model that cannot be fetched over the one that
/// is installed leaves that one as it was: its files stay listed
/// with their sums, so the next installation fetches over them, and
/// the settings name them while they are of one revision.
#[test]
fn a_revision_that_cannot_be_fetched_leaves_the_one_that_was_installed() {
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
        let file = models(home).join(name);
        let saved = Manifest::load(&at(home)).unwrap();
        assert!(saved.entries.contains(&Entry::Kept(file.clone())), "{name}");
        assert_eq!(saved.sums.get(&file), Some(&sha256(body)), "{name}");
        assert_eq!(fs::read(&file).unwrap(), body, "{name}");
        assert!(no_part(&models(home)));
    };
    let named = |home: &Path| {
        let model = settings(&home.join(".config/aildb/gui.json"))["model"].clone();
        assert_eq!(
            model["file"],
            models(home).join(model::PICTURE_FILE).to_str().unwrap()
        );
        assert_eq!(
            model["projector"],
            models(home)
                .join(model::PICTURE_PROJECTOR)
                .to_str()
                .unwrap()
        );
    };
    // which of the two files have another revision, and which of
    // their servers has it not at first
    for (model, projector, fails) in [
        (false, true, 1),
        (true, true, 0),
        (true, true, 1),
        (true, false, 0),
    ] {
        let case = format!("{model} {projector} {fails}");
        let top = tempfile::tempdir().unwrap();
        let (first, _) = pictures(PROJECTOR);
        let (env, mut a, home) = asked(top.path(), Model::Fetch(first.clone()));
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert!(done.notes.is_empty(), "{:?}", done.notes);
        named(&home);

        let bodies = [
            if model { NEXT_MODEL } else { PICTURES },
            if projector { NEXT_PROJECTOR } else { PROJECTOR },
        ];
        let servers = [
            serve(bodies[0].to_vec(), Answer::File),
            serve(bodies[1].to_vec(), Answer::File),
        ];
        *servers[fails].2.lock().unwrap() = Answer::Missing;
        a.model = Some(Model::Fetch(model::Offered {
            remote: remote_of(&servers[0], bodies[0]),
            projector: Some((
                model::PICTURE_PROJECTOR.to_string(),
                remote_of(&servers[1], bodies[1]),
            )),
            ..first
        }));
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert!(
            done.notes
                .last()
                .unwrap()
                .starts_with("the model was not installed"),
            "{case}: {:?}",
            done.notes
        );
        assert_eq!(servers[fails].1.lock().unwrap().len(), 1, "{case}");
        // the file whose revision was not fetched is the one that was
        // installed, and the manifest has it with the sum of then
        let was = [PICTURES, PROJECTOR];
        let names = [model::PICTURE_FILE, model::PICTURE_PROJECTOR];
        listed(&home, names[fails], was[fails]);
        // the model came first: with it fetched and the projector
        // not, the two are of two revisions, and the settings name
        // no model; otherwise they name the pair that was installed
        let mixed = fails == 1 && model;
        match mixed {
            true => {
                listed(&home, names[0], NEXT_MODEL);
                assert!(
                    settings(&home.join(".config/aildb/gui.json"))["model"].is_null(),
                    "{case}"
                );
                assert_eq!(done.notes.len(), 2, "{:?}", done.notes);
                assert!(done.notes[0].contains("names no model any more"));
            }
            false => {
                listed(&home, names[1 - fails], was[1 - fails]);
                named(&home);
                assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
            }
        }

        // the server has it now: it is asked again, and the pair is
        // the next revision, with its sums
        *servers[fails].2.lock().unwrap() = Answer::File;
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert!(done.notes.is_empty(), "{case}: {:?}", done.notes);
        assert_eq!(servers[fails].1.lock().unwrap().len(), 2, "{case}");
        listed(&home, names[0], bodies[0]);
        listed(&home, names[1], bodies[1]);
        named(&home);
        assert!(install::uninstall(&env, None).unwrap().is_empty());
        assert!(!home.join(".local/share/aildb").exists(), "{case}");
    }

    // and a model of one file
    let top = tempfile::tempdir().unwrap();
    let file = |home: &Path| models(home).join(model::FILE);
    let server = serve(BODY.to_vec(), Answer::File);
    let (env, mut a, home) = asked(top.path(), Model::Fetch(offered(remote_of(&server, BODY))));
    install::install(&env, &a, &mut |_| {}).unwrap();
    let next = serve(NEXT_MODEL.to_vec(), Answer::Missing);
    a.model = Some(Model::Fetch(offered(remote_of(&next, NEXT_MODEL))));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    listed(&home, model::FILE, BODY);
    let gui = home.join(".config/aildb/gui.json");
    assert_eq!(
        settings(&gui)["model"]["file"],
        file(&home).to_str().unwrap()
    );
    *next.2.lock().unwrap() = Answer::File;
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    assert_eq!(next.1.lock().unwrap().len(), 2);
    listed(&home, model::FILE, NEXT_MODEL);
    assert_eq!(
        settings(&gui)["model"]["file"],
        file(&home).to_str().unwrap()
    );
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
        fs::read(models(&home).join(model::PICTURE_PROJECTOR)).unwrap(),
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
    let projector = models(&home).join(model::PICTURE_PROJECTOR);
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
        fs::read(models(&home).join(model::PICTURE_PROJECTOR)).unwrap(),
        big
    );
    let saved = Manifest::load(&at(&home)).unwrap();
    assert!(!saved.entries.contains(&Entry::Kept(part.clone())));
    assert!(saved.parts.is_empty());
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(fs::read(&part).unwrap(), theirs);
}

/// The first file of the model that an installation was asked for.
fn a_remote(asked: &Asked) -> Remote {
    match &asked.model {
        Some(Model::Fetch(offered)) => offered.remote.clone(),
        _ => panic!("no model is fetched"),
    }
}
