//! A file fetched from a server of this machine: whole, after a fetch
//! that was interrupted, not at all when it is there, and refused
//! when it is not the file that is expected.

mod common;

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};

use aildb::error::Error;
use aildb_installer::fetch::{self, Remote};
use common::{Answer, serve, sha256};

fn body() -> Vec<u8> {
    (0..300_000u32).map(|i| (i % 251) as u8).collect()
}

#[test]
fn a_file_fetched_whole_and_once() {
    let top = tempfile::tempdir().unwrap();
    let to = top.path().join("model.gguf");
    let (url, asked, _) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: body().len() as u64,
    };
    let mut seen = Vec::new();
    let stop = AtomicBool::new(false);
    assert!(fetch::fetch(&remote, &to, &stop, &mut |done, of| seen.push((done, of))).unwrap());
    assert_eq!(fs::read(&to).unwrap(), body());
    assert!(!fetch::part(&to).exists());
    // the progress begins at nothing, grows, and ends at the whole
    assert_eq!(seen.first(), Some(&(0, 300_000)));
    assert_eq!(seen.last(), Some(&(300_000, 300_000)));
    assert!(seen.windows(2).all(|w| w[0].0 < w[1].0));
    assert_eq!(*asked.lock().unwrap(), [""]);

    // it is there: the server is not asked again
    assert!(fetch::fetch(&remote, &to, &stop, &mut |_, _| panic!("fetched")).unwrap());
    assert_eq!(asked.lock().unwrap().len(), 1);

    // a file of that name that is another is fetched over
    fs::write(&to, b"another").unwrap();
    assert!(fetch::fetch(&remote, &to, &stop, &mut |_, _| {}).unwrap());
    assert_eq!(fs::read(&to).unwrap(), body());
}

#[test]
fn a_fetch_that_was_interrupted_goes_on() {
    let top = tempfile::tempdir().unwrap();
    let to = top.path().join("model.gguf");
    let (url, asked, answer) = serve(body(), Answer::Cut(100_000));
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        // a size that is not known is taken from the server
        bytes: 0,
    };
    let stop = AtomicBool::new(false);
    // the connection ends early: what came is kept
    match fetch::fetch(&remote, &to, &stop, &mut |_, _| {}) {
        Err(Error::Io(text, _)) => assert!(text.starts_with("cannot fetch http://"), "{text}"),
        other => panic!("{other:?}"),
    }
    assert!(!to.exists());
    assert_eq!(fs::read(fetch::part(&to)).unwrap(), &body()[..100_000]);

    *answer.lock().unwrap() = Answer::File;
    let mut seen = Vec::new();
    assert!(fetch::fetch(&remote, &to, &stop, &mut |done, of| seen.push((done, of))).unwrap());
    assert_eq!(fs::read(&to).unwrap(), body());
    assert_eq!(*asked.lock().unwrap(), ["", "100000-"]);
    assert_eq!(seen.first(), Some(&(100_000, 300_000)));

    // a server that gives the whole file to a request for a part
    fs::remove_file(&to).unwrap();
    fs::write(fetch::part(&to), &body()[..7]).unwrap();
    *answer.lock().unwrap() = Answer::Whole;
    assert!(fetch::fetch(&remote, &to, &stop, &mut |_, _| {}).unwrap());
    assert_eq!(fs::read(&to).unwrap(), body());

    // what was left is longer than the file: it is fetched anew
    fs::remove_file(&to).unwrap();
    fs::write(fetch::part(&to), vec![1u8; 400_000]).unwrap();
    *answer.lock().unwrap() = Answer::File;
    assert!(fetch::fetch(&remote, &to, &stop, &mut |_, _| {}).unwrap());
    assert_eq!(fs::read(&to).unwrap(), body());
}

#[test]
fn a_fetch_that_is_stopped() {
    let top = tempfile::tempdir().unwrap();
    let to = top.path().join("model.gguf");
    let (url, _, _) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: 300_000,
    };
    let stop = AtomicBool::new(false);
    let whole = fetch::fetch(&remote, &to, &stop, &mut |done, _| {
        if done > 0 {
            stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(!whole && !to.exists());
    let kept = fs::metadata(fetch::part(&to)).unwrap().len();
    assert!(kept > 0 && kept < 300_000, "{kept}");
    stop.store(false, Ordering::Relaxed);
    assert!(fetch::fetch(&remote, &to, &stop, &mut |_, _| {}).unwrap());
    assert_eq!(fs::read(&to).unwrap(), body());
}

#[test]
fn a_file_that_is_not_the_one_expected() {
    let top = tempfile::tempdir().unwrap();
    let to = top.path().join("model.gguf");
    let (url, _, answer) = serve(body(), Answer::File);
    let stop = AtomicBool::new(false);
    let other = Remote {
        url: url.clone(),
        sha256: sha256(b"another file"),
        bytes: 300_000,
    };
    match fetch::fetch(&other, &to, &stop, &mut |_, _| {}) {
        Err(Error::Invalid(text)) => {
            assert!(text.contains("is not the file that is expected"), "{text}");
            assert!(text.contains(&sha256(&body())), "{text}");
        }
        other => panic!("{other:?}"),
    }
    // nothing of it is kept
    assert_eq!(fs::read_dir(top.path()).unwrap().count(), 0);

    *answer.lock().unwrap() = Answer::Missing;
    match fetch::fetch(&other, &to, &stop, &mut |_, _| {}) {
        Err(Error::Io(_, e)) => assert_eq!(e.to_string(), "status 404"),
        other => panic!("{other:?}"),
    }
    // a server that is not there
    let gone = Remote {
        url: "http://127.0.0.1:1/file".to_string(),
        ..other
    };
    assert!(matches!(
        fetch::fetch(&gone, &to, &stop, &mut |_, _| {}),
        Err(Error::Io(..))
    ));
    assert_eq!(fs::read_dir(top.path()).unwrap().count(), 0);
}
