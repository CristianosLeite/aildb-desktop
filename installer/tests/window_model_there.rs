//! The step of the options of the installer, drawn by the simulator
//! of iced, over an installation that has files of the model that
//! the answer chooses: what the step says is fetched is what is
//! still missing, which is nothing where every file is there.
//!
//! With `AILDB_GUI_SHOTS=DIRECTORY` in the environment the step is
//! also written there as PNG files, for a person to look at.
#![cfg(all(feature = "window", target_os = "linux"))]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use aildb_installer::fetch::Remote;
use aildb_installer::manifest::Manifest;
use aildb_installer::model::{self, Offered};
use aildb_installer::payload::Payload;
use aildb_installer::system::{self, Env};
use aildb_installer::wizard::{Chosen, Message, Setup, Step, Wizard};
use common::{CARD, PROCESSOR, aildb, payload_of};
use iced_test::core::{Settings as CoreSettings, Size};
use iced_test::{Simulator, selector};

const WINDOW: Size = Size::new(900.0, 780.0);

fn sim(w: &Wizard) -> Simulator<'_, Message> {
    Simulator::with_size(CoreSettings::default(), WINDOW, w.view())
}

/// What the user does to the window as it is drawn now, and the
/// messages that came of it given to the state.
fn act(w: &mut Wizard, what: impl FnOnce(&mut Simulator<'_, Message>)) {
    let mut ui = sim(w);
    what(&mut ui);
    let messages: Vec<Message> = ui.into_messages().collect();
    for m in messages {
        drop(w.update(m));
    }
}

fn shot(w: &Wizard, name: &str) {
    let mut ui = sim(w);
    let snapshot = ui.snapshot(&w.theme()).unwrap();
    if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
        for old in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let file = old.file_name().to_string_lossy().into_owned();
            if file.starts_with(&format!("{name}-")) && file.ends_with(".png") {
                let _ = fs::remove_file(old.path());
            }
        }
        snapshot.matches_image(Path::new(&dir).join(name)).unwrap();
    }
}

/// The models that are offered, with the sizes of their files and
/// no server behind them.
fn setup(top: &Path) -> Setup {
    let home = top.join("home");
    fs::create_dir_all(home.join(".local/bin")).unwrap();
    let path = top.join("vulkan.tar.gz");
    fs::write(&path, payload_of(&aildb(&[PROCESSOR, CARD]))).unwrap();
    let bin = home.join(".local/bin");
    let env = Env::of(&[("HOME", home.as_path()), ("PATH", bin.as_path())]);
    let nowhere = |remote: Remote| Remote {
        url: "http://127.0.0.1:1/file".to_string(),
        ..remote
    };
    Setup {
        settings: system::settings(&env),
        env,
        payloads: vec![("vulkan".to_string(), Payload::File(path))],
        cuda: None,
        model: Offered {
            remote: nowhere(model::remote()),
            ..model::nomic()
        },
        card_model: Offered {
            remote: nowhere(model::card_remote()),
            ..model::qwen3()
        },
        speech_model: aildb_installer::model::speech(),
        speech_card_model: aildb_installer::model::speech_card(),
        picture_model: Offered {
            remote: nowhere(model::picture_remote()),
            projector: Some((
                model::PICTURE_PROJECTOR.to_string(),
                nowhere(model::picture_projector_remote()),
            )),
            ..model::pictures()
        },
        uninstaller: None,
        dir: None,
    }
}

/// A file of so many bytes that holds none: the step looks at the
/// length of a file and reads nothing of it.
fn of_length(path: &Path, bytes: u64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::File::create(path).unwrap().set_len(bytes).unwrap();
}

#[test]
fn the_step_of_the_options_says_what_is_still_fetched() {
    let top = tempfile::tempdir().unwrap();
    let mut w = Wizard::new(setup(top.path()), false);
    w.variant = "vulkan".to_string();
    w.step = Step::Options;
    let places = system::places(&w.setup.env, None).unwrap();
    let pictures = w.setup.picture_model.clone();
    let files: Vec<(PathBuf, Remote)> = pictures
        .files()
        .into_iter()
        .map(|(name, remote)| {
            (
                model::place(&places.models, name, &remote.sha256),
                remote.clone(),
            )
        })
        .collect();

    // nothing is installed: every file of either model is fetched
    const NOTHING: &str = "Without pictures and videos: Qwen3-Embedding-0.6B, about 0.6 GB. With them: \
                           Qwen3-VL-Embedding-2B, about 1.9 GB, in two files.";
    const ALL: &str = "Download: Qwen3-VL-Embedding-2B, about 1.9 GB, in two files. It embeds \
                       texts too, and is larger and slower than the model of texts.";
    assert_eq!(w.there(&pictures), [false, false]);
    act(&mut w, |ui| {
        ui.find(NOTHING).unwrap();
        ui.click(selector::id("pictures-yes")).unwrap();
    });
    assert_eq!(w.chosen(), Some(Chosen::Pictures));
    act(&mut w, |ui| {
        ui.find(ALL).unwrap();
    });

    // files of the length of the model's that no installation lists
    // are not said to be installed: nothing says whose they are
    for (path, remote) in &files {
        of_length(path, remote.bytes);
    }
    assert_eq!(w.there(&pictures), [false, false]);

    // an installation that lists both: nothing is fetched, and the
    // step says so in the place of a download
    let at = places.files.join(Manifest::NAME);
    let mut manifest = Manifest::new("0.2.0", "vulkan");
    manifest.bind(&at);
    for (path, remote) in &files {
        manifest.kept_as(path, &remote.sha256).unwrap();
    }
    manifest.save(&at).unwrap();
    assert_eq!(w.there(&pictures), [true, true]);
    shot(&w, "installer-options-pictures-there");
    act(&mut w, |ui| {
        ui.find(
            "Qwen3-VL-Embedding-2B is installed already: nothing is fetched. Its files are \
             checked when the installation runs.",
        )
        .unwrap();
        assert!(ui.find(ALL).is_err());
        // the model of texts is not installed, and is fetched whole
        ui.click(selector::id("pictures-no")).unwrap();
    });
    act(&mut w, |ui| {
        ui.find("Download: Qwen3-Embedding-0.6B, about 0.6 GB.")
            .unwrap();
    });
    // and before an answer, of either model
    for answer in &mut w.answers {
        answer.1 = None;
    }
    act(&mut w, |ui| {
        ui.find(
            "Without pictures and videos: Qwen3-Embedding-0.6B, about 0.6 GB. With them: \
             Qwen3-VL-Embedding-2B, installed already.",
        )
        .unwrap();
        ui.click(selector::id("pictures-yes")).unwrap();
    });

    // one of the two files is gone, or is of another length: the
    // other is there, and what is fetched is the one, by its name
    fs::remove_file(&files[0].0).unwrap();
    assert_eq!(w.there(&pictures), [false, true]);
    shot(&w, "installer-options-pictures-one-there");
    act(&mut w, |ui| {
        ui.find(
            "Download: Qwen3-VL-Embedding-2B, about 1.1 GB, the file \
             Qwen3-VL-Embedding-2B-Q4_K_M.gguf: its other file is installed already. It \
             embeds texts too, and is larger and slower than the model of texts.",
        )
        .unwrap();
    });
    of_length(&files[0].0, files[0].1.bytes - 1);
    assert_eq!(w.there(&pictures), [false, true]);
    of_length(&files[0].0, files[0].1.bytes);
    assert_eq!(w.there(&pictures), [true, true]);

    // another directory of the files has no installation: the line
    // follows the field
    let other = top.path().join("other");
    drop(w.update(Message::Dir(other.display().to_string())));
    assert_eq!(w.there(&pictures), [false, false]);
    act(&mut w, |ui| {
        ui.find(ALL).unwrap();
    });
}
