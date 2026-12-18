//! The manifest: read back as it was written, and each kind of entry
//! undone, the last first, without touching what it does not list.

mod common;

use std::fs;
use std::path::PathBuf;

use aildb::error::Error;
use aildb_installer::manifest::{Entry, Manifest};
use aildb_installer::model;

/// The names under a directory, from it, with `/` between.
fn names(top: &std::path::Path) -> Vec<String> {
    common::tree(top)
        .into_iter()
        .map(|(name, _)| name.to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn a_manifest_read_back() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    let mut manifest = Manifest::new("0.1.0", "vulkan");
    manifest.agreed = vec!["the licences".to_string(), "another".to_string()];
    manifest.agreed_at = 1_797_000_000;
    manifest.entries = vec![
        Entry::Directory(p("d")),
        Entry::File(p("d/f")),
        Entry::Link(p("l")),
        Entry::Kept(p("d/model")),
        Entry::Line {
            file: p(".profile"),
            text: "export A=\"b\" # c".to_string(),
        },
        Entry::Moved {
            from: p("a"),
            to: p("a.before"),
        },
        Entry::Path(p("d")),
        Entry::Key(r"Software\A\b".to_string()),
        Entry::Server {
            command: p("client"),
            remove: vec!["mcp".to_string(), "remove".to_string()],
        },
    ];
    let at = p(Manifest::NAME);
    manifest.save(&at).unwrap();
    assert_eq!(Manifest::load(&at).unwrap(), manifest);
    // no file is left beside it
    assert_eq!(fs::read_dir(top.path()).unwrap().count(), 1);

    for not_one in [
        "",
        "{}",
        "[1]",
        r#"{"version":"1","variant":"cpu","entries":[{"other":1}]}"#,
    ] {
        fs::write(&at, not_one).unwrap();
        match Manifest::load(&at) {
            Err(Error::Invalid(text)) => assert!(text.ends_with("is no manifest"), "{text}"),
            other => panic!("{other:?} for {not_one:?}"),
        }
    }
    assert!(matches!(Manifest::load(&p("missing")), Err(Error::Io(..))));
}

#[test]
fn directories_and_files_undone() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    fs::create_dir(p("was")).unwrap();
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&p("was/new/deep/f"), b"x").unwrap();
    manifest.file(&p("was/g"), b"y").unwrap();
    // only what was made is listed
    assert_eq!(
        manifest.entries,
        [
            Entry::Directory(p("was/new")),
            Entry::Directory(p("was/new/deep")),
            Entry::File(p("was/new/deep/f")),
            Entry::File(p("was/g")),
        ]
    );
    // a file that another program put there stays, with its directory
    fs::write(p("was/new/theirs"), b"z").unwrap();
    assert!(manifest.undo().is_empty());
    assert!(p("was").is_dir() && !p("was/g").exists() && !p("was/new/deep").exists());
    assert_eq!(fs::read(p("was/new/theirs")).unwrap(), b"z");
    // a second time there is nothing to do, and nothing fails
    assert!(manifest.undo().is_empty());
}

#[test]
fn a_line_added_and_taken_out() {
    let top = tempfile::tempdir().unwrap();
    let profile = top.path().join(".profile");
    let made = top.path().join(".zprofile");
    fs::write(&profile, "first\nlast without an end").unwrap();
    let mut manifest = Manifest::new("1", "cpu");
    manifest.line(&profile, "ours").unwrap();
    manifest.line(&profile, "ours").unwrap();
    manifest.line(&made, "ours").unwrap();
    assert_eq!(manifest.entries.len(), 2);
    assert_eq!(
        fs::read_to_string(&profile).unwrap(),
        "first\nlast without an end\nours\n"
    );
    assert_eq!(fs::read_to_string(&made).unwrap(), "ours\n");
    // what the user wrote since stays
    fs::write(&profile, "first\nlast without an end\nours\nlater\n").unwrap();
    assert!(manifest.undo().is_empty());
    assert_eq!(
        fs::read_to_string(&profile).unwrap(),
        "first\nlast without an end\nlater\n"
    );
    // the file that was made for the line is gone with it
    assert!(!made.exists());

    // a file that had the line is not changed, and nothing is undone
    fs::write(&profile, "ours\n").unwrap();
    let mut manifest = Manifest::new("1", "cpu");
    manifest.line(&profile, "ours").unwrap();
    assert!(manifest.entries.is_empty());
    manifest.undo();
    assert_eq!(fs::read_to_string(&profile).unwrap(), "ours\n");
}

#[cfg(unix)]
#[test]
fn a_link_and_a_file_that_was_in_the_way() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    fs::write(p("aildb"), b"theirs").unwrap();
    let mut manifest = Manifest::new("1", "cpu");
    manifest.moved(&p("aildb"), &p("aildb.before")).unwrap();
    std::os::unix::fs::symlink(p("target"), p("aildb")).unwrap();
    manifest.entries.push(Entry::Link(p("aildb")));
    assert!(manifest.undo().is_empty());
    assert_eq!(fs::read(p("aildb")).unwrap(), b"theirs");
    assert!(!p("aildb.before").exists());

    // a name that is no link any more is not ours to remove, and a
    // name that is taken again keeps what it has
    manifest.moved(&p("aildb"), &p("aildb.before")).unwrap();
    fs::write(p("aildb"), b"newer").unwrap();
    assert!(manifest.undo().is_empty());
    assert_eq!(fs::read(p("aildb")).unwrap(), b"newer");
    assert_eq!(fs::read(p("aildb.before")).unwrap(), b"theirs");
}

/// An installation over another keeps the model the other fetched,
/// takes over what both have, and takes away the rest of the other
/// only when it is whole; until then the manifest of the other is
/// as it was.
#[test]
fn what_an_installation_over_another_keeps() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    let at = p("files/installed.json");
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&at, b"").unwrap();
    manifest.file(&p("files/aildb"), b"old").unwrap();
    manifest
        .file(&p("files/gone"), b"of the old one alone")
        .unwrap();
    manifest.directory(&p("files/models")).unwrap();
    manifest
        .kept_as(&p("files/models/m.gguf"), &common::sha256(b"a model"))
        .unwrap();
    fs::write(p("files/models/m.gguf"), b"a model").unwrap();
    manifest.file(&p("other/shortcut"), b"x").unwrap();
    manifest.line(&p("profile"), "a line").unwrap();
    manifest.save(&at).unwrap();
    let old = fs::read(&at).unwrap();

    let mut next = Manifest::new("2", "cpu");
    next.over(&manifest, &at);
    assert_eq!(
        next.entries,
        [
            Entry::Directory(p("files")),
            Entry::Directory(p("files/models")),
            Entry::Kept(p("files/models/m.gguf")),
            Entry::Directory(p("other")),
        ]
    );
    next.bind(&at);
    next.add(Entry::File(at.clone())).unwrap();
    // nothing of the old one is gone before the new one is whole
    assert_eq!(fs::read(p("files/aildb")).unwrap(), b"old");
    next.file(&p("files/aildb"), b"new").unwrap();
    // its line is this one's now, and is in the file once
    next.line(&p("profile"), "a line").unwrap();
    assert_eq!(fs::read_to_string(p("profile")).unwrap(), "a line\n");
    assert!(next.entries.contains(&Entry::Line {
        file: p("profile"),
        text: "a line".to_string()
    }));
    // the manifest of the old one is as it was, and this one is
    // beside it
    assert_eq!(fs::read(&at).unwrap(), old);
    assert!(Manifest::journal(&at).is_file());

    next.publish(&at).unwrap();
    assert!(!Manifest::journal(&at).exists());
    let left = next.settle(&at).unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(fs::read(p("files/aildb")).unwrap(), b"new");
    // what the new one did not write again is gone, and so is the
    // copy of what it wrote over
    assert!(!p("files/gone").exists() && !p("other/shortcut").exists());
    assert_eq!(
        names(&p("files")),
        ["aildb", "installed.json", "models", "models/m.gguf"]
    );
    assert_eq!(fs::read(p("files/models/m.gguf")).unwrap(), b"a model");
    assert!(p("profile").exists());
    // and the file is the manifest of the new one alone
    let (kept, left) = Manifest::open(&at).unwrap();
    assert!(left.is_empty());
    assert_eq!((kept.version.as_str(), &kept.entries), ("2", &next.entries));

    // the new manifest takes away what it kept with what it added
    assert!(next.undo().is_empty());
    assert_eq!(fs::read_dir(top.path()).unwrap().count(), 0);
}

/// An installation over another that fails puts the other back as
/// it was, and a file that is of no installation is not written.
#[test]
fn an_installation_over_another_that_fails_puts_it_back() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    let at = p("files/installed.json");
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&at, b"").unwrap();
    manifest.file(&p("files/aildb"), b"old").unwrap();
    manifest.line(&p("profile"), "a line").unwrap();
    manifest.save(&at).unwrap();
    fs::write(p("files/notes"), b"of a person").unwrap();
    let before = common::tree(top.path());

    let mut next = Manifest::new("2", "cpu");
    next.over(&manifest, &at);
    next.bind(&at);
    next.add(Entry::File(at.clone())).unwrap();
    next.file(&p("files/aildb"), b"new").unwrap();
    next.file(&p("files/more"), b"of the new one alone")
        .unwrap();
    next.line(&p("profile"), "a line").unwrap();
    next.line(&p("profile"), "another").unwrap();
    // a file of a person has a name that is to be written
    match next.file(&p("files/notes"), b"new") {
        Err(Error::Invalid(text)) => {
            assert!(text.contains("is no file of an installation"), "{text}")
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(fs::read(p("files/notes")).unwrap(), b"of a person");

    let left = next.rollback().unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(common::tree(top.path()), before);

    // with no installation under it, every file that is there is
    // someone else's
    let mut first = Manifest::new("1", "cpu");
    assert!(first.file(&p("files/aildb"), b"x").is_err());
    assert_eq!(fs::read(p("files/aildb")).unwrap(), b"old");
    assert!(first.rollback().unwrap().is_empty());
    assert_eq!(common::tree(top.path()), before);
}

/// An installation over another that was ended, at any of its
/// steps, is undone by whoever opens the manifest next; one that was
/// ended once it was whole is finished.
#[test]
fn an_installation_over_another_that_was_ended() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    let at = p("files/installed.json");
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&at, b"").unwrap();
    manifest.file(&p("files/aildb"), b"old").unwrap();
    manifest
        .file(&p("files/gone"), b"of the old one alone")
        .unwrap();
    manifest.save(&at).unwrap();
    let before = common::tree(top.path());

    // ended after each step: the value is dropped, as a process
    // that is killed drops it, and only the files are left
    for steps in 1..=4 {
        let mut next = Manifest::new("2", "cpu");
        next.over(&manifest, &at);
        next.bind(&at);
        next.add(Entry::File(at.clone())).unwrap();
        if steps > 1 {
            next.file(&p("files/aildb"), b"new").unwrap();
        }
        if steps > 2 {
            next.file(&p("files/more"), b"of the new one alone")
                .unwrap();
        }
        if steps > 3 {
            next.line(&p("profile"), "a line").unwrap();
        }
        drop(next);
        assert_ne!(common::tree(top.path()), before);
        let (found, left) = Manifest::open(&at).unwrap();
        assert!(left.is_empty(), "{left:?}");
        assert_eq!(found, manifest);
        assert_eq!(common::tree(top.path()), before, "after {steps} steps");
    }

    // ended once its manifest had the name
    let mut next = Manifest::new("2", "cpu");
    next.over(&manifest, &at);
    next.bind(&at);
    next.add(Entry::File(at.clone())).unwrap();
    next.file(&p("files/aildb"), b"new").unwrap();
    next.publish(&at).unwrap();
    let entries = next.entries.clone();
    drop(next);
    assert!(p("files/gone").exists());
    let (found, left) = Manifest::open(&at).unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!((found.version.as_str(), &found.entries), ("2", &entries));
    assert_eq!(fs::read(p("files/aildb")).unwrap(), b"new");
    assert_eq!(names(&p("files")), ["aildb", "installed.json"]);
    assert_eq!(Manifest::load(&at).unwrap(), found);

    // a file of that name that no installation wrote is not read as
    // one, and stays
    let mut next = Manifest::new("3", "cpu");
    next.over(&found, &at);
    drop(next);
    fs::write(Manifest::journal(&at), b"of a person").unwrap();
    match Manifest::open(&at) {
        Err(Error::Invalid(text)) => {
            assert!(text.contains("is no file of an installation"), "{text}")
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(fs::read(Manifest::journal(&at)).unwrap(), b"of a person");
}

/// A file of the installation written over that cannot be put back
/// is an error for as long as it cannot, and what says where it is
/// kept stays until it is back.
#[test]
fn a_file_that_cannot_be_put_back_is_put_back_later() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    let at = p("files/installed.json");
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&at, b"").unwrap();
    manifest.file(&p("files/aildb"), b"old").unwrap();
    manifest.file(&p("files/other"), b"old too").unwrap();
    manifest.save(&at).unwrap();
    let before = common::tree(top.path());

    let mut next = Manifest::new("2", "cpu");
    next.over(&manifest, &at);
    next.bind(&at);
    next.add(Entry::File(at.clone())).unwrap();
    next.file(&p("files/aildb"), b"new").unwrap();
    next.file(&p("files/other"), b"new too").unwrap();
    next.file(&p("files/more"), b"of the new one alone")
        .unwrap();
    // ended here, and then something that is not a file, and is not
    // empty, has the name of an executable
    drop(next);
    fs::remove_file(p("files/aildb")).unwrap();
    fs::create_dir(p("files/aildb")).unwrap();
    fs::write(p("files/aildb/in the way"), b"").unwrap();

    for _ in 0..2 {
        match Manifest::open(&at) {
            Err(Error::Io(text, _)) => {
                assert!(text.contains("is not whole: cannot put"), "{text}");
                assert!(text.contains("aildb back from"), "{text}");
            }
            other => panic!("{other:?}"),
        }
        // what else there was to put back is back, and the file of
        // the unfinished installation is still there with the copy
        assert_eq!(fs::read(p("files/other")).unwrap(), b"old too");
        assert!(!p("files/more").exists());
        assert!(Manifest::journal(&at).is_file());
        let kept: Vec<String> = names(&p("files"))
            .into_iter()
            .filter(|name| name.starts_with(".replaced-"))
            .collect();
        // the directory and the one copy in it
        assert_eq!(kept.len(), 2, "{kept:?}");
    }

    // once nothing is in the way the installation is as it was
    fs::remove_dir_all(p("files/aildb")).unwrap();
    let (found, left) = Manifest::open(&at).unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(found, manifest);
    assert_eq!(common::tree(top.path()), before);
}

/// What a manifest lists below its directory is touched only where
/// it is in the directory still: a directory on the way that is a
/// link by now leads to files of someone else.
#[cfg(unix)]
#[test]
fn a_directory_of_the_installation_that_is_a_link_by_now() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    let at = p("files/installed.json");
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&at, b"").unwrap();
    manifest.file(&p("files/aildb"), b"old").unwrap();
    manifest.file(&p("files/models/model"), b"fetched").unwrap();
    manifest.save(&at).unwrap();
    let outside = |what: &str| {
        fs::create_dir(p("other")).unwrap();
        fs::write(p("other/model"), what).unwrap();
        fs::rename(p("files/models"), p("moved")).unwrap();
        std::os::unix::fs::symlink(p("other"), p("files/models")).unwrap();
    };
    let inside_again = || {
        fs::remove_file(p("files/models")).unwrap();
        fs::rename(p("moved"), p("files/models")).unwrap();
        fs::remove_dir_all(p("other")).unwrap();
    };

    // an installation over it that was ended, with the file moved
    // aside: it is not put back through the link
    let mut next = Manifest::new("2", "cpu");
    next.over(&manifest, &at);
    next.bind(&at);
    next.add(Entry::File(at.clone())).unwrap();
    next.file(&p("files/models/model"), b"new").unwrap();
    drop(next);
    outside("of a person");
    match Manifest::open(&at) {
        Err(Error::Io(text, _)) => assert!(text.contains("is not whole"), "{text}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(fs::read(p("other/model")).unwrap(), b"of a person");
    assert_eq!(fs::read(p("moved/model")).unwrap(), b"new");
    assert!(Manifest::journal(&at).is_file());
    inside_again();
    let (found, left) = Manifest::open(&at).unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(found, manifest);
    assert_eq!(fs::read(p("files/models/model")).unwrap(), b"fetched");

    // a file is not written through the link
    outside("of a person");
    let mut next = Manifest::new("2", "cpu");
    next.over(&found, &at);
    next.bind(&at);
    match next.file(&p("files/models/model"), b"new") {
        Err(Error::Invalid(text)) => assert!(text.contains("leads elsewhere"), "{text}"),
        other => panic!("{other:?}"),
    }
    next.rollback().unwrap();
    assert_eq!(fs::read(p("other/model")).unwrap(), b"of a person");

    // and the removal leaves what is there, says so, and takes the
    // rest away
    let (found, _) = Manifest::open(&at).unwrap();
    let left = found.undo();
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(
        left[0].contains("models/model is not in") && left[0].contains("leads elsewhere"),
        "{left:?}"
    );
    assert_eq!(fs::read(p("other/model")).unwrap(), b"of a person");
    assert_eq!(fs::read(p("moved/model")).unwrap(), b"fetched");
    assert!(!p("files/aildb").exists() && !at.exists());
    assert!(p("files/models").is_symlink());
}

/// The names that the installer takes for itself are ones that
/// nothing had: a file or a directory that is there under such a
/// name is neither written nor taken away.
#[test]
fn the_names_beside_a_manifest_are_of_no_one_else() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    let at = p("files/installed.json");
    fs::create_dir(p("files")).unwrap();
    // what the earlier names were, and the first of the names now
    let own = std::process::id();
    let theirs = [
        "installed.json.tmp".to_string(),
        format!("installed.json.{own}-0.tmp"),
        format!(".replaced-{own}"),
        format!(".replaced-{own}-0"),
    ];
    for name in &theirs[..2] {
        fs::write(p("files").join(name), b"of a person").unwrap();
    }
    for name in &theirs[2..] {
        fs::create_dir(p("files").join(name)).unwrap();
        fs::write(p("files").join(name).join("0"), b"of a person").unwrap();
    }
    let mut manifest = Manifest::new("1", "cpu");
    manifest.bind(&at);
    manifest.claim(&at).unwrap();
    manifest.file(&p("files/aildb"), b"old").unwrap();
    manifest.save(&at).unwrap();
    let mut next = Manifest::new("2", "cpu");
    next.over(&manifest, &at);
    next.bind(&at);
    next.add(Entry::File(at.clone())).unwrap();
    next.file(&p("files/aildb"), b"new").unwrap();
    next.publish(&at).unwrap();
    assert!(next.settle(&at).unwrap().is_empty());
    assert!(next.undo().is_empty());
    let mut left = names(&p("files"));
    left.sort();
    let mut expected: Vec<String> = theirs.to_vec();
    expected.extend(theirs[2..].iter().map(|name| format!("{name}/0")));
    expected.sort();
    assert_eq!(left, expected);
    for (name, _) in common::tree(&p("files")) {
        if p("files").join(&name).is_file() {
            assert_eq!(fs::read(p("files").join(&name)).unwrap(), b"of a person");
        }
    }
}

#[cfg(not(windows))]
#[test]
fn what_is_of_windows_is_left_elsewhere_and_said() {
    let top = tempfile::tempdir().unwrap();
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&top.path().join("d/f"), b"x").unwrap();
    manifest.entries.push(Entry::Path(top.path().join("d")));
    manifest
        .entries
        .push(Entry::Key("Software\\aildb".to_string()));
    let left = manifest.undo();
    assert_eq!(left.len(), 2, "{left:?}");
    assert!(left[0].contains("only on Windows"), "{left:?}");
    assert!(left[1].contains("only on Windows"), "{left:?}");
    assert!(!top.path().join("d").exists());
}

/// A file that is kept with the sum of its bytes is taken away
/// while it has that sum, and stays, with a line, once it has
/// another. One that a manifest of before keeps with no sum is
/// taken away where its sum is one of a model that the installer
/// offers, and the part of a fetch that it lists, of which it says
/// nothing, stays.
#[test]
fn a_file_that_is_kept_and_is_another_by_now_stays() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    let at = p("installed.json");
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&at, b"").unwrap();
    for name in ["same.gguf", "edited.gguf", "gone.gguf"] {
        fs::write(p(name), b"a model").unwrap();
        manifest
            .kept_as(&p(name), &common::sha256(b"a model"))
            .unwrap();
    }
    for name in ["offered.gguf", "other.gguf", "m.gguf.part"] {
        fs::write(p(name), name.as_bytes()).unwrap();
        manifest.kept(&p(name)).unwrap();
    }
    manifest.save(&at).unwrap();
    // the sums are a member of their own, beside entries that are
    // as an installer of before wrote and reads them
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&at).unwrap()).unwrap();
    assert_eq!(json["sums"].as_object().unwrap().len(), 3);
    assert_eq!(
        json["sums"][p("same.gguf").to_str().unwrap()],
        common::sha256(b"a model")
    );
    assert!(
        json["entries"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!({"kept": p("same.gguf").to_str().unwrap()}))
    );
    let mut read = Manifest::load(&at).unwrap();
    assert_eq!(read.sums, manifest.sums);
    assert_eq!(read.entries, manifest.entries);
    read.offered = vec![common::sha256(b"offered.gguf")];

    fs::write(p("edited.gguf"), b"a model, and a line of a person").unwrap();
    fs::remove_file(p("gone.gguf")).unwrap();
    assert!(read.same(&p("same.gguf")) && read.same(&p("offered.gguf")));
    assert!(!read.same(&p("edited.gguf")) && !read.same(&p("other.gguf")));
    let mut left = read.undo();
    left.sort();
    assert_eq!(left.len(), 3, "{left:?}");
    for (line, (name, what)) in left.iter().zip([
        ("edited.gguf", "the file that was installed"),
        (
            "m.gguf.part",
            "the part of a file that an installation left",
        ),
        ("other.gguf", "the file that was installed"),
    ]) {
        assert!(
            line.starts_with(&format!("{} is not {what} any more", p(name).display())),
            "{line}"
        );
    }
    assert_eq!(
        names(top.path()),
        ["edited.gguf", "m.gguf.part", "other.gguf"]
    );
    assert_eq!(fs::read(p("m.gguf.part")).unwrap(), b"m.gguf.part");
    assert_eq!(
        fs::read(p("edited.gguf")).unwrap(),
        b"a model, and a line of a person"
    );
    assert_eq!(fs::read(p("other.gguf")).unwrap(), b"other.gguf");
}

/// The part of a file that is being fetched is kept with what the
/// manifest knows of it, and is the installation's while it is in
/// the directory of the parts and is as the manifest says: the whole
/// of what an installation that returned left, by its length and its
/// sum, or, where the installer was ended, a file that begins with
/// what the part began with. Any other file is another, and stays
/// with a line: one that begins otherwise or has fewer bytes, one
/// that has a byte where the part was left with none, and every
/// part beside the file of a model, as an installer of before left
/// it. One that has no byte goes, whatever the manifest says of it.
#[test]
fn the_part_of_a_fetch_that_is_kept() {
    let top = tempfile::tempdir().unwrap();
    let dir = top.path().join(model::FETCHING);
    fs::create_dir(&dir).unwrap();
    let p = |name: &str| dir.join(format!("{name}.gguf.part"));
    let at = top.path().join("installed.json");
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&at, b"").unwrap();
    let begins = common::sha256(b"the first");
    // what a fetch said of the part before an installer was ended
    for name in ["as-left", "longer", "another", "shorter", "empty", "gone"] {
        fs::write(p(name), b"the first").unwrap();
        manifest.part_as(&p(name), 9, &begins).unwrap();
        assert!(manifest.entries.contains(&Entry::Kept(p(name))));
    }
    // and what an installation that returned said of the whole part
    for name in ["whole", "whole-and-more", "whole-and-other"] {
        fs::write(p(name), b"the first").unwrap();
        manifest.part_left(&p(name), 9, &begins).unwrap();
    }
    // one that was left with no byte
    for name in ["none", "none-and-more"] {
        fs::write(p(name), b"").unwrap();
        manifest
            .part_left(&p(name), 0, &common::sha256(b""))
            .unwrap();
    }
    // of a manifest of before, with no byte
    fs::write(p("before"), b"").unwrap();
    manifest.kept(&p("before")).unwrap();
    // and one beside the file of a model, which begins as is said
    let beside = top.path().join("model.gguf.part");
    fs::write(&beside, b"the first").unwrap();
    manifest.part_as(&beside, 9, &begins).unwrap();
    let whole_beside = top.path().join("other.gguf.part");
    fs::write(&whole_beside, b"the first").unwrap();
    manifest.part_left(&whole_beside, 9, &begins).unwrap();
    manifest.save(&at).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&at).unwrap()).unwrap();
    assert_eq!(
        json["parts"][p("longer").to_str().unwrap()],
        serde_json::json!({"bytes": 9, "sha256": begins, "whole": false})
    );
    assert_eq!(
        json["parts"][p("whole").to_str().unwrap()],
        serde_json::json!({"bytes": 9, "sha256": begins, "whole": true})
    );
    assert!(json["sums"].is_null());
    let read = Manifest::load(&at).unwrap();
    assert_eq!(read.parts, manifest.parts);
    assert_eq!(read.entries, manifest.entries);

    fs::write(p("longer"), b"the first, and more of it").unwrap();
    fs::write(p("another"), b"of a person, as long or longer").unwrap();
    fs::write(p("shorter"), b"the").unwrap();
    fs::write(p("empty"), b"").unwrap();
    fs::remove_file(p("gone")).unwrap();
    fs::write(p("whole-and-more"), b"the first, and more of it").unwrap();
    fs::write(p("whole-and-other"), b"the other").unwrap();
    fs::write(p("none-and-more"), b"of a person").unwrap();
    let own = [
        ("as-left", true),
        ("longer", true),
        ("another", false),
        ("shorter", false),
        ("empty", true),
        ("gone", false),
        ("whole", true),
        ("whole-and-more", false),
        ("whole-and-other", false),
        ("none", true),
        ("none-and-more", false),
        ("before", true),
    ];
    for (name, own) in own {
        assert_eq!(read.own_part(&p(name)), own, "{name}");
    }
    assert!(!read.own_part(&beside) && !read.own_part(&whole_beside));
    let mut left = read.undo();
    left.sort();
    let mut stay: Vec<PathBuf> = own
        .iter()
        .filter(|(name, own)| !own && *name != "gone")
        .map(|(name, _)| p(name))
        .chain([beside.clone(), whole_beside.clone()])
        .collect();
    stay.sort();
    assert_eq!(left.len(), stay.len(), "{left:?}");
    for (line, path) in left.iter().zip(&stay) {
        assert!(
            line.starts_with(&format!(
                "{} is not the part of a file that an installation left any more",
                path.display()
            )),
            "{line}"
        );
        assert!(path.is_file());
    }
    assert_eq!(fs::read(p("none-and-more")).unwrap(), b"of a person");
    assert_eq!(fs::read(&beside).unwrap(), b"the first");
    for (name, own) in own {
        assert_eq!(p(name).exists(), !own && name != "gone", "{name}");
    }

    // what a manifest says of a part without saying whether it is
    // the whole of it, as one of 2026-12-16 did for a part beside
    // its file, is not read
    let mut json = json;
    let said = json["parts"][p("whole").to_str().unwrap()]
        .as_object_mut()
        .unwrap();
    said.remove("whole").unwrap();
    fs::write(&at, format!("{json:#}\n")).unwrap();
    let read = Manifest::load(&at).unwrap();
    assert!(!read.parts.contains_key(&p("whole")));
    assert!(read.parts.contains_key(&p("longer")));

    // a part that is released is said nothing of
    let mut manifest = Manifest::new("1", "cpu");
    manifest.part_as(&p("x"), 9, &begins).unwrap();
    manifest.release(&p("x")).unwrap();
    assert!(manifest.parts.is_empty() && manifest.entries.is_empty());
}
