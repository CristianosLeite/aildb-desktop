//! The window without a window: the messages that a user's clicks and
//! keys send, given to the state one by one, with the work of each
//! done here as the thread of the window does it. With the engine of
//! the tests.
#![cfg(feature = "fake-embedder")]

use std::path::{Path, PathBuf};

use aildb_desktop::settings::{Settings, Tab};
use aildb_desktop::work::{self, Asked, Building};
use aildb_desktop::{App, Message, Status, TurnOutcome};

fn put(dir: &Path, path: &str, bytes: &[u8]) {
    let at = dir.join(path);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, bytes).unwrap();
}

/// The messages given to the window; what they start is let go, since
/// the test does that work itself.
fn send(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for m in messages {
        drop(app.update(m));
        // what the window shows is made after every message
        drop(app.view());
    }
}

/// The build that the button starts, with the file it writes as
/// the form names it at that moment.
fn build(app: &App) -> Result<(PathBuf, String), String> {
    let out = PathBuf::from(app.building.out.trim());
    work::build(&app.building).map(|said| (out, said))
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
fn a_directory_indexed_searched_and_browsed() {
    let _alone = alone();
    // git is to find no work tree above the directory
    let top = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("GIT_CEILING_DIRECTORIES", top.path()) };
    let dir = top.path().join("project");
    put(&dir, "animals.txt", b"zebra giraffe elephant\n");
    put(&dir, "src/tools.rs", b"hammer wrench pliers\n");
    let settings = top.path().join("config/gui.json");
    let mut app = App::new(Some(settings.clone()));
    drop(app.view());
    assert_eq!(app.target(), None);

    // a path typed at the left that is not there, and one that is
    send(
        &mut app,
        [Message::Entry("/no/such/place".into()), Message::AddEntry],
    );
    assert!(matches!(app.status, Status::Failed(_)));
    send(
        &mut app,
        [Message::Entry(dir.display().to_string()), Message::AddEntry],
    );
    assert_eq!(app.target(), Some(dir.as_path()));
    assert_eq!(app.entry, "");
    // a new index keeps the text and has groups
    assert!(app.indexing.store && app.indexing.groups && !app.indexing.integers);
    assert_eq!(app.indexing.model, "");

    // a directory that has no index is opened in the Index view,
    // which says that it has none and that no model is known
    assert_eq!(app.settings.tab, Tab::Index);
    assert_eq!(app.origin, work::Origin::Nothing);
    assert!(app.origin.line().unwrap().contains("has no index yet"));

    // a question before there is an index is answered by the window:
    // nothing is searched, and no failure of the engine is shown
    send(
        &mut app,
        [
            Message::Tab(Tab::Search),
            Message::Query("zebra".into()),
            Message::Search,
        ],
    );
    assert!(!app.busy());
    assert_eq!(app.status, Status::Idle);
    assert_eq!(app.turns.len(), 1);
    assert_eq!(app.turns[0].query, "zebra");
    assert_eq!(app.turns[0].outcome, TurnOutcome::NoIndex);
    assert_eq!(app.asked.query, "");
    // the engine itself says it as a failure
    assert!(
        work::search_directory(app.engines(), &dir, &Asked::default(), None)
            .unwrap_err()
            .contains("status 2")
    );
    send(&mut app, [Message::NewSession]);

    // the index: the inputs, the button, the progress and the end
    send(
        &mut app,
        [
            Message::Tab(Tab::Index),
            Message::Model("fake:32".into()),
            Message::QueryPrefix("q: ".into()),
            Message::Lines("10".into()),
            Message::Integers(true),
            Message::RunIndex,
        ],
    );
    assert!(app.busy());
    let mut seen = Vec::new();
    let done = work::index(
        &dir,
        &app.indexing.clone(),
        None,
        &work::Stop::default(),
        &mut |p| seen.push(p),
    );
    assert!(!seen.is_empty());
    let run = app.run;
    send(
        &mut app,
        seen.into_iter().map(|p| Message::Progress(run, p)),
    );
    assert!(app.progress.is_some());
    let run = app.run;
    send(&mut app, [Message::Indexed(run, done)]);
    assert!(app.progress.is_none());
    assert!(matches!(app.status, Status::Done(_)), "{:?}", app.status);
    // what the run did, as the engine says it and in sentences
    let ran = app.summary.clone().unwrap();
    assert_eq!((ran.summary.records, ran.summary.files), (2, 2));
    let said = ran.sentences();
    assert!(
        said[0].starts_with("The index is as the directory was on 20"),
        "{said:?}"
    );
    assert!(said[1].starts_with("It has 2 passages of 2 files, in "));
    assert!(said.contains(&"The model embedded 2 passages.".to_string()));
    // the inputs are those of the index now, and the settings keep
    // its model for a directory that has no index yet
    assert_eq!(app.origin, work::Origin::Index);
    assert_eq!(app.origin.line(), None);
    let last = Settings::load(&settings).last.unwrap();
    assert_eq!(last.file, Path::new("fake:32"));
    assert_eq!(last.query_prefix, "q: ");
    assert_eq!(app.indexing.model, "fake:32");
    assert_eq!(app.indexing.lines, "10");
    assert_eq!(app.indexing.bytes, "1500");
    assert!(app.indexing.integers);

    // a search in words, a filter, and a record selected
    send(
        &mut app,
        [
            Message::Tab(Tab::Search),
            Message::Query("elephant giraffe zebra".into()),
            Message::Limit("5".into()),
        ],
    );
    search(&mut app);
    assert_eq!(app.results.len(), 2);
    assert_eq!(app.status, Status::Done("2 records".into()));
    assert_eq!(app.results[0].name, "animals.txt:1-1");
    // a result is written by its file and its place, and what was
    // found names its model and says how a score is read
    assert_eq!(app.results[0].title(), "animals.txt");
    assert_eq!(app.results[0].tags(), ["line 1", "text"]);
    let TurnOutcome::Results(found) = &app.turns[0].outcome else {
        panic!("{:?}", app.turns[0].outcome)
    };
    assert_eq!(found.model, "fake:32");
    assert_eq!(found.refresh, work::Refresh::Done);
    assert!(found.score_line().contains("cosine similarity"));
    assert_eq!(app.turns[0].set, [("Results", "top 5".to_string())]);
    assert_eq!(
        app.results[0].text.as_deref(),
        Some("zebra giraffe elephant\n")
    );
    assert_eq!(app.selected, Some(0));
    send(&mut app, [Message::Select(1)]);
    assert_eq!(app.selected, Some(1));
    send(&mut app, [Message::Filters("language=rust".into())]);
    search(&mut app);
    assert_eq!(app.results.len(), 1);
    assert_eq!(app.status, Status::Done("1 record".into()));
    assert_eq!(app.results[0].name, "src/tools.rs:1-1");
    // a file written since is found, and not with the index as it is
    put(&dir, "sea.txt", b"submarine periscope\n");
    send(
        &mut app,
        [
            Message::Filters(String::new()),
            Message::Query("submarine periscope".into()),
            Message::Stale(true),
        ],
    );
    search(&mut app);
    assert_ne!(app.results[0].name, "sea.txt:1-1");
    send(&mut app, [Message::Stale(false)]);
    search(&mut app);
    // a search leaves the refresh out, and says so, when the lock
    // of the index is held (`work::search_directory`). Nothing else
    // writes this index, but the other tests of this file start
    // processes, and one that is started while a lock is open holds
    // it for a moment after its writer let it go: the search is made
    // again then. Seen once, on a runner of macOS.
    for _ in 0..50 {
        if app.results[0].name == "sea.txt:1-1" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        search(&mut app);
    }
    assert_eq!(app.results[0].name, "sea.txt:1-1");
    // inputs that are wrong
    send(&mut app, [Message::Limit("many".into())]);
    search(&mut app);
    assert!(
        matches!(&app.status, Status::Failed(e) if e.contains("status 2")),
        "{:?}",
        app.status
    );
    assert!(app.results.is_empty());

    // the browser checks the file and lists its records
    send(&mut app, [Message::Tab(Tab::Browser)]);
    assert!(app.busy());
    let browsed = work::browse(&work::file_of(&dir));
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, browsed)]);
    // the report is in words for a reader, with the model first,
    // and says why an index that was asked for groups has none
    let report = |name: &str| {
        let pair = app.browsed.report.iter().find(|(k, _)| k == name);
        pair.unwrap_or_else(|| panic!("{name}: {:?}", app.browsed.report))
            .1
            .clone()
    };
    assert_eq!(app.browsed.report[0], ("Model".into(), "fake:32".into()));
    assert_eq!(report("Before a document"), "none");
    assert_eq!(report("Before a question"), "\"q: \"");
    assert_eq!(report("Numbers of a vector"), "32 (the dimension)");
    assert_eq!(report("Scores"), "cosine similarity: higher is nearer");
    assert_eq!(report("Records"), "3");
    assert!(
        report("Groups for a faster search").starts_with("none: a part is cut into groups from"),
        "{}",
        report("Groups for a faster search")
    );
    assert_eq!(app.browsed.records.len(), 3);
    send(&mut app, [Message::SelectRecord(2)]);
    assert_eq!(app.record, Some(2));

    // how the server is added to a client
    send(&mut app, [Message::Tab(Tab::Mcp), Message::Copy(0)]);
    let exports = app.exports();
    assert_eq!(exports.len(), 3);
    assert!(exports[0].1.starts_with("claude mcp add aildb -- "));
    assert!(exports[0].1.contains(" mcp -d "));
    assert!(exports[0].1.contains(dir.to_str().unwrap()));
    // the JSON is written over several lines, and is still JSON
    let json = serde_json::from_str::<serde_json::Value>(&exports[2].1).unwrap();
    assert_eq!(json["mcpServers"]["aildb"]["args"][1], "-d");
    assert!(
        exports[2].1.contains("\n    \"aildb\": {\n"),
        "{}",
        exports[2].1
    );
    // the server is the command aildb, not this executable: the one
    // beside it, or the name alone, as here, where none is
    assert_eq!(work::engine(), Path::new("aildb"));
    assert!(exports[0].1.contains(" -- aildb mcp -d "));
    let named = work::export(&dir, Path::new("/opt/aildb/aildb"));
    assert!(named[1].1.contains("command = \"/opt/aildb/aildb\""));
    assert_eq!(app.copied, Some(0));

    // the theme and the target are kept; a new window always opens on Search
    send(&mut app, [Message::Light(true)]);
    let kept = Settings::load(&settings);
    assert!(kept.light);
    assert_eq!(kept.tab, Tab::Mcp);
    assert_eq!(kept.selected.as_deref(), Some(dir.as_path()));
    let again = App::new(Some(settings.clone()));
    assert_eq!(again.target(), Some(dir.as_path()));
    assert_eq!(again.settings.tab, Tab::Search);
    assert_eq!(again.indexing.model, "fake:32");
    assert_eq!(again.theme(), aildb_desktop::theme::iced_theme(true));
    // harness UI state transitions: sidebar, options, path entry, new session
    send(
        &mut app,
        [
            Message::ToggleSidebar,
            Message::ToggleOptions,
            Message::TogglePathEntry,
            Message::NewSession,
        ],
    );
    assert!(!app.sidebar_open);
    assert!(app.options_open);
    assert!(app.path_input_open);
    assert_eq!(app.settings.tab, Tab::Search);
    assert!(app.turns.is_empty());
    send(
        &mut app,
        [Message::Pin(dir.clone()), Message::Remove(dir.clone())],
    );
    assert_eq!(app.target(), None);
    assert!(Settings::load(&settings).targets.is_empty());
    // pasting an existing path into the composer opens it directly
    send(
        &mut app,
        [Message::Query(dir.display().to_string()), Message::Search],
    );
    assert_eq!(app.target(), Some(dir.as_path()));
    assert_eq!(app.asked.query, "");
    send(&mut app, [Message::Remove(dir.clone())]);
    assert_eq!(app.target(), None);
}

#[test]
fn a_file_built_and_searched_by_a_vector() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    put(
        top.path(),
        "r.jsonl",
        b"{\"name\":\"east\",\"vector\":[1,0],\"data\":\"the east\"}\n{\"name\":\"north\",\"vector\":[0,1]}\n",
    );
    let records = top.path().join("r.jsonl");
    let out = top.path().join("i.aildb");
    let mut app = App::new(None);
    send(&mut app, [Message::Tab(Tab::Build), Message::RunBuild]);
    let built = build(&app);
    send(&mut app, [Message::Built(built)]);
    assert!(matches!(&app.status, Status::Failed(e) if e.contains("status 2")));
    send(
        &mut app,
        [
            Message::BuildRecords(records.display().to_string()),
            Message::BuildOut(out.display().to_string()),
            Message::BuildMeasure("l2"),
            Message::BuildIntegers(true),
            Message::RunBuild,
        ],
    );
    let built = build(&app);
    send(&mut app, [Message::Built(built)]);
    assert_eq!(
        app.status,
        Status::Done(format!(
            "2 records of the dimension 2 in {} bytes",
            std::fs::metadata(&out).unwrap().len()
        ))
    );
    // the file that was built is the target in use
    assert_eq!(app.target(), Some(out.as_path()));
    send(
        &mut app,
        [Message::Tab(Tab::Search), Message::Query("0.1, 0.9".into())],
    );
    search(&mut app);
    assert_eq!(app.results[0].name, "north");
    assert_eq!(app.results[1].text.as_deref(), Some("the east"));
    // the index tab is of a directory
    send(&mut app, [Message::Tab(Tab::Index), Message::RunIndex]);
    assert!(matches!(app.status, Status::Failed(_)));
    let exports = app.exports();
    assert!(exports[1].1.contains("\"-s\""));
    let asked = Asked {
        query: "one, two".into(),
        ..Default::default()
    };
    assert!(
        work::search_file(&out, &asked)
            .unwrap_err()
            .contains("status 2")
    );
}

/// What a search finds is of the target and the session it was
/// started in: after another target is opened, or the session is
/// cleared, it is not shown and the window does not wait for it.
#[test]
fn a_search_that_ends_after_its_session_is_not_shown() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let rows = |name: &str| {
        put(
            top.path(),
            &format!("{name}.jsonl"),
            format!("{{\"name\":\"{name}\",\"vector\":[1,0]}}\n").as_bytes(),
        );
        let out = top.path().join(format!("{name}.aildb"));
        let asked = Building {
            records: top
                .path()
                .join(format!("{name}.jsonl"))
                .display()
                .to_string(),
            out: out.display().to_string(),
            ..Building::default()
        };
        work::build(&asked).unwrap();
        out
    };
    let (first, second) = (rows("first"), rows("second"));
    let mut app = App::new(None);
    send(
        &mut app,
        [
            Message::Entry(first.display().to_string()),
            Message::AddEntry,
            Message::Query("1,0".to_string()),
            Message::Search,
        ],
    );
    assert!(app.busy());
    let (session, asked) = (app.session, app.asked.clone());
    let found = work::search_file(&first, &asked);
    assert_eq!(found.as_ref().unwrap().rows.len(), 1);

    // another target is opened while the search runs
    send(
        &mut app,
        [
            Message::Entry(second.display().to_string()),
            Message::AddEntry,
        ],
    );
    assert_eq!(app.target(), Some(second.as_path()));
    assert!(!app.busy());
    assert!(app.turns.is_empty());
    send(&mut app, [Message::Found(session, found.clone())]);
    assert!(app.turns.is_empty() && app.results.is_empty());
    assert_eq!(app.status, Status::Idle);

    // and so for a session that is cleared
    send(
        &mut app,
        [Message::Query("1,0".to_string()), Message::Search],
    );
    let session = app.session;
    send(&mut app, [Message::NewSession]);
    assert!(!app.busy());
    send(&mut app, [Message::Found(session, found.clone())]);
    assert!(app.turns.is_empty() && app.results.is_empty());

    // a search of the session that is open is shown
    send(
        &mut app,
        [Message::Query("1,0".to_string()), Message::Search],
    );
    let found = work::search_file(&second, &app.asked);
    let session = app.session;
    send(&mut app, [Message::Found(session, found)]);
    assert_eq!(app.turns.len(), 1);
    assert_eq!(app.results[0].name, "second");
}

/// What the browser read is of the file it read: after another
/// target is opened, a check or a page of the one before is not
/// shown under it.
#[test]
fn what_the_browser_read_of_another_target_is_not_shown() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    let rows = |name: &str| {
        put(
            top.path(),
            &format!("{name}.jsonl"),
            format!("{{\"name\":\"{name}\",\"vector\":[1,0]}}\n").as_bytes(),
        );
        let out = top.path().join(format!("{name}.aildb"));
        let asked = Building {
            records: top
                .path()
                .join(format!("{name}.jsonl"))
                .display()
                .to_string(),
            out: out.display().to_string(),
            ..Building::default()
        };
        work::build(&asked).unwrap();
        out
    };
    let (first, second) = (rows("first"), rows("second"));
    let mut app = App::new(None);
    send(
        &mut app,
        [
            Message::Entry(first.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Browser),
        ],
    );
    assert!(app.busy());
    let opened = app.opened;
    let checked = work::browse(&first);
    assert_eq!(checked.as_ref().unwrap().records.len(), 1);
    let page = work::page(&first, 0, false);

    // another target is opened while the check runs
    send(
        &mut app,
        [
            Message::Entry(second.display().to_string()),
            Message::AddEntry,
        ],
    );
    assert!(!app.busy());
    for late in [checked.clone(), page, Err("it failed".to_string())] {
        send(&mut app, [Message::Browsed(opened, late)]);
        assert!(app.browsed.records.is_empty() && app.browsed.report.is_empty());
        assert_eq!(app.record, None);
        assert_eq!(app.status, Status::Idle);
    }

    // what is read of the target that is open is shown
    send(&mut app, [Message::Browse]);
    let checked = work::browse(&second);
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, checked)]);
    assert_eq!(app.browsed.records.len(), 1);
    assert_eq!(app.browsed.records[0].name, "second");

    // and a target that is taken out of the list shows nothing of it
    send(&mut app, [Message::BrowsePage(true)]);
    let page = work::page(&second, 0, false);
    assert!(app.busy());
    send(&mut app, [Message::Remove(second.clone())]);
    // the window does not wait for what it will not show
    assert!(!app.busy());
    send(&mut app, [Message::Browsed(opened, page)]);
    assert!(app.browsed.records.is_empty());
    assert_eq!(app.status, Status::Idle);
}

/// The file that a build opens is the one it wrote, whatever the
/// field says when it ends.
#[test]
fn a_build_opens_the_file_it_wrote() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    put(
        top.path(),
        "r.jsonl",
        b"{\"name\":\"east\",\"vector\":[1,0]}\n",
    );
    let (a, b) = (top.path().join("a.aildb"), top.path().join("b.aildb"));
    let mut app = App::new(None);
    send(
        &mut app,
        [
            Message::BuildRecords(top.path().join("r.jsonl").display().to_string()),
            Message::BuildOut(a.display().to_string()),
            Message::RunBuild,
        ],
    );
    let built = build(&app);
    // the field is typed in before the build ends
    send(
        &mut app,
        [
            Message::BuildOut(b.display().to_string()),
            Message::Built(built),
        ],
    );
    assert!(a.is_file() && !b.exists());
    assert_eq!(app.target(), Some(a.as_path()));
    assert!(matches!(app.status, Status::Done(_)));
}

/// The line for Claude Code is one that a shell reads: each path is
/// one argument, and the program that is started gets it as it is.
#[test]
fn the_line_for_a_shell_gives_each_path_as_it_is() {
    let _alone = alone();
    use work::shell_argument;
    assert_eq!(
        shell_argument("/opt/aildb/aildb", false),
        "/opt/aildb/aildb"
    );
    assert_eq!(
        shell_argument("/a b/it's $HOME", false),
        r"'/a b/it'\''s $HOME'"
    );
    assert_eq!(shell_argument("", false), "''");
    // a path of Windows keeps its backslashes, single
    assert_eq!(
        shell_argument(r"C:\Users\RUNNER~1\aildb.exe", true),
        r"C:\Users\RUNNER~1\aildb.exe"
    );
    assert_eq!(
        shell_argument(r"C:\Program Files\aildb\aildb.exe", true),
        "'C:\\Program Files\\aildb\\aildb.exe'"
    );
    let line = &work::export(Path::new(r"C:\work dir"), Path::new(r"C:\a\aildb.exe"))[0].1;
    if cfg!(windows) {
        assert_eq!(
            line,
            r"claude mcp add aildb -- C:\a\aildb.exe mcp -s 'C:\work dir'"
        );
    }
}

/// A shell of POSIX is given the arguments and prints what a program
/// would get.
#[cfg(unix)]
#[test]
fn a_shell_reads_the_arguments_back() {
    let _alone = alone();
    for path in [
        "/opt/aildb/aildb",
        "/a b/c",
        "/it's/a \"quote\"",
        "/$HOME/`x`/\\n/*?[",
        "~/x",
        "-d",
    ] {
        let script = format!("printf '%s' {}", work::shell_argument(path, false));
        let out = std::process::Command::new("sh")
            .args(["-c", &script])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8(out.stdout).unwrap(), path, "{script}");
    }
}

/// PowerShell is given the arguments and prints what it read, with
/// a variable of the name that a path has after a `$` set: on
/// Windows always, and elsewhere where it is installed.
#[test]
fn powershell_reads_the_arguments_back() {
    let _alone = alone();
    let found = ["powershell", "pwsh"].into_iter().find(|name| {
        std::process::Command::new(name)
            .args(["-NoProfile", "-Command", "exit 0"])
            .output()
            .is_ok_and(|out| out.status.success())
    });
    let Some(powershell) = found else {
        if cfg!(windows) {
            panic!("Windows has no PowerShell");
        }
        return;
    };
    for path in [
        r"C:\Users\RUNNER~1\AppData\aildb.exe",
        r"C:\Program Files\aildb\aildb.exe",
        r"D:\a\work dir",
        r"C:\work dir\$draft",
        r"C:\it's\a 'quote'\$draft",
        r"C:\a`b\$(x)\{y};z&w",
        "C:\\a \"b\" c",
    ] {
        let script = format!(
            "$draft = 'changed'; Write-Output {}",
            work::shell_argument(path, true)
        );
        let out = std::process::Command::new(powershell)
            .args(["-NoProfile", "-Command", &script])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8(out.stdout).unwrap().trim_end(),
            path,
            "{script}"
        );
    }
}
