//! The manifest: read back as it was written, and each kind of entry
//! undone, the last first, without touching what it does not list.

use std::fs;

use aildb::error::Error;
use aildb_installer::manifest::{Entry, Manifest};

#[test]
fn a_manifest_read_back() {
    let top = tempfile::tempdir().unwrap();
    let p = |name: &str| top.path().join(name);
    let manifest = Manifest {
        version: "0.1.0".to_string(),
        variant: "vulkan".to_string(),
        agreed: vec!["the licences".to_string(), "another".to_string()],
        agreed_at: 1_797_000_000,
        entries: vec![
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
        ],
    };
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
    manifest.directory(&p("files/models")).unwrap();
    manifest.kept(&p("files/models/m.gguf")).unwrap();
    fs::write(p("files/models/m.gguf"), b"a model").unwrap();
    manifest.file(&p("other/shortcut"), b"x").unwrap();

    let (left, carried) = manifest.replace();
    assert!(left.is_empty());
    assert!(!p("files/aildb").exists() && !p("other").exists());
    assert_eq!(fs::read(p("files/models/m.gguf")).unwrap(), b"a model");
    assert_eq!(
        carried,
        [
            Entry::Directory(p("files")),
            Entry::Directory(p("files/models")),
            Entry::Kept(p("files/models/m.gguf")),
        ]
    );
    // the next manifest takes them away with what it adds
    let next = Manifest {
        entries: carried,
        ..Manifest::new("2", "cpu")
    };
    assert!(next.undo().is_empty());
    assert_eq!(fs::read_dir(top.path()).unwrap().count(), 0);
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
