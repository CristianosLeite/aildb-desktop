//! The previews drawn by the simulator of iced: a picture of more
//! points than the pane, fitted and zoomed, a sheet of more columns
//! and rows than a grid shows, a passage and a table of a document of
//! Word, one result after another, an index that was moved from its
//! directory, an index that keeps no file, and a run of the Index
//! view that could not read a picture. With the engine of the tests.
//!
//! With `AILDB_GUI_SHOTS=DIRECTORY` in the environment each of them
//! is also written there as a PNG file, for a person to look at.
//!
//! It is a file of its own, and so a process of its own, as
//! `tests/window_score.rs` says why.
#![cfg(feature = "fake-embedder")]

mod common;

use std::path::{Path, PathBuf};

use aildb_desktop::settings::Tab;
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
    // the view is drawn whole, whether or not it is kept; and twice,
    // since the renderer gives a picture of 2 MiB of points or more
    // to a thread of its own, and draws it in the frame after
    drop(ui.snapshot(&app.theme()).unwrap());
    std::thread::sleep(std::time::Duration::from_millis(500));
    let snapshot = ui.snapshot(&app.theme()).unwrap();
    if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
        let path = Path::new(&dir).join(name);
        let _ = std::fs::remove_file(path.with_extension("png"));
        snapshot.matches_image(path).unwrap();
    }
}

/// A directory of a text, a picture of 2600 by 1300 points, a sheet
/// of 60 columns and 81 rows and a document of Word, indexed.
fn indexed(top: &Path, name: &str, store: bool) -> PathBuf {
    let dir = top.join(name);
    std::fs::create_dir_all(dir.join("photos")).unwrap();
    std::fs::write(dir.join("notes.txt"), "zebra giraffe elephant\n").unwrap();
    let mut wide = vec![(1..=60).map(|c| format!("Heading {c}")).collect::<Vec<_>>()];
    for r in 2..=81 {
        wide.push((1..=60).map(|c| format!("r{r}c{c}")).collect());
    }
    std::fs::write(dir.join("wide.xlsx"), common::xlsx(&[("Measures", wide)])).unwrap();
    // a sheet with a cell of 75 lines, more than a tip has room for
    let lines: Vec<String> = (1..=75).map(|n| format!("row {n}")).collect();
    let long = vec![
        vec!["Part".to_string(), "Remarks".to_string()],
        vec!["flange".to_string(), lines.join("\n")],
        // a cell of ten characters, eight of them tabs
        vec!["gasket".to_string(), "A\t\t\t\t\t\t\t\tZ".to_string()],
    ];
    std::fs::write(dir.join("long.xlsx"), common::xlsx(&[("Parts", long)])).unwrap();
    let document = common::docx(&[
        "# The tools",
        "Each tool hangs on the wall of the workshop, at the height of the hand that takes it.",
        "A tool that is taken is written on the board with the name of who took it.",
        "| Tool | Use",
        "| Hammer | Drives a nail",
        "| Wrench | Turns a nut",
    ]);
    std::fs::write(dir.join("tools.docx"), document).unwrap();
    let picture = common::png(2600, 1300, "sunset beach waves", |x, y| {
        [(x / 11) as u8, (y / 6) as u8, ((x + y) / 16) as u8]
    });
    std::fs::write(dir.join("photos/sunset.png"), picture).unwrap();
    let projector = top.join("projector.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let options = aildb::index::Options {
        model: Some("fake:256".into()),
        projector: Some(projector.display().to_string()),
        store: Some(store),
        lines: Some(8),
        ..Default::default()
    };
    aildb::index::run(&dir, &options, &mut |_| {}).unwrap();
    dir
}

/// A search of the directory for these words, done as the thread of
/// the window does it, with the small pictures of its results.
fn ask(app: &mut App, dir: &Path, words: &str) {
    send(app, [Message::Query(words.into()), Message::Search]);
    let found = work::search_directory(app.engines(), dir, &app.asked, None);
    let session = app.session;
    send(app, [Message::Found(session, found)]);
    let small = work::thumbs(&work::file_of(dir), &app.thumbs_asked());
    let seen = app.index_seen();
    send(app, [Message::Thumbs(seen, small)]);
}

/// The preview of the record in view read, as its thread does it.
fn read(app: &mut App, file: &Path) -> Shown {
    let of = app.previewing().unwrap().clone();
    let row = app.previewed_row().unwrap().clone();
    let shown = work::shown(file, &row);
    send(app, [Message::Previewed(of, shown.clone())]);
    shown
}

#[test]
fn the_previews_drawn() {
    let top = tempfile::tempdir().unwrap();
    let dir = indexed(top.path(), "project", true);
    let file = work::file_of(&dir);
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [Message::Entry(dir.display().to_string()), Message::AddEntry],
    );

    // a picture of more points than the pane: while it is read, a
    // line says so
    ask(&mut app, &dir, "sunset beach waves");
    assert_eq!(app.selected_row().unwrap().kind(), Kind::Picture);
    assert!(app.thumb(app.selected_row().unwrap()).is_some());
    assert!(
        sim(&app)
            .find("Reading the preview from the index\u{2026}")
            .is_ok()
    );
    // read, it is made smaller with its proportions, and fitted
    let Shown::Picture(pixels) = read(&mut app, &file) else {
        panic!("a picture is its points");
    };
    assert_eq!((pixels.width, pixels.height), (work::SIDE, 1024));
    let mut ui = sim(&app);
    assert!(
        ui.find("Reading the preview from the index\u{2026}")
            .is_err()
    );
    assert!(ui.find("Zoom").is_ok());
    drop(ui);
    shot(&app, "preview-picture");
    // zoomed by its button, and fitted again by it
    let mut ui = sim(&app);
    ui.click("Zoom").unwrap();
    let messages: Vec<Message> = ui.into_messages().collect();
    send(&mut app, messages);
    assert!(app.zoomed);
    assert!(sim(&app).find("Fit").is_ok());
    shot(&app, "preview-picture-zoomed");
    let mut ui = sim(&app);
    ui.click("Fit").unwrap();
    let messages: Vec<Message> = ui.into_messages().collect();
    send(&mut app, messages);
    assert!(!app.zoomed);

    // a sheet of more columns and rows than a grid shows
    let row: Vec<String> = (1..=60).map(|c| format!("r40c{c}")).collect();
    ask(&mut app, &dir, &row.join(" "));
    assert_eq!(app.selected_row().unwrap().kind(), Kind::Cells);
    let Shown::Grid(grid) = read(&mut app, &file) else {
        panic!("the cells of a sheet are a grid");
    };
    assert_eq!(grid.columns.len(), work::COLUMNS);
    assert!(grid.cut);
    assert!((grid.marked.0..=grid.marked.1).contains(&40));
    let mut ui = sim(&app);
    assert!(ui.find(grid.title.as_str()).is_ok());
    assert!(ui.find("Heading 1").is_ok());
    assert!(ui.find("r40c1").is_ok());
    assert!(
        ui.find("The file has more rows or columns than are shown here.")
            .is_ok()
    );
    drop(ui);
    shot(&app, "preview-grid-wide");

    // a cell of more lines than a tip has room for: a press of it
    // has its whole text under the grid, in a pane that is scrolled,
    // and the record of another file puts it away
    let remarks: Vec<String> = (1..=75).map(|n| format!("row {n}")).collect();
    ask(
        &mut app,
        &dir,
        &format!("Part Remarks flange {}", remarks.join(" ")),
    );
    let long = app
        .results
        .iter()
        .position(|r| r.name.starts_with("long.xlsx:"))
        .unwrap();
    send(&mut app, [Message::Select(long)]);
    let Shown::Grid(parts) = read(&mut app, &file) else {
        panic!("the cells of a sheet are a grid");
    };
    let whole = parts.cell(2, 1).unwrap().to_string();
    assert!(whole.starts_with("row 1\n") && whole.ends_with("\nrow 75"));
    assert!(work::tip(&whole).unwrap().ends_with("row 8…"));
    let mut ui = sim(&app);
    assert!(ui.find("Close cell").is_err());
    ui.click(whole.as_str()).unwrap();
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(matches!(messages[..], [Message::Cell(2, 1)]));
    send(&mut app, messages);
    assert_eq!(app.cell, Some((2, 1)));
    let mut ui = sim(&app);
    assert!(ui.find("B2").is_ok());
    assert!(ui.find(iced_test::selector::id("grid-cell")).is_ok());
    ui.click("Close cell").unwrap();
    let messages: Vec<Message> = ui.into_messages().collect();
    send(&mut app, messages);
    assert_eq!(app.cell, None);
    send(&mut app, [Message::Cell(2, 1)]);
    shot(&app, "preview-grid-cell");
    send(&mut app, [Message::CloseCell]);
    // a cell of few characters with tabs, which is drawn cut: a
    // press of it has its whole text too, to its last letter
    let tabs = parts.cell(3, 1).unwrap().to_string();
    assert_eq!(tabs, "A\t\t\t\t\t\t\t\tZ");
    let mut ui = sim(&app);
    ui.click(tabs.as_str()).unwrap();
    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(matches!(messages[..], [Message::Cell(3, 1)]));
    send(&mut app, messages);
    let mut ui = sim(&app);
    assert!(ui.find("B3").is_ok());
    assert!(ui.find(iced_test::selector::id("grid-cell")).is_ok());
    drop(ui);
    assert!(parts.cell(3, 1).unwrap().ends_with('Z'));
    shot(&app, "preview-grid-cell-tabs");
    send(&mut app, [Message::CloseCell]);

    // one result after another: what was read for the first comes
    // after the second was selected, and the second is drawn
    ask(
        &mut app,
        &dir,
        "Tool Use Hammer Drives a nail Wrench Turns a nut",
    );
    let table = app
        .results
        .iter()
        .position(|r| r.kind() == Kind::Table)
        .unwrap();
    let passage = app
        .results
        .iter()
        .position(|r| r.kind() == Kind::Passage)
        .unwrap();
    send(&mut app, [Message::Select(table)]);
    let of_table = app.previewing().unwrap().clone();
    let late = work::shown(&file, app.selected_row().unwrap());
    send(&mut app, [Message::Select(passage)]);
    send(&mut app, [Message::Previewed(of_table, late)]);
    assert_eq!(app.shown(), None);
    let mut ui = sim(&app);
    assert!(ui.find("The tools, table 1").is_err());
    assert!(
        ui.find("A tool that is taken is written on the board with the name of who took it.")
            .is_ok()
    );
    drop(ui);
    shot(&app, "preview-passage");
    // and the table of the document, by the grid
    send(&mut app, [Message::Select(table)]);
    assert!(matches!(read(&mut app, &file), Shown::Grid(_)));
    let mut ui = sim(&app);
    assert!(ui.find("The tools, table 1").is_ok());
    // a cell that may be cut has a tip, and is drawn as the others
    assert_eq!(work::tip("Hammer"), None);
    assert!(work::tip("Drives a nail").is_some());
    assert!(ui.find("Drives a nail").is_ok());
    drop(ui);
    shot(&app, "preview-table");

    // the index moved from its directory, which is gone: its
    // browser draws the picture and the cells still
    let moved = top.path().join("moved.aildb");
    std::fs::rename(&file, &moved).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    send(
        &mut app,
        [
            Message::Entry(moved.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Browser),
        ],
    );
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&moved))]);
    let at = |app: &App, kind: Kind| {
        app.browsed
            .records
            .iter()
            .position(|r| r.kind() == kind)
            .unwrap()
    };
    let picture = at(&app, Kind::Picture);
    send(&mut app, [Message::SelectRecord(picture)]);
    assert!(matches!(read(&mut app, &moved), Shown::Picture(_)));
    assert!(app.picture().is_some());
    shot(&app, "preview-moved-picture");
    // which is zoomed and fitted there as in a search, and fitted
    // again by another record
    for (button, zoomed) in [("Zoom", true), ("Fit", false), ("Zoom", true)] {
        let mut ui = sim(&app);
        ui.click(button).unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        send(&mut app, messages);
        assert_eq!(app.zoomed, zoomed);
    }
    let cells = app
        .browsed
        .records
        .iter()
        .position(|r| r.name.starts_with("wide.xlsx:"))
        .unwrap();
    send(&mut app, [Message::SelectRecord(cells)]);
    assert!(!app.zoomed);
    assert!(matches!(read(&mut app, &moved), Shown::Grid(_)));
    assert!(sim(&app).find("Zoom").is_err());
    assert!(sim(&app).find("Heading 1").is_ok());
    shot(&app, "preview-moved-grid");

    // an index that keeps no file: a line says why, over the text
    // and the place of the record
    let bare = indexed(top.path(), "bare", false);
    send(
        &mut app,
        [
            Message::Entry(bare.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Search),
        ],
    );
    ask(&mut app, &bare, &row.join(" "));
    assert_eq!(app.selected_row().unwrap().kind(), Kind::Cells);
    let Shown::Missing(why) = read(&mut app, &work::file_of(&bare)) else {
        panic!("an index made with the store off keeps no file");
    };
    let mut ui = sim(&app);
    assert!(ui.find(why.as_str()).is_ok());
    assert!(ui.find("Heading 1").is_err());
    drop(ui);
    shot(&app, "preview-missing");

    // a run of the Index view on a directory with a picture that
    // the engine cannot read: its path and why are drawn under the
    // sentences of the run
    let scans = top.path().join("scans");
    std::fs::create_dir_all(&scans).unwrap();
    let unread = common::png(64, 48, "unreadable-picture", |_, _| [1, 2, 3]);
    std::fs::write(scans.join("scan.png"), unread).unwrap();
    send(
        &mut app,
        [
            Message::Entry(scans.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Index),
        ],
    );
    let asked = work::Indexing {
        model: "fake:256".into(),
        projector: top.path().join("projector.gguf").display().to_string(),
        ..app.indexing.clone()
    };
    let ran = work::index(&scans, &asked, None, &work::Stop::default(), &mut |_| {}).unwrap();
    let lines = ran.unread();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("scan.png: "));
    let run = app.run;
    send(&mut app, [Message::Indexed(run, Ok(ran))]);
    let mut ui = sim(&app);
    assert!(
        ui.find("1 file could not be read, and the index has no passage of it:")
            .is_ok()
    );
    assert!(ui.find(lines[0].as_str()).is_ok());
    drop(ui);
    shot(&app, "index-unread");

    // a search of that directory finds nothing, and its turn says
    // the picture and why
    send(&mut app, [Message::Tab(Tab::Search)]);
    ask(&mut app, &scans, "flowers");
    assert!(app.results.is_empty());
    let mut ui = sim(&app);
    assert!(ui.find("No matching records found.").is_ok());
    assert!(
        ui.find("1 file could not be read, and the index has no passage of it:")
            .is_ok()
    );
    assert!(ui.find(lines[0].as_str()).is_ok());
    drop(ui);
    shot(&app, "search-unread");
}
