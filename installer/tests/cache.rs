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
    assert_eq!(stopped, None);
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
    assert_eq!(again, None);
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
    let whole = cache::fetched(&env, &remote, &stop, &mut |_, _| {}).unwrap();
    assert_eq!(whole.as_deref(), Some(archive.as_path()));
    assert_eq!(asked.lock().unwrap().len(), requests + 1);
    assert_eq!(
        asked.lock().unwrap().last().unwrap(),
        &format!("{}-", left.len())
    );
    assert_eq!(fs::read(&archive).unwrap(), body());
    assert!(!part.exists());
    // there, it is read and not fetched
    let there = cache::fetched(&env, &remote, &stop, &mut |_, _| panic!("fetched")).unwrap();
    assert_eq!(there.as_deref(), Some(archive.as_path()));
    assert_eq!(asked.lock().unwrap().len(), requests + 1);

    // installed: nothing of it is left
    cache::installed(&env, &remote);
    assert!(!dir.exists());
    // and a file of someone in the directory keeps it there
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("of a person"), b"theirs").unwrap();
    fs::write(&archive, body()).unwrap();
    cache::installed(&env, &remote);
    assert!(!archive.exists());
    assert_eq!(fs::read(dir.join("of a person")).unwrap(), b"theirs");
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
