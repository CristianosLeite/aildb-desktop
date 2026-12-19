//! The licences: every crate of the executables is named with its
//! texts, nothing is written before the agreement, and each thing
//! that has a licence of its own asks for its own.

mod common;

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

// of the one test that only Linux runs
#[cfg(target_os = "linux")]
use aildb::error::Error;
use aildb_installer::install::{self, Asked};
use aildb_installer::licences::{self, Agreed};
#[cfg(target_os = "linux")]
use aildb_installer::manifest::Manifest;
use aildb_installer::model::{self, Model};
use aildb_installer::payload::Payload;
use aildb_installer::system::{Env, Wanted};

/// The packages of `Cargo.lock`, by their names.
fn locked() -> BTreeSet<String> {
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../Cargo.lock");
    std::fs::read_to_string(lock)
        .unwrap()
        .lines()
        .filter_map(|l| l.strip_prefix("name = \""))
        .map(|l| l.trim_end_matches('"').to_string())
        .collect()
}

#[test]
fn every_crate_of_the_executables_is_named() {
    let named = licences::third_party();
    let names: BTreeSet<&str> = named
        .iter()
        .map(|l| l.of.split(' ').next().unwrap())
        .collect();
    // what the window is drawn with, what the engine is, what the
    // installer fetches and unpacks with, and aildb itself
    for name in [
        "iced",
        "wgpu",
        "llama-cpp-2",
        "llama-cpp-sys-2",
        "ureq",
        "rustls",
        "ring",
        "tar",
        "flate2",
        "serde_json",
        "pdf-extract",
        "rayon",
        "aildb",
        "aildb-desktop",
    ] {
        assert!(names.contains(name), "{name} is not named");
    }
    // none that Cargo.lock has not, and each with a licence and a
    // version
    let locked = locked();
    for licence in named {
        let (name, version) = licence.of.split_once(' ').unwrap();
        assert!(locked.contains(name), "{name} is in no Cargo.lock");
        assert!(
            version.chars().next().unwrap().is_ascii_digit(),
            "{}",
            licence.of
        );
        assert!(!licence.licence.is_empty(), "{} has no licence", licence.of);
    }
    // what only a test uses is in no executable
    assert!(!names.contains("iced_test") && !names.contains("tempfile"));
    assert!(
        named.len() > 100 && named.len() <= locked.len(),
        "{}",
        named.len()
    );

    // llama.cpp is among the texts of the crate that carries it
    let llama = named
        .iter()
        .find(|l| l.of.starts_with("llama-cpp-sys-2 "))
        .unwrap();
    assert!(
        llama
            .texts
            .iter()
            .any(|(name, text)| *name == "llama.cpp/LICENSE" && text.contains("The ggml authors")),
        "{:?}",
        llama.texts.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    // a text that many crates have is kept once, and is whole
    let apache = named.iter().find(|l| l.of.starts_with("ureq ")).unwrap();
    assert!(
        apache
            .texts
            .iter()
            .any(|(_, text)| text.contains("Apache License"))
    );
    let with_texts = named.iter().filter(|l| !l.texts.is_empty()).count();
    assert!(
        with_texts * 10 > named.len() * 7,
        "{with_texts} of {}",
        named.len()
    );
}

#[test]
fn the_licences_of_aildb_and_of_what_is_chosen() {
    let own = licences::own();
    assert_eq!(own.len(), 3);
    assert!(
        own[0].texts[0].1.contains("Apache License") && own[0].texts[0].1.contains("Version 2.0")
    );
    assert!(own[1].texts[0].1.contains("llama.cpp") && own[1].texts[0].1.contains("MIT License"));
    // what hears a recording and reads a video, each with its text,
    // and what the notice says of the patents of H.264
    let media = own[2].texts[0].1;
    for part in [
        "whisper.cpp",
        "Silero Team",
        "Mozilla Public",
        "Copyright (c) 2013, Cisco Systems",
        "does not come with it",
        "libvpx",
    ] {
        assert!(media.contains(part), "{part}");
    }
    let cuda = licences::cuda();
    // built without the text of NVIDIA, it says where the text is
    assert!(cuda.texts[0].1.contains(licences::CUDA_ADDRESS));
    assert!(licences::model().texts[0].1.contains("Apache License"));
    // each model that is offered has its licence, by what it is
    use aildb_installer::model;
    assert_eq!(licences::of_model(&model::nomic()), licences::model());
    assert_eq!(licences::of_model(&model::qwen3()), licences::card_model());
    let pictures = licences::of_model(&model::pictures());
    assert_eq!(pictures, licences::picture_model());
    assert_eq!(
        (
            pictures.of.as_str(),
            pictures.licence.as_str(),
            pictures.source.as_str()
        ),
        (
            "The model Qwen3-VL-Embedding-2B, by Alibaba Cloud, and its projector, as the \
             files of GGUF that gorse-io publishes of them",
            "Apache-2.0",
            "https://huggingface.co/gorse-io/Qwen3-VL-Embedding-2B-GGUF"
        )
    );
    assert!(pictures.texts[0].1.contains("Apache License"));
    // the files are fetched from the repository that is named
    for (_, remote) in model::pictures().files() {
        assert!(
            remote
                .url
                .starts_with(&format!("{}/resolve/", pictures.source))
        );
    }
    let all = licences::all();
    for part in [
        "llama.cpp, the embedding engine",
        "The libraries of NVIDIA CUDA",
        "The model nomic-embed-text v1.5, by Nomic AI",
        "The model Qwen3-Embedding-0.6B, by Alibaba Cloud",
        "The model Qwen3-VL-Embedding-2B, by Alibaba Cloud, and its projector",
        "https://huggingface.co/gorse-io/Qwen3-VL-Embedding-2B-GGUF",
        "==== crate iced ",
        "==== text 1 ",
    ] {
        assert!(all.contains(part), "{part}");
    }
}

#[test]
fn what_each_installation_needs_agreed_to() {
    let first = Agreed {
        licences: true,
        ..Default::default()
    };
    assert!(first.missing("cpu", false, false).is_empty());
    assert!(first.missing("vulkan", false, false).is_empty());
    assert_eq!(
        first.missing("cuda", false, false),
        ["the licence of the libraries of CUDA"]
    );
    assert_eq!(
        first.missing("cpu", true, false),
        ["the licence of the model"]
    );
    assert_eq!(Agreed::default().missing("cuda", true, false).len(), 3);
    assert!(Agreed::ALL.missing("cuda", true, false).is_empty());
    // what was not asked for is not counted
    let other = Agreed {
        licences: false,
        cuda: true,
        model: true,
        speech: true,
    };
    assert_eq!(other.missing("cpu", false, false).len(), 1);
    // the model of speech has an agreement of its own, asked where
    // it is fetched
    assert_eq!(
        first.missing("cpu", false, true),
        ["the licence of the model of speech"]
    );
    assert_eq!(Agreed::default().missing("cuda", true, true).len(), 4);
    assert!(Agreed::ALL.missing("cuda", true, true).is_empty());
}

fn asked(top: &Path, variant: &str, model: bool, agreed: Agreed) -> (Env, Asked) {
    let home = top.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(top.join("p.tar.gz"), common::payload()).unwrap();
    let asked = Asked {
        variant: variant.to_string(),
        payload: Payload::File(top.join("p.tar.gz")),
        dir: None,
        wanted: Wanted {
            path: true,
            shortcut: true,
            replace: false,
        },
        uninstaller: None,
        fallback: None,
        // a server that is not there: nothing is to reach it
        model: model.then(|| {
            Model::Fetch(model::Offered {
                remote: aildb_installer::fetch::Remote {
                    url: "http://127.0.0.1:1/model".to_string(),
                    ..model::remote()
                },
                ..model::nomic()
            })
        }),
        processor_model: None,
        settings: Some(home.join("gui.json")),
        speech: None,
        processor_speech: None,
        drop_old_models: false,
        stop: Default::default(),
        agreed,
        mcp: None,
    };
    (Env::of(&[("HOME", &home)]), asked)
}

#[cfg(target_os = "linux")]
#[test]
fn nothing_is_written_before_the_agreement() {
    let first = Agreed {
        licences: true,
        ..Default::default()
    };
    for (variant, model, agreed, missing) in [
        ("cpu", false, Agreed::default(), "the licences of aildb"),
        ("cuda", false, first, "the licence of the libraries of CUDA"),
        ("cpu", true, first, "the licence of the model"),
    ] {
        let top = tempfile::tempdir().unwrap();
        let (env, a) = asked(top.path(), variant, model, agreed);
        match install::install(&env, &a, &mut |_| panic!("it began")) {
            Err(Error::Usage(text)) => {
                assert!(text.starts_with("nothing is installed before these are agreed to: "));
                assert!(text.contains(missing), "{text}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(common::tree(&top.path().join("home")), []);
    }

    // agreed to, it is installed, and the manifest says to what and
    // when
    let top = tempfile::tempdir().unwrap();
    let (env, a) = asked(top.path(), "cuda", false, Agreed::ALL);
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(
        done.manifest.agreed,
        [
            "the licences of aildb, of llama.cpp and of the crates in them",
            "the licence of the libraries of CUDA"
        ]
    );
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(done.manifest.agreed_at <= now && done.manifest.agreed_at + 60 > now);
    let kept = Manifest::load(&done.places.files.join(Manifest::NAME)).unwrap();
    assert_eq!(kept.agreed, done.manifest.agreed);
    assert_eq!(kept.agreed_at, done.manifest.agreed_at);
}

#[test]
fn the_command_asks_for_the_agreement() {
    let top = tempfile::tempdir().unwrap();
    std::fs::write(top.path().join("p.tar.gz"), common::payload()).unwrap();
    let run = |args: &[&str]| {
        let done = Command::new(env!("CARGO_BIN_EXE_aildb-installer"))
            .args(args)
            .env_clear()
            .env("HOME", top.path().join("home"))
            .output()
            .unwrap();
        (
            done.status.code(),
            String::from_utf8(done.stdout).unwrap(),
            String::from_utf8(done.stderr).unwrap(),
        )
    };
    let payload = top.path().join("p.tar.gz");
    let (status, out, err) = run(&[
        "--silent",
        "--no-model",
        "--payload",
        payload.to_str().unwrap(),
    ]);
    assert_eq!(
        (status, out.as_str(), err.as_str()),
        (
            Some(2),
            "",
            "aildb-installer: nothing is installed before the licences are agreed to: \
             --licences prints them and --accept-licences agrees to them\n"
        )
    );
    assert!(!top.path().join("home").exists());

    // the texts are printed whole
    let (status, out, err) = run(&["--licences"]);
    assert_eq!((status, err.as_str()), (Some(0), ""));
    assert_eq!(out, licences::all());
    assert!(out.len() > 100_000);
}

/// An installation that is its files in a directory that is named,
/// and nothing of the system: on Windows the directory of the
/// commands and the shortcut are of the user who runs the test.
fn files_alone((env, mut asked): (Env, Asked)) -> (Env, Asked) {
    asked.dir = asked.settings.as_ref().map(|s| s.with_file_name("files"));
    asked.wanted.path = false;
    asked.wanted.shortcut = false;
    (env, asked)
}

#[test]
fn the_texts_stay_beside_the_executables() {
    // a variant for a card is asked for its devices once it is
    // written, and one that does not start is taken away: the
    // `aildb` of the payload of the tests is a script of the shell,
    // which Windows does not start
    #[cfg(unix)]
    {
        let top = tempfile::tempdir().unwrap();
        let (env, a) = files_alone(asked(top.path(), "cuda", false, Agreed::ALL));
        let done = install::install(&env, &a, &mut |_| {}).unwrap();
        assert_eq!(
            std::fs::read_to_string(done.places.files.join("THIRD-PARTY")).unwrap(),
            licences::THIRD_PARTY
        );
        assert_eq!(
            std::fs::read_to_string(done.places.files.join("NVIDIA-CUDA-LICENCE")).unwrap(),
            licences::cuda().texts[0].1
        );
    }
    // the text of NVIDIA is of its variant alone
    let other = tempfile::tempdir().unwrap();
    let (env, a) = files_alone(asked(other.path(), "cpu", false, Agreed::ALL));
    let done = install::install(&env, &a, &mut |_| {}).unwrap();
    assert_eq!(
        std::fs::read_to_string(done.places.files.join("THIRD-PARTY")).unwrap(),
        licences::THIRD_PARTY
    );
    assert!(!done.places.files.join("NVIDIA-CUDA-LICENCE").exists());
}
