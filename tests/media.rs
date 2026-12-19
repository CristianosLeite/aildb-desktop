//! A record of a recording or of a video as the window says it: the
//! interval and what it is of, speech or a scene, the frame of a
//! scene, and what was heard as the text of the record, in a search
//! and in the records of the file; the model of speech of the Index
//! view, what a run and a search say of recordings that were left
//! out for the lack of one, and of a track that was not read whole.
//! And the frame of a scene, which the preview reads from the copy
//! of the video in the index or from the video in the directory of
//! the index, and which is let go of when it is not in view. With the engines of the tests and
//! the files of `tests/media`, so the file is compiled with the
//! decoders of video too.
#![cfg(all(feature = "fake-embedder", feature = "video"))]

mod common;

use std::path::Path;

use aildb_desktop::work::{self, Asked, Indexing, Kind, Row, Shown};
use aildb_desktop::{App, Message};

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

fn run(dir: &Path, asked: &Indexing) -> work::Ran {
    work::index(dir, asked, None, &work::Stop::default(), &mut |_| {}).unwrap()
}

/// A directory with one recording and a text, and no index.
fn recorded(top: &Path) -> std::path::PathBuf {
    let dir = top.join("spoken");
    std::fs::create_dir_all(&dir).unwrap();
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media");
    std::fs::copy(kept.join("words.mp3"), dir.join("words.mp3")).unwrap();
    std::fs::write(dir.join("notes.txt"), "zebra giraffe elephant\n").unwrap();
    dir
}

#[test]
fn a_model_of_speech_named_in_the_window_has_the_recordings_heard() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = recorded(top.path());
    assert!(work::hears() && work::sees());

    // a directory without an index: the input is empty, and it is
    // what is typed or what the dialog gave
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    drop(app.update(Message::Picked(Some(dir.clone()))));
    assert_eq!(app.indexing.speech_model, "");
    drop(app.update(Message::SpeechModel("typed".into())));
    assert_eq!(app.indexing.speech_model, "typed");
    let file = top.path().join("ggml-tiny.bin");
    drop(app.update(Message::PickedSpeechModel(Some(file.clone()))));
    assert_eq!(app.indexing.speech_model, file.display().to_string());
    drop(app.update(Message::PickedSpeechModel(None)));
    assert_eq!(app.indexing.speech_model, file.display().to_string());

    // a run without one counts the recording, and says where a model
    // is named; a search says it too
    let without = Indexing {
        model: "fake:256".into(),
        ..Indexing::of(&dir, None, None).0
    };
    assert_eq!(without.speech_model, "");
    let ran = run(&dir, &without);
    assert_eq!((ran.summary.files, ran.summary.speech_skipped), (2, 1));
    let left = "What is said in 1 recording or video was left out: the index has no model of \
                speech.";
    assert_eq!(work::recordings_left_out(1), left);
    assert_eq!(
        work::recordings_left_out(3),
        "What is said in 3 recordings and videos were left out: the index has no model of speech."
    );
    assert!(ran.sentences().contains(&format!(
        "{left} Name one in the field of the model of speech over this, and run again."
    )));
    let asked = Asked {
        query: "lantern signal".into(),
        ..Asked::default()
    };
    let found = work::search_directory(&work::Engines::default(), &dir, &asked, None).unwrap();
    assert_eq!(found.speech_skipped, 1);
    assert!(found.rows.iter().all(|r| r.kind() == Kind::Text));

    // the model named: the recording is heard, and no other file is
    // embedded again
    let with = Indexing {
        speech_model: "fake-speech:".into(),
        ..Indexing::of(&dir, None, None).0
    };
    let ran = run(&dir, &with);
    let s = &ran.summary;
    assert!(!s.rebuilt);
    assert_eq!((s.speech_skipped, s.unchanged, s.embedded), (0, 1, 1));
    assert!(s.transcribed_ms > 0);
    assert!(ran.sentences().contains(&format!(
        "The model of speech heard {} of recordings and videos.",
        work::clock(s.transcribed_ms)
    )));
    assert!(ran.incomplete().is_empty());
    assert_eq!(found_kind(&dir, "lantern signal"), Kind::Speech);

    // the index has the model, which the inputs of its directory
    // begin with, and the settings keep it for a directory that has
    // no index
    let (again, _) = Indexing::of(&dir, None, None);
    assert_eq!(again.speech_model, "fake-speech:");
    let last = again.model();
    assert_eq!(last.speech_model, "fake-speech:");
    let other = top.path().join("other");
    std::fs::create_dir_all(&other).unwrap();
    assert_eq!(
        Indexing::of(&other, None, Some(&last)).0.speech_model,
        "fake-speech:"
    );
    // a model of speech whose file is gone is not offered
    let gone = aildb_desktop::settings::Model {
        speech_model: top.path().join("gone.bin").display().to_string(),
        ..last.clone()
    };
    assert_eq!(Indexing::of(&other, None, Some(&gone)).0.speech_model, "");

    // the input emptied: the index hears nothing, and says so again
    let emptied = Indexing {
        speech_model: "  ".into(),
        ..again
    };
    let ran = run(&dir, &emptied);
    assert_eq!(ran.summary.speech_skipped, 1);
    assert_eq!(found_kind(&dir, "lantern signal"), Kind::Text);
}

fn found_kind(dir: &Path, words: &str) -> Kind {
    found(dir, words)[0].kind()
}

#[test]
fn a_track_that_is_not_read_whole_is_said_with_its_reason() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("films");
    std::fs::create_dir_all(&dir).unwrap();
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media");
    // a video whose sound is of Opus, which the engine does not read
    std::fs::copy(kept.join("unheard.webm"), dir.join("unheard.webm")).unwrap();
    let projector = top.path().join("projector.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let asked = Indexing {
        model: "fake:256".into(),
        projector: projector.display().to_string(),
        speech_model: "fake-speech:".into(),
        ..Indexing::of(&dir, None, None).0
    };
    let line = "unheard.webm, sound: its sound is of a codec that is not read: opus";

    // the scenes are records, and the run says the track after its
    // sentences; a run that finds nothing changed says it still
    for _ in 0..2 {
        let ran = run(&dir, &asked);
        assert_eq!(ran.summary.records, 3);
        assert!(ran.unread().is_empty());
        assert_eq!(ran.incomplete(), [line]);
    }
    assert_eq!(
        work::not_read_whole(1),
        "1 track of a recording or a video was not read whole, and the index has what was read \
         of it:"
    );
    assert!(work::not_read_whole(2).starts_with("2 tracks of recordings and videos were"));

    // and so does a search, of the index that it searched
    let asked = Asked {
        query: "red".into(),
        ..Asked::default()
    };
    let found = work::search_directory(&work::Engines::default(), &dir, &asked, None).unwrap();
    assert_eq!(found.rows[0].kind(), Kind::Scene);
    assert_eq!(found.incomplete_lines(), [line]);
    assert_eq!(found.speech_skipped, 0);

    // and a search of the same index opened as a file, for a vector
    let asked = Asked {
        query: vec!["1"; 256].join(","),
        ..Asked::default()
    };
    let direct = work::search_file(&work::file_of(&dir), &asked).unwrap();
    assert_eq!(direct.rows.len(), 3);
    assert_eq!(direct.incomplete_lines(), [line]);

    // an index that is of no directory has no track to say
    let records = top.path().join("two.jsonl");
    std::fs::write(
        &records,
        b"{\"name\":\"east\",\"vector\":[1,0]}\n{\"name\":\"north\",\"vector\":[0,1]}\n",
    )
    .unwrap();
    let out = top.path().join("two.aildb");
    work::build(&work::Building {
        records: records.display().to_string(),
        out: out.display().to_string(),
        ..work::Building::default()
    })
    .unwrap();
    let asked = Asked {
        query: "1,0".into(),
        ..Asked::default()
    };
    let plain = work::search_file(&out, &asked).unwrap();
    assert_eq!(plain.rows.len(), 2);
    assert!(plain.incomplete_lines().is_empty());
}

/// The points of the middle of a picture: red, green and blue.
fn middle(pixels: &work::Pixels) -> (u8, u8, u8) {
    let at = ((pixels.height / 2 * pixels.width + pixels.width / 2) * 4) as usize;
    (pixels.rgba[at], pixels.rgba[at + 1], pixels.rgba[at + 2])
}

/// Whether the middle of a picture is mostly of this colour.
fn mostly(pixels: &work::Pixels, colour: &str) -> bool {
    let (r, g, b) = middle(pixels);
    match colour {
        "red" => r > g && r > b,
        "green" => g > r && g > b,
        _ => b > r && b > g,
    }
}

/// The frame of the scene `scene`, which is to be a picture.
fn frame(file: &Path, scene: &Row) -> work::Pixels {
    match work::shown(file, scene) {
        Shown::Picture(pixels) => pixels,
        other => panic!("the frame of a scene is a picture: {other:?}"),
    }
}

/// What is said of a video that the index keeps no copy of and that
/// is not read in its directory.
fn not_read(why: &str) -> Shown {
    Shown::Missing(format!(
        "The index keeps no copy of this video, and its frame is read from the video in the \
         directory of the index, {why}."
    ))
}

#[test]
fn the_frame_of_a_scene_is_read_from_the_copy_in_the_index() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = common::filmed(top.path(), true);
    let file = work::file_of(&dir);
    let video = dir.join("films/scenes.mp4");

    // each scene has the frame of its own colour
    let mut sizes = Vec::new();
    for colour in ["red", "green", "blue"] {
        let scene = found(&dir, colour).remove(0);
        assert_eq!(scene.kind(), Kind::Scene);
        let pixels = frame(&file, &scene);
        assert!(mostly(&pixels, colour), "{colour}: {:?}", middle(&pixels));
        sizes.push((pixels.width, pixels.height));
    }
    assert!(sizes[0].0 > 0 && sizes.iter().all(|s| *s == sizes[0]));
    let scene = found(&dir, "green").remove(0);
    let green = frame(&file, &scene);

    // the index that was moved has it, with no video beside it
    let moved = top.path().join("moved.aildb");
    std::fs::copy(&file, &moved).unwrap();
    assert!(frame(&moved, &scene) == green);
    // and so has the index whose video is another by now, or gone:
    // the frame is of the video that was indexed
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media");
    std::fs::copy(kept.join("unheard.webm"), &video).unwrap();
    assert!(frame(&file, &scene) == green);
    std::fs::remove_file(&video).unwrap();
    assert!(frame(&file, &scene) == green);

    // told to end, nothing is read of it
    let stop = std::sync::atomic::AtomicBool::new(true);
    let reading = work::Reading {
        stop: &stop,
        summed: &|| panic!("no file of the directory is summed"),
    };
    assert_eq!(work::shown_until(&file, &scene, &reading), None);
    // and what is no scene is read whatever it is told
    let said = found(&dir, "lantern signal").remove(0);
    assert_eq!(work::shown_until(&file, &said, &reading), Some(Shown::Text));
}

#[test]
fn the_frame_of_a_scene_is_read_from_the_video_of_the_directory() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let _alone = alone();
    // an index that keeps the bytes of no file: the frame is of the
    // file in the directory
    let top = tempfile::tempdir().unwrap();
    let dir = common::filmed(top.path(), false);
    let file = work::file_of(&dir);
    let video = dir.join("films/scenes.mp4");
    for colour in ["red", "green", "blue"] {
        let scene = found(&dir, colour).remove(0);
        let pixels = frame(&file, &scene);
        assert!(mostly(&pixels, colour), "{colour}: {:?}", middle(&pixels));
    }
    let scene = found(&dir, "green").remove(0);
    let green = frame(&file, &scene);

    // an index that is not in its directory has no video beside
    // it, by its name or by what is there
    let moved = top.path().join("moved.aildb");
    std::fs::copy(&file, &moved).unwrap();
    assert_eq!(
        work::shown(&moved, &scene),
        not_read("and this index is not in its directory")
    );
    let other = top.path().join("elsewhere");
    std::fs::create_dir_all(&other).unwrap();
    let there = work::file_of(&other);
    std::fs::copy(&file, &there).unwrap();
    let gone = not_read("and the file is not there");
    assert_eq!(work::shown(&there, &scene), gone);

    // a video of other bytes under the name is not the one the
    // record was made of, and no frame of it is drawn
    let bytes = std::fs::read(&video).unwrap();
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media");
    std::fs::copy(kept.join("unheard.webm"), &video).unwrap();
    assert_eq!(
        work::shown(&file, &scene),
        not_read("and the file there is another than the one that was indexed")
    );
    // gone, it is said so; back, the frame is drawn again
    std::fs::remove_file(&video).unwrap();
    assert_eq!(work::shown(&file, &scene), gone);
    std::fs::write(&video, &bytes).unwrap();
    assert!(frame(&file, &scene) == green);

    // told to end before the file is summed, and when it was summed:
    // nothing is given, and no frame is decoded for it
    let stop = AtomicBool::new(true);
    let reading = work::Reading {
        stop: &stop,
        summed: &|| panic!("the file is not summed to its end"),
    };
    assert_eq!(work::shown_until(&file, &scene, &reading), None);
    let stop = AtomicBool::new(false);
    let reading = work::Reading {
        stop: &stop,
        summed: &|| stop.store(true, Ordering::Relaxed),
    };
    assert_eq!(work::shown_until(&file, &scene, &reading), None);

    // the file is written between its sum and its frames: what was
    // summed is not what is decoded, and no frame is drawn
    let stop = AtomicBool::new(false);
    let reading = work::Reading {
        stop: &stop,
        summed: &|| {
            use std::io::Write;
            let mut open = std::fs::OpenOptions::new()
                .append(true)
                .open(&video)
                .unwrap();
            open.write_all(b"more").unwrap();
        },
    };
    assert_eq!(
        work::shown_until(&file, &scene, &reading),
        Some(not_read("which was written while it was read"))
    );
    std::fs::write(&video, &bytes).unwrap();

    // another file takes the name between the two, as a program
    // that saves a video does: the frame is of the file that was
    // summed, the one that was indexed
    #[cfg(unix)]
    {
        let reading = work::Reading {
            stop: &stop,
            summed: &|| {
                let new = dir.join("films/new");
                std::fs::copy(kept.join("unheard.webm"), &new).unwrap();
                std::fs::rename(&new, &video).unwrap();
            },
        };
        let Some(Shown::Picture(pixels)) = work::shown_until(&file, &scene, &reading) else {
            panic!("the file that was summed is read");
        };
        assert!(pixels == green);
        // and after it the file of that name is the other one
        assert_eq!(
            work::shown(&file, &scene),
            not_read("and the file there is another than the one that was indexed")
        );
    }
}

/// The preview of a scene that is not in view any more is told to
/// end, and the record in view is read when it has: the frame of a
/// late scene of a long video does not keep the next waiting.
#[test]
fn a_preview_that_is_not_in_view_is_told_to_end() {
    use std::sync::atomic::Ordering;
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = common::filmed(top.path(), false);
    let file = work::file_of(&dir);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    let send = |app: &mut App, m: Message| drop(app.update(m));
    send(&mut app, Message::Entry(dir.display().to_string()));
    send(&mut app, Message::AddEntry);
    send(&mut app, Message::Query("green".into()));
    send(&mut app, Message::Search);
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    send(&mut app, Message::Found(session, found));

    // the first scene is being read, and is not told to end
    assert_eq!(app.selected_row().unwrap().kind(), Kind::Scene);
    assert_eq!(app.previews_begun, 1);
    let first = app.let_go();
    let first_row = app.previewed_row().unwrap().clone();
    assert!(!first.load(Ordering::Relaxed));

    // another scene is selected: the first is told to end, and one
    // preview is read at a time still
    let next = (0..app.results.len())
        .find(|i| app.results[*i].kind() == Kind::Scene && app.results[*i] != first_row)
        .unwrap();
    send(&mut app, Message::Select(next));
    assert!(first.load(Ordering::Relaxed));
    assert_eq!(app.previews_begun, 1);
    // so its thread ends with nothing, before the file is summed
    let reading = work::Reading {
        stop: &first,
        summed: &|| panic!("the file is not summed to its end"),
    };
    assert_eq!(work::shown_until(&file, &first_row, &reading), None);
    send(&mut app, Message::PreviewStopped);

    // and the scene in view is read, with a flag of its own
    assert_eq!(app.previews_begun, 2);
    let second = app.let_go();
    assert!(!second.load(Ordering::Relaxed));
    let reading = work::Reading {
        stop: &second,
        summed: &|| {},
    };
    let row = app.previewed_row().unwrap().clone();
    let shown = work::shown_until(&file, &row, &reading).unwrap();
    assert!(matches!(shown, Shown::Picture(_)));
    let of = app.previewing().unwrap().clone();
    send(&mut app, Message::Previewed(of, shown));
    assert!(matches!(app.shown(), Some(Shown::Picture(_))));
    assert!(!second.load(Ordering::Relaxed));

    // the pane is closed while a third is read: it is told to end
    send(&mut app, Message::Select(0));
    assert_eq!(app.previews_begun, 3);
    let third = app.let_go();
    send(&mut app, Message::ClosePreview);
    assert!(third.load(Ordering::Relaxed));
    send(&mut app, Message::PreviewStopped);
    assert_eq!(app.previews_begun, 3);
}
