//! The window of the installer drawn without a display, by the
//! simulator of iced: the widgets are found by their text or ID and
//! clicked, and the messages they give are what the state is changed
//! by.
//!
//! With `AILDB_GUI_SHOTS=DIRECTORY` in the environment each step is
//! also written there as a PNG file, for a person to look at.
#![cfg(all(feature = "window", target_os = "linux"))]

mod common;

use std::fs;
use std::path::Path;

use aildb_installer::detect::{Card, Device, Found};
use aildb_installer::fetch::Remote;
use aildb_installer::install::Said;
use aildb_installer::model::{self, Offered};
use aildb_installer::payload::Payload;
use aildb_installer::system::{self, Env};
use aildb_installer::wizard::{Chosen, Message, Setup, Step, Wizard};
use common::{CARD, CLIENT, PROCESSOR, aildb, payload_of};
use iced_test::core::{Settings as CoreSettings, Size};
use iced_test::{Simulator, selector};

const WINDOW: Size = Size::new(900.0, 720.0);

fn sim(w: &Wizard) -> Simulator<'_, Message> {
    Simulator::with_size(CoreSettings::default(), WINDOW, w.view())
}

/// What the user does to the window as it is drawn now, and the
/// messages that came of it given to the state.
fn act(w: &mut Wizard, what: impl FnOnce(&mut Simulator<'_, Message>)) -> Vec<Message> {
    let mut ui = sim(w);
    what(&mut ui);
    let messages: Vec<Message> = ui.into_messages().collect();
    for m in &messages {
        drop(w.update(m.clone()));
    }
    messages
}

fn shot(w: &Wizard, name: &str) {
    let mut ui = sim(w);
    // the step is drawn whole, whether or not it is kept
    let snapshot = ui.snapshot(&w.theme()).unwrap();
    if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
        // the file gets the name of the renderer after its own, and
        // one that is there is compared with and not written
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
    let kept = |name: &str, lines: &[&str]| {
        let path = top.join(name);
        fs::write(&path, payload_of(&aildb(lines))).unwrap();
        Payload::File(path)
    };
    let path = home.join(".local/bin");
    for client in ["claude", "codex"] {
        fs::write(path.join(client), CLIENT).unwrap();
    }
    let env = Env::of(&[("HOME", home.as_path()), ("PATH", path.as_path())]);
    Setup {
        settings: system::settings(&env),
        env,
        payloads: vec![
            ("cpu".to_string(), kept("cpu.tar.gz", &[PROCESSOR])),
            (
                "vulkan".to_string(),
                kept("vulkan.tar.gz", &[PROCESSOR, CARD]),
            ),
        ],
        cuda: Some(Remote {
            url: "http://127.0.0.1:1/cuda".to_string(),
            sha256: "0".repeat(64),
            bytes: 729_000_000,
        }),
        model: Offered {
            remote: Remote {
                url: "http://127.0.0.1:1/model".to_string(),
                sha256: "0".repeat(64),
                bytes: 84_106_624,
            },
            ..model::nomic()
        },
        card_model: Offered {
            remote: Remote {
                url: "http://127.0.0.1:1/card-model".to_string(),
                sha256: "0".repeat(64),
                bytes: 639_150_592,
            },
            ..model::qwen3()
        },
        // the sizes are those of the files that are offered
        picture_model: Offered {
            remote: Remote {
                url: "http://127.0.0.1:1/picture-model".to_string(),
                ..model::picture_remote()
            },
            projector: Some((
                model::PICTURE_PROJECTOR.to_string(),
                Remote {
                    url: "http://127.0.0.1:1/projector".to_string(),
                    ..model::picture_projector_remote()
                },
            )),
            ..model::pictures()
        },
        uninstaller: None,
        dir: None,
    }
}

#[test]
fn the_steps_clicked_through() {
    let top = tempfile::tempdir().unwrap();
    let home = top.path().join("home");
    let mut w = Wizard::new(setup(top.path()), false);
    shot(&w, "installer-welcome");
    let sent = act(&mut w, |ui| {
        ui.click(selector::id("theme")).unwrap();
    });
    assert!(matches!(sent[..], [Message::Theme]));
    assert!(w.light);
    shot(&w, "installer-welcome-light");
    drop(w.update(Message::Theme));

    act(&mut w, |ui| {
        ui.click("Begin").unwrap();
    });
    assert_eq!(w.step, Step::Licences);
    shot(&w, "installer-licences");
    // without the agreement the button gives no message
    let sent = act(&mut w, |ui| {
        ui.click("Next").unwrap();
    });
    assert!(sent.is_empty());
    assert_eq!(w.step, Step::Licences);
    // a licence of the list is shown by a click on it
    act(&mut w, |ui| {
        ui.click("llama.cpp, the embedding engine").unwrap();
    });
    assert_eq!(w.shown, 1);
    shot(&w, "installer-licences-llama");
    let sent = act(&mut w, |ui| {
        ui.click("I have read and agree to these licences").unwrap();
    });
    assert!(matches!(sent[..], [Message::Agree(true)]));
    act(&mut w, |ui| {
        ui.click("Next").unwrap();
    });
    assert_eq!(w.step, Step::Card);
    shot(&w, "installer-card-looking");

    // a machine with a card of NVIDIA, which Vulkan lists too
    let found = Found {
        offered: Vec::new(),
        vulkan: Some(Ok(vec![Device {
            name: "Vulkan0".to_string(),
            kind: "gpu".to_string(),
            description: "NVIDIA GeForce RTX 3050 Laptop GPU".to_string(),
            memory: 4 << 30,
        }])),
        nvidia: vec![Card {
            name: "NVIDIA GeForce RTX 3050 Laptop GPU".to_string(),
            memory: 4 << 30,
        }],
    };
    drop(w.update(Message::Found(Ok(found))));
    assert_eq!(w.variant, "cuda");
    shot(&w, "installer-card-cuda");
    // the licence of NVIDIA is asked for where its variant is chosen
    let sent = act(&mut w, |ui| {
        ui.click("Next").unwrap();
    });
    assert!(sent.is_empty());
    act(&mut w, |ui| {
        ui.click(selector::id("variant-vulkan")).unwrap();
    });
    assert_eq!(w.variant, "vulkan");
    shot(&w, "installer-card-vulkan");
    act(&mut w, |ui| {
        ui.click("Next").unwrap();
    });
    assert_eq!(w.step, Step::Options);

    // a program of the name of the command is said, with its choice
    fs::write(home.join(".local/bin/aildb"), b"another").unwrap();
    shot(&w, "installer-options");
    let sent = act(&mut w, |ui| {
        ui.click("Install").unwrap();
    });
    assert!(sent.is_empty());
    act(&mut w, |ui| {
        ui.click("No model").unwrap();
    });
    shot(&w, "installer-options-no-model");
    act(&mut w, |ui| {
        ui.click("A file on this disk").unwrap();
    });
    act(&mut w, |ui| {
        ui.click("/path/to/model.gguf").unwrap();
        ui.typewrite("/models/m.gguf");
    });
    assert_eq!(w.model_file, "/models/m.gguf");
    // the model that embeds pictures is a choice beside the one of
    // texts, and what is fetched for each is said before either is
    let sent = act(&mut w, |ui| {
        ui.find(
            "Texts and pictures: Qwen3-VL-Embedding-2B, a download of about 1.9 GB, in two \
             files. It embeds pictures of PNG and JPEG as well as texts, and is larger and \
             slower than the model of texts.",
        )
        .unwrap();
        ui.find("Texts: Qwen3-Embedding-0.6B, a download of about 0.6 GB.")
            .unwrap();
        ui.click("Texts and pictures").unwrap();
    });
    assert!(matches!(sent[..], [Message::Model(Chosen::Pictures)]));
    shot(&w, "installer-options-pictures");
    act(&mut w, |ui| {
        ui.click("I agree to the licence of the model").unwrap();
    });
    assert!(w.agreed.model && w.can_next());
    // the agreement was to the licence of that model
    act(&mut w, |ui| {
        ui.click("Texts").unwrap();
    });
    assert!(w.model == Chosen::Fetch && !w.agreed.model && !w.can_next());
    act(&mut w, |ui| {
        ui.click("I agree to the licence of the model").unwrap();
    });
    assert!(w.agreed.model && w.can_next());
    let sent = act(&mut w, |ui| {
        ui.click("Install").unwrap();
    });
    assert!(matches!(sent[..], [Message::Next]));
    assert_eq!(w.step, Step::Installing);
    drop(w.update(Message::Said(Said::Part("Fetching the model"))));
    drop(w.update(Message::Said(Said::Fetched {
        done: 31_000_000,
        of: 84_106_624,
    })));
    shot(&w, "installer-installing");
    let sent = act(&mut w, |ui| {
        ui.click("Skip the model").unwrap();
    });
    assert!(matches!(sent[..], [Message::Stop]));
    // the projector of a model is skipped as the model is
    drop(w.update(Message::Said(Said::Part(
        "Fetching the projector of the model",
    ))));
    drop(w.update(Message::Said(Said::Fetched {
        done: 1_000_000,
        of: 819_395_200,
    })));
    let sent = act(&mut w, |ui| {
        ui.click("Skip the model").unwrap();
    });
    assert!(matches!(sent[..], [Message::Stop]));

    // the end, as the thread of the window brings it: here the
    // model was not asked for, so that no server is
    drop(w.update(Message::Model(Chosen::Nothing)));
    let done = w.perform(&mut |_| {});
    drop(w.update(Message::Installed(done.map(Box::new))));
    assert_eq!(w.step, Step::Done, "{:?}", w.error);
    shot(&w, "installer-done");

    drop(
        w.update(Message::Installed(Err(
            "cannot write /home/a/.local/share/aildb/aildb: No space left on device (os error 28)"
                .to_string(),
        ))),
    );
    shot(&w, "installer-failed");

    // the removal
    let mut remove = Wizard::new(setup(top.path()), true);
    shot(&remove, "installer-remove");
    let sent = act(&mut remove, |ui| {
        ui.click("Uninstall").unwrap();
    });
    assert!(matches!(sent[..], [Message::Remove]));
    assert_eq!(remove.step, Step::Removing);
    let left = remove.remove();
    drop(remove.update(Message::Removed(left)));
    shot(&remove, "installer-removed");
    assert!(!home.join(".local/share/aildb").exists());
}
