//! The Index view of a directory of recordings drawn by the
//! simulator of iced: its model of speech beside the projector, a
//! run without one, which says the recordings it left out, the line
//! of a run that hears, and a run that ended with a track that was
//! not read whole. With the engines of the tests and the files of
//! `tests/media`.
//!
//! With `AILDB_GUI_SHOTS=DIRECTORY` in the environment each of them
//! is also written there as a PNG file, for a person to look at.
//!
//! It is a file of its own, and so a process of its own, as
//! `tests/window_score.rs` says why.
#![cfg(all(feature = "fake-embedder", feature = "video"))]

use std::path::Path;

use aildb_desktop::settings::Tab;
use aildb_desktop::work::{self, Indexing};
use aildb_desktop::{App, Message};
use iced_test::Simulator;
use iced_test::core::{Settings as CoreSettings, Size};

const WINDOW: Size = Size::new(1200.0, 780.0);

fn sim(app: &App) -> Simulator<'_, Message> {
    Simulator::with_size(CoreSettings::default(), WINDOW, app.view())
}

fn send(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for m in messages {
        drop(app.update(m));
    }
}

fn shot(app: &App, name: &str) {
    let mut ui = sim(app);
    let snapshot = ui.snapshot(&app.theme()).unwrap();
    if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
        let path = Path::new(&dir).join(name);
        let _ = std::fs::remove_file(path.with_extension("png"));
        snapshot.matches_image(path).unwrap();
    }
}

#[test]
fn the_index_view_of_a_directory_of_recordings() {
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("films");
    std::fs::create_dir_all(&dir).unwrap();
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media");
    for name in ["unheard.webm", "words.mp3"] {
        std::fs::copy(kept.join(name), dir.join(name)).unwrap();
    }
    let projector = top.path().join("projector.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [Message::Picked(Some(dir.clone())), Message::Tab(Tab::Index)],
    );

    // the input of the model of speech, beside the one of the
    // projector; this executable has both engines, and says nothing
    // of a part it lacks
    let mut ui = sim(&app);
    assert!(ui.find("Model of speech of whisper.cpp (optional)").is_ok());
    assert!(ui.find("Projector of a model of images (optional)").is_ok());
    drop(ui);

    // a run without one: the recordings are counted, and the view
    // says where a model is named
    let without = Indexing {
        model: "fake:256".into(),
        projector: projector.display().to_string(),
        ..app.indexing.clone()
    };
    let ran = work::index(&dir, &without, None, &work::Stop::default(), &mut |_| {}).unwrap();
    assert_eq!(ran.summary.speech_skipped, 2);
    let number = app.run;
    send(&mut app, [Message::Indexed(number, Ok(ran))]);
    assert!(
        sim(&app)
            .find(
                "What is said in 2 recordings and videos were left out: the index has no \
                 model of speech. Name one in the field of the model of speech over this, \
                 and run again."
            )
            .is_ok()
    );
    shot(&app, "index-speech-left-out");

    // a run that hears: while it does, the line of its progress
    // says how much was heard
    send(
        &mut app,
        [
            Message::Model("fake:256".into()),
            Message::Projector(projector.display().to_string()),
            Message::SpeechModel("fake-speech:".into()),
            Message::RunIndex,
        ],
    );
    let number = app.run;
    let during = aildb::index::Progress {
        files_done: 1,
        files: 2,
        embedded: 3,
        transcribed_ms: 3_725_000,
    };
    send(&mut app, [Message::Progress(number, during)]);
    assert!(
        sim(&app)
            .find("1 / 2 files  \u{b7}  3 chunks  \u{b7}  1:02:05 heard")
            .is_ok()
    );
    shot(&app, "index-hearing");

    // ended, it says what was heard and the track that was not read
    let ran = work::index(
        &dir,
        &app.indexing,
        None,
        &work::Stop::default(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(ran.summary.speech_skipped, 0);
    send(&mut app, [Message::Indexed(number, Ok(ran))]);
    let mut ui = sim(&app);
    assert!(ui.find(work::not_read_whole(1).as_str()).is_ok());
    assert!(
        ui.find("unheard.webm, sound: its sound is of a codec that is not read: opus")
            .is_ok()
    );
    drop(ui);
    shot(&app, "index-incomplete");
}
