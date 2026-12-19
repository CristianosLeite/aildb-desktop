//! What the tests share: a payload put together, and a directory
//! listed whole.
#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use aildb_installer::install::Said;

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

/// The line of `aildb devices` for a processor.
pub const PROCESSOR: &str = r#"{"name":"CPU","kind":"cpu","backend":"CPU","description":"A processor","memory":1024,"memory_free":512}"#;
/// And for a card of its own.
pub const CARD: &str = r#"{"name":"Vulkan0","kind":"gpu","backend":"Vulkan","description":"A card","memory":4294967296,"memory_free":2048}"#;
/// And for a card of its own of less memory than a variant is taken
/// for: 2 GiB.
pub const SMALL: &str = r#"{"name":"Vulkan0","kind":"gpu","backend":"Vulkan","description":"A small card","memory":2147483648,"memory_free":2048}"#;
/// And for one that is a part of the processor.
pub const PART: &str = r#"{"name":"Vulkan1","kind":"igpu","backend":"Vulkan","description":"A part of the processor","memory":0,"memory_free":0}"#;

/// A script in the place of `aildb`, which prints these lines. It
/// runs no command, so that it needs no `PATH`.
pub fn aildb(lines: &[&str]) -> Vec<u8> {
    let mut script = String::from("#!/bin/sh\n");
    for line in lines {
        script.push_str(&format!("echo '{line}'\n"));
    }
    script.into_bytes()
}

/// A script in the place of the command of a client of MCP: it
/// writes its arguments to `<script>.log`, a line for each call, and
/// keeps in `<script>.state` whether it has the server, which
/// `mcp get` answers by its status. It runs no command.
pub const CLIENT: &str = r#"#!/bin/sh
echo "$@" >> "$0.log"
state=
[ -f "$0.state" ] && read state < "$0.state"
case "$2" in
get) [ "$state" = added ] ;;
add) echo added > "$0.state" ;;
remove) echo removed > "$0.state" ;;
esac
"#;

/// A payload as a release has one, whose executables are scripts:
/// its `aildb` lists a processor and a card.
pub fn payload() -> Vec<u8> {
    payload_of(&aildb(&[PROCESSOR, CARD]))
}

/// A payload with this file as its `aildb`.
pub fn payload_of(aildb: &[u8]) -> Vec<u8> {
    // by the names that the executables have on the system of the
    // test, which the installer asks a payload for
    let named = |name: &str| format!("{name}{}", std::env::consts::EXE_SUFFIX);
    archive(&[
        program(&named("aildb-desktop"), b"#!/bin/sh\necho aildb-desktop\n"),
        program(&named("aildb"), aildb),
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

/// The name of a part of an installation kept, and nothing else it
/// says.
pub fn part(parts: &mut Vec<String>, said: Said) {
    if let Said::Part(name) = said {
        parts.push(name.to_string());
    }
}

/// The SHA-256 of these bytes.
pub fn sha256(bytes: &[u8]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bytes");
    std::fs::write(&file, bytes).unwrap();
    aildb::embed::file_sha256(&file).unwrap()
}

/// How a server of a test answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The file, or the part of it that is asked for.
    File,
    /// So many bytes of what is asked for, and then the connection
    /// is closed.
    Cut(usize),
    /// The whole file, whatever part is asked for.
    Whole,
    /// No such file.
    Missing,
}

/// What `serve` gives: the address, the requests and the answer.
pub type Served = (String, Arc<Mutex<Vec<String>>>, Arc<Mutex<Answer>>);

/// A server of one file on this machine. It returns its address and
/// the `Range` of each request it got, empty for one without. What
/// it answers can be changed between two requests.
pub fn serve(body: Vec<u8>, answer: Answer) -> Served {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/file", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let answer = Arc::new(Mutex::new(answer));
    let (seen, how) = (asked.clone(), answer.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") {
                if stream.read(&mut byte).unwrap_or(0) == 0 {
                    break;
                }
                request.push(byte[0]);
            }
            let request = String::from_utf8_lossy(&request).to_ascii_lowercase();
            let range = request
                .lines()
                .find_map(|l| l.strip_prefix("range: bytes="))
                .unwrap_or("")
                .to_string();
            seen.lock().unwrap().push(range.clone());
            let how = *how.lock().unwrap();
            let from: usize = range.trim_end_matches('-').parse().unwrap_or(0);
            let head = |status: &str, length: usize, more: &str| {
                format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {length}\r\n{more}Connection: close\r\n\r\n"
                )
            };
            let (head, sent) = match how {
                Answer::Missing => (head("404 Not Found", 0, ""), &body[..0]),
                Answer::Whole => (head("200 OK", body.len(), ""), &body[..]),
                _ if from > body.len() => (head("416 Range Not Satisfiable", 0, ""), &body[..0]),
                _ if range.is_empty() => (head("200 OK", body.len(), ""), &body[..]),
                _ => (
                    head(
                        "206 Partial Content",
                        body.len() - from,
                        &format!(
                            "Content-Range: bytes {from}-{}/{}\r\n",
                            body.len() - 1,
                            body.len()
                        ),
                    ),
                    &body[from..],
                ),
            };
            let sent = match how {
                Answer::Cut(n) => &sent[..n.min(sent.len())],
                _ => sent,
            };
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(sent);
        }
    });
    (url, asked, answer)
}

/// A file with these bytes that is run as a program.
#[cfg(unix)]
pub fn script(path: &Path, text: &[u8]) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}
