//! A record of a recording or of a video as the window says it: the
//! interval and what it is of, speech or a scene, the frame of a
//! scene, and what was heard as the text of the record, in a search
//! and in the records of the file. With the engines of the tests and
//! the files of `tests/media`, so the file is compiled with the
//! decoders of video too.
#![cfg(all(feature = "fake-embedder", feature = "video"))]

mod common;

use std::path::Path;

use aildb_desktop::work::{self, Asked, Kind, Row, Shown};

/// One test of this file at a time, as `tests/flow.rs` says why.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn found(dir: &Path, words: &str) -> Vec<Row> {
    let asked = Asked {
        query: words.to_string(),
        ..Asked::default()
    };
    work::search_directory(&work::Engines::default(), dir, &asked, None)
        .unwrap()
        .rows
}

#[test]
fn a_time_is_said_as_hours_minutes_and_seconds() {
    assert_eq!(work::clock(0), "0:00:00");
    assert_eq!(work::clock(999), "0:00:00");
    assert_eq!(work::clock(65_000), "0:01:05");
    assert_eq!(work::clock(3_601_500), "1:00:01");
    assert_eq!(work::clock(100 * 3_600_000), "100:00:00");
}

#[test]
fn what_is_said_has_its_interval_and_its_words() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = common::filmed(top.path(), true);

    let rows = found(&dir, "lantern signal");
    let said = rows
        .iter()
        .find(|r| r.path() == Some("words.mp3"))
        .expect("the recording is found by what is said in it");
    assert_eq!(said.kind(), Kind::Speech);
    assert_eq!(said.title(), "words.mp3");
    assert_eq!(
        said.place().as_deref(),
        Some("speech, 0:00:01\u{2013}0:00:02")
    );
    // the place and the format, and no field that the place says
    assert_eq!(said.tags(), [said.place().unwrap(), "mp3".to_string()]);
    // what was heard is the text, and is prose that the preview wraps
    let (text, prose) = said.shown().unwrap();
    assert_eq!((text.trim(), prose), ("lantern signal.", true));
    assert!(
        said.excerpt()
            .starts_with("words.mp3, speech, 0:00:01\u{2013}0:00:02\n\nlantern signal")
    );
    // nothing is read from the index for it beside its text
    assert_eq!(work::shown(&work::file_of(&dir), said), Shown::Text);

    // the video says the same, as a record of its own beside those
    // of its scenes
    let film = rows
        .iter()
        .find(|r| r.path() == Some("films/scenes.mp4"))
        .expect("the video is found by what is said in it");
    assert_eq!(film.kind(), Kind::Speech);
    assert!(film.place().unwrap().starts_with("speech, 0:00:0"));
}

#[test]
fn a_scene_has_its_interval_and_its_frame() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = common::filmed(top.path(), true);

    for (colour, place, frame) in [
        ("red", "scene, 0:00:00\u{2013}0:00:02", "frame at 0:00:01"),
        ("green", "scene, 0:00:02\u{2013}0:00:04", "frame at 0:00:03"),
        ("blue", "scene, 0:00:04\u{2013}0:00:06", "frame at 0:00:05"),
    ] {
        let rows = found(&dir, colour);
        let scene = &rows[0];
        assert_eq!(scene.kind(), Kind::Scene, "{colour}");
        assert_eq!(scene.path(), Some("films/scenes.mp4"));
        assert_eq!(scene.place().as_deref(), Some(place));
        assert_eq!(
            scene.tags(),
            [place.to_string(), frame.to_string(), "mp4".to_string()]
        );
        // a scene has no words
        assert_eq!(scene.text.as_deref().unwrap_or(""), "");
        assert_eq!(
            scene.excerpt().trim_end(),
            format!("films/scenes.mp4, {place}")
        );
    }
}

#[test]
fn the_records_of_a_file_say_the_interval_too() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = common::filmed(top.path(), false);
    let browsed = work::browse(&work::file_of(&dir)).unwrap();
    let kinds: Vec<(Kind, String)> = browsed
        .records
        .iter()
        .map(|r| (r.kind(), r.place().unwrap()))
        .collect();
    assert_eq!(kinds.iter().filter(|(k, _)| *k == Kind::Scene).count(), 3);
    assert_eq!(kinds.iter().filter(|(k, _)| *k == Kind::Speech).count(), 2);
    assert!(
        kinds
            .iter()
            .all(|(_, place)| place.starts_with("speech, ") || place.starts_with("scene, "))
    );
}
