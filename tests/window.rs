//! The window drawn without a display, by the simulator of iced: the
//! widgets are found by their text or ID, clicked and typed into, and
//! the messages they give are what the state is changed by. With the
//! engine of the tests.
//!
//! With `AILDB_GUI_SHOTS=DIRECTORY` in the environment each view is
//! also written there as a PNG file, for a person to look at.
//!
//! One test alone draws the window in this file: a second one is a
//! file of its own, as `tests/window_score.rs`, and so another
//! process. Two renderers at a time in one process ended with a
//! fault of the memory once, in a run of two threads.
#![cfg(feature = "fake-embedder")]

use std::path::Path;

use aildb_desktop::settings::{Settings, Tab};
use aildb_desktop::work;
use aildb_desktop::{App, Message, Status};
use iced_test::core::{Settings as CoreSettings, Size};
use iced_test::{Simulator, selector};

const WINDOW: Size = Size::new(1200.0, 780.0);

fn put(dir: &Path, path: &str, bytes: &[u8]) {
    let at = dir.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, bytes).unwrap();
}

fn sim(app: &App) -> Simulator<'_, Message> {
    Simulator::with_size(CoreSettings::default(), WINDOW, app.view())
}

/// What the user does to the window as it is drawn now, and the
/// messages that came of it given to the state.
fn act(app: &mut App, what: impl FnOnce(&mut Simulator<'_, Message>)) -> Vec<Message> {
    let mut ui = sim(app);
    what(&mut ui);
    let messages: Vec<Message> = ui.into_messages().collect();
    for m in &messages {
        drop(app.update(m.clone()));
    }
    messages
}

fn shot(app: &App, name: &str) {
    let mut ui = sim(app);
    // the view is drawn whole, whether or not it is kept
    let snapshot = ui.snapshot(&app.theme()).unwrap();
    if let Some(dir) = std::env::var_os("AILDB_GUI_SHOTS") {
        let path = Path::new(&dir).join(name);
        let _ = std::fs::remove_file(path.with_extension("png"));
        snapshot.matches_image(path).unwrap();
    }
}

#[test]
fn the_views_clicked_through() {
    let top = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("GIT_CEILING_DIRECTORIES", top.path()) };
    let dir = top.path().join("project");
    put(&dir, "animals.txt", b"zebra giraffe elephant\nlion tiger\n");
    put(&dir, "src/tools.rs", b"fn hammer() {}\n\nfn wrench() {}\n");
    put(&dir, "notes/fruit.md", b"# Fruit\n\napple banana cherry\n");
    let file = top.path().join("gui.json");

    // fresh start without any target still opens directly on the text screen
    let empty_app = App::new(None);
    assert_eq!(empty_app.settings.tab, Tab::Search);
    shot(&empty_app, "welcome-empty");

    let mut settings = Settings::default();
    settings.open(&dir);
    settings.tab = Tab::Mcp;
    settings.save(&file).unwrap();
    let mut app = App::new(Some(file));
    // always launches on the text interaction screen
    assert_eq!(app.settings.tab, Tab::Search);
    shot(&app, "search-welcome");

    // the Index tool: inputs, run and busy guard
    act(&mut app, |ui| {
        ui.click("Index").unwrap();
    });
    assert_eq!(app.settings.tab, Tab::Index);
    act(&mut app, |ui| {
        ui.click("/path/to/model.gguf").unwrap();
        ui.typewrite("fake:32");
    });
    assert_eq!(app.indexing.model, "fake:32");
    // the projector of a model of images has an input under it,
    // which is left empty for this model of texts
    act(&mut app, |ui| {
        ui.click("/path/to/mmproj.gguf").unwrap();
        ui.typewrite("mmproj");
    });
    assert_eq!(app.indexing.projector, "mmproj");
    drop(app.update(Message::Projector(String::new())));
    // and so has the model of speech, by which a recording is heard
    act(&mut app, |ui| {
        ui.click("/path/to/ggml-model.bin").unwrap();
        ui.typewrite("ggml");
    });
    assert_eq!(app.indexing.speech_model, "ggml");
    drop(app.update(Message::SpeechModel(String::new())));
    let sent = act(&mut app, |ui| {
        ui.click("Index directory").unwrap();
    });
    assert!(matches!(sent[..], [Message::RunIndex]));
    assert!(app.busy());
    shot(&app, "index-working");
    // while it works the button gives no message
    let sent = act(&mut app, |ui| {
        ui.click("Index directory").unwrap();
    });
    assert!(sent.is_empty());
    let done = work::index(
        &dir,
        &app.indexing.clone(),
        None,
        &work::Stop::default(),
        &mut |_| {},
    );
    drop(app.update(Message::Indexed(app.run, done)));
    assert!(matches!(app.status, Status::Done(_)), "{:?}", app.status);
    shot(&app, "index-done");

    // back to Search: toggle options, type in composer, send via icon button
    act(&mut app, |ui| {
        ui.click("Search").unwrap();
    });
    assert_eq!(app.settings.tab, Tab::Search);
    act(&mut app, |ui| {
        ui.click(selector::id("toggle-options")).unwrap();
    });
    assert!(app.options_open);
    shot(&app, "search-options");
    act(&mut app, |ui| {
        ui.click(selector::id("toggle-options")).unwrap();
    });
    assert!(!app.options_open);

    act(&mut app, |ui| {
        ui.click(selector::id("composer-input")).unwrap();
        ui.typewrite("apple banana cherry");
    });
    assert_eq!(app.asked.query, "apple banana cherry");
    let sent = act(&mut app, |ui| {
        ui.click(selector::id("send-query")).unwrap();
    });
    assert!(matches!(sent[..], [Message::Search]));
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    drop(app.update(Message::Found(session, found)));
    assert_eq!(app.results[0].name, "notes/fruit.md:1-3");
    assert_eq!(app.turns.len(), 1);
    assert!(app.preview_open);
    assert_eq!(app.asked.query, "");
    shot(&app, "search-results");

    // clicking another result card updates the preview pane
    let second_name = app.results[1].title().to_string();
    act(&mut app, |ui| {
        ui.click(second_name.as_str()).unwrap();
    });
    assert_eq!(app.selected, Some(1));

    // second turn in the conversational feed
    act(&mut app, |ui| {
        ui.click(selector::id("composer-input")).unwrap();
        ui.typewrite("hammer wrench");
    });
    let sent = act(&mut app, |ui| {
        ui.click(selector::id("send-query")).unwrap();
    });
    assert!(matches!(sent[..], [Message::Search]));
    let found = work::search_directory(app.engines(), &dir, &app.asked, None);
    let session = app.session;
    drop(app.update(Message::Found(session, found)));
    assert_eq!(app.turns.len(), 2);
    assert_eq!(app.results[0].name, "src/tools.rs:1-3");
    shot(&app, "search-feed");

    // closing the preview and collapsing the sidebar
    act(&mut app, |ui| {
        ui.click(selector::id("close-preview")).unwrap();
    });
    assert!(!app.preview_open);
    act(&mut app, |ui| {
        ui.click(selector::id("toggle-sidebar")).unwrap();
    });
    assert!(!app.sidebar_open);
    shot(&app, "search-collapsed");
    act(&mut app, |ui| {
        ui.click(selector::id("toggle-sidebar")).unwrap();
    });
    assert!(app.sidebar_open);

    // Browser, Build and MCP tools
    let sent = act(&mut app, |ui| {
        ui.click("Browser").unwrap();
    });
    assert!(matches!(sent[..], [Message::Tab(Tab::Browser)]));
    let browsed = work::browse(&work::file_of(&dir));
    let opened = app.opened;
    drop(app.update(Message::Browsed(opened, browsed)));
    shot(&app, "browser");
    act(&mut app, |ui| {
        ui.click("Build").unwrap();
    });
    shot(&app, "build");
    act(&mut app, |ui| {
        ui.click("MCP").unwrap();
    });
    shot(&app, "mcp");
    let sent = act(&mut app, |ui| {
        ui.click(selector::id("copy-0")).unwrap();
    });
    assert!(matches!(sent[..], [Message::Copy(0)]));
    assert_eq!(app.copied, Some(0));

    // Light theme across Search and MCP
    act(&mut app, |ui| {
        ui.click(selector::id("toggle-theme")).unwrap();
    });
    assert!(app.settings.light);
    shot(&app, "mcp-light");
    act(&mut app, |ui| {
        ui.click("Search").unwrap();
    });
    shot(&app, "search-light");

    // removing the target returns to the no-target welcome canvas
    act(&mut app, |ui| {
        ui.click(selector::id("remove-0")).unwrap();
    });
    assert_eq!(app.target(), None);
    shot(&app, "no-target-light");
}
