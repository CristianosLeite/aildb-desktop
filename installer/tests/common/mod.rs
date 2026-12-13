//! What the tests share: a payload put together, and a directory
//! listed whole.
#![allow(dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;
use tar::{Builder, EntryType, Header};

/// An entry of a payload that a test writes.
pub struct Part<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
    pub mode: u32,
    pub kind: EntryType,
}

pub fn file<'a>(path: &'a str, bytes: &'a [u8]) -> Part<'a> {
    Part {
        path,
        bytes,
        mode: 0o644,
        kind: EntryType::Regular,
    }
}

pub fn program<'a>(path: &'a str, bytes: &'a [u8]) -> Part<'a> {
    Part {
        mode: 0o755,
        ..file(path, bytes)
    }
}

/// The archive of these entries. A path is written as it is given,
/// also one that no archive should have.
pub fn archive(parts: &[Part]) -> Vec<u8> {
    let mut tar = Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    for part in parts {
        let mut header = Header::new_gnu();
        let name = header.as_old_mut().name.as_mut();
        name[..part.path.len()].copy_from_slice(part.path.as_bytes());
        header.set_entry_type(part.kind);
        header.set_mode(part.mode);
        header.set_size(part.bytes.len() as u64);
        if part.kind == EntryType::Symlink {
            header.set_link_name("aildb").unwrap();
        }
        header.set_cksum();
        tar.append(&header, part.bytes).unwrap();
    }
    let mut gz = tar.into_inner().unwrap();
    gz.flush().unwrap();
    gz.finish().unwrap()
}

/// A payload as a release has one, whose executables are scripts that
/// say their name.
pub fn payload() -> Vec<u8> {
    archive(&[
        program("aildb-desktop", b"#!/bin/sh\necho aildb-desktop\n"),
        program("aildb", b"#!/bin/sh\necho aildb\n"),
        file("LICENSE", b"the licence\n"),
        file("NOTICE", b"the notice\n"),
        file("BUILD", b"aildb-desktop 0.1.0\n"),
    ])
}

/// Every file, link and directory under `top`, by its path from it,
/// with what a file has in it and where a link goes.
pub fn tree(top: &Path) -> Vec<(PathBuf, String)> {
    fn walk(top: &Path, dir: &Path, all: &mut Vec<(PathBuf, String)>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap())
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let path = e.path();
            let name = path.strip_prefix(top).unwrap().to_path_buf();
            let kind = std::fs::symlink_metadata(&path).unwrap();
            if kind.is_symlink() {
                let to = std::fs::read_link(&path).unwrap();
                all.push((name, format!("-> {}", to.display())));
            } else if kind.is_dir() {
                all.push((name, "/".to_string()));
                walk(top, &path, all);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                all.push((name, String::from_utf8_lossy(&bytes).into_owned()));
            }
        }
    }
    let mut all = Vec::new();
    walk(top, top, &mut all);
    all
}
