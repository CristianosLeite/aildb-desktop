//! The manifest: read back as it was written, and each kind of entry
//! undone, the last first, without touching what it does not list.

mod common;

use std::fs;

use aildb::error::Error;
use aildb_installer::manifest::{Entry, Manifest};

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

/// An installation over another keeps what is the same for both, and
/// the directories that are still there go on to the next manifest.
#[test]
fn what_an_installation_over_another_keeps() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&p("files/aildb"), b"old").unwrap();
    manifest
        .file(&p("files/gone"), b"of the old one alone")
        .unwrap();
    manifest.directory(&p("files/models")).unwrap();
    manifest.kept(&p("files/models/m.gguf")).unwrap();
    fs::write(p("files/models/m.gguf"), b"a model").unwrap();
    manifest.file(&p("other/shortcut"), b"x").unwrap();
    manifest.line(&p("profile"), "a line").unwrap();

    let mut next = Manifest::new("2", "cpu");
    next.over(&manifest, p("files/.aside"));
    assert_eq!(
        next.entries,
        [
            Entry::Directory(p("files")),
            Entry::Directory(p("files/models")),
            Entry::Kept(p("files/models/m.gguf")),
            Entry::Directory(p("other")),
        ]
    );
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

    let left = next.settle();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(fs::read(p("files/aildb")).unwrap(), b"new");
    // what the new one did not write again is gone, and so is the
    // copy of what it wrote over
    assert!(!p("files/gone").exists() && !p("other/shortcut").exists());
    assert!(!p("files/.aside").exists());
    assert_eq!(fs::read(p("files/models/m.gguf")).unwrap(), b"a model");
    assert!(p("profile").exists());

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
    let mut manifest = Manifest::new("1", "cpu");
    manifest.file(&p("files/aildb"), b"old").unwrap();
    manifest
        .file(&p("files/installed.json"), b"the old list")
        .unwrap();
    manifest.line(&p("profile"), "a line").unwrap();
    fs::write(p("files/notes"), b"of a person").unwrap();
    let before = common::tree(top.path());

    let mut next = Manifest::new("2", "cpu");
    next.over(&manifest, p("files/.aside"));
    next.file(&p("files/installed.json"), b"the new list")
        .unwrap();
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

    let left = next.rollback();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(common::tree(top.path()), before);
    assert_eq!(fs::read(p("files/aildb")).unwrap(), b"old");
    assert_eq!(
        fs::read(p("files/installed.json")).unwrap(),
        b"the old list"
    );
    assert_eq!(fs::read_to_string(p("profile")).unwrap(), "a line\n");

    // with no installation under it, every file that is there is
    // someone else's
    let mut first = Manifest::new("1", "cpu");
    assert!(first.file(&p("files/aildb"), b"x").is_err());
    assert_eq!(fs::read(p("files/aildb")).unwrap(), b"old");
    assert!(first.rollback().is_empty());
    assert_eq!(common::tree(top.path()), before);
}

/// What only Windows keeps is taken away only there: elsewhere the
/// entry is said to be left, and the rest is undone.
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
