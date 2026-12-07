//! The window drawn without a display, by the simulator of iced: the
//! widgets are found by their text, clicked and typed into, and the
//! messages they give are what the state is changed by. With the
//! engine of the tests.
//!
//! With `AILDB_GUI_SHOTS=DIRECTORY` in the environment each view is
//! also written there as a PNG file, for a person to look at.
#![cfg(feature = "fake-embedder")]

use std::path::Path;

use aildb_desktop::settings::{Settings, Tab};
use aildb_desktop::work;
use aildb_desktop::{App, Message, Status};
use iced_test::simulator;

fn put(dir: &Path, path: &str, bytes: &[u8]) {
    let at = dir.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, bytes).unwrap();
}

/// What the user does to the window as it is drawn now, and the
/// messages that came of it given to the state.
fn act(app: &mut App, what: impl FnOnce(&mut iced_test::Simulator<'_, Message>)) -> Vec<Message> {
    let mut ui = simulator(app.view());
    what(&mut ui);
    let messages: Vec<Message> = ui.into_messages().collect();
    for m in &messages {
        drop(app.update(m.clone()));
    }
    messages
}

fn shot(app: &App, name: &str) {
    let mut ui = simulator(app.view());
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
    let mut settings = Settings::default();
    settings.open(&dir);
    settings.save(&file).unwrap();
    let mut app = App::new(Some(file));
    shot(&app, "search-empty");

    // the tab of the index, its inputs and its button
    act(&mut app, |ui| {
        ui.click("Index").unwrap();
    });
    assert_eq!(app.settings.tab, Tab::Index);
    act(&mut app, |ui| {
        ui.click("/path/to/model.gguf").unwrap();
        ui.typewrite("fake:32");
    });
    assert_eq!(app.indexing.model, "fake:32");
    let sent = act(&mut app, |ui| {
        ui.click("Index the directory").unwrap();
    });
    assert!(matches!(sent[..], [Message::RunIndex]));
    assert!(app.busy());
    shot(&app, "index-working");
    // while it works the button gives no message
    let sent = act(&mut app, |ui| {
        ui.click("Index the directory").unwrap();
    });
    assert!(sent.is_empty());
    let done = work::index(
        &dir,
        &app.indexing.clone(),
        &work::Stop::default(),
        &mut |_| {},
    );
    drop(app.update(Message::Indexed(done)));
    assert!(matches!(app.status, Status::Done(_)), "{:?}", app.status);
    shot(&app, "index-done");

    // a search typed and started with the button
    act(&mut app, |ui| {
        ui.click("Search").unwrap();
    });
    assert_eq!(app.settings.tab, Tab::Search);
    act(&mut app, |ui| {
        ui.click("What to find, in words").unwrap();
        ui.typewrite("apple banana cherry");
    });
    assert_eq!(app.asked.query, "apple banana cherry");
    let found = work::search_directory(app.engines(), &dir, &app.asked);
    drop(app.update(Message::Found(found)));
    assert_eq!(app.results[0].name, "notes/fruit.md:1-3");
    shot(&app, "search-results");
    // a record of the list clicked is the one that is shown
    let second = format!(
        "{:>3}  {:<10}  {}",
        app.results[1].rank, app.results[1].score, app.results[1].name
    );
    act(&mut app, |ui| {
        ui.click(second.as_str()).unwrap();
    });
    assert_eq!(app.selected, Some(1));

    // the browser, the build and the MCP server
    let sent = act(&mut app, |ui| {
        ui.click("Browser").unwrap();
    });
    assert!(matches!(sent[..], [Message::Tab(Tab::Browser)]));
    let browsed = work::browse(&work::file_of(&dir));
    drop(app.update(Message::Browsed(browsed)));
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
        ui.click("Copy").unwrap();
    });
    assert!(matches!(sent[..], [Message::Copy(0)]));
    assert_eq!(app.copied, Some(0));
    // the theme
    act(&mut app, |ui| {
        ui.click("Light theme").unwrap();
    });
    assert!(app.settings.light);
    shot(&app, "mcp-light");
    // a target taken off the list
    act(&mut app, |ui| {
        ui.click("Del").unwrap();
    });
    assert_eq!(app.target(), None);
    shot(&app, "no-target");
}
