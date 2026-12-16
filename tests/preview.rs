//! What the preview of a record shows beside its text: the picture,
//! the cells of a sheet and the rows of a table, read from the bytes
//! that the index keeps of a file, also when the index was moved
//! from its directory; what is said where the index keeps none; and
//! the window, which reads a preview apart and lets go of what was
//! read for a record that is not in view any more. With the engine of
//! the tests.
#![cfg(feature = "fake-embedder")]

mod common;

use std::path::Path;

use aildb_desktop::settings::Tab;
use aildb_desktop::work::{self, Asked, Kind, Row, Shown};
use aildb_desktop::{App, Message};

/// One test of this file at a time, as `tests/flow.rs` says why: a
/// run starts git, and a process that another test starts at that
/// moment has the open file of a lock until it runs its program, so
/// a refresh right after it can find the index taken.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A directory of its own for a test, in that of the temporary files
/// of the system, which is in no work tree of git.
fn top() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

/// The first record that a search of the file of an index finds for
/// these words, by the vector the engine of the tests gives of them.
fn first(dir: &Path, words: &str) -> Row {
    let asked = Asked {
        query: words.to_string(),
        ..Asked::default()
    };
    let found = work::search_directory(&work::Engines::default(), dir, &asked, None).unwrap();
    found.rows[0].clone()
}

fn send(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for m in messages {
        drop(app.update(m));
        drop(app.view());
    }
}

#[test]
fn what_a_preview_shows_is_read_from_the_index() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);

    // rows of a sheet: its headings, the rows of the record and those
    // about them, and the letters of its columns
    let cells = first(&dir, "A-030 article30 300");
    assert_eq!(cells.kind(), Kind::Cells);
    let Shown::Grid(grid) = work::shown(&file, &cells) else {
        panic!("the cells of a sheet are a grid");
    };
    assert_eq!(grid.columns, ["A", "B", "C"]);
    assert_eq!(
        grid.head,
        Some((1, vec!["Code".into(), "Item".into(), "Quantity".into()]))
    );
    let (from, to) = grid.marked;
    assert!((from..=to).contains(&31), "{:?}", grid.marked);
    assert!(grid.title.starts_with("Stock, A"), "{}", grid.title);
    let numbers: Vec<u64> = grid.rows.iter().map(|(n, _)| *n).collect();
    assert_eq!(
        numbers.first(),
        Some(&from.saturating_sub(work::BEFORE).max(2))
    );
    assert_eq!(numbers.last(), Some(&(to + work::ABOUT).min(61)));
    let row = grid.rows.iter().find(|(n, _)| *n == 31).unwrap();
    assert_eq!(row.1, ["A-030", "article30", "300"]);
    // the sheet has more rows than are shown
    assert!(grid.cut);

    // the rows of a table of a document, which has no letters
    let table = first(&dir, "Wrench Turns a nut Hammer");
    assert_eq!(table.kind(), Kind::Table);
    let Shown::Grid(grid) = work::shown(&file, &table) else {
        panic!("the rows of a table are a grid");
    };
    assert_eq!(grid.title, "The tools, table 1");
    assert!(grid.columns.is_empty());
    assert_eq!(grid.head, Some((1, vec!["Tool".into(), "Use".into()])));
    assert_eq!(
        grid.rows,
        [
            (2, vec!["Hammer".to_string(), "Drives a nail".to_string()]),
            (3, vec!["Wrench".to_string(), "Turns a nut".to_string()]),
        ]
    );
    assert!(!grid.cut);

    // a picture: its points, made from the bytes of its file
    let picture = first(&dir, "sunset beach waves");
    assert_eq!(picture.kind(), Kind::Picture);
    let Shown::Picture(pixels) = work::shown(&file, &picture) else {
        panic!("a picture is its points");
    };
    assert_eq!((pixels.width, pixels.height), (64, 48));
    // the point of the column 10 of the row 5, as the test drew it
    let at = (5 * 64 + 10) * 4;
    assert_eq!(pixels.rgba[at..at + 4], [200, 30, 40, 255]);
    // made small for a card, with its proportions; a text is none
    let text_row = first(&dir, "zebra giraffe elephant");
    let small = work::thumbs(
        &file,
        &[picture.filed().unwrap(), text_row.filed().unwrap()],
    );
    // a file that is no picture is left out
    assert_eq!(small.len(), 1);
    assert_eq!(small[0].0, picture.filed().unwrap());
    // and of a version that the index has not, nothing
    let other = ("photos/sunset.png".to_string(), "0".repeat(64));
    assert!(work::thumbs(&file, &[other]).is_empty());
    assert_eq!((small[0].1.width, small[0].1.height), (64, 48));
    let large = work::pixels(&common::png(400, 100, "", |_, _| [1, 2, 3]), work::THUMB).unwrap();
    assert_eq!((large.width, large.height), (96, 24));
    assert!(work::pixels(b"no picture", work::THUMB).is_err());

    // a text and a passage of a document have their text alone
    let text = first(&dir, "zebra giraffe elephant");
    assert_eq!(
        (text.kind(), work::shown(&file, &text)),
        (Kind::Text, Shown::Text)
    );
    let passage = first(&dir, "each tool hangs on the wall of the workshop");
    assert_eq!(passage.kind(), Kind::Passage);
    assert_eq!(work::shown(&file, &passage), Shown::Text);
    // it is drawn under its heading, which its text begins with and
    // the passage has once
    assert_eq!(
        passage.passage(),
        Some((
            "The tools",
            "Each tool hangs on the wall of the workshop.".to_string()
        ))
    );
    assert_eq!(text.passage(), None);
    assert_eq!(table.passage(), None);

    // the index moved, and its directory gone: the same is shown
    let moved = top.path().join("moved.aildb");
    std::fs::rename(&file, &moved).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(work::shown(&moved, &picture), Shown::Picture(pixels));
    assert!(matches!(work::shown(&moved, &cells), Shown::Grid(_)));
    assert!(matches!(work::shown(&moved, &table), Shown::Grid(_)));
    // a file that is no index of it says so in a line
    std::fs::write(&moved, b"not an index").unwrap();
    let Shown::Missing(why) = work::shown(&moved, &cells) else {
        panic!("no preview is read from what is no index");
    };
    assert!(why.starts_with("The preview could not be read"), "{why}");
}

#[test]
fn an_index_that_keeps_no_file_says_why_there_is_no_preview() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), false);
    let file = work::file_of(&dir);
    for words in ["A-030 article30 300", "sunset beach waves"] {
        let row = first(&dir, words);
        let Shown::Missing(why) = work::shown(&file, &row) else {
            panic!("an index made with the store off keeps no file");
        };
        assert_eq!(
            why,
            "The index keeps no copy of this file: the index was made with --store off."
        );
        // the place of the record is known still
        assert!(row.place().is_some());
    }
}

#[test]
fn what_was_read_for_another_record_is_let_go() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [Message::Entry(dir.display().to_string()), Message::AddEntry],
    );
    assert_eq!(app.settings.tab, Tab::Search);
    // a search that finds the picture first and a row of the sheet
    // somewhere after it
    send(
        &mut app,
        [Message::Query("sunset beach waves".into()), Message::Search],
    );
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    let picture = app.selected_row().unwrap().clone();
    assert_eq!(picture.kind(), Kind::Picture);
    // the preview of the first record is being read
    let of_picture = app.previewing().unwrap().clone();
    assert_eq!(of_picture.2, picture.name);
    assert_eq!(app.shown(), None);

    // the pictures of the results are made small for their cards,
    // and those of a target that was closed are let go
    assert_eq!(app.thumbs_asked(), [picture.filed().unwrap()]);
    assert!(app.thumb(&picture).is_none());
    let small = work::thumbs(&file, &app.thumbs_asked());
    let seen = app.index_seen();
    send(&mut app, [Message::Thumbs(seen + 1, small.clone())]);
    assert!(app.thumb(&picture).is_none());
    send(&mut app, [Message::Thumbs(seen, small)]);
    assert!(app.thumb(&picture).is_some());
    // the picture of the preview once it was read, fitted, then
    // zoomed; another record has it fitted again
    let read = work::shown(&file, &picture);
    send(&mut app, [Message::Previewed(of_picture.clone(), read)]);
    assert!(app.picture().is_some() && !app.zoomed);
    send(&mut app, [Message::Zoom(true)]);
    assert!(app.zoomed);
    send(&mut app, [Message::Select(1), Message::Select(0)]);
    assert!(app.picture().is_none() && !app.zoomed);
    let of_picture = app.previewing().unwrap().clone();

    // another record is selected before the picture was read
    let other = app
        .results
        .iter()
        .position(|r| r.kind() == Kind::Cells)
        .unwrap();
    send(&mut app, [Message::Select(other)]);
    let of_cells = app.previewing().unwrap().clone();
    assert_ne!(of_cells, of_picture);
    // what was read for the picture comes late, and is not shown
    let late = work::shown(&file, &picture);
    send(&mut app, [Message::Previewed(of_picture.clone(), late)]);
    assert_eq!(app.shown(), None);
    // what was read for the record in view is
    let cells = app.selected_row().unwrap().clone();
    send(
        &mut app,
        [Message::Previewed(of_cells, work::shown(&file, &cells))],
    );
    assert!(matches!(app.shown(), Some(Shown::Grid(_))));

    // a record whose text is its preview has nothing read for it
    let text = app
        .results
        .iter()
        .position(|r| r.kind() == Kind::Text)
        .unwrap();
    send(&mut app, [Message::Select(text)]);
    assert_eq!((app.previewing(), app.shown()), (None, None));
    // the picture again, and the preview closed while it is read
    send(&mut app, [Message::Select(0)]);
    let again = app.previewing().unwrap().clone();
    send(&mut app, [Message::ClosePreview]);
    assert_eq!(app.previewing(), None);
    send(
        &mut app,
        [Message::Previewed(again, work::shown(&file, &picture))],
    );
    assert_eq!(app.shown(), None);

    // the browser reads the preview of its record as the search does
    send(&mut app, [Message::Tab(Tab::Browser)]);
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    let at = app
        .browsed
        .records
        .iter()
        .position(|r| r.kind() == Kind::Picture)
        .unwrap();
    send(&mut app, [Message::SelectRecord(at)]);
    let of = app.previewing().unwrap().clone();
    assert_eq!((of.1, of.2.as_str()), (Tab::Browser, "photos/sunset.png"));
    let row = app.browsed.records[at].clone();
    send(&mut app, [Message::Previewed(of, work::shown(&file, &row))]);
    assert!(matches!(app.shown(), Some(Shown::Picture(_))));
}

#[test]
fn a_run_of_the_window_keeps_the_pictures_of_an_index() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);
    // the inputs of the directory as the Index view has them, and a
    // run with them as they are
    let (asked, origin) = work::Indexing::of(&dir, None, None);
    assert_eq!(origin, work::Origin::Index);
    assert!(asked.projector.ends_with("projector.gguf"));
    let ran = work::index(&dir, &asked, None, &work::Stop::default(), &mut |_| {}).unwrap();
    assert!(!ran.summary.rebuilt);
    assert_eq!(ran.summary.images_skipped, 0);
    // the picture is found and drawn as before the run
    let picture = first(&dir, "sunset beach waves");
    assert_eq!(picture.kind(), Kind::Picture);
    assert!(matches!(work::shown(&file, &picture), Shown::Picture(_)));

    // a run whose input of the projector was emptied asks for a model
    // without one: the index is made anew without the picture, and
    // the run says so
    let other = work::Indexing {
        projector: "  ".into(),
        ..asked.clone()
    };
    let ran = work::index(&dir, &other, None, &work::Stop::default(), &mut |_| {}).unwrap();
    assert!(ran.summary.rebuilt);
    assert_eq!(ran.summary.images_skipped, 1);
    // a search of the directory says the picture too, on its turn,
    // which finds the text alone
    let found = work::search_directory(
        &work::Engines::default(),
        &dir,
        &work::Asked {
            query: "sunset beach waves".into(),
            ..Default::default()
        },
        None,
    )
    .unwrap();
    assert_eq!(found.images_skipped, 1);
    assert!(found.rows.iter().all(|r| r.kind() != Kind::Picture));
    assert_eq!(
        work::pictures_left_out(found.images_skipped),
        "1 picture was left out: the model was given no projector, by which it would embed \
         a picture."
    );
    let said = ran.sentences().join(" ");
    assert!(
        said.contains(
            "1 picture was left out: the model was given no projector, by which it would \
             embed a picture. Name one in the field of the projector over this, and run again."
        ),
        "{said}"
    );
    // a projector that is gone is said, and nothing is written
    let (again, _) = work::Indexing::of(&dir, None, None);
    assert_eq!(again.projector, "");
    let lost = work::Indexing {
        projector: top.path().join("gone.gguf").display().to_string(),
        ..again.clone()
    };
    let before = std::fs::read(&file).unwrap();
    assert!(work::index(&dir, &lost, None, &work::Stop::default(), &mut |_| {}).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), before);
    // the projector named again in the input, the picture is back
    let named = work::Indexing {
        projector: asked.projector.clone(),
        ..again
    };
    let ran = work::index(&dir, &named, None, &work::Stop::default(), &mut |_| {}).unwrap();
    assert_eq!(ran.summary.images_skipped, 0);
    assert_eq!(first(&dir, "sunset beach waves").kind(), Kind::Picture);
}

#[test]
fn a_projector_named_in_the_window_gives_a_new_index_its_pictures() {
    let _alone = alone();
    let top = top();
    let dir = top.path().join("new");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("notes.txt"), "zebra giraffe elephant\n").unwrap();
    let picture = common::png(64, 48, "sunset beach waves", |x, _| {
        [200, (x * 3) as u8, 40]
    });
    std::fs::write(dir.join("sunset.png"), picture).unwrap();
    let projector = top.path().join("projector.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(&mut app, [Message::Picked(Some(dir.clone()))]);
    // a directory without an index and no model that is known: the
    // input of the projector is empty, and it is what is typed or
    // the file that was picked
    assert_eq!(app.indexing.projector, "");
    send(
        &mut app,
        [
            Message::Model("fake:256".into()),
            Message::Projector("typed".into()),
            Message::PickedProjector(None),
        ],
    );
    assert_eq!(app.indexing.projector, "typed");
    send(
        &mut app,
        [Message::PickedProjector(Some(projector.clone()))],
    );
    assert_eq!(app.indexing.projector, projector.display().to_string());
    // a run with these inputs embeds the picture
    let ran = work::index(
        &dir,
        &app.indexing,
        None,
        &work::Stop::default(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(ran.summary.images_skipped, 0);
    assert_eq!(first(&dir, "sunset beach waves").kind(), Kind::Picture);
    // the model of these inputs has its projector, which the next
    // directory without an index is offered while its file is there
    let last = app.indexing.model();
    assert_eq!(last.projector, projector.display().to_string());
    let next = top.path().join("next");
    std::fs::create_dir_all(&next).unwrap();
    let (offered, origin) = work::Indexing::of(&next, None, Some(&last));
    assert_eq!(origin, work::Origin::Last);
    assert_eq!(offered.projector, last.projector);
    std::fs::remove_file(&projector).unwrap();
    let (offered, _) = work::Indexing::of(&next, None, Some(&last));
    assert_eq!(
        (offered.model.as_str(), offered.projector.as_str()),
        ("fake:256", "")
    );
}

#[test]
fn a_picture_that_cannot_be_read_is_said_with_its_reason() {
    let _alone = alone();
    let top = top();
    let dir = top.path().join("scans");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("notes.txt"), "zebra giraffe elephant\n").unwrap();
    // a picture that the engine of the tests cannot read, as the
    // engine cannot read one whose bytes are no picture
    let unread = common::png(64, 48, "unreadable-picture", |_, _| [1, 2, 3]);
    std::fs::write(dir.join("scan.png"), unread).unwrap();
    let projector = top.path().join("projector.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let asked = work::Indexing {
        model: "fake:256".into(),
        projector: projector.display().to_string(),
        ..work::Indexing::of(&dir, None, None).0
    };
    let run = || work::index(&dir, &asked, None, &work::Stop::default(), &mut |_| {}).unwrap();

    // the run ends well, and says the file and why after its
    // sentences; the picture is none that the model left out
    let ran = run();
    assert_eq!(ran.summary.images_skipped, 0);
    let said = ran.sentences();
    assert_eq!(
        said.last().map(String::as_str),
        Some("1 file could not be read, and the index has no passage of it:")
    );
    let lines = ran.unread();
    assert_eq!(lines.len(), 1);
    let reason = &ran.summary.skipped[0].reason;
    assert!(!reason.is_empty());
    assert_eq!(lines[0], format!("scan.png: {reason}"));

    // a run that finds nothing changed says it still
    let again = run();
    assert_eq!(again.summary.embedded, 0);
    assert_eq!(again.sentences().last(), said.last());
    assert_eq!(again.unread(), lines);

    // the window has the line under the sentences of the run
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(&mut app, [Message::Picked(Some(dir.clone()))]);
    let number = app.run;
    send(&mut app, [Message::Indexed(number, Ok(again))]);
    assert_eq!(app.summary.as_ref().map(work::Ran::unread), Some(lines));

    // a second file that cannot be read is counted with the first
    let other = common::png(8, 8, "unreadable-picture", |_, _| [9, 9, 9]);
    std::fs::write(dir.join("other.png"), other).unwrap();
    let two = run();
    assert_eq!(
        two.sentences().last().map(String::as_str),
        Some("2 files could not be read, and the index has no passage of them:")
    );
    assert_eq!(two.unread().len(), 2);
    std::fs::remove_file(dir.join("other.png")).unwrap();

    // the picture written again as one that is read: nothing is said
    // of it any more, and it is found
    let good = common::png(64, 48, "sunset beach waves", |_, _| [1, 2, 3]);
    std::fs::write(dir.join("scan.png"), good).unwrap();
    let repaired = run();
    assert!(repaired.unread().is_empty());
    assert!(
        repaired
            .sentences()
            .iter()
            .all(|s| !s.contains("could not be read")),
    );
    assert_eq!(first(&dir, "sunset beach waves").kind(), Kind::Picture);
}

#[test]
fn a_search_says_the_picture_that_its_refresh_could_not_read() {
    let _alone = alone();
    let top = top();
    let dir = top.path().join("scans");
    std::fs::create_dir_all(&dir).unwrap();
    let good = common::png(64, 48, "flowers in a field", |_, _| [1, 2, 3]);
    std::fs::write(dir.join("scan.png"), &good).unwrap();
    let projector = top.path().join("projector.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(&mut app, [Message::Picked(Some(dir.clone()))]);
    let asked = work::Indexing {
        model: "fake:256".into(),
        projector: projector.display().to_string(),
        ..app.indexing.clone()
    };
    // a run of the Index view, and a search as the thread of the
    // window does it
    let index = |app: &mut App| {
        let ran = work::index(&dir, &asked, None, &work::Stop::default(), &mut |_| {});
        let run = app.run;
        send(app, [Message::Indexed(run, ran)]);
    };
    let search = |app: &mut App| {
        send(app, [Message::Query("flowers".into()), Message::Search]);
        let found = work::search_directory(app.engines(), &dir, &app.asked, None).unwrap();
        let session = app.session;
        send(app, [Message::Found(session, Ok(found.clone()))]);
        found
    };
    index(&mut app);
    assert!(app.summary.as_ref().unwrap().unread().is_empty());
    // a search that finds the directory as it was writes nothing,
    // and what the run said is still said
    let found = search(&mut app);
    assert_eq!(found.rows.len(), 1);
    assert!(!found.wrote && found.skipped.is_empty());
    assert!(app.summary.is_some());

    // the picture written again as one that cannot be read: the
    // search refreshes the index, finds nothing, and says the file
    // and why; what the run before said of the index is let go
    let bad = common::png(64, 48, "unreadable-picture", |_, _| [1, 2, 3]);
    std::fs::write(dir.join("scan.png"), bad).unwrap();
    let found = search(&mut app);
    assert_eq!(found.refresh, work::Refresh::Done);
    assert!(found.rows.is_empty() && found.wrote);
    assert_eq!(found.skipped.len(), 1);
    assert_eq!(found.skipped[0].0, "scan.png");
    assert!(!found.skipped[0].1.is_empty());
    let lines = found.skipped_lines();
    assert_eq!(lines, [format!("scan.png: {}", found.skipped[0].1)]);
    assert_eq!(app.summary, None);
    assert_eq!(
        app.selected_found().map(work::Found::skipped_lines),
        Some(lines.clone())
    );
    // a search without a refresh says it of the index as it is
    send(&mut app, [Message::Stale(true)]);
    let stale = search(&mut app);
    assert_eq!(stale.refresh, work::Refresh::LeftOut);
    assert_eq!(stale.skipped_lines(), lines);
    send(&mut app, [Message::Stale(false)]);

    // a run of the Index view says it too; the picture repaired, a
    // search finds it, says nothing of it, and the run that said it
    // could not be read is said no more
    index(&mut app);
    assert_eq!(app.summary.as_ref().unwrap().unread(), lines);
    std::fs::write(dir.join("scan.png"), &good).unwrap();
    let found = search(&mut app);
    assert_eq!(found.rows.len(), 1);
    assert!(found.wrote && found.skipped.is_empty());
    assert_eq!(app.summary, None);
}

/// A name of a file may end with a space on Unix; Windows takes the
/// space off the name.
#[cfg(unix)]
#[test]
fn a_projector_whose_name_ends_with_a_space_is_named_as_it_is() {
    let _alone = alone();
    let top = top();
    let dir = top.path().join("album");
    std::fs::create_dir_all(&dir).unwrap();
    let picture = common::png(64, 48, "sunset beach waves", |_, _| [1, 2, 3]);
    std::fs::write(dir.join("sunset.png"), picture).unwrap();
    // two projectors of other bytes, whose names differ by the space
    // at the end of the first
    let spaced = format!("{} ", top.path().join("projector.gguf").display());
    let bare = spaced.trim().to_string();
    std::fs::write(&spaced, b"GGUF with a space").unwrap();
    std::fs::write(&bare, b"GGUF without one").unwrap();
    let asked = work::Indexing {
        model: "fake:256".into(),
        projector: spaced.clone(),
        ..work::Indexing::of(&dir, None, None).0
    };
    assert_eq!(asked.projector(), spaced);
    work::index(&dir, &asked, None, &work::Stop::default(), &mut |_| {}).unwrap();
    // the inputs of the index have the name as it is, and a run with
    // them is of the same projector: the index is not made anew
    let (again, origin) = work::Indexing::of(&dir, None, None);
    assert_eq!(origin, work::Origin::Index);
    assert_eq!(again.projector, spaced);
    let ran = work::index(&dir, &again, None, &work::Stop::default(), &mut |_| {}).unwrap();
    assert!(!ran.summary.rebuilt);
    assert_eq!((ran.summary.embedded, ran.summary.images_skipped), (0, 0));
    // the settings keep it so, and the next directory is offered it
    let last = again.model();
    assert_eq!(last.projector, spaced);
    let file = top.path().join("config/gui.json");
    let settings = aildb_desktop::settings::Settings {
        last: Some(last),
        ..Default::default()
    };
    settings.save(&file).unwrap();
    let read = aildb_desktop::settings::Settings::load(&file);
    let next = top.path().join("next");
    std::fs::create_dir_all(&next).unwrap();
    let (offered, _) = work::Indexing::of(&next, None, read.last.as_ref());
    assert_eq!(offered.projector, spaced);
    // the file of that name gone, the other is not taken in its
    // place: the name is as it was, the run fails for the file that
    // is not there, and the index is as it was, byte for byte
    let index_file = work::file_of(&dir);
    let before = std::fs::read(&index_file).unwrap();
    std::fs::remove_file(&spaced).unwrap();
    assert_eq!(again.projector(), spaced);
    assert_eq!(again.model().projector, spaced);
    let failed = work::index(&dir, &again, None, &work::Stop::default(), &mut |_| {}).unwrap_err();
    assert!(failed.contains("projector.gguf "), "{failed}");
    assert_eq!(std::fs::read(&index_file).unwrap(), before);
    // blanks alone are no projector
    let none = work::Indexing {
        projector: " \t".into(),
        ..again.clone()
    };
    assert_eq!(none.projector(), "");
}

#[test]
fn a_file_written_again_has_its_new_preview() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [Message::Entry(dir.display().to_string()), Message::AddEntry],
    );
    // a search, as its thread does it, which refreshes the index
    let ask = |app: &mut App| {
        send(
            app,
            [Message::Query("sunset beach waves".into()), Message::Search],
        );
        let found = work::search_directory(app.engines(), &dir, &app.asked, None);
        let session = app.session;
        send(app, [Message::Found(session, found)]);
    };
    let read = |app: &App| {
        (
            app.previewing().unwrap().clone(),
            work::shown(&file, app.previewed_row().unwrap()),
            work::thumbs(&file, &app.thumbs_asked()),
        )
    };
    let colour = |app: &App| match app.shown() {
        Some(Shown::Picture(p)) => p.rgba[..3].to_vec(),
        other => panic!("{other:?}"),
    };
    ask(&mut app);
    let (of_first, first_shown, first_small) = read(&app);
    let seen = app.index_seen();
    send(
        &mut app,
        [
            Message::Previewed(of_first.clone(), first_shown.clone()),
            Message::Thumbs(seen, first_small.clone()),
        ],
    );
    assert_eq!(colour(&app), [200, 0, 40]);
    let first_row = app.selected_row().unwrap().clone();
    assert!(app.thumb(&first_row).is_some());

    // the picture written again, of the same width and height, and
    // the same question: what the window had of it is let go
    for (width, height, red) in [(64, 48, 10), (88, 42, 20)] {
        let other = common::png(width, height, "sunset beach waves", |_, _| [red, 90, 90]);
        std::fs::write(dir.join("photos/sunset.png"), other).unwrap();
        let before = app.previewing().unwrap().clone();
        ask(&mut app);
        assert_ne!(app.previewing(), Some(&before));
        assert_eq!(app.shown(), None);
        assert!(app.picture().is_none());
        let row = app.selected_row().unwrap().clone();
        assert_ne!(row.version, first_row.version);
        assert!(app.thumb(&row).is_none());
        assert_eq!(app.thumbs_asked(), [row.filed().unwrap()]);
        // what was read now, and then what had been read before,
        // which comes last and changes nothing
        let (of, shown, small) = read(&app);
        let now = app.index_seen();
        send(
            &mut app,
            [
                Message::Previewed(of, shown),
                Message::Thumbs(now, small),
                Message::Previewed(of_first.clone(), first_shown.clone()),
                Message::Previewed(before, first_shown.clone()),
                Message::Thumbs(seen, first_small.clone()),
            ],
        );
        assert_eq!(colour(&app), [red, 90, 90]);
        let Some(Shown::Picture(p)) = app.shown() else {
            panic!("the picture is shown");
        };
        assert_eq!((p.width, p.height), (width, height));
    }
}

#[test]
fn records_selected_quickly_have_one_preview_read_at_a_time() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [Message::Entry(dir.display().to_string()), Message::AddEntry],
    );
    // the rows of the sheet, each a record whose cells are read
    send(
        &mut app,
        [
            Message::Query("A-030 article30 300".into()),
            Message::Search,
        ],
    );
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    let cells: Vec<usize> = (0..app.results.len())
        .filter(|i| app.results[*i].kind() == Kind::Cells)
        .collect();
    assert!(cells.len() >= 4, "{}", cells.len());
    // the first is being read; three more are selected before it
    // ends, and nothing is begun for them
    assert_eq!(app.previews_begun, 1);
    let of_first = app.previewing().unwrap().clone();
    let first_row = app.previewed_row().unwrap().clone();
    send(&mut app, cells[1..4].iter().map(|i| Message::Select(*i)));
    assert_eq!(app.previews_begun, 1);
    let last = app.previewing().unwrap().clone();
    assert_ne!(last, of_first);
    // the first ends: it is let go, and the record in view is read,
    // those between the two never
    send(
        &mut app,
        [Message::Previewed(of_first, work::shown(&file, &first_row))],
    );
    assert_eq!(app.shown(), None);
    assert_eq!(app.previews_begun, 2);
    assert_eq!(app.previewing(), Some(&last));
    let row = app.previewed_row().unwrap().clone();
    send(
        &mut app,
        [Message::Previewed(last, work::shown(&file, &row))],
    );
    assert!(matches!(app.shown(), Some(Shown::Grid(_))));
    // what is shown is not read again by the messages after it
    send(&mut app, [Message::Zoom(false)]);
    assert_eq!(app.previews_begun, 2);
}

#[test]
fn a_record_of_an_earlier_search_has_no_preview_of_a_later_file() {
    let _alone = alone();
    let top = top();
    let dir = top.path().join("project");
    std::fs::create_dir_all(&dir).unwrap();
    let book = |quantity: &str| {
        common::xlsx(&[(
            "Stock",
            vec![
                vec!["Item".to_string(), "Quantity".to_string()],
                vec!["hammer".to_string(), quantity.to_string()],
            ],
        )])
    };
    std::fs::write(dir.join("stock.xlsx"), book("300")).unwrap();
    let options = aildb::index::Options {
        model: Some("fake:256".into()),
        ..Default::default()
    };
    aildb::index::run(&dir, &options, &mut |_| {}).unwrap();
    let file = work::file_of(&dir);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [Message::Entry(dir.display().to_string()), Message::AddEntry],
    );
    let ask = |app: &mut App| {
        send(app, [Message::Query("hammer".into()), Message::Search]);
        let found = work::search_directory(app.engines(), &dir, &app.asked, None);
        let session = app.session;
        send(app, [Message::Found(session, found)]);
    };
    // what the pane has of the record in view, read as its thread
    // does it, and the excerpt of the record, which Copy takes
    let read = |app: &mut App| {
        let of = app.previewing().unwrap().clone();
        let row = app.previewed_row().unwrap().clone();
        send(app, [Message::Previewed(of, work::shown(&file, &row))]);
        (app.shown().unwrap().clone(), row.text.unwrap())
    };
    let quantity = |shown: &Shown| match shown {
        Shown::Grid(grid) => grid.rows[0].1[1].clone(),
        other => panic!("{other:?}"),
    };

    // two searches, with the quantity written again between them
    ask(&mut app);
    let (shown, excerpt) = read(&mut app);
    assert_eq!(quantity(&shown), "300");
    assert!(excerpt.contains("300"));
    std::fs::write(dir.join("stock.xlsx"), book("9111")).unwrap();
    ask(&mut app);
    let (shown, excerpt) = read(&mut app);
    assert_eq!(quantity(&shown), "9111");
    assert!(excerpt.contains("9111") && !excerpt.contains("300"));
    let later = app.previewing().unwrap().clone();

    // the result of the first search again: its excerpt is that of
    // then, and the grid of now is not drawn beside it
    send(&mut app, [Message::SelectResult(0, 0)]);
    assert_ne!(app.previewing(), Some(&later));
    assert_eq!(app.shown(), None);
    let (shown, excerpt) = read(&mut app);
    assert_eq!(shown, Shown::Missing(work::WRITTEN_SINCE.to_string()));
    assert!(excerpt.contains("300") && !excerpt.contains("9111"));
    // and that of the second, which has its grid
    send(&mut app, [Message::SelectResult(1, 0)]);
    let (shown, excerpt) = read(&mut app);
    assert_eq!(quantity(&shown), "9111");
    assert!(excerpt.contains("9111"));
}

#[test]
fn the_browser_reads_the_index_again_after_a_search_refreshed_it() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [
            Message::Entry(dir.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Browser),
        ],
    );
    assert!(app.busy());
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    let picture = |app: &App| {
        app.browsed
            .records
            .iter()
            .position(|r| r.kind() == Kind::Picture)
            .unwrap()
    };
    let at = picture(&app);
    send(&mut app, [Message::SelectRecord(at)]);
    assert!(
        app.browsed.records[at]
            .tags()
            .contains(&"64 \u{d7} 48".to_string())
    );

    // the picture written again, and a search, which refreshes
    let other = common::png(88, 42, "sunset beach waves", |_, _| [9, 9, 9]);
    std::fs::write(dir.join("photos/sunset.png"), other).unwrap();
    send(
        &mut app,
        [
            Message::Tab(Tab::Search),
            Message::Query("sunset beach waves".into()),
            Message::Search,
        ],
    );
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    // what the browser had read is let go, and it reads again when
    // it is opened, with no button pressed
    assert!(app.browsed.report.is_empty() && app.browsed.records.is_empty());
    assert_eq!(app.record, None);
    send(&mut app, [Message::Tab(Tab::Browser)]);
    assert!(app.busy());
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    let at = picture(&app);
    send(&mut app, [Message::SelectRecord(at)]);
    let row = app.browsed.records[at].clone();
    assert!(
        row.tags().contains(&"88 \u{d7} 42".to_string()),
        "{:?}",
        row.tags()
    );
    let of = app.previewing().unwrap().clone();
    send(&mut app, [Message::Previewed(of, work::shown(&file, &row))]);
    let Some(Shown::Picture(p)) = app.shown() else {
        panic!("the picture is shown");
    };
    assert_eq!((p.width, p.height), (88, 42));

    // a search that ends while the browser is in view has it read
    // at once
    send(
        &mut app,
        [
            Message::Tab(Tab::Search),
            Message::Query("zebra".into()),
            Message::Search,
            Message::Tab(Tab::Browser),
        ],
    );
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    assert!(!app.browsed.report.is_empty());
    send(&mut app, [Message::Found(session, found)]);
    assert!(app.browsed.report.is_empty());
    assert!(app.busy());
}

#[test]
fn a_search_of_a_session_that_was_cleared_still_has_the_browser_read_again() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [
            Message::Entry(dir.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Browser),
        ],
    );
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    let size = |app: &App| {
        let row = app
            .browsed
            .records
            .iter()
            .find(|r| r.kind() == Kind::Picture)
            .unwrap();
        row.tags()
            .into_iter()
            .find(|t| t.contains('\u{d7}'))
            .unwrap()
    };
    assert_eq!(size(&app), "64 \u{d7} 48");
    // the picture written again and a search begun, whose session is
    // cleared while it is under way: the search of before, as its
    // thread does it, and the session it was begun in
    let begun = |app: &mut App, width: u32, height: u32| {
        let other = common::png(width, height, "sunset beach waves", |_, _| [9, 9, 9]);
        std::fs::write(dir.join("photos/sunset.png"), other).unwrap();
        send(
            app,
            [
                Message::Tab(Tab::Search),
                Message::Query("sunset beach waves".into()),
                Message::Search,
            ],
        );
        let asked = app.asked.clone();
        let session = app.session;
        send(app, [Message::NewSession]);
        assert_ne!(app.session, session);
        assert!(!app.busy());
        (session, asked)
    };

    // the browser is in view when the search ends: it reads again at
    // once, and nothing of the search is shown
    let (session, asked) = begun(&mut app, 97, 46);
    send(&mut app, [Message::Tab(Tab::Browser)]);
    assert!(!app.busy());
    assert_eq!(size(&app), "64 \u{d7} 48");
    let found = work::search_directory(app.engines(), &dir, &asked, None);
    let seen = app.index_seen();
    send(&mut app, [Message::Found(session, found)]);
    assert_ne!(app.index_seen(), seen);
    assert!(app.turns.is_empty() && app.results.is_empty());
    assert!(app.browsed.report.is_empty() && app.record.is_none());
    assert!(app.busy());
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    assert_eq!(size(&app), "97 \u{d7} 46");

    // it is opened after the search ended: it reads then. The search
    // of the new session, which ended first, has its turn and its
    // status as they were
    let (session, asked) = begun(&mut app, 80, 40);
    let found = work::search_directory(app.engines(), &dir, &asked, None);
    send(
        &mut app,
        [Message::Query("zebra giraffe".into()), Message::Search],
    );
    let now = app.session;
    let leaves = aildb_desktop::work::Asked {
        stale: true,
        ..app.asked.clone()
    };
    let of_now = work::search_directory(app.engines(), &dir, &leaves, None);
    assert!(matches!(
        of_now.as_ref().unwrap().refresh,
        work::Refresh::LeftOut
    ));
    send(&mut app, [Message::Found(now, of_now)]);
    let status = app.status.clone();
    let turns = app.turns.len();
    assert_eq!(turns, 1);
    assert!(!app.browsed.report.is_empty());
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.status, status);
    assert_eq!(app.turns.len(), turns);
    assert!(app.selected_row().is_some());
    assert!(app.browsed.report.is_empty());
    assert!(!app.busy());
    send(&mut app, [Message::Tab(Tab::Browser)]);
    assert!(app.busy());
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    assert_eq!(size(&app), "80 \u{d7} 40");

    // a search of another source, which ends when this one is open
    // again, leaves what the browser read of this one
    let apart = tempfile::tempdir().unwrap();
    let other = common::indexed(apart.path(), true);
    send(
        &mut app,
        [
            Message::Entry(other.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Search),
            Message::Query("sunset beach waves".into()),
            Message::Search,
        ],
    );
    let session = app.session;
    let found = work::search_directory(app.engines(), &other, &app.asked, None);
    send(
        &mut app,
        [Message::Open(dir.clone()), Message::Tab(Tab::Browser)],
    );
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    let seen = app.index_seen();
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.index_seen(), seen);
    assert_eq!(size(&app), "80 \u{d7} 40");
    assert!(!app.busy());

    // the file of the index is a source too: a search of the
    // directory that ends while that file is open refreshed what the
    // browser read of it
    let other = common::png(70, 30, "sunset beach waves", |_, _| [9, 9, 9]);
    std::fs::write(dir.join("photos/sunset.png"), other).unwrap();
    send(
        &mut app,
        [
            Message::Tab(Tab::Search),
            Message::Query("sunset beach waves".into()),
            Message::Search,
        ],
    );
    let session = app.session;
    let asked = app.asked.clone();
    send(
        &mut app,
        [
            Message::Entry(file.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Browser),
        ],
    );
    assert_eq!(app.target(), Some(file.as_path()));
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    assert_eq!(size(&app), "80 \u{d7} 40");
    let found = work::search_directory(app.engines(), &dir, &asked, None);
    let seen = app.index_seen();
    send(&mut app, [Message::Found(session, found)]);
    assert_ne!(app.index_seen(), seen);
    assert!(app.turns.is_empty());
    assert!(app.browsed.report.is_empty() && app.record.is_none());
    assert!(app.busy());
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    assert_eq!(size(&app), "70 \u{d7} 30");
}

#[test]
fn a_hard_link_to_the_index_of_a_search_is_read_again_in_the_browser() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);
    // another name of the file of the index, which is a source too
    let linked = top.path().join("linked.aildb");
    std::fs::hard_link(&file, &linked).unwrap();
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    let size = |app: &App| {
        let row = app
            .browsed
            .records
            .iter()
            .find(|r| r.kind() == Kind::Picture)
            .unwrap();
        row.tags()
            .into_iter()
            .find(|t| t.contains('\u{d7}'))
            .unwrap()
    };
    // the picture written again and the directory searched; the link
    // is opened in the browser while the search is under way
    let other = common::png(97, 46, "sunset beach waves", |_, _| [9, 9, 9]);
    std::fs::write(dir.join("photos/sunset.png"), other).unwrap();
    send(
        &mut app,
        [
            Message::Entry(dir.display().to_string()),
            Message::AddEntry,
            Message::Query("sunset beach waves".into()),
            Message::Search,
        ],
    );
    let session = app.session;
    let asked = app.asked.clone();
    send(
        &mut app,
        [
            Message::Entry(linked.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Browser),
        ],
    );
    assert_eq!(app.target(), Some(linked.as_path()));
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&linked))]);
    assert_eq!(size(&app), "64 \u{d7} 48");
    // the search ends: it wrote the file that the link names, which
    // a run does unless it wrote the index again as a new file
    let found = work::search_directory(app.engines(), &dir, &asked, None);
    assert!(matches!(
        found.as_ref().unwrap().refresh,
        work::Refresh::Done
    ));
    let seen = app.index_seen();
    send(&mut app, [Message::Found(session, found)]);
    assert_ne!(app.index_seen(), seen);
    assert!(app.turns.is_empty());
    assert!(app.browsed.report.is_empty() && app.record.is_none());
    assert!(app.busy());
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&linked))]);
    assert_eq!(size(&app), "97 \u{d7} 46");
}

#[test]
fn a_hard_link_is_read_again_when_the_search_wrote_the_index_as_a_new_file() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);
    let linked = top.path().join("linked.aildb");
    std::fs::hard_link(&file, &linked).unwrap();
    let records = |file: &Path| work::browse(file).unwrap().records.len();
    let before = records(&linked);
    // the workbook, which most of the records are of, goes away: the
    // run of the search takes them out of the file and then, more
    // being out than kept, writes the index again as a new file
    std::fs::remove_file(dir.join("stock.xlsx")).unwrap();
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [
            Message::Entry(dir.display().to_string()),
            Message::AddEntry,
            Message::Query("zebra giraffe elephant".into()),
            Message::Search,
        ],
    );
    let session = app.session;
    let asked = app.asked.clone();
    send(
        &mut app,
        [
            Message::Entry(linked.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Browser),
        ],
    );
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&linked))]);
    assert_eq!(app.browsed.records.len(), before);
    let found = work::search_directory(app.engines(), &dir, &asked, None);
    // the link names the file of before, which has fewer records
    // than the browser shows, and not the index of the directory
    assert!(!same_file::is_same_file(&file, &linked).unwrap());
    let after = records(&linked);
    assert!(after < before, "{after} {before}");
    assert_eq!(records(&file), after);
    let seen = app.index_seen();
    send(&mut app, [Message::Found(session, found)]);
    assert_ne!(app.index_seen(), seen);
    assert!(app.browsed.report.is_empty() && app.record.is_none());
    assert!(app.busy());
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&linked))]);
    assert_eq!(app.browsed.records.len(), after);

    // a link that is opened after the index was written again was
    // read as it stays, and another search of the directory, which
    // writes the new file, leaves it
    send(
        &mut app,
        [
            Message::Open(dir.clone()),
            Message::Tab(Tab::Search),
            Message::Query("zebra".into()),
            Message::Search,
        ],
    );
    let session = app.session;
    let asked = app.asked.clone();
    std::fs::write(dir.join("more.txt"), "lion tiger\n").unwrap();
    send(
        &mut app,
        [Message::Open(linked.clone()), Message::Tab(Tab::Browser)],
    );
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&linked))]);
    let found = work::search_directory(app.engines(), &dir, &asked, None);
    let seen = app.index_seen();
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.index_seen(), seen);
    assert_eq!(app.browsed.records.len(), after);
    assert!(!app.busy());
}

#[test]
fn the_browser_keeps_its_record_when_a_search_changed_nothing() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [
            Message::Entry(dir.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Browser),
        ],
    );
    let opened = app.opened;
    send(
        &mut app,
        [
            Message::Browsed(opened, work::browse(&file)),
            Message::SelectRecord(5),
        ],
    );
    let name = app.browsed.records[5].name.clone();
    let page = app.browsed.clone();
    let read = |app: &mut App| {
        assert!(app.busy());
        assert!(app.browsed.records.is_empty());
        let opened = app.opened;
        send(app, [Message::Browsed(opened, work::browse(&file))]);
    };

    // a search of a session that was cleared ends while the browser
    // is in view, and the directory is as its index has it
    send(
        &mut app,
        [
            Message::Tab(Tab::Search),
            Message::Query("zebra".into()),
            Message::Search,
        ],
    );
    let session = app.session;
    let asked = app.asked.clone();
    send(&mut app, [Message::NewSession, Message::Tab(Tab::Browser)]);
    let found = work::search_directory(app.engines(), &dir, &asked, None);
    send(&mut app, [Message::Found(session, found)]);
    read(&mut app);
    assert_eq!(app.record, Some(5));
    assert_eq!(app.browsed, page);

    // and a search of the session in use, with the browser opened
    // after it ended
    send(
        &mut app,
        [
            Message::Tab(Tab::Search),
            Message::Query("zebra".into()),
            Message::Search,
        ],
    );
    let session = app.session;
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    send(
        &mut app,
        [Message::Found(session, found), Message::Tab(Tab::Browser)],
    );
    read(&mut app);
    assert_eq!(app.record, Some(5));

    // a record that the search took out is selected no longer: the
    // first of the page is
    assert!(name.starts_with("stock.xlsx"), "{name}");
    std::fs::remove_file(dir.join("stock.xlsx")).unwrap();
    send(
        &mut app,
        [
            Message::Tab(Tab::Search),
            Message::Query("zebra".into()),
            Message::Search,
        ],
    );
    let session = app.session;
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    send(
        &mut app,
        [Message::Found(session, found), Message::Tab(Tab::Browser)],
    );
    read(&mut app);
    assert_eq!(app.record, Some(0));
    assert!(app.browsed.records.iter().all(|r| r.name != name));

    // another source has its first record, whatever was selected
    let apart = tempfile::tempdir().unwrap();
    let other = common::indexed(apart.path(), true);
    send(
        &mut app,
        [
            Message::SelectRecord(2),
            Message::Entry(other.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Browser),
        ],
    );
    let opened = app.opened;
    let file = work::file_of(&other);
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    assert_eq!(app.record, Some(0));
}

#[test]
fn a_small_picture_is_held_while_a_result_has_it() {
    let _alone = alone();
    let top = top();
    let dir = common::indexed(top.path(), true);
    let file = work::file_of(&dir);
    let apart = tempfile::tempdir().unwrap();
    let other = common::indexed(apart.path(), true);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [Message::Entry(dir.display().to_string()), Message::AddEntry],
    );
    // a search that finds the picture, and its small picture as the
    // thread makes it, not given to the window yet
    let ask = |app: &mut App| {
        send(
            app,
            [Message::Query("sunset beach waves".into()), Message::Search],
        );
        let found = work::search_directory(app.engines(), &dir, &app.asked, None);
        let session = app.session;
        send(app, [Message::Found(session, found)]);
        let asked = app.thumbs_asked();
        assert_eq!(asked.len(), 1);
        Message::Thumbs(app.index_seen(), work::thumbs(&file, &asked))
    };
    let made = ask(&mut app);
    send(&mut app, [made]);
    assert_eq!(app.thumbs_held(), 1);
    let row = app.selected_row().unwrap().clone();

    // the turns that are put away for a source keep theirs, and have
    // it when the source is opened again
    send(
        &mut app,
        [
            Message::Entry(other.display().to_string()),
            Message::AddEntry,
        ],
    );
    assert!(app.turns.is_empty());
    assert_eq!(app.thumbs_held(), 1);
    send(&mut app, [Message::Open(dir.clone())]);
    assert_eq!(app.turns.len(), 1);
    assert!(app.thumb(&row).is_some());

    // a session that is cleared lets go of them, also of one that is
    // made after it was cleared
    send(&mut app, [Message::NewSession]);
    assert_eq!(app.thumbs_held(), 0);
    for red in 1..4 {
        let again = common::png(64, 48, "sunset beach waves", |_, _| [red, 0, 0]);
        std::fs::write(dir.join("photos/sunset.png"), again).unwrap();
        let made = ask(&mut app);
        send(&mut app, [Message::NewSession, made]);
        assert_eq!(app.thumbs_held(), 0);
        assert!(app.thumbs_asked().is_empty());
    }

    // and a source that is removed, of the turns put away for it
    let made = ask(&mut app);
    send(&mut app, [made]);
    assert_eq!(app.thumbs_held(), 1);
    send(&mut app, [Message::Open(other.clone())]);
    assert_eq!(app.thumbs_held(), 1);
    send(&mut app, [Message::Remove(dir.clone())]);
    assert_eq!(app.thumbs_held(), 0);
}

#[test]
fn a_cell_that_may_be_cut_has_a_tip() {
    // a cell of few characters on one line is read as it is drawn
    assert_eq!(work::tip(""), None);
    assert_eq!(work::tip("0123456789"), None);
    assert_eq!(work::tip("ação àéîõü"), None);
    // one of more says the whole of it, and so does one of two lines
    assert_eq!(work::tip("01234567890").as_deref(), Some("01234567890"));
    assert_eq!(work::tip("a\nb").as_deref(), Some("a\nb"));
    // and a short one with tabs, which are drawn wide
    let tabs = "A\t\t\t\t\t\t\t\tZ";
    assert_eq!(tabs.chars().count(), work::FITS);
    assert_eq!(work::tip(tabs).as_deref(), Some(tabs));
    // up to the most characters of a tip, and then a sign that it
    // goes on
    let most = "é".repeat(work::TIP);
    assert_eq!(work::tip(&most).as_deref(), Some(most.as_str()));
    let more = work::tip(&format!("{most}é")).unwrap();
    assert_eq!(more, format!("{most}…"));
    // and up to the most lines of one: a tip is not scrolled, so a
    // cell of many lines says its first ones and that it goes on
    let lines: Vec<String> = (1..=75).map(|n| format!("row {n}")).collect();
    let said = work::tip(&lines.join("\n")).unwrap();
    assert_eq!(said, format!("{}…", lines[..work::TIP_LINES].join("\n")));
    let fits = lines[..work::TIP_LINES].join("\n");
    assert_eq!(work::tip(&fits).as_deref(), Some(fits.as_str()));
}

#[test]
fn a_cell_that_is_pressed_has_its_whole_text() {
    let lines: Vec<String> = (1..=75).map(|n| format!("row {n}")).collect();
    let long = lines.join("\n");
    let sheet = work::Grid {
        columns: vec!["A".into(), "B".into()],
        head: Some((1, vec!["Name".into(), "Notes".into()])),
        rows: vec![(7, vec!["bolt".into(), long.clone()])],
        ..Default::default()
    };
    // a cell is found by the number of its row and its column, among
    // the headings and the rows, and named as a sheet names it
    assert_eq!(sheet.cell(7, 1), Some(long.as_str()));
    assert!(sheet.cell(7, 1).unwrap().ends_with("row 75"));
    assert_eq!(sheet.cell(1, 0), Some("Name"));
    assert_eq!(sheet.cell(7, 2), None);
    assert_eq!(sheet.cell(8, 0), None);
    assert_eq!(sheet.named(7, 1), "B7");
    // a table of a document has no letters
    let table = work::Grid {
        columns: Vec::new(),
        ..sheet.clone()
    };
    assert_eq!(table.named(7, 1), "Row 7, column 2");

    // the window keeps the cell that was pressed, lets it go when
    // it is pressed again or closed, and with the preview of
    // another record
    let top = top();
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(&mut app, [Message::Cell(7, 1)]);
    assert_eq!(app.cell, Some((7, 1)));
    send(&mut app, [Message::Cell(7, 1)]);
    assert_eq!(app.cell, None);
    send(&mut app, [Message::Cell(7, 1), Message::Cell(1, 0)]);
    assert_eq!(app.cell, Some((1, 0)));
    send(&mut app, [Message::CloseCell]);
    assert_eq!(app.cell, None);
}
