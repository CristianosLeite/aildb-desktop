//! The window without a window, for what takes long or is large: a
//! run of the index that is stopped, and the records of a file page
//! by page, and a run whose target is closed. With the engine of the
//! tests.
#![cfg(feature = "fake-embedder")]

use std::path::Path;
use std::sync::atomic::Ordering;

use aildb::store::Index;
use aildb_desktop::settings::Tab;
use aildb_desktop::work::{self, BROWSED, Ran};
use aildb_desktop::{App, Message, Status};

fn put(dir: &Path, path: &str, lines: usize) {
    let text: String = (0..lines)
        .map(|i| format!("{path} line {i} words\n"))
        .collect();
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(path), text).unwrap();
}

fn send(app: &mut App, messages: impl IntoIterator<Item = Message>) {
    for m in messages {
        drop(app.update(m));
        drop(app.view());
    }
}

/// A figure of what a run did, by the name the engine gives it.
fn pair(ran: &Ran, name: &str) -> String {
    let s = &ran.summary;
    match name {
        "stopped" => s.stopped.to_string(),
        "files" => s.files.to_string(),
        "records" => s.records.to_string(),
        "unchanged" => s.unchanged.to_string(),
        "embedded" => s.embedded.to_string(),
        "bytes" => s.bytes.to_string(),
        _ => panic!("{name}"),
    }
}

/// The page that the button asks for, read and given back.
fn turn(app: &mut App, next: bool) {
    let first = match next {
        true => app.browsed.first + BROWSED,
        false => app.browsed.first.saturating_sub(BROWSED),
    };
    send(app, [Message::BrowsePage(next)]);
    assert!(app.busy());
    let file = work::file_of(app.target().unwrap());
    let read = work::page(&file, first, false);
    let opened = app.opened;
    send(app, [Message::Browsed(opened, read)]);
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
fn a_run_that_is_stopped_and_the_pages_of_its_records() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("GIT_CEILING_DIRECTORIES", top.path()) };
    let dir = top.path().join("project");
    // three files of 600 chunks each: a part of a run is one file
    for name in ["a.txt", "b.txt", "c.txt"] {
        put(&dir, name, 600);
    }
    let mut app = App::new(Some(top.path().join("config/gui.json")));
    send(
        &mut app,
        [
            Message::Entry(dir.display().to_string()),
            Message::AddEntry,
            Message::Tab(Tab::Index),
            Message::Model("fake:8".into()),
            Message::Lines("1".into()),
        ],
    );
    // the button that stops does nothing while no run is under way
    send(&mut app, [Message::StopIndex]);
    assert!(app.stop.is_none() && !app.busy());
    send(&mut app, [Message::RunIndex]);
    let stop = app.stop.clone().unwrap();
    assert!(!stop.load(Ordering::Relaxed));

    // the run, stopped by the button once it has published a part
    let asked = app.indexing.clone();
    let mut pressed = false;
    let done = {
        let app = &mut app;
        let pressed = &mut pressed;
        work::index(&dir, &asked, None, &stop, &mut |p| {
            if p.files_done == 1 && !*pressed {
                *pressed = true;
                send(app, [Message::StopIndex]);
            }
        })
    };
    assert!(pressed && stop.load(Ordering::Relaxed));
    assert!(matches!(&app.status, Status::Working(w) if w == "stopping the run"));
    let pairs = done.clone().unwrap();
    assert_eq!(pair(&pairs, "stopped"), "true");
    assert_eq!(pair(&pairs, "files"), "1");
    assert_eq!(pair(&pairs, "records"), "600");
    let run = app.run;
    send(&mut app, [Message::Indexed(run, done)]);
    assert!(app.stop.is_none());
    assert!(
        matches!(&app.status, Status::Done(d) if d.contains("was stopped")),
        "{:?}",
        app.status
    );
    // the index is whole, of the part that was published
    let report = Index::open(&dir.join(".aildb")).unwrap().verify().unwrap();
    assert_eq!((report.records, report.tail), (600, 0));

    // the next run does what was left, and no more
    send(&mut app, [Message::RunIndex]);
    let stop = app.stop.clone().unwrap();
    let done = work::index(&dir, &app.indexing.clone(), None, &stop, &mut |_| {});
    let pairs = done.clone().unwrap();
    assert_eq!(pair(&pairs, "stopped"), "false");
    assert_eq!(pair(&pairs, "unchanged"), "1");
    assert_eq!(pair(&pairs, "embedded"), "1200");
    assert_eq!(pair(&pairs, "records"), "1800");
    let run = app.run;
    send(&mut app, [Message::Indexed(run, done)]);
    assert!(matches!(&app.status, Status::Done(d) if d.contains("as the directory is")));

    // a run that is stopped before its first part changes nothing
    put(&dir, "d.txt", 5);
    let before = std::fs::read(dir.join(".aildb")).unwrap();
    let stop = work::Stop::default();
    stop.store(true, Ordering::Relaxed);
    let pairs = work::index(&dir, &app.indexing.clone(), None, &stop, &mut |_| {}).unwrap();
    assert_eq!(pair(&pairs, "stopped"), "true");
    assert_eq!(pair(&pairs, "records"), "1800");
    assert_eq!(pair(&pairs, "bytes"), before.len().to_string());
    assert!(std::fs::read(dir.join(".aildb")).unwrap() == before);
    std::fs::remove_file(dir.join("d.txt")).unwrap();

    // records taken out in the middle: a file that changes
    put(&dir, "b.txt", 30);
    let pairs = work::index(
        &dir,
        &app.indexing.clone(),
        None,
        &work::Stop::default(),
        &mut |_| {},
    );
    assert_eq!(pair(&pairs.unwrap(), "records"), "1230");

    // the browser: the first page with the check, then page by page
    send(&mut app, [Message::Tab(Tab::Browser)]);
    let file = work::file_of(&dir);
    let opened = app.opened;
    send(&mut app, [Message::Browsed(opened, work::browse(&file))]);
    let report = app.browsed.report.clone();
    assert!(report.contains(&("Records".to_string(), "1230".to_string())));
    assert_eq!((app.browsed.first, app.browsed.total), (0, 1230));
    assert_eq!(app.browsed.records.len(), BROWSED);
    // every record that was not taken out, once, in the order of the
    // file
    let mut all: Vec<String> = Vec::new();
    for s in Index::open(&file).unwrap().segments() {
        let index = Index::open(&file).unwrap();
        let records = index.records(s).unwrap();
        for (a, n) in s.live_ranges() {
            for i in a..a + n {
                all.push(records.get(i as usize).unwrap().name.to_string());
            }
        }
    }
    assert_eq!(all.len(), 1230);
    let mut seen: Vec<String> = Vec::new();
    loop {
        let b = &app.browsed;
        assert_eq!(b.first, seen.len());
        assert_eq!(b.records[0].rank, b.first + 1);
        seen.extend(b.records.iter().map(|r| r.name.clone()));
        // the report of the check stays while pages are turned
        assert_eq!(b.report, report);
        if b.first + b.records.len() == b.total {
            break;
        }
        turn(&mut app, true);
        assert!(matches!(&app.status, Status::Done(d) if d == "the records were read"));
    }
    assert_eq!(seen, all);
    assert_eq!(app.browsed.records.len(), 1230 % BROWSED);
    assert!(app.browsed.records[0].text.is_some());
    // back, and a page asked for beyond the last is the last
    turn(&mut app, false);
    assert_eq!(app.browsed.first, 1000);
    assert_eq!(app.browsed.records[0].name, all[1000]);
    let last = work::page(&file, 99_999, false).unwrap();
    assert_eq!((last.first, last.records.len()), (1200, 30));
    assert!(last.report.is_empty());
}

#[test]
fn what_a_run_says_after_its_target_was_closed_is_not_shown() {
    let _alone = alone();
    let top = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("GIT_CEILING_DIRECTORIES", top.path()) };
    let (first, second) = (top.path().join("first"), top.path().join("second"));
    put(&first, "a.txt", 30);
    put(&second, "b.txt", 5);
    let mut app = App::new(None);
    let open = |app: &mut App, dir: &Path| {
        send(
            app,
            [
                Message::Entry(dir.display().to_string()),
                Message::AddEntry,
                Message::Tab(Tab::Index),
                Message::Model("fake:8".into()),
                Message::Lines("1".into()),
            ],
        );
    };
    open(&mut app, &first);
    send(&mut app, [Message::RunIndex]);
    let (run_of_first, stop_of_first) = (app.run, app.stop.clone().unwrap());
    let mut seen = Vec::new();
    let done_of_first = work::index(
        &first,
        &app.indexing.clone(),
        None,
        &work::Stop::default(),
        &mut |p| seen.push(p),
    );
    assert_eq!(pair(done_of_first.as_ref().unwrap(), "records"), "30");

    // another target is opened while the run goes: the run is told
    // to stop, and the window does not wait for it
    open(&mut app, &second);
    assert!(stop_of_first.load(Ordering::Relaxed));
    assert!(!app.busy() && app.stop.is_none());
    send(&mut app, [Message::RunIndex]);
    assert!(app.busy());
    let (run, stop) = (app.run, app.stop.clone().unwrap());
    assert_ne!(run, run_of_first);

    // what the first run still says changes nothing of the second
    send(
        &mut app,
        seen.into_iter().map(|p| Message::Progress(run_of_first, p)),
    );
    assert!(app.progress.is_none());
    send(&mut app, [Message::Indexed(run_of_first, done_of_first)]);
    assert!(app.busy() && app.summary.is_none());
    assert!(matches!(&app.status, Status::Working(w) if w.contains("second")));
    // and the button still stops the run that is shown
    send(&mut app, [Message::StopIndex]);
    assert!(stop.load(Ordering::Relaxed));

    let done = work::index(
        &second,
        &app.indexing.clone(),
        None,
        &work::Stop::default(),
        &mut |_| {},
    );
    send(&mut app, [Message::Indexed(run, done)]);
    assert!(!app.busy() && app.stop.is_none());
    assert_eq!(pair(app.summary.as_ref().unwrap(), "records"), "5");

    // a target that is taken off the list ends its run as well
    send(&mut app, [Message::RunIndex]);
    let stop = app.stop.clone().unwrap();
    send(&mut app, [Message::Remove(second.clone())]);
    assert!(stop.load(Ordering::Relaxed));
    assert!(!app.busy() && app.stop.is_none());
}
