//! The executable of the installer started with arguments: what it
//! prints and its status, and an installation without a window.

mod common;

use std::path::Path;
use std::process::Command;

fn run(home: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let done = Command::new(env!("CARGO_BIN_EXE_aildb-installer"))
        .args(args)
        .env_clear()
        .env("HOME", home)
        // no command of the machine is found, so that what the
        // installer says of it is the same on every machine
        .env("PATH", home.join(".local/bin"))
        .output()
        .unwrap();
    (
        done.status.code(),
        String::from_utf8(done.stdout).unwrap(),
        String::from_utf8(done.stderr).unwrap(),
    )
}

const USAGE: &str = "\
Usage: aildb-installer [--uninstall] [--dir DIRECTORY]
       aildb-installer --silent --accept-licences [--variant NAME] [--payload FILE]
                       [--dir DIRECTORY] [--no-path] [--no-shortcut] [--replace]
                       [--no-model | --model FILE | --picture-model] [--speech-model]
                       [--mcp DIRECTORY] [--drop-old-models]
       aildb-installer --licences
       aildb-installer --uninstall --silent [--dir DIRECTORY]
       aildb-installer --detect
       aildb-installer --clean-cache [--dir DIRECTORY]
       aildb-installer --version
";

#[test]
fn the_version_and_the_usage() {
    let top = tempfile::tempdir().unwrap();
    let version = format!("aildb-installer {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        assert_eq!(
            run(top.path(), &[flag]),
            (Some(0), version.clone(), String::new())
        );
    }
    // the help says each model that is fetched, with what, and about
    // how much it is
    let models = "
A model is fetched unless --no-model or --model FILE says otherwise:
  nomic-embed-text v1.5, about 84 MB, with the variant cpu
  Qwen3-Embedding-0.6B, about 0.6 GB, with a variant for a graphics card
  Qwen3-VL-Embedding-2B, about 1.9 GB, in two files, with --picture-model
    and any variant: it embeds pictures and the scenes of videos as well as texts,
    and is larger and slower than a model of texts
With --speech-model a model of speech is fetched beside the model, which hears
what is said in a recording or a video, in any language of Whisper:
  Whisper small, about 0.5 GB, with the variant cpu
  Whisper large-v3-turbo, about 0.6 GB, with a variant for a graphics card
The files of a model that was installed before stay, since an index that was
made with them reads them where they are. --drop-old-models takes away those
of the model that is installed, each while it is the file that was installed;
an index that was made with one is then given its model again in the window:
with the same bytes it keeps its records, and with another revision its
files are embedded again
A fetch that did not come to its end leaves what came, and the next goes on
from it: --clean-cache takes that away, of a model and of the variant of CUDA
";
    assert_eq!(
        run(top.path(), &["--help"]),
        (Some(0), format!("{USAGE}{models}"), String::new())
    );
    for args in [
        &["--version", "x"][..],
        &["install"],
        &["--silent", "--dir"],
        &["--silent", "--other"],
        // the window is opened by no argument, and by the removal
        // alone
        &["--no-model"],
        &["--picture-model"],
        &["--drop-old-models"],
        // one model at the most
        &[
            "--silent",
            "--accept-licences",
            "--picture-model",
            "--no-model",
        ],
        &[
            "--silent",
            "--accept-licences",
            "--picture-model",
            "--model",
            "m.gguf",
        ],
        &[
            "--silent",
            "--accept-licences",
            "--no-model",
            "--model",
            "m.gguf",
        ],
        &["--uninstall", "--replace"],
    ] {
        assert_eq!(
            run(top.path(), args),
            (Some(2), String::new(), USAGE.to_string()),
            "{args:?}"
        );
    }
    // an executable of a test carries no payload
    assert_eq!(
        run(top.path(), &["--silent", "--accept-licences"]),
        (
            Some(2),
            String::new(),
            "aildb-installer: this installer carries no payload: name one with --payload\n"
                .to_string()
        )
    );
    // and so it has nothing to choose from
    assert_eq!(
        run(top.path(), &["--detect"]),
        (Some(0), String::new(), String::new())
    );
    assert_eq!(
        run(
            top.path(),
            &["--silent", "--accept-licences", "--variant", "cuda"]
        ),
        (
            Some(2),
            String::new(),
            "aildb-installer: this installer has no variant cuda: it has none\n".to_string()
        )
    );
    assert_eq!(std::fs::read_dir(top.path()).unwrap().count(), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn installed_and_uninstalled_without_a_window() {
    let top = tempfile::tempdir().unwrap();
    let home = top.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let payload = top.path().join("p.tar.gz");
    std::fs::write(&payload, common::payload()).unwrap();
    let files = home.join(".local/share/aildb");

    let (status, out, err) = run(
        &home,
        &[
            "--silent",
            "--accept-licences",
            "--variant",
            "vulkan",
            "--payload",
            payload.to_str().unwrap(),
            // nothing is fetched by a test
            "--no-model",
        ],
    );
    assert_eq!(
        (status, out, err),
        (
            Some(0),
            format!(
                "aildb {} (vulkan) is installed in {}\n",
                env!("CARGO_PKG_VERSION"),
                files.display()
            ),
            String::new()
        )
    );
    // the installer is its own uninstaller, and beside the manifest
    // it needs no directory named
    let uninstaller = files.join("aildb-installer");
    assert_eq!(
        std::fs::read(&uninstaller).unwrap(),
        std::fs::read(env!("CARGO_BIN_EXE_aildb-installer")).unwrap()
    );
    let done = Command::new(&uninstaller)
        .args(["--uninstall", "--silent"])
        .env_clear()
        // another home, where nothing is installed
        .env("HOME", top.path())
        .output()
        .unwrap();
    assert_eq!(
        (done.status.code(), String::from_utf8(done.stdout).unwrap()),
        (Some(0), "aildb is uninstalled\n".to_string())
    );
    assert_eq!(common::tree(&home), []);

    let (status, out, err) = run(&home, &["--uninstall", "--silent"]);
    assert_eq!(
        (status, out, err),
        (
            Some(3),
            String::new(),
            format!(
                "aildb-installer: nothing is installed in {}\n",
                files.display()
            )
        )
    );
}

/// What the command line says is fetched is the model that the
/// installation fetches: the one of the processor where the variant
/// that was named lists no card here, and the model of pictures
/// with `--picture-model` whatever the variant lists. A file of
/// someone else under the name of each model keeps the test from
/// the network: nothing is fetched over it.
#[cfg(target_os = "linux")]
#[test]
fn the_model_that_is_said_to_be_fetched_is_the_one_that_is() {
    use aildb_installer::model;
    for (option, file, sum, line) in [
        (
            None,
            model::FILE,
            model::remote().sha256,
            "the model nomic-embed-text v1.5 is fetched: about 84 MB\n",
        ),
        (
            Some("--picture-model"),
            model::PICTURE_FILE,
            model::picture_remote().sha256,
            "the model Qwen3-VL-Embedding-2B is fetched: about 1.9 GB, in two files\n",
        ),
    ] {
        let top = tempfile::tempdir().unwrap();
        let home = top.path().join("home");
        let models = home.join(".local/share/aildb/models");
        // a file of a person where the model goes keeps the fetch
        // from the network
        let there = model::place(&models, file, &sum);
        std::fs::create_dir_all(there.parent().unwrap()).unwrap();
        std::fs::write(&there, b"of a person").unwrap();
        let payload = top.path().join("p.tar.gz");
        // its aildb starts and lists the processor alone
        let aildb = common::aildb(&[common::PROCESSOR]);
        std::fs::write(&payload, common::payload_of(&aildb)).unwrap();
        let mut args = vec![
            "--silent",
            "--accept-licences",
            "--variant",
            "vulkan",
            "--payload",
            payload.to_str().unwrap(),
            "--no-path",
            "--no-shortcut",
        ];
        args.extend(option);
        let (status, out, err) = run(&home, &args);
        assert_eq!(status, Some(0), "{err}");
        assert_eq!(
            out,
            format!(
                "{line}aildb {} (vulkan) is installed in {}\n",
                env!("CARGO_PKG_VERSION"),
                home.join(".local/share/aildb").display()
            )
        );
        assert!(
            err.contains("the variant vulkan does not compute on a card here: "),
            "{err}"
        );
        // the model for a card is said to be another only where it
        // was the one chosen
        assert_eq!(
            err.contains(
                "the model Qwen3-Embedding-0.6B is the one for a card, and nomic-embed-text v1.5 was chosen in its place"
            ),
            option.is_none(),
            "{err}"
        );
        assert!(
            err.contains("is there already and is not the model that is fetched"),
            "{err}"
        );
        assert_eq!(std::fs::read(&there).unwrap(), b"of a person");
    }
}

/// A directory and a payload named from the working directory are
/// kept as they are from every directory: the link leads to the
/// executable, and the uninstaller that is started elsewhere takes
/// the installation away.
#[cfg(target_os = "linux")]
#[test]
fn a_directory_named_from_the_working_directory() {
    let top = tempfile::tempdir().unwrap();
    let top = top.path().canonicalize().unwrap();
    let home = top.join("home");
    let (here, elsewhere) = (top.join("here"), top.join("elsewhere"));
    for dir in [&home, &here, &elsewhere] {
        std::fs::create_dir(dir).unwrap();
    }
    std::fs::write(top.join("p.tar.gz"), common::payload()).unwrap();
    let run = |program: &Path, cwd: &Path, args: &[&str]| {
        let done = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .env_clear()
            .env("HOME", &home)
            .env("PATH", home.join(".local/bin"))
            .output()
            .unwrap();
        (done.status.code(), String::from_utf8(done.stderr).unwrap())
    };
    let (status, err) = run(
        Path::new(env!("CARGO_BIN_EXE_aildb-installer")),
        &here,
        &[
            "--silent",
            "--accept-licences",
            "--payload",
            "../p.tar.gz",
            "--dir",
            "./relative",
            "--no-model",
        ],
    );
    assert_eq!(status, Some(0), "{err}");
    let files = here.join("relative");
    let link = home.join(".local/bin/aildb");
    assert_eq!(std::fs::read_link(&link).unwrap(), files.join("aildb"));
    assert!(link.exists(), "the link leads nowhere");
    let manifest = std::fs::read_to_string(files.join("installed.json")).unwrap();
    assert!(!manifest.contains("./relative"), "{manifest}");

    let (status, err) = run(
        &files.join("aildb-installer"),
        &elsewhere,
        &["--uninstall", "--silent"],
    );
    assert_eq!((status, err.as_str()), (Some(0), ""));
    assert!(!files.exists());
    assert!(std::fs::symlink_metadata(&link).is_err());
    assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
}

/// `--clean-cache` takes away what fetches left and says each file:
/// here a record of the installer, with no part, and a file of
/// someone beside it, which stays. It takes the directory of an
/// installation and no other argument.
// the directory of the installer is where Linux has it
#[cfg(target_os = "linux")]
#[test]
fn what_fetches_left_is_cleaned_without_a_window() {
    let top = tempfile::tempdir().unwrap();
    assert_eq!(
        run(top.path(), &["--clean-cache"]),
        (
            Some(0),
            "nothing of a fetch was there\n".to_string(),
            String::new()
        )
    );
    let dir = top.path().join(".cache/aildb-installer");
    std::fs::create_dir_all(&dir).unwrap();
    let sum = "0123456789abcdef".repeat(4);
    let record = dir.join("cuda-0123456789ab.json");
    let said = format!("{{\"sha256\": \"{sum}\", \"part\": null}}\n");
    std::fs::write(&record, &said).unwrap();
    let theirs = dir.join("notes");
    std::fs::write(&theirs, b"of a person").unwrap();
    assert_eq!(
        run(top.path(), &["--clean-cache"]),
        (
            Some(0),
            format!(
                "removed {}, {} bytes\nleft {}: nothing says that it is a file of this installer\n",
                record.display(),
                said.len(),
                theirs.display()
            ),
            String::new()
        )
    );
    assert!(!record.exists());
    assert_eq!(std::fs::read(&theirs).unwrap(), b"of a person");
    for args in [
        &["--clean-cache", "--silent"][..],
        &["--clean-cache", "--uninstall"],
    ] {
        assert_eq!(run(top.path(), args).0, Some(2), "{args:?}");
    }
}
