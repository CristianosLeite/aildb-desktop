//! A file fetched from a server of this machine: whole, after a fetch
//! that was interrupted, not at all when it is there, and refused
//! when it is not the file that is expected.

mod common;

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};

use aildb::error::Error;
use aildb_installer::fetch::{self, Remote};
use common::{Answer, serve, sha256};

/// A fetch that is told that the part beside the file is its own,
/// as what calls a fetch says where it knows the part by more than
/// its name: it goes on from what is there.
const OWN: fetch::How = fetch::How {
    own: true,
    part: None,
};

/// Whether the file is there, whole, after a fetch that goes on.
fn fetch_on(
    remote: &Remote,
    to: &std::path::Path,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> aildb::error::Result<bool> {
    fetch::tried(remote, to, OWN, stop, progress).ended
}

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
    assert!(fetch_on(&remote, &to, &stop, &mut |done, of| seen.push((done, of))).unwrap());
    assert_eq!(fs::read(&to).unwrap(), body());
    assert!(!fetch::part(&to).exists());
    // the progress begins at nothing, grows, and ends at the whole
    assert_eq!(seen.first(), Some(&(0, 300_000)));
    assert_eq!(seen.last(), Some(&(300_000, 300_000)));
    assert!(seen.windows(2).all(|w| w[0].0 < w[1].0));
    assert_eq!(*asked.lock().unwrap(), [""]);

    // it is there: the server is not asked again, and nothing is
    // fetched over a file, the one that is expected or another
    for there in [body(), b"another".to_vec()] {
        fs::write(&to, &there).unwrap();
        match fetch_on(&remote, &to, &stop, &mut |_, _| panic!("fetched")) {
            Err(Error::Invalid(text)) => {
                assert!(text.contains("is there already"), "{text}")
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(asked.lock().unwrap().len(), 1);
        assert_eq!(fs::read(&to).unwrap(), there);
        assert!(!fetch::part(&to).exists());
    }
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
    match fetch_on(&remote, &to, &stop, &mut |_, _| {}) {
        Err(Error::Io(text, _)) => assert!(text.starts_with("cannot fetch http://"), "{text}"),
        other => panic!("{other:?}"),
    }
    assert!(!to.exists());
    assert_eq!(fs::read(fetch::part(&to)).unwrap(), &body()[..100_000]);

    *answer.lock().unwrap() = Answer::File;
    let mut seen = Vec::new();
    assert!(fetch_on(&remote, &to, &stop, &mut |done, of| seen.push((done, of))).unwrap());
    assert_eq!(fs::read(&to).unwrap(), body());
    assert_eq!(*asked.lock().unwrap(), ["", "100000-"]);
    assert_eq!(seen.first(), Some(&(100_000, 300_000)));

    // a server that gives the whole file to a request for a part
    fs::remove_file(&to).unwrap();
    fs::write(fetch::part(&to), &body()[..7]).unwrap();
    *answer.lock().unwrap() = Answer::Whole;
    assert!(fetch_on(&remote, &to, &stop, &mut |_, _| {}).unwrap());
    assert_eq!(fs::read(&to).unwrap(), body());

    // what was left is longer than the file: it is fetched anew
    fs::remove_file(&to).unwrap();
    fs::write(fetch::part(&to), vec![1u8; 400_000]).unwrap();
    *answer.lock().unwrap() = Answer::File;
    assert!(fetch_on(&remote, &to, &stop, &mut |_, _| {}).unwrap());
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
    let whole = fetch_on(&remote, &to, &stop, &mut |done, _| {
        if done > 0 {
            stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(!whole && !to.exists());
    let kept = fs::metadata(fetch::part(&to)).unwrap().len();
    assert!(kept > 0 && kept < 300_000, "{kept}");
    stop.store(false, Ordering::Relaxed);
    assert!(fetch_on(&remote, &to, &stop, &mut |_, _| {}).unwrap());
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
    match fetch_on(&other, &to, &stop, &mut |_, _| {}) {
        Err(Error::Invalid(text)) => {
            assert!(text.contains("is not the file that is expected"), "{text}");
            assert!(text.contains(&sha256(&body())), "{text}");
        }
        other => panic!("{other:?}"),
    }
    // nothing of it is kept
    assert_eq!(fs::read_dir(top.path()).unwrap().count(), 0);

    *answer.lock().unwrap() = Answer::Missing;
    match fetch_on(&other, &to, &stop, &mut |_, _| {}) {
        Err(Error::Io(_, e)) => assert_eq!(e.to_string(), "status 404"),
        other => panic!("{other:?}"),
    }
    // a server that is not there
    let gone = Remote {
        url: "http://127.0.0.1:1/file".to_string(),
        ..other
    };
    assert!(matches!(
        fetch_on(&gone, &to, &stop, &mut |_, _| {}),
        Err(Error::Io(..))
    ));
    assert_eq!(fs::read_dir(top.path()).unwrap().count(), 0);
}

/// A file that is fetched as a new one takes its name only where no
/// file has it, at the start and when it is whole.
#[test]
fn a_file_fetched_where_none_is() {
    let top = tempfile::tempdir().unwrap();
    let to = top.path().join("model.gguf");
    let (url, asked, _) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: 300_000,
    };
    let stop = AtomicBool::new(false);
    let taken = |done: aildb::error::Result<bool>| match done {
        Err(Error::Invalid(text)) => assert!(
            text.ends_with(
                "is there already and is no file that was fetched here: it was left as it is"
            ),
            "{text}"
        ),
        other => panic!("{other:?}"),
    };
    // a file that is put there while it is fetched stays, and what
    // was fetched is beside it
    let mut put = false;
    taken(fetch_on(&remote, &to, &stop, &mut |done, _| {
        if done > 0 && !put {
            put = true;
            fs::write(&to, b"of a person").unwrap();
        }
    }));
    assert_eq!(fs::read(&to).unwrap(), b"of a person");
    assert_eq!(fs::read(fetch::part(&to)).unwrap(), body());
    // nothing is asked of the server while the name is taken, also by
    // the file that is expected or by a link that leads nowhere
    taken(fetch_on(&remote, &to, &stop, &mut |_, _| {}));
    fs::write(&to, body()).unwrap();
    taken(fetch_on(&remote, &to, &stop, &mut |_, _| {}));
    #[cfg(unix)]
    {
        fs::remove_file(&to).unwrap();
        std::os::unix::fs::symlink(top.path().join("nowhere"), &to).unwrap();
        taken(fetch_on(&remote, &to, &stop, &mut |_, _| {}));
    }
    assert_eq!(asked.lock().unwrap().len(), 1);
    // the name is free: what was fetched takes it, and is not
    // fetched again
    fs::remove_file(&to).unwrap();
    assert!(fetch_on(&remote, &to, &stop, &mut |_, _| panic!("fetched")).unwrap());
    assert_eq!(fs::read(&to).unwrap(), body());
    assert!(!fetch::part(&to).exists());
    assert_eq!(asked.lock().unwrap().len(), 1);
}

/// A fetch says whether the part of its file is there when it ends:
/// what lists the part as its own lists none that is not there.
#[test]
fn the_part_that_a_fetch_leaves() {
    let top = tempfile::tempdir().unwrap();
    let to = top.path().join("model.gguf");
    let part = fetch::part(&to);
    let (url, _, answer) = serve(body(), Answer::Missing);
    let remote = Remote {
        url: url.clone(),
        sha256: sha256(&body()),
        bytes: 300_000,
    };
    let stop = AtomicBool::new(false);
    let tried = |remote: &Remote, stops: bool, stop: &AtomicBool| {
        let tried = fetch::tried(remote, &to, OWN, stop, &mut |done, _| {
            if done > 0 && stops {
                stop.store(true, Ordering::Relaxed);
            }
        });
        // what it says is what is so
        assert_eq!(tried.part, part.exists(), "{tried:?}");
        tried
    };
    // a server that has no such file, and one that is not there:
    // nothing was written
    let none = tried(&remote, false, &stop);
    assert!(none.ended.is_err() && !none.part, "{none:?}");
    let gone = Remote {
        url: "http://127.0.0.1:1/file".to_string(),
        ..remote.clone()
    };
    let none = tried(&gone, false, &stop);
    assert!(none.ended.is_err() && !none.part, "{none:?}");
    // other bytes than the sum says: what came is taken away
    *answer.lock().unwrap() = Answer::File;
    let other = Remote {
        sha256: sha256(b"another file"),
        ..remote.clone()
    };
    let none = tried(&other, false, &stop);
    assert!(none.ended.is_err() && !none.part, "{none:?}");
    // a connection that ends early, and a fetch that is stopped: what
    // came stays
    *answer.lock().unwrap() = Answer::Cut(100_000);
    let cut = tried(&remote, false, &stop);
    assert!(cut.ended.is_err() && cut.part, "{cut:?}");
    fs::remove_file(&part).unwrap();
    *answer.lock().unwrap() = Answer::File;
    let stopped = tried(&remote, true, &stop);
    assert!(matches!(stopped.ended, Ok(false)) && stopped.part);
    stop.store(false, Ordering::Relaxed);
    // and stays when the server then has no such file
    *answer.lock().unwrap() = Answer::Missing;
    let still = tried(&remote, false, &stop);
    assert!(still.ended.is_err() && still.part, "{still:?}");
    // a name that is taken once the file is whole leaves the part
    // beside it, and a file that takes its name leaves none
    *answer.lock().unwrap() = Answer::File;
    fs::remove_file(&part).unwrap();
    let mut put = false;
    let taken = fetch::tried(&remote, &to, OWN, &stop, &mut |done, _| {
        if done > 0 && !put {
            put = true;
            fs::write(&to, b"of a person").unwrap();
        }
    });
    assert!(taken.ended.is_err() && taken.part && part.is_file());
    fs::remove_file(&to).unwrap();
    let whole = tried(&remote, false, &stop);
    assert!(matches!(whole.ended, Ok(true)) && !whole.part);
    assert_eq!(fs::read(&to).unwrap(), body());
}

/// A fetch that is told that the part is not its own makes it, and
/// writes over no file that has its name, when it begins or when the
/// first byte comes. One that is told it is its own goes on with a
/// part of no bytes too.
#[test]
fn a_part_that_is_not_of_the_fetch() {
    let top = tempfile::tempdir().unwrap();
    let to = top.path().join("model.gguf");
    let part = fetch::part(&to);
    let (url, asked, answer) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: 300_000,
    };
    let stop = AtomicBool::new(false);
    let taken = |tried: fetch::Tried| {
        assert!(!tried.part, "{tried:?}");
        match tried.ended {
            Err(e) => assert!(e.to_string().contains(".part is there already"), "{e}"),
            other => panic!("{other:?}"),
        }
    };
    {
        let how = fetch::How::NEW;
        // there when the fetch begins: the server is not asked
        fs::write(&part, b"of a person").unwrap();
        let before = asked.lock().unwrap().len();
        taken(fetch::tried(&remote, &to, how, &stop, &mut |_, _| {
            panic!("fetched")
        }));
        assert_eq!(asked.lock().unwrap().len(), before);
        assert_eq!(fs::read(&part).unwrap(), b"of a person");
        fs::remove_file(&part).unwrap();
        // put there while the server waits to answer
        let held = answer.lock().unwrap();
        let tried = std::thread::scope(|scope| {
            let fetching = scope
                .spawn(|| fetch::tried(&remote, &to, how, &stop, &mut |_, _| panic!("fetched")));
            while asked.lock().unwrap().len() == before {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            fs::write(&part, b"of a person").unwrap();
            drop(held);
            fetching.join().unwrap()
        });
        taken(tried);
        assert_eq!(fs::read(&part).unwrap(), b"of a person");
        assert!(!to.exists());
        fs::remove_file(&part).unwrap();
        // and with none it is made
        let whole = fetch::tried(&remote, &to, how, &stop, &mut |_, _| {});
        assert!(matches!(whole.ended, Ok(true)) && !whole.part, "{whole:?}");
        assert_eq!(fs::read(&to).unwrap(), body());
        fs::remove_file(&to).unwrap();
    }
    // a part of no bytes that is the fetch's own
    {
        let how = OWN;
        fs::write(&part, b"").unwrap();
        let whole = fetch::tried(&remote, &to, how, &stop, &mut |_, _| {});
        assert!(matches!(whole.ended, Ok(true)) && !whole.part, "{whole:?}");
        assert_eq!(fs::read(&to).unwrap(), body());
        fs::remove_file(&to).unwrap();
    }
}

/// The part of a fetch is the file that the fetch opened: where that
/// file was moved away, or another has its name, the fetch says that
/// it left none, and gives the name of the file to nothing.
#[test]
fn a_part_that_is_another_file_by_the_end() {
    let top = tempfile::tempdir().unwrap();
    let to = top.path().join("model.gguf");
    let part = fetch::part(&to);
    let aside = top.path().join("aside");
    let (url, _, _) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: 300_000,
    };
    for (how, replaced, stops) in [
        (OWN, false, true),
        (fetch::How::NEW, true, true),
        (OWN, true, false),
        (fetch::How::NEW, false, false),
    ] {
        let stop = AtomicBool::new(false);
        let mut moved = false;
        let tried = fetch::tried(&remote, &to, how, &stop, &mut |done, _| {
            if done > 0 && !moved {
                moved = true;
                fs::rename(&part, &aside).unwrap();
                if replaced {
                    fs::write(&part, b"of a person").unwrap();
                }
                stop.store(stops, Ordering::Relaxed);
            }
        });
        assert!(moved && !tried.part, "{tried:?}");
        match (stops, tried.ended) {
            (true, Ok(false)) => {}
            // a fetch that went on to its end has no file to name
            (false, Err(e)) => assert!(!e.to_string().contains("SHA-256"), "{e}"),
            other => panic!("{other:?}"),
        }
        assert!(!to.exists());
        match replaced {
            true => assert_eq!(fs::read(&part).unwrap(), b"of a person"),
            false => assert!(!part.exists()),
        }
        let _ = fs::remove_file(&part);
        fs::remove_file(&aside).unwrap();
    }
}

/// A fetch that is given another part than the one beside its file
/// writes there, leaves what came there when it is stopped, goes on
/// from it, and gives the file its name from there: nothing is ever
/// under the name of the part beside the file, and a file that
/// someone has there stays.
#[test]
fn a_file_fetched_by_a_part_in_another_directory() {
    let top = tempfile::tempdir().unwrap();
    let to = top.path().join("of-its-revision/model.gguf");
    let part = top.path().join("fetching/model.gguf.part");
    for path in [&to, &part] {
        fs::create_dir(path.parent().unwrap()).unwrap();
    }
    let beside = fetch::part(&to);
    fs::write(&beside, b"of a person").unwrap();
    let (url, requests, _) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: 300_000,
    };
    let how = fetch::How {
        own: false,
        part: Some(&part),
    };
    let stop = AtomicBool::new(false);
    let stopped = fetch::tried(&remote, &to, how, &stop, &mut |done, _| {
        if done > 0 {
            stop.store(true, Ordering::Relaxed);
        }
    });
    assert!(
        matches!(stopped.ended, Ok(false)) && stopped.part,
        "{stopped:?}"
    );
    let left = fs::metadata(&part).unwrap().len();
    assert!(left > 0 && !to.exists());
    // a part that is there is this fetch's only where it is told so
    stop.store(false, Ordering::Relaxed);
    let taken = fetch::tried(&remote, &to, how, &stop, &mut |_, _| {});
    assert!(taken.ended.is_err() && !taken.part, "{taken:?}");
    assert_eq!(fs::metadata(&part).unwrap().len(), left);
    let own = fetch::How { own: true, ..how };
    let whole = fetch::tried(&remote, &to, own, &stop, &mut |_, _| {});
    assert!(matches!(whole.ended, Ok(true)) && !whole.part, "{whole:?}");
    assert_eq!(
        requests.lock().unwrap().last().unwrap(),
        &format!("{left}-")
    );
    assert_eq!(fs::read(&to).unwrap(), body());
    assert!(!part.exists());
    assert_eq!(fs::read(&beside).unwrap(), b"of a person");
}

/// A fetch says what the part that it begins is known by, before it
/// writes the first bytes of it: their number and their SHA-256,
/// which the part begins with whenever the fetch ends. One that goes
/// on with a part says nothing, and one that begins it again, since
/// the server has the whole file alone, says it again.
#[test]
fn what_a_part_begins_with() {
    let top = tempfile::tempdir().unwrap();
    let to = top.path().join("model.gguf");
    let part = fetch::part(&to);
    let (url, asked, answer) = serve(body(), Answer::Cut(200_000));
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: 300_000,
    };
    let stop = AtomicBool::new(false);
    let mut marks: Vec<(u64, String)> = Vec::new();
    let fetched = |marks: &mut Vec<(u64, String)>| {
        fetch::tried_marking(
            &remote,
            &to,
            OWN,
            &stop,
            &mut |_, _| {},
            &mut |bytes, sum| {
                // before the bytes are there
                assert!(fs::metadata(&part).unwrap().len() == 0);
                marks.push((bytes, sum.to_string()))
            },
        )
    };
    let tried = fetched(&mut marks);
    assert!(tried.ended.is_err() && tried.part, "{tried:?}");
    assert_eq!(marks.len(), 1);
    let (bytes, sum) = marks[0].clone();
    assert!(bytes > 0 && bytes <= 200_000);
    assert_eq!(sum, sha256(&body()[..bytes as usize]));
    assert_eq!(
        fetch::sha256_of_start(&part, bytes).unwrap(),
        Some(sum.clone())
    );
    // a file with fewer bytes has no such start
    assert_eq!(fetch::sha256_of_start(&part, 200_001).unwrap(), None);
    assert_eq!(
        fetch::sha256_of_start(&part, 200_000).unwrap(),
        Some(sha256(&body()[..200_000]))
    );

    // it goes on: nothing is said, and the part begins as it did
    *answer.lock().unwrap() = Answer::Cut(50_000);
    let tried = fetched(&mut marks);
    assert!(tried.ended.is_err() && tried.part, "{tried:?}");
    assert_eq!(asked.lock().unwrap().last().unwrap(), "200000-");
    assert_eq!(marks.len(), 1);
    assert_eq!(fetch::sha256_of_start(&part, bytes).unwrap(), Some(sum));

    // the server gives the whole file whatever is asked: the part
    // begins again, and says so
    *answer.lock().unwrap() = Answer::Whole;
    let tried = fetched(&mut marks);
    assert!(matches!(tried.ended, Ok(true)) && !tried.part, "{tried:?}");
    assert_eq!(marks.len(), 2);
    assert_eq!(marks[1].1, sha256(&body()[..marks[1].0 as usize]));
    assert_eq!(fs::read(&to).unwrap(), body());
}

/// A fetch is not begun where the disk has less room than what is
/// still to come, and the error says both numbers and where; with
/// as much room as that, and where the system does not say, it is.
/// The system says the room of a directory, and of one that is not
/// there yet by the directory it will be made in.
#[test]
fn the_room_that_a_fetch_needs() {
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join("models");
    // the bytes and the margin that is left free, 32 MiB
    assert_eq!(fetch::MARGIN, 33_554_432);
    match fetch::room_for(1_000, Some(33_555_431), &dir) {
        Err(Error::Invalid(text)) => assert_eq!(
            text,
            format!(
                "1000 bytes are still to be fetched to {}, and 33555431 bytes are free on its disk, of which 33554432 are left free: nothing was fetched. Make room, and it is fetched",
                dir.display()
            )
        ),
        other => panic!("{other:?}"),
    }
    assert!(fetch::room_for(1_000, Some(999), &dir).is_err());
    assert!(fetch::room_for(1_000, Some(33_555_432), &dir).is_ok());
    assert!(fetch::room_for(u64::MAX, Some(u64::MAX - 1), &dir).is_err());
    // nothing to fetch needs no room
    assert!(fetch::room_for(0, Some(0), &dir).is_ok());
    assert!(fetch::room_for(u64::MAX, None, &dir).is_ok());

    // what this machine says of the directory of the test: some
    // room, and less than every disk there is
    let free = aildb_installer::system::room(top.path()).unwrap();
    assert!(free > 0 && free < 1 << 60, "{free}");
    // a directory that is not there yet is on the disk of the one
    // above it: the two answers are a moment apart
    let below = aildb_installer::system::room(&dir.join("fetching")).unwrap();
    assert!(
        below > 0 && below.abs_diff(free) < 1 << 30,
        "{below} {free}"
    );
}
