//! A recording and a video drawn by the simulator of iced: a result
//! of what is said, with its interval and its words, and a result
//! of a scene, with its interval, the time of its frame and the
//! frame. With the
//! engines of the tests and the files of `tests/media`.
//!
//! With `AILDB_GUI_SHOTS=DIRECTORY` in the environment each of them
//! is also written there as a PNG file, for a person to look at.
//!
//! It is a file of its own, and so a process of its own, as
//! `tests/window_score.rs` says why.
#![cfg(all(feature = "fake-embedder", feature = "video"))]

mod common;

use std::path::Path;

use aildb_desktop::work::{self, Kind, Shown};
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

/// A search of the directory for these words, done as the thread of
/// the window does it.
fn ask(app: &mut App, dir: &Path, words: &str) {
    send(app, [Message::Query(words.into()), Message::Search]);
    let found = work::search_directory(app.engines(), dir, &app.asked, None);
    let session = app.session;
    send(app, [Message::Found(session, found)]);
}

#[test]
fn a_recording_and_a_video_drawn() {
    let top = tempfile::tempdir().unwrap();
    let dir = common::filmed(top.path(), true);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [Message::Entry(dir.display().to_string()), Message::AddEntry],
    );

    // what is said: the interval under the name of the file, and the
    // words that were heard
    ask(&mut app, &dir, "lantern signal");
    let said = app.selected_row().unwrap();
    assert_eq!(said.kind(), Kind::Speech);
    let place = said.place().unwrap();
    assert!(
        place.starts_with("speech, 0:00:01\u{2013}0:00:0"),
        "{place}"
    );
    let mut ui = sim(&app);
    assert!(ui.find(place.as_str()).is_ok());
    assert!(ui.find("lantern signal.").is_ok());
    drop(ui);
    shot(&app, "search-speech");

    // a scene: its interval and the time of the frame it is of
    ask(&mut app, &dir, "green");
    let scene = app.selected_row().unwrap();
    assert_eq!(scene.kind(), Kind::Scene);
    assert_eq!(scene.path(), Some("films/scenes.mp4"));
    let mut ui = sim(&app);
    assert!(ui.find("scene, 0:00:02\u{2013}0:00:04").is_ok());
    assert!(ui.find("frame at 0:00:03").is_ok());
    assert!(ui.find("Reading the frame from the video\u{2026}").is_ok());
    drop(ui);
    // its frame, read as the thread of the window reads it, from
    // the video in the directory
    let of = app.previewing().unwrap().clone();
    let shown = work::shown(&work::file_of(&dir), app.previewed_row().unwrap());
    assert!(matches!(shown, Shown::Picture(_)));
    send(&mut app, [Message::Previewed(of, shown)]);
    assert!(sim(&app).find("Zoom").is_ok());
    shot(&app, "search-scene");
}
