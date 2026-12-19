//! The step of the installation of the installer, drawn by the
//! simulator of iced, while the files of a model that are there are
//! read and nothing is fetched: the part is named for what it does,
//! and the line says that the model is installed already.
//!
//! With `AILDB_GUI_SHOTS=DIRECTORY` in the environment the step is
//! also written there as a PNG file, for a person to look at.
#![cfg(all(feature = "window", target_os = "linux"))]

mod common;

use std::fs;
use std::path::Path;

use aildb_installer::install::{self, Said};
use aildb_installer::model;
use aildb_installer::payload::Payload;
use aildb_installer::system::{self, Env};
use aildb_installer::wizard::{Message, Setup, Step, Wizard};
use common::{PROCESSOR, aildb, payload_of};
use iced_test::Simulator;
use iced_test::core::{Settings as CoreSettings, Size};

const WINDOW: Size = Size::new(900.0, 780.0);

fn sim(w: &Wizard) -> Simulator<'_, Message> {
    Simulator::with_size(CoreSettings::default(), WINDOW, w.view())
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

fn setup(top: &Path) -> Setup {
    let home = top.join("home");
    fs::create_dir_all(home.join(".local/bin")).unwrap();
    let path = top.join("cpu.tar.gz");
    fs::write(&path, payload_of(&aildb(&[PROCESSOR]))).unwrap();
    let bin = home.join(".local/bin");
    let env = Env::of(&[("HOME", home.as_path()), ("PATH", bin.as_path())]);
    Setup {
        settings: system::settings(&env),
        env,
        payloads: vec![("cpu".to_string(), Payload::File(path))],
        cuda: None,
        model: model::nomic(),
        card_model: model::qwen3(),
        speech_model: aildb_installer::model::speech(),
        speech_card_model: aildb_installer::model::speech_card(),
        picture_model: model::pictures(),
        uninstaller: None,
        dir: None,
    }
}

#[test]
fn the_step_of_the_installation_says_that_nothing_is_fetched() {
    let top = tempfile::tempdir().unwrap();
    let mut w = Wizard::new(setup(top.path()), false);
    w.variant = "cpu".to_string();
    w.step = Step::Installing;
    const THERE: &str = "Qwen3-VL-Embedding-2B is installed already: nothing is fetched.";

    // the files that are there are read before anything is known
    drop(w.update(Message::Said(Said::Part(install::CHECKING))));
    let sent: Vec<Message> = {
        let mut ui = sim(&w);
        ui.find("Checking the model that is installed").unwrap();
        assert!(ui.find("Fetching the model").is_err());
        assert!(ui.find(THERE).is_err());
        // nothing is fetched, so nothing is there to skip
        ui.click("Skip the model").unwrap();
        ui.into_messages().collect()
    };
    assert!(sent.is_empty());

    // each has the sum of the model: nothing is fetched, which is
    // said while they are read once more for the settings
    drop(w.update(Message::Said(Said::There {
        name: "Qwen3-VL-Embedding-2B".to_string(),
    })));
    drop(w.update(Message::Said(Said::Read(top.path().join("a.gguf")))));
    shot(&w, "installer-installing-model-there");
    {
        let mut ui = sim(&w);
        ui.find("Checking the model that is installed").unwrap();
        ui.find(THERE).unwrap();
        assert!(
            ui.find("Download: Qwen3-VL-Embedding-2B, about 1.9 GB, in two files.")
                .is_err()
        );
    }

    // a model of which a file is missing: the line is of that file,
    // beside the bytes of its fetch
    drop(w.update(Message::Said(Said::Model {
        name: "Qwen3-VL-Embedding-2B".to_string(),
        size: model::pictures().still(&[true, false]).unwrap(),
    })));
    drop(w.update(Message::Said(Said::Part(install::FETCHING[0]))));
    drop(w.update(Message::Said(Said::Part(install::FETCHING[1]))));
    drop(w.update(Message::Said(Said::Fetched {
        done: 1_000_000,
        of: 819_395_200,
    })));
    let sent: Vec<Message> = {
        let mut ui = sim(&w);
        ui.find("Fetching the projector of the model").unwrap();
        ui.find(
            "Download: Qwen3-VL-Embedding-2B, about 0.8 GB, the file \
             mmproj-Qwen3-VL-Embedding-2B-F16.gguf: its other file is installed already.",
        )
        .unwrap();
        ui.click("Skip the model").unwrap();
        ui.into_messages().collect()
    };
    assert!(matches!(sent[..], [Message::Stop]));
}
