//! The payload of CUDA in the directory of the installer: what a
//! fetch leaves there, by what the next knows it again, and what is
//! taken away once the payload is installed.
#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};

use aildb_installer::cache;
use aildb_installer::fetch::{self, Remote};
use aildb_installer::system::{self, Env};
use common::{Answer, serve, sha256};

fn body() -> Vec<u8> {
    (0..(1u32 << 20)).map(|i| (i % 249) as u8).collect()
}

fn record(at: &std::path::Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(at).unwrap()).unwrap()
}

/// A fetch that is stopped leaves its part and a record of the whole
/// of it, and the next goes on from its length. An installer that is
/// ended while it adds to the part leaves a record of what the part
/// began with, and the part is known again by that. Another file
/// under the name of the part is not gone on with. The archive
/// takes its name once it is whole, and it and the record go when
/// the payload is installed.
#[test]
fn the_part_of_a_payload_that_a_fetch_left() {
    let top = tempfile::tempdir().unwrap();
    let env = Env::of(&[("HOME", top.path())]);
    let (url, asked, _) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: body().len() as u64,
    };
    let dir = system::cache(&env).unwrap();
    assert_eq!(dir, top.path().join(".cache/aildb-installer"));
    let archive = cache::place(&env, &remote).unwrap();
    assert_eq!(
        archive,
        dir.join(format!("cuda-{}.tar.gz", &remote.sha256[..12]))
    );
    let part = fetch::part(&archive);
    let said = dir.join(format!("cuda-{}.json", &remote.sha256[..12]));

    // stopped once the first bytes are there
    let stop = AtomicBool::new(false);
    let stopped = cache::fetched(&env, &remote, &stop, &mut |done, _| {
        if done > 0 {
            stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(stopped.is_none());
    let first = fs::read(&part).unwrap();
    assert!(!first.is_empty() && first.len() < body().len());
    assert_eq!(
        record(&said),
        serde_json::json!({
            "sha256": remote.sha256,
            "part": {"bytes": first.len(), "sha256": sha256(&first), "whole": true},
        })
    );
    // only the user reads the directory
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    // gone on with, and the record and the part as they are while
    // more bytes are added, put back once the fetch returned: what
    // an installer that was ended then leaves
    stop.store(false, Ordering::Relaxed);
    let mut then = None;
    let again = cache::fetched(&env, &remote, &stop, &mut |done, _| {
        if then.is_none() && done > first.len() as u64 + (1 << 16) {
            then = Some((fs::read(&said).unwrap(), fs::read(&part).unwrap()));
            stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(again.is_none());
    assert_eq!(
        asked.lock().unwrap().last().unwrap(),
        &format!("{}-", first.len())
    );
    let (was, left) = then.unwrap();
    assert!(left.len() > first.len() && left.len() < body().len());
    fs::write(&said, was).unwrap();
    fs::write(&part, &left).unwrap();
    assert_eq!(
        record(&said)["part"],
        serde_json::json!({"bytes": first.len(), "sha256": sha256(&first), "whole": false})
    );

    // another file under the name of the part, which begins as
    // another file does: it stays, and the server is not asked
    stop.store(false, Ordering::Relaxed);
    let aside = top.path().join("aside");
    fs::rename(&part, &aside).unwrap();
    fs::write(&part, vec![7u8; left.len()]).unwrap();
    let requests = asked.lock().unwrap().len();
    let refused = cache::fetched(&env, &remote, &stop, &mut |_, _| panic!("fetched")).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("is not the part of a fetch that this installer left"),
        "{refused}"
    );
    assert_eq!(asked.lock().unwrap().len(), requests);
    assert_eq!(fs::read(&part).unwrap(), vec![7u8; left.len()]);

    // the part of the installer that was ended, back under its name:
    // the fetch goes on from where it ends, to the archive
    fs::rename(&aside, &part).unwrap();
    let whole = cache::fetched(&env, &remote, &stop, &mut |_, _| {})
        .unwrap()
        .unwrap();
    assert_eq!(whole.archive, archive);
    assert_eq!(asked.lock().unwrap().len(), requests + 1);
    assert_eq!(
        asked.lock().unwrap().last().unwrap(),
        &format!("{}-", left.len())
    );
    assert_eq!(fs::read(&archive).unwrap(), body());
    assert!(!part.exists());
    // there, it is read and not fetched
    drop(whole);
    let there = cache::fetched(&env, &remote, &stop, &mut |_, _| panic!("fetched"))
        .unwrap()
        .unwrap();
    assert_eq!(there.archive, archive);
    assert_eq!(asked.lock().unwrap().len(), requests + 1);

    // installed: nothing of it is left
    assert_eq!(cache::installed(&env, there), Vec::<String>::new());
    assert!(!dir.exists());
    // and a file of someone in the directory keeps it there
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("of a person"), b"theirs").unwrap();
    fs::write(&archive, body()).unwrap();
    let there = cache::fetched(&env, &remote, &stop, &mut |_, _| panic!("fetched"))
        .unwrap()
        .unwrap();
    assert_eq!(cache::installed(&env, there), Vec::<String>::new());
    assert!(!archive.exists());
    assert_eq!(fs::read(dir.join("of a person")).unwrap(), b"theirs");
}

/// What is taken away once the payload is installed is the archive
/// that was read for its sum and the record that was written: a
/// file that has one of the two names by then and is another, of
/// the same bytes or of others, stays, and a line names it.
#[test]
fn what_has_the_names_of_a_payload_once_it_is_installed() {
    let top = tempfile::tempdir().unwrap();
    let env = Env::of(&[("HOME", top.path())]);
    let (url, _, _) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: body().len() as u64,
    };
    let dir = system::cache(&env).unwrap();
    let archive = cache::place(&env, &remote).unwrap();
    let said = dir.join(format!("cuda-{}.json", &remote.sha256[..12]));
    let stop = AtomicBool::new(false);
    let fetched = || {
        cache::fetched(&env, &remote, &stop, &mut |_, _| {})
            .unwrap()
            .unwrap()
    };
    let not_ours = |path: &std::path::Path| {
        format!(
            "{} is not the file that this installer fetched or wrote any more: it was left as it is",
            path.display()
        )
    };

    // the pair as it was fetched: both go, and the directory
    let whole = fetched();
    assert!(archive.is_file() && said.is_file());
    assert_eq!(cache::installed(&env, whole), Vec::<String>::new());
    assert!(!dir.exists());

    // the archive moved away and another file under its name, with
    // the same bytes: it is not the file that was fetched
    let whole = fetched();
    let aside = top.path().join("aside");
    fs::rename(&archive, &aside).unwrap();
    fs::write(&archive, body()).unwrap();
    assert_eq!(cache::installed(&env, whole), [not_ours(&archive)]);
    assert_eq!(fs::read(&archive).unwrap(), body());
    assert!(!said.exists());
    fs::remove_file(&archive).unwrap();
    fs::remove_file(&aside).unwrap();

    // a record that someone wrote over, and an archive that is gone
    let whole = fetched();
    fs::write(&said, b"of a person").unwrap();
    fs::remove_file(&archive).unwrap();
    assert_eq!(cache::installed(&env, whole), [not_ours(&said)]);
    assert_eq!(fs::read(&said).unwrap(), b"of a person");
    fs::remove_file(&said).unwrap();

    // an archive that was there with no record, and a record that
    // came since: the record was not written here
    fs::write(&archive, body()).unwrap();
    let whole = fetched();
    fs::write(&said, b"of a person").unwrap();
    assert_eq!(cache::installed(&env, whole), [not_ours(&said)]);
    assert!(!archive.exists());
    assert_eq!(fs::read(&said).unwrap(), b"of a person");
}

/// A file under the name of the record that is no record of this
/// installer for the archive that is fetched is someone's: one that
/// is no record at all, and the record of an archive with another
/// sum that begins with the same characters. It stays as it is, the
/// server is not asked, and the error names it. A record that
/// someone writes over while the payload is fetched stays as well.
#[test]
fn a_record_that_is_not_of_this_payload_stays() {
    let top = tempfile::tempdir().unwrap();
    let env = Env::of(&[("HOME", top.path())]);
    let (url, asked, _) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: body().len() as u64,
    };
    let dir = system::cache(&env).unwrap();
    let archive = cache::place(&env, &remote).unwrap();
    let part = fetch::part(&archive);
    let said = dir.join(format!("cuda-{}.json", &remote.sha256[..12]));
    let stop = AtomicBool::new(false);
    fs::create_dir_all(&dir).unwrap();

    // the same first characters, and another sum after them
    let mut other = remote.sha256.clone();
    let last = if other.ends_with('0') { "1" } else { "0" };
    other.replace_range(63.., last);
    let of_another = format!("{:#}\n", serde_json::json!({"sha256": other, "part": null}));
    let with_more = format!(
        "{:#}\n",
        serde_json::json!({"sha256": remote.sha256, "part": null, "of": "a person"})
    );
    for theirs in [
        b"{\"notes\": \"of a person\"}\n".to_vec(),
        b"no JSON".to_vec(),
        of_another.into_bytes(),
        with_more.into_bytes(),
    ] {
        fs::write(&said, &theirs).unwrap();
        let refused =
            cache::fetched(&env, &remote, &stop, &mut |_, _| panic!("fetched")).unwrap_err();
        assert!(
            refused.to_string().starts_with(&format!(
                "{} is there already and is not the record of the payload that is fetched",
                said.display()
            )) && refused.to_string().contains("Move it away"),
            "{refused}"
        );
        assert!(asked.lock().unwrap().is_empty());
        assert_eq!(fs::read(&said).unwrap(), theirs);
        assert!(!part.exists() && !archive.exists());
    }

    // written over while the payload is fetched: it stays, and the
    // fetch says so
    fs::remove_file(&said).unwrap();
    let mut put = false;
    let refused = cache::fetched(&env, &remote, &stop, &mut |done, _| {
        if done > 0 && !put {
            put = true;
            fs::write(&said, b"of a person").unwrap();
        }
    })
    .unwrap_err();
    assert!(
        put && refused
            .to_string()
            .contains("is not the record that this installer wrote"),
        "{refused}"
    );
    assert_eq!(fs::read(&said).unwrap(), b"of a person");
}

/// What is asked to clean takes away of the directory of the
/// installer what a record of the installer says is its own: the
/// part that was left, the archive with the sum of the record, and
/// the record. A part that is another file, an archive with other
/// bytes, a file that is no record and one that nothing says
/// anything of stay, each with a line. A fetch that was stopped
/// says its part and its bytes until then.
#[test]
fn what_fetches_left_in_the_directory_of_the_installer_is_cleaned() {
    let top = tempfile::tempdir().unwrap();
    let env = Env::of(&[("HOME", top.path())]);
    let (url, asked, _) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: body().len() as u64,
    };
    let dir = system::cache(&env).unwrap();
    let archive = cache::place(&env, &remote).unwrap();
    let part = fetch::part(&archive);
    let said = dir.join(format!("cuda-{}.json", &remote.sha256[..12]));
    let stop = AtomicBool::new(false);
    let stopped = || {
        stop.store(false, Ordering::Relaxed);
        let none = cache::fetched(&env, &remote, &stop, &mut |done, _| {
            if done > 0 {
                stop.store(true, Ordering::Relaxed);
            }
        })
        .unwrap();
        assert!(none.is_none());
        stop.store(false, Ordering::Relaxed);
        fs::read(&part).unwrap().len() as u64
    };
    // nothing is there, and the directory is not made
    assert_eq!(cache::clean(&env), Vec::<String>::new());
    assert_eq!(cache::kept(&env, &remote), None);
    assert!(!dir.exists());

    // the part of a fetch that was stopped: said, and taken away
    // with its record and the directory
    let left = stopped();
    assert_eq!(cache::kept(&env, &remote), Some((part.clone(), left)));
    let record = fs::metadata(&said).unwrap().len();
    assert_eq!(
        cache::clean(&env),
        [
            format!("removed {}, {left} bytes", part.display()),
            format!("removed {}, {record} bytes", said.display()),
        ]
    );
    assert!(!dir.exists());
    // the next fetch begins at the first byte
    stopped();
    assert_eq!(asked.lock().unwrap().last().unwrap(), "");

    // another file under the name of the part, and files that no
    // record says anything of: they stay, and only the record goes
    let theirs = vec![7u8; fs::read(&part).unwrap().len()];
    fs::write(&part, &theirs).unwrap();
    assert_eq!(cache::kept(&env, &remote), None);
    fs::write(dir.join("cuda-000000000000.json"), b"of a person").unwrap();
    fs::write(dir.join("cuda-000000000000.tar.gz.part"), b"theirs").unwrap();
    fs::write(dir.join("notes"), b"theirs").unwrap();
    let record = fs::metadata(&said).unwrap().len();
    assert_eq!(
        cache::clean(&env),
        [
            format!(
                "left {}: it is not the part of a fetch that this installer left",
                part.display()
            ),
            format!("removed {}, {record} bytes", said.display()),
            format!(
                "left {}: nothing says that it is a file of this installer",
                dir.join("cuda-000000000000.json").display()
            ),
            format!(
                "left {}: nothing says that it is a file of this installer",
                dir.join("cuda-000000000000.tar.gz.part").display()
            ),
            format!(
                "left {}: nothing says that it is a file of this installer",
                dir.join("notes").display()
            ),
        ]
    );
    assert_eq!(fs::read(&part).unwrap(), theirs);
    assert_eq!(
        fs::read(dir.join("cuda-000000000000.json")).unwrap(),
        b"of a person"
    );
    assert_eq!(fs::read(dir.join("notes")).unwrap(), b"theirs");
    fs::remove_dir_all(&dir).unwrap();

    // an archive that is whole and was not installed goes with its
    // record; one with other bytes under its name stays
    let whole = cache::fetched(&env, &remote, &stop, &mut |_, _| {})
        .unwrap()
        .unwrap();
    drop(whole);
    let record = fs::metadata(&said).unwrap().len();
    assert_eq!(
        cache::clean(&env),
        [
            format!("removed {}, {} bytes", archive.display(), body().len()),
            format!("removed {}, {record} bytes", said.display()),
        ]
    );
    assert!(!dir.exists());
    let whole = cache::fetched(&env, &remote, &stop, &mut |_, _| {})
        .unwrap()
        .unwrap();
    drop(whole);
    fs::write(&archive, b"of a person").unwrap();
    assert_eq!(
        cache::clean(&env)[0],
        format!(
            "left {}: it is not the payload that its record says",
            archive.display()
        )
    );
    assert_eq!(fs::read(&archive).unwrap(), b"of a person");
}

/// A fetch that is at work is left to its installer: while it
/// writes its part, another fetch of the payload is refused, the
/// part is not said to be one that was left, and the cleaning takes
/// nothing of it away and says so. The fetch then comes to its end.
/// What an installer that was ended left, its part, its record and
/// its lock, which nothing holds any more, is taken away.
#[test]
fn a_fetch_that_is_at_work_is_not_cleaned() {
    let top = tempfile::tempdir().unwrap();
    let env = Env::of(&[("HOME", top.path())]);
    let (url, _, _) = serve(body(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&body()),
        bytes: body().len() as u64,
    };
    let dir = system::cache(&env).unwrap();
    let archive = cache::place(&env, &remote).unwrap();
    let part = fetch::part(&archive);
    let said = dir.join(format!("cuda-{}.json", &remote.sha256[..12]));
    let lock = dir.join(format!("cuda-{}.lock", &remote.sha256[..12]));

    // while the first bytes are there and more come
    let stop = AtomicBool::new(false);
    let mut seen = Vec::new();
    let whole = cache::fetched(&env, &remote, &stop, &mut |done, _| {
        if done == 0 || !seen.is_empty() {
            return;
        }
        let before = (fs::read(&part).unwrap(), fs::read(&said).unwrap());
        let other = cache::fetched(&env, &remote, &stop, &mut |_, _| {}).unwrap_err();
        seen.push(other.to_string());
        assert_eq!(cache::kept(&env, &remote), None);
        seen.extend(cache::clean(&env));
        assert!(lock.is_file());
        assert_eq!((fs::read(&part).unwrap(), fs::read(&said).unwrap()), before);
    })
    .unwrap()
    .unwrap();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert!(
        seen[0].contains("another installer is fetching the variant of CUDA"),
        "{}",
        seen[0]
    );
    assert_eq!(
        seen[1],
        format!(
            "left {}: an installer is fetching it, and it is taken away once that one has ended",
            part.display()
        )
    );
    // the archive is held until it was installed from
    assert_eq!(fs::read(&archive).unwrap(), body());
    assert!(cache::clean(&env)[0].starts_with("left "));
    assert!(archive.is_file() && said.is_file());
    assert_eq!(cache::installed(&env, whole), Vec::<String>::new());
    assert!(!dir.exists());

    // an installer that was ended while it fetched: nothing holds
    // its lock, and what it left goes
    let none = cache::fetched(&env, &remote, &stop, &mut |done, _| {
        if done > 0 {
            stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap();
    assert!(none.is_none());
    assert!(!lock.exists());
    fs::write(&lock, b"").unwrap();
    let left = fs::metadata(&part).unwrap().len();
    assert_eq!(cache::kept(&env, &remote), Some((part.clone(), left)));
    fs::write(&lock, b"").unwrap();
    // and the lock of one that was ended before it wrote a record
    fs::write(dir.join("cuda-000000000000.lock"), b"").unwrap();
    let record = fs::metadata(&said).unwrap().len();
    assert_eq!(
        cache::clean(&env),
        [
            format!("removed {}, {left} bytes", part.display()),
            format!("removed {}, {record} bytes", said.display()),
        ]
    );
    assert!(!dir.exists());
}
