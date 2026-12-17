//! A payload read and unpacked: its files where they belong, an
//! executable still one, and an archive refused that would write
//! outside its directory or anything but a file.

mod common;

use std::path::{Path, PathBuf};

use aildb::error::Error;
use aildb_installer::manifest::{Entry, Manifest};
use aildb_installer::payload::{self, Payload};
use common::{Part, archive, file, program};
use tar::EntryType;

fn kept(dir: &Path, bytes: &[u8]) -> Payload {
    let path = dir.join("payload.tar.gz");
    std::fs::write(&path, bytes).unwrap();
    Payload::File(path)
}

#[test]
fn the_files_of_a_payload() {
    let top = tempfile::tempdir().unwrap();
    let payload = kept(
        top.path(),
        &archive(&[
            program("aildb", b"#!/bin/sh\n"),
            file("LICENSE", b"the licence\n"),
            file("licences/MIT", b"another\n"),
        ]),
    );
    let names: Vec<PathBuf> = ["aildb", "LICENSE", "licences/MIT"]
        .iter()
        .map(PathBuf::from)
        .collect();
    assert_eq!(payload.names().unwrap(), names);
    // and the bytes that each has once it is written
    assert_eq!(
        payload.files().unwrap(),
        [
            (PathBuf::from("aildb"), 10),
            (PathBuf::from("LICENSE"), 12),
            (PathBuf::from("licences/MIT"), 8),
        ]
    );

    let into = top.path().join("into");
    let mut manifest = Manifest::new("1", "cpu");
    manifest.directory(&into).unwrap();
    payload.unpack(&into, &mut manifest).unwrap();
    assert_eq!(
        std::fs::read(into.join("LICENSE")).unwrap(),
        b"the licence\n"
    );
    assert_eq!(
        std::fs::read(into.join("licences/MIT")).unwrap(),
        b"another\n"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |name: &str| {
            std::fs::metadata(into.join(name))
                .unwrap()
                .permissions()
                .mode()
        };
        assert_eq!(mode("aildb") & 0o111, 0o111);
        assert_eq!(mode("LICENSE") & 0o111, 0);
    }
    // everything that was written is in the manifest, a directory
    // before what is in it
    assert_eq!(
        manifest.entries,
        [
            Entry::Directory(into.clone()),
            Entry::File(into.join("aildb")),
            Entry::File(into.join("LICENSE")),
            Entry::Directory(into.join("licences")),
            Entry::File(into.join("licences/MIT")),
        ]
    );
    assert!(manifest.undo().is_empty());
    assert!(!into.exists());
}

#[test]
fn an_archive_that_is_no_payload() {
    let top = tempfile::tempdir().unwrap();
    let link = Part {
        kind: EntryType::Symlink,
        ..file("link", b"")
    };
    let cases = [
        (archive(&[file("../outside", b"x")]), "leaves its directory"),
        (
            archive(&[file("/tmp/outside", b"x")]),
            "leaves its directory",
        ),
        (
            archive(&[file("a/../../outside", b"x")]),
            "leaves its directory",
        ),
        (archive(&[link]), "which is no file"),
        (b"not gzip at all".to_vec(), "the payload is not valid"),
    ];
    for (bytes, said) in cases {
        let payload = kept(top.path(), &bytes);
        let into = top.path().join("into");
        let mut manifest = Manifest::new("1", "cpu");
        for done in [
            payload.names().map(|_| ()),
            payload.unpack(&into, &mut manifest),
        ] {
            match done {
                Err(Error::Invalid(text)) => assert!(text.contains(said), "{text}"),
                other => panic!("{other:?} for {said}"),
            }
        }
        assert!(!top.path().join("outside").exists());
        assert!(!into.exists());
    }
    match Payload::File(top.path().join("missing")).names() {
        Err(Error::Io(text, _)) => assert!(text.starts_with("cannot open "), "{text}"),
        other => panic!("{other:?}"),
    }
}

/// An executable that is built without `AILDB_PAYLOAD_DIR` carries no
/// payload.
#[test]
fn a_build_without_payloads() {
    assert!(payload::carried().is_empty());
    assert!(Payload::of("cpu").is_none());
}

/// The files of an installation are written only where the disk has
/// room for them and for the margin that is left free; the error
/// says the three numbers. A system that does not say what is free
/// refuses nothing.
#[test]
fn the_room_that_the_files_of_a_payload_need() {
    let dir = Path::new("/somewhere/aildb");
    let margin = aildb_installer::fetch::MARGIN;
    match payload::room_for(1_000, Some(margin + 999), dir) {
        Err(Error::Invalid(text)) => assert_eq!(
            text,
            "the files that are installed are 1000 bytes, and 33555431 bytes are free on the disk of /somewhere/aildb, of which 33554432 are left free: nothing was written. Make room, and it is installed"
        ),
        other => panic!("{other:?}"),
    }
    assert!(payload::room_for(1_000, Some(margin + 1_000), dir).is_ok());
    assert!(payload::room_for(0, Some(margin - 1), dir).is_err());
    assert!(payload::room_for(u64::MAX, Some(u64::MAX - 1), dir).is_err());
    assert!(payload::room_for(u64::MAX, None, dir).is_ok());
}
