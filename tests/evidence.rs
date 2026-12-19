//! What the window says of a search beside its records, and what it
//! keeps of one: the questions of each source, the least score and
//! what is below it, the refresh that another writer left no room
//! for, the status of each tool, the place of the feed. Without a
//! window, with the messages given to the state as the clicks give
//! them, and with the engine of the tests.
#![cfg(feature = "fake-embedder")]

use std::path::{Path, PathBuf};

use aildb_desktop::settings::{Model, Settings, Tab};
use aildb_desktop::work::{self, Building, Origin, Refresh};
use aildb_desktop::{App, Message, Place, Status, TurnOutcome};

fn put(dir: &Path, path: &str, bytes: &[u8]) {
    let at = dir.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, bytes).unwrap();
}

fn send(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for m in messages {
        drop(app.update(m));
        drop(app.view());
    }
}

/// The search that the button starts, done and given back.
fn search(app: &mut App) {
    send(app, [Message::Search]);
    assert!(app.busy());
    let target = app.target().unwrap().to_path_buf();
    let found = match target.is_dir() {
        true => work::search_directory(app.engines(), &target, &app.asked, None),
        false => work::search_file(&target, &app.asked),
    };
    let session = app.session;
    send(app, [Message::Found(session, found)]);
    assert!(!app.busy());
}

/// The file of an index of two records, `east` and `north`, at right
/// angles to each other.
fn built(top: &Path, name: &str, measure: &'static str) -> PathBuf {
    put(
        top,
        &format!("{name}.jsonl"),
        b"{\"name\":\"east\",\"vector\":[1,0]}\n{\"name\":\"north\",\"vector\":[0,1]}\n",
    );
    let out = top.join(format!("{name}.aildb"));
    let asked = Building {
        records: top.join(format!("{name}.jsonl")).display().to_string(),
        out: out.display().to_string(),
        measure,
        ..Building::default()
    };
    work::build(&asked).unwrap();
    out
}

fn open(app: &mut App, path: &Path) {
    send(
        app,
        [
            Message::Entry(path.display().to_string()),
            Message::AddEntry,
        ],
    );
    assert_eq!(app.target(), Some(path));
}

/// The directory of a test, indexed with the engine of the tests.
fn indexed(top: &Path) -> PathBuf {
    unsafe { std::env::set_var("GIT_CEILING_DIRECTORIES", top) };
    let dir = top.join("project");
    put(&dir, "animals.txt", b"zebra giraffe elephant\n");
    put(&dir, "tools.txt", b"hammer wrench pliers\n");
    let asked = work::Indexing {
        model: "fake:32".to_string(),
        store: true,
        ..work::Indexing::default()
    };
    work::index(&dir, &asked, None, &work::Stop::default(), &mut |_| {}).unwrap();
    dir
}
/// One test of this file at a time. A lock of an index is held by an
/// open file, which a process that another test starts at that
/// moment has too until it runs its program: the lock then outlives
/// the writer for an instant, and a refresh right after it finds
/// the index taken. On macOS a search of this file said so once.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn the_questions_of_a_source_come_back_with_it() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let (first, second) = (
        built(top.path(), "first", "cosine"),
        built(top.path(), "second", "cosine"),
    );
    let mut app = App::new(None);
    open(&mut app, &first);
    send(&mut app, [Message::Query("1,0".into())]);
    search(&mut app);
    send(&mut app, [Message::Query("0,1".into())]);
    search(&mut app);
    send(
        &mut app,
        [
            Message::SelectResult(0, 1),
            Message::Scrolled(Place {
                offset: 120.0,
                height: 400.0,
                content: 900.0,
            }),
        ],
    );
    assert_eq!(
        (app.turns.len(), app.active_turn, app.selected),
        (2, Some(0), Some(1))
    );

    // another source has none of them, and the first keeps its own
    open(&mut app, &second);
    assert!(app.turns.is_empty() && app.results.is_empty());
    assert_eq!((app.kept_sources(), app.place), (1, None));
    send(&mut app, [Message::Query("0,1".into())]);
    search(&mut app);
    assert_eq!(app.turns.len(), 1);
    assert_eq!(app.results[0].name, "north");

    // back at the first: its turns, the record that was chosen and
    // the place of its feed
    open(&mut app, &first);
    assert_eq!(
        (app.turns.len(), app.active_turn, app.selected),
        (2, Some(0), Some(1))
    );
    assert_eq!(app.turns[1].query, "0,1");
    assert_eq!(app.selected_row().unwrap().name, "north");
    assert_eq!(app.place.unwrap().offset, 120.0);
    assert!(app.preview_open);
    assert_eq!(app.kept_sources(), 1);
    // a click on the source that is open changes nothing
    send(&mut app, [Message::Open(first.clone())]);
    assert_eq!(app.turns.len(), 2);

    // a search that is under way when its source is left is not kept
    send(&mut app, [Message::Query("1,0".into()), Message::Search]);
    assert_eq!(app.turns.len(), 3);
    open(&mut app, &second);
    assert_eq!(app.turns.len(), 1);
    open(&mut app, &first);
    assert_eq!(app.turns.len(), 2);

    // a new search forgets those of this source alone, and a source
    // that is taken out of the list has none left
    send(&mut app, [Message::NewSession]);
    assert!(app.turns.is_empty());
    assert_eq!(app.kept_sources(), 1);
    send(&mut app, [Message::Remove(second.clone())]);
    assert_eq!(app.kept_sources(), 0);
    open(&mut app, &second);
    assert!(app.turns.is_empty());
}

#[test]
fn a_least_score_and_what_is_below_it() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let file = built(top.path(), "angles", "cosine");
    let mut app = App::new(None);
    open(&mut app, &file);
    // nearer to the east than to the north
    send(
        &mut app,
        [Message::Query("1,0.2".into()), Message::Least("0.5".into())],
    );
    assert!(app.has_custom_options());
    search(&mut app);
    let TurnOutcome::Results(found) = &app.turns[0].outcome else {
        panic!("{:?}", app.turns[0].outcome)
    };
    assert_eq!(found.rows.len(), 1);
    assert_eq!(found.rows[0].name, "east");
    assert_eq!(found.below.len(), 1);
    assert_eq!(found.below[0].name, "north");
    assert!(found.below[0].score < 0.5 && found.rows[0].score > 0.9);
    assert_eq!(
        app.turns[0].set,
        [("Least score", "at least 0.5".to_string())]
    );
    assert_eq!(app.results.len(), 1);
    assert_eq!(app.status, Status::Done("1 record".into()));
    // what is below is within reach, with its place among the others
    send(&mut app, [Message::ShowBelow(0)]);
    assert!(app.turns[0].below_shown);
    assert_eq!(app.results.len(), 2);
    assert_eq!(
        (app.results[1].name.as_str(), app.results[1].rank),
        ("north", 2)
    );
    send(&mut app, [Message::SelectResult(0, 1)]);
    assert_eq!(app.selected_row().unwrap().name, "north");

    // nothing is near enough: no record, said as that and not as a
    // failure, with the nearest within reach
    send(
        &mut app,
        [Message::Query("1,0".into()), Message::Least("2".into())],
    );
    search(&mut app);
    let TurnOutcome::Results(found) = &app.turns[1].outcome else {
        panic!("{:?}", app.turns[1].outcome)
    };
    assert!(found.rows.is_empty());
    assert_eq!(found.below.len(), 2);
    assert_eq!(app.status, Status::Done("no record".into()));
    assert!(!app.preview_open);
    send(
        &mut app,
        [Message::ShowBelow(1), Message::SelectResult(1, 0)],
    );
    assert_eq!(app.selected_row().unwrap().name, "east");

    // one action clears what was set, and the words stay
    send(
        &mut app,
        [Message::Limit("1".into()), Message::Query("1,0".into())],
    );
    assert_eq!(app.asked.set().len(), 2);
    send(&mut app, [Message::ClearOptions]);
    assert!(!app.has_custom_options());
    assert_eq!(app.asked.query, "1,0");
    search(&mut app);
    assert_eq!(app.results.len(), 2);

    // a least score that is no number, and one for an index of
    // distances, whose scores have no least
    send(
        &mut app,
        [Message::Query("1,0".into()), Message::Least("high".into())],
    );
    search(&mut app);
    assert!(
        matches!(&app.status, Status::Failed(e) if e.contains("is no score") && e.contains("status 2")),
        "{:?}",
        app.status
    );
    let distances = built(top.path(), "distances", "l2");
    open(&mut app, &distances);
    send(
        &mut app,
        [Message::Query("1,0".into()), Message::Least("0.5".into())],
    );
    search(&mut app);
    assert!(
        matches!(&app.status, Status::Failed(e) if e.contains("status 2")),
        "{:?}",
        app.status
    );
    send(
        &mut app,
        [Message::ClearOptions, Message::Query("1,0".into())],
    );
    search(&mut app);
    let TurnOutcome::Results(found) = &app.turns.last().unwrap().outcome else {
        panic!()
    };
    assert_eq!(found.measure, "l2");
    assert!(found.score_line().contains("lower is nearer"));
}

#[test]
fn a_refresh_that_another_writer_leaves_no_room_for() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = indexed(top.path());
    let mut app = App::new(None);
    open(&mut app, &dir);
    assert_eq!(app.settings.tab, Tab::Search);
    send(&mut app, [Message::Query("zebra".into())]);
    search(&mut app);
    let refresh = |app: &App| match &app.turns.last().unwrap().outcome {
        TurnOutcome::Results(found) => found.refresh,
        other => panic!("{other:?}"),
    };
    assert_eq!(refresh(&app), Refresh::Done);

    // a file is written, and another writer has the lock of the index
    put(&dir, "sea.txt", b"submarine periscope\n");
    let held = aildb::store::writer::lock(&aildb::index::index_path(&dir)).unwrap();
    send(&mut app, [Message::Query("submarine periscope".into())]);
    search(&mut app);
    // the search is made, of the index as it was published last,
    // and what it found says that it was not refreshed
    assert_eq!(refresh(&app), Refresh::Busy);
    assert!(matches!(app.status, Status::Done(_)), "{:?}", app.status);
    assert!(app.results.iter().all(|r| r.title() != "sea.txt"));
    drop(held);
    send(&mut app, [Message::Query("submarine periscope".into())]);
    search(&mut app);
    assert_eq!(refresh(&app), Refresh::Done);
    assert_eq!(app.results[0].title(), "sea.txt");
    // and a search that was asked for no refresh says that instead
    send(
        &mut app,
        [Message::Query("zebra".into()), Message::Stale(true)],
    );
    search(&mut app);
    assert_eq!(refresh(&app), Refresh::LeftOut);
    assert_eq!(
        app.turns.last().unwrap().set,
        [("No refresh", "no refresh".to_string())]
    );
}

#[test]
fn a_directory_without_an_index_is_offered_a_model() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("GIT_CEILING_DIRECTORIES", top.path()) };
    let dir = top.path().join("new");
    put(&dir, "a.txt", b"one\n");
    let file = top.path().join("gui.json");
    let settings = Settings {
        model: Some(Model {
            file: PathBuf::from("fake:16"),
            query_prefix: "ask: ".to_string(),
            name: "Qwen3-Embedding-0.6B".to_string(),
            card: Some(true),
            ..Model::default()
        }),
        device: Some("cpu".to_string()),
        ..Settings::default()
    };
    settings.save(&file).unwrap();
    let mut app = App::new(Some(file.clone()));
    open(&mut app, &dir);
    // the Index view, with the model of the installer and why
    assert_eq!(app.settings.tab, Tab::Index);
    assert_eq!(app.indexing.model, "fake:16");
    assert_eq!(app.indexing.query_prefix, "ask: ");
    let line = app.origin.line().unwrap();
    assert!(
        line.contains("Qwen3-Embedding-0.6B") && line.contains("graphics card"),
        "{line}"
    );
    // the devices are there for the view, and the one of the
    // settings is the one that is chosen
    assert!(app.devices.len() >= 2);
    assert_eq!(app.device().unwrap().name.as_deref(), Some("cpu"));
    let chosen = app.devices[0].clone();
    send(&mut app, [Message::Device(chosen)]);
    assert_eq!(app.settings.device, None);
    assert_eq!(Settings::load(&file).device, None);
    let processor = app.devices[1].clone();
    send(&mut app, [Message::Device(processor)]);
    assert_eq!(Settings::load(&file).device.as_deref(), Some("cpu"));

    // indexed on that device, the directory is searched on it, and
    // the next directory without an index is offered its model
    send(
        &mut app,
        [Message::Model("fake:8".into()), Message::RunIndex],
    );
    let done = work::index(
        &dir,
        &app.indexing.clone(),
        app.settings.device.as_deref(),
        &work::Stop::default(),
        &mut |_| {},
    );
    let run = app.run;
    send(&mut app, [Message::Indexed(run, done)]);
    assert_eq!(app.origin, Origin::Index);
    assert_eq!(
        Settings::load(&file).last.unwrap().file,
        Path::new("fake:8")
    );
    let found = work::search_directory(
        app.engines(),
        &dir,
        &work::Asked {
            query: "one".to_string(),
            ..Default::default()
        },
        Some("cpu"),
    )
    .unwrap();
    assert_eq!(found.rows[0].title(), "a.txt");

    // the model of the installer is still the first that is offered
    let other = top.path().join("other");
    put(&other, "b.txt", b"two\n");
    open(&mut app, &other);
    assert_eq!(app.settings.tab, Tab::Index);
    assert_eq!(app.indexing.model, "fake:16");
    // and a file of an index, opened from there, is opened in Search
    let built = built(top.path(), "angles", "cosine");
    open(&mut app, &built);
    assert_eq!(app.settings.tab, Tab::Search);
}

#[test]
fn what_ended_is_said_in_the_view_of_its_tool() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let file = built(top.path(), "angles", "cosine");
    let mut app = App::new(None);
    open(&mut app, &file);

    // the check of the browser is under way in every view, and what
    // it says at its end is said in Browser alone
    send(&mut app, [Message::Tab(Tab::Browser)]);
    assert!(matches!(app.shown_status(), Status::Working(_)));
    send(&mut app, [Message::Tab(Tab::Search)]);
    assert!(matches!(app.shown_status(), Status::Working(_)));
    let (opened, checked) = (app.opened, work::browse(&file));
    send(&mut app, [Message::Browsed(opened, checked)]);
    assert_eq!(app.status, Status::Done("the file is valid".into()));
    assert_eq!(app.status_of, Tab::Browser);
    assert_eq!(app.shown_status(), &Status::Idle);
    send(&mut app, [Message::Tab(Tab::Browser)]);
    assert_eq!(
        app.shown_status(),
        &Status::Done("the file is valid".into())
    );

    // a search that fails says so in Search, and not in Index
    send(
        &mut app,
        [Message::Tab(Tab::Search), Message::Query("one, two".into())],
    );
    search(&mut app);
    assert!(matches!(app.shown_status(), Status::Failed(_)));
    send(&mut app, [Message::Tab(Tab::Index)]);
    assert_eq!(app.shown_status(), &Status::Idle);
    // what a view says itself is of that view
    send(&mut app, [Message::RunIndex]);
    assert!(matches!(app.shown_status(), Status::Failed(e) if e.contains("of a directory")));
    send(&mut app, [Message::Tab(Tab::Search)]);
    assert_eq!(app.shown_status(), &Status::Idle);
}

#[test]
fn the_feed_follows_a_new_turn_from_its_end_alone() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let file = built(top.path(), "angles", "cosine");
    let mut app = App::new(None);
    open(&mut app, &file);
    // all of the feed is seen: it follows
    send(&mut app, [Message::Query("1,0".into()), Message::Search]);
    assert_eq!(app.following(), Some(0.0));
    let (session, found) = (app.session, work::search_file(&file, &app.asked));
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.following(), None);

    // at its end, it goes to where the new turn begins: the end of
    // what it showed before
    let at_end = Place {
        offset: 500.0,
        height: 400.0,
        content: 900.0,
    };
    send(
        &mut app,
        [
            Message::Scrolled(at_end),
            Message::Query("0,1".into()),
            Message::Search,
        ],
    );
    let top_of_turn = app.following().unwrap();
    assert!((880.0..=900.0).contains(&top_of_turn), "{top_of_turn}");
    let (session, found) = (app.session, work::search_file(&file, &app.asked));
    send(&mut app, [Message::Found(session, found)]);

    // a person who reads above is left where they are
    let above = Place {
        offset: 100.0,
        height: 400.0,
        content: 1400.0,
    };
    send(
        &mut app,
        [
            Message::Scrolled(above),
            Message::Query("1,1".into()),
            Message::Search,
        ],
    );
    assert_eq!(app.following(), None);
    let (session, found) = (app.session, work::search_file(&file, &app.asked));
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.place, Some(above));
    // and the place is kept while another tool is open and while
    // the sidebar is hidden
    send(
        &mut app,
        [
            Message::Tab(Tab::Build),
            Message::Tab(Tab::Search),
            Message::ToggleSidebar,
            Message::ToggleSidebar,
        ],
    );
    assert_eq!(app.place, Some(above));
}

/// What is wrong in the options is said for its turn, and the turn
/// after it is as any other: a recall that is no number, one that is
/// out of its range, a filter that is not one, and then a recall and
/// a filter that are.
#[test]
fn options_that_are_wrong_and_the_turn_after_them() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = indexed(top.path());
    let mut app = App::new(None);
    open(&mut app, &dir);
    let failed = |app: &App| match &app.turns.last().unwrap().outcome {
        TurnOutcome::Error(line) => line.clone(),
        other => panic!("{other:?}"),
    };
    for (recall, filters) in [("much", ""), ("7", ""), ("", "language")] {
        send(
            &mut app,
            [
                Message::Query("zebra".into()),
                Message::Recall(recall.into()),
                Message::Filters(filters.into()),
            ],
        );
        search(&mut app);
        assert!(!failed(&app).is_empty(), "{recall} {filters}");
        assert!(matches!(app.status, Status::Failed(_)), "{:?}", app.status);
    }
    send(
        &mut app,
        [
            Message::Query("zebra".into()),
            Message::Recall("0.9".into()),
            Message::Filters("path=animals.txt".into()),
        ],
    );
    search(&mut app);
    assert!(matches!(app.status, Status::Done(_)), "{:?}", app.status);
    let titles: Vec<&str> = app.results.iter().map(|r| r.title()).collect();
    assert_eq!(titles, ["animals.txt"]);
    assert_eq!(
        app.turns.last().unwrap().set,
        [
            ("Filter", "filter: path=animals.txt".to_string()),
            ("Recall", "recall 0.9".to_string())
        ]
    );
}

#[test]
fn the_model_that_is_offered_next_is_the_one_the_index_has() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("GIT_CEILING_DIRECTORIES", top.path()) };
    let dir = top.path().join("first");
    put(&dir, "a.txt", b"one\n");
    let file = top.path().join("gui.json");
    let mut app = App::new(Some(file.clone()));
    open(&mut app, &dir);
    send(
        &mut app,
        [
            Message::Model("fake:8".into()),
            Message::DocumentPrefix("doc: ".into()),
            Message::RunIndex,
        ],
    );
    // the run has the inputs as they were when it began
    let asked = app.indexing.clone();
    let done = work::index(&dir, &asked, None, &work::Stop::default(), &mut |_| {});
    // and they are written in while it goes
    send(
        &mut app,
        [
            Message::Model("fake:32".into()),
            Message::QueryPrefix("ask: ".into()),
        ],
    );
    let run = app.run;
    send(&mut app, [Message::Indexed(run, done)]);
    let last = Settings::load(&file).last.unwrap();
    assert_eq!(last.file, Path::new("fake:8"));
    assert_eq!(
        (last.document_prefix.as_str(), last.query_prefix.as_str()),
        ("doc: ", "")
    );
    assert_eq!(app.indexing.model, "fake:8");

    // an index that was to be made anew with another model, in a run
    // that is stopped before it publishes, is still of the first
    send(
        &mut app,
        [
            Message::Model("fake:16".into()),
            Message::DocumentPrefix(String::new()),
            Message::RunIndex,
        ],
    );
    let stop = work::Stop::default();
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let done = work::index(&dir, &app.indexing.clone(), None, &stop, &mut |_| {});
    assert!(done.as_ref().unwrap().summary.stopped);
    let run = app.run;
    send(&mut app, [Message::Indexed(run, done)]);
    let last = Settings::load(&file).last.unwrap();
    assert_eq!(last.file, Path::new("fake:8"));
    assert_eq!(last.document_prefix, "doc: ");
    assert_eq!(app.indexing.model, "fake:8");

    // which is what the next directory without an index is offered
    let other = top.path().join("other");
    put(&other, "b.txt", b"two\n");
    open(&mut app, &other);
    assert_eq!(app.indexing.model, "fake:8");
    assert_eq!(app.indexing.document_prefix, "doc: ");
    assert!(matches!(app.origin, Origin::Last), "{:?}", app.origin);
}

#[test]
fn a_device_is_chosen_while_a_search_has_the_model() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = indexed(top.path());
    let mut app = App::new(Some(top.path().join("gui.json")));
    open(&mut app, &dir);
    // a search has the model, as for the time of a long refresh
    let engines = app.engines().clone();
    let (has_it, it_has) = std::sync::mpsc::channel();
    let (let_go, goes) = std::sync::mpsc::channel::<()>();
    let search = std::thread::spawn(move || {
        engines.held(|| {
            has_it.send(()).unwrap();
            // whether it was told to end, and did not give up waiting
            goes.recv_timeout(std::time::Duration::from_secs(20))
                .is_ok()
        })
    });
    it_has.recv().unwrap();
    // the device is another at once, and the window goes on
    let device = work::Device {
        name: Some("cpu".to_string()),
        label: "the processor".to_string(),
    };
    send(&mut app, [Message::Device(device)]);
    assert_eq!(app.settings.device.as_deref(), Some("cpu"));
    let_go.send(()).unwrap();
    assert!(search.join().unwrap(), "the window waited for the search");

    // the search after it is on that device, with a model of its own
    send(&mut app, [Message::Query("zebra".into())]);
    send(&mut app, [Message::Search]);
    let found = work::search_directory(app.engines(), &dir, &app.asked, Some("cpu"));
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.turns.last().unwrap().rows()[0].title(), "animals.txt");
}

#[test]
fn a_prefix_of_two_lines_is_one_line_in_its_input() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("GIT_CEILING_DIRECTORIES", top.path()) };
    let dir = top.path().join("new");
    put(&dir, "a.txt", b"one\n");
    let file = top.path().join("gui.json");
    // the prefix of Qwen3-Embedding, as the installer writes it
    let asked = "Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery:";
    let settings = Settings {
        model: Some(Model {
            file: PathBuf::from("fake:16"),
            query_prefix: asked.to_string(),
            ..Model::default()
        }),
        ..Settings::default()
    };
    settings.save(&file).unwrap();
    let mut app = App::new(Some(file.clone()));
    open(&mut app, &dir);
    // the input has it without its line feed, which is written
    let shown = "Instruct: Given a web search query, retrieve relevant passages that answer the query\\nQuery:";
    assert_eq!(app.indexing.query_prefix, shown);
    assert_eq!(app.indexing.model().query_prefix, asked);

    // the index is given the prefix, not its text
    send(&mut app, [Message::RunIndex]);
    let done = work::index(
        &dir,
        &app.indexing.clone(),
        None,
        &work::Stop::default(),
        &mut |_| {},
    );
    let run = app.run;
    send(&mut app, [Message::Indexed(run, done)]);
    assert_eq!(app.origin, Origin::Index);
    let index = aildb::store::Index::open(&aildb::index::index_path(&dir)).unwrap();
    let (config, _) =
        aildb::index::state(&index.root().sections, &aildb::index::index_path(&dir)).unwrap();
    assert_eq!(config.query_prefix, asked);
    assert_eq!(Settings::load(&file).last.unwrap().query_prefix, asked);
    // and the input of the index that is has its text again
    assert_eq!(app.indexing.query_prefix, shown);

    // what is typed is read the same way, a tab and a backslash too
    send(&mut app, [Message::DocumentPrefix("a\\tb\\\\c\\".into())]);
    assert_eq!(app.indexing.model().document_prefix, "a\tb\\c\\");
}

/// A device that no engine lists: the tenth card of Vulkan.
const GONE: &str = "Vulkan9";

// with the engine of llama.cpp, which lists its devices
#[cfg(feature = "llama")]
#[test]
fn a_device_that_the_engine_has_not_is_let_go_before_a_search() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = indexed(top.path());
    // the settings of an installation for a card, kept by one for
    // the processor
    let file = top.path().join("gui.json");
    let settings = Settings {
        device: Some(GONE.to_string()),
        ..Settings::default()
    };
    settings.save(&file).unwrap();
    let mut app = App::new(Some(file.clone()));
    open(&mut app, &dir);
    // the Index view was never opened: nothing asked for the devices
    assert_eq!(app.settings.tab, Tab::Search);
    assert!(app.devices.is_empty());
    assert_eq!(app.settings.device.as_deref(), Some(GONE));
    assert_eq!(app.device_gone, None);

    // the search is on the device the engine chooses, and says why
    send(&mut app, [Message::Query("zebra".into()), Message::Search]);
    assert!(app.busy());
    assert_eq!(app.settings.device, None);
    assert_eq!(Settings::load(&file).device, None);
    let why = app.device_gone.clone().unwrap();
    assert!(
        why.starts_with("Vulkan9, the device that was chosen"),
        "{why}"
    );
    assert_eq!(app.turns.last().unwrap().note.as_ref(), Some(&why));
    let found = work::search_directory(
        app.engines(),
        &dir,
        &app.asked,
        app.settings.device.as_deref(),
    );
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.turns.last().unwrap().rows()[0].title(), "animals.txt");
    // what it found does not take the reason away
    assert_eq!(app.turns.last().unwrap().note.as_ref(), Some(&why));

    // the next search is of a device that is there: its turn has no
    // note, and the Index view still says why until one is chosen
    send(&mut app, [Message::Query("hammer".into())]);
    search(&mut app);
    assert_eq!(app.turns.last().unwrap().note, None);
    send(&mut app, [Message::Tab(Tab::Index)]);
    assert_eq!(app.device_gone.as_ref(), Some(&why));
    assert_eq!(app.device().unwrap().name, None);
    let processor = app.devices[1].clone();
    send(&mut app, [Message::Device(processor)]);
    assert_eq!(app.device_gone, None);

    // a device that the engine takes stays through a search
    assert_eq!(app.settings.device.as_deref(), Some("cpu"));
    send(
        &mut app,
        [Message::Tab(Tab::Search), Message::Query("zebra".into())],
    );
    send(&mut app, [Message::Search]);
    assert_eq!(app.settings.device.as_deref(), Some("cpu"));
    assert_eq!(Settings::load(&file).device.as_deref(), Some("cpu"));
    assert_eq!(
        (
            app.device_gone.clone(),
            app.turns.last().unwrap().note.clone()
        ),
        (None, None)
    );
}

// with the engine of llama.cpp, which lists its devices
#[cfg(feature = "llama")]
#[test]
fn a_device_that_the_engine_has_not_is_let_go_before_a_run() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("new");
    put(&dir, "a.txt", b"one\n");
    let file = top.path().join("gui.json");
    let settings = Settings {
        device: Some(GONE.to_string()),
        ..Settings::default()
    };
    settings.save(&file).unwrap();
    let mut app = App::new(Some(file.clone()));
    // a directory without an index opens on Index, whose list has no
    // such device: the choice of the engine is what it shows
    open(&mut app, &dir);
    assert_eq!(app.settings.tab, Tab::Index);
    assert_eq!(app.device().unwrap().name, None);
    assert!(app.device_gone.as_ref().unwrap().starts_with(GONE));
    assert_eq!(Settings::load(&file).device, None);

    // and a run that is started with it kept, as by a file that was
    // written since, is not given it
    app.settings.device = Some(GONE.to_string());
    app.device_gone = None;
    send(
        &mut app,
        [Message::Model("fake:8".into()), Message::RunIndex],
    );
    assert!(app.busy());
    assert_eq!(app.settings.device, None);
    assert!(app.device_gone.as_ref().unwrap().starts_with(GONE));
    assert_eq!(Settings::load(&file).device, None);
}

// without the engine of llama.cpp, which no executable that is
// distributed is: nothing lists the devices
#[cfg(not(feature = "llama"))]
#[test]
fn a_device_stays_where_the_engine_lists_none() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let dir = indexed(top.path());
    let file = top.path().join("gui.json");
    let settings = Settings {
        device: Some(GONE.to_string()),
        ..Settings::default()
    };
    settings.save(&file).unwrap();
    let mut app = App::new(Some(file.clone()));
    open(&mut app, &dir);
    assert_eq!(work::unavailable(GONE), None);
    // a search, the Index view and a run leave the choice as it is:
    // the engine says itself what it has not
    send(&mut app, [Message::Query("zebra".into()), Message::Search]);
    assert_eq!(app.turns.last().unwrap().note, None);
    let found = work::search_directory(app.engines(), &dir, &app.asked, Some(GONE));
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    send(&mut app, [Message::Tab(Tab::Index), Message::RunIndex]);
    assert!(app.busy());
    assert_eq!(app.settings.device.as_deref(), Some(GONE));
    assert_eq!(Settings::load(&file).device.as_deref(), Some(GONE));
    assert_eq!(app.device_gone, None);
}
