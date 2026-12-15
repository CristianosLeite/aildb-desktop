//! A score that is below the least score of its search, drawn by the
//! simulator of iced: the window writes it with the digits that keep
//! it below, and not with three decimals that would say it is the
//! least. With the engine of the tests.
//!
//! It is a file of its own, and so a process of its own: each test
//! that draws the window makes a renderer, and two of them in one
//! process at a time ended with a fault of the memory (signal 11) in a
//! run of `cargo test --test window -- --test-threads=2` on Ubuntu
//! 26.04 with Rust 1.99, whose cause was not found.
#![cfg(feature = "fake-embedder")]

use std::path::Path;

use aildb_desktop::work::{self, Building};
use aildb_desktop::{App, Message, TurnOutcome};
use iced_test::Simulator;
use iced_test::core::{Settings as CoreSettings, Size};

const WINDOW: Size = Size::new(1200.0, 780.0);

fn put(dir: &Path, path: &str, bytes: &[u8]) {
    let at = dir.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, bytes).unwrap();
}

fn sim(app: &App) -> Simulator<'_, Message> {
    Simulator::with_size(CoreSettings::default(), WINDOW, app.view())
}

#[test]
fn a_score_below_the_least_is_not_drawn_as_the_least() {
    // two records at right angles, and a question whose nearest
    // record scores 0.79961604: below a least score of 0.8, which
    // three decimals would write as 0.800
    let top = tempfile::tempdir().unwrap();
    put(
        top.path(),
        "angles.jsonl",
        b"{\"name\":\"east\",\"vector\":[1,0]}\n{\"name\":\"north\",\"vector\":[0,1]}\n",
    );
    let file = top.path().join("angles.aildb");
    work::build(&Building {
        records: top.path().join("angles.jsonl").display().to_string(),
        out: file.display().to_string(),
        measure: "cosine",
        ..Building::default()
    })
    .unwrap();
    let mut app = App::new(None);
    for m in [
        Message::Entry(file.display().to_string()),
        Message::AddEntry,
        Message::Query("1,0.751".into()),
        Message::Least("0.8".into()),
        Message::Search,
    ] {
        drop(app.update(m));
    }
    let found = work::search_file(&file, &app.asked);
    let session = app.session;
    drop(app.update(Message::Found(session, found)));
    let TurnOutcome::Results(found) = &app.turns[0].outcome else {
        panic!("{:?}", app.turns[0].outcome)
    };
    assert!(found.rows.is_empty());
    assert_eq!(found.below.len(), 2);
    let nearest = found.below[0].score;
    assert!(nearest < 0.8 && format!("{nearest:.3}") == "0.800");
    assert_eq!(found.score(nearest), nearest.to_string());
    // a score that three decimals leave on its side is written so
    assert_eq!(found.score(found.below[1].score), "0.601");
    assert_eq!(work::score_text(0.79961604, None), "0.800");
    assert_eq!(work::score_text(0.8004, Some(0.8)), "0.800");

    // the window says the score with its digits, and not 0.800
    let said = format!(
        "Nothing of this source scored the least that was asked for: the nearest record \
         scored {nearest}. It may have no answer to this question."
    );
    assert!(said.contains("0.7996"), "{said}");
    let mut ui = sim(&app);
    assert!(ui.find(said.as_str()).is_ok());
    assert!(ui.find("0.800").is_err());
    drop(ui);

    // and so does the list once what is below is shown
    drop(app.update(Message::ShowBelow(0)));
    let mut ui = sim(&app);
    assert!(ui.find(nearest.to_string().as_str()).is_ok());
    assert!(ui.find("0.601").is_ok());
    assert!(ui.find("0.800").is_err());
}
