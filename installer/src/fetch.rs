//! A file fetched from a server, to a file beside its place that
//! takes its name once it is whole and its SHA-256 is the one that is
//! expected. A fetch that was interrupted goes on from where it was,
//! where it is told that what is there is its own. The file takes
//! its name only where no file has it: one that is there, or that
//! another program put there meanwhile, stays, and nothing is ever
//! fetched over a file.
//! A fetch says whether the file it writes until the other is whole
//! is there when it ends. That file is one that the fetch made, where
//! no file had its name, or one that it was told is its to go on
//! with, and it is the file that was opened: one that has the name
//! by the end and is another is someone else's.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use aildb::embed::file_sha256;
use aildb::error::{Error, Result};

/// A file on a server, and what it is known by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub url: String,
    /// Its SHA-256, in lower case.
    pub sha256: String,
    /// Its size, or 0 where it is not known.
    pub bytes: u64,
}

/// The file a fetch writes until it is whole.
pub fn part(to: &Path) -> PathBuf {
    let mut name = to.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

fn failed(url: &str, why: impl std::fmt::Display) -> Error {
    Error::io(
        format!("cannot fetch {url}"),
        std::io::Error::other(why.to_string()),
    )
}

/// The bytes of a disk that the installer leaves free beyond what
/// it writes: 32 MiB. What it writes beside a file that it counted
/// (a manifest, a record, the settings, the directories) and what a
/// file system keeps of its own for a file are far below it, and
/// another program that writes meanwhile finds the disk not full to
/// its last byte. The number is chosen and was not measured.
pub const MARGIN: u64 = 32 << 20;

/// Whether what is still to be fetched has room on the disk it is
/// written to: `needed` bytes and the margin, where `free` can be
/// written in `dir`. Too little is an error that says the three,
/// before a server is asked. Nothing to fetch needs no room. Where
/// the system does not say what is free, nothing is known and the
/// fetch is tried. What calls a fetch asks the system
/// (`system::room`) and gives the answer here; a test gives a
/// number of its own, since it cannot fill a disk.
pub fn room_for(needed: u64, free: Option<u64>, dir: &Path) -> Result<()> {
    match free {
        Some(free) if needed > 0 && free < needed.saturating_add(MARGIN) => {
            Err(Error::invalid(format!(
                "{} bytes are still to be fetched to {}, and {} bytes are free on its disk, of which {} are left free: nothing was fetched. Make room, and it is fetched",
                needed,
                dir.display(),
                free,
                MARGIN
            )))
        }
        _ => Ok(()),
    }
}

/// What is said of the part of a fetch that did not come to its
/// end and is kept: where it is and how many bytes it has, that the
/// next fetch goes on from it, and what takes it away. `dir` is the
/// directory of the installation that the part is in, where it was
/// named and is not the one of the system: the command is then said
/// with it, since without it the command cleans the installation of
/// the system and leaves this part. The part of the variant of CUDA
/// is in the directory of the installer and has none.
pub fn kept_line(part: &Path, bytes: u64, dir: Option<&Path>) -> String {
    let named = dir.map_or_else(String::new, |dir| format!(" --dir {}", quoted(dir)));
    format!(
        "what came of the fetch is kept in {}, {} bytes, and the next installation goes on from it; aildb-installer --clean-cache{named} takes it away",
        part.display(),
        bytes
    )
}

/// A path as one argument of a command, for the shell of the system:
/// as it is where it has only letters, digits and the signs of a
/// plain path, between double quotes on Windows, where a name has
/// none, and between single quotes elsewhere, with a single quote of
/// its own written as the shells of Unix read one.
fn quoted(path: &Path) -> String {
    let path = path.display().to_string();
    let plain = |c: char| c.is_alphanumeric() || "/\\._-:".contains(c);
    if !path.is_empty() && path.chars().all(plain) {
        path
    } else if cfg!(windows) {
        format!("\"{path}\"")
    } else {
        format!("'{}'", path.replace('\'', "'\\''"))
    }
}

/// What is said of a file that cannot be written: that the disk is
/// full, where that is why, and that what came stays.
fn not_written(path: &Path, e: std::io::Error) -> Error {
    match e.kind() {
        std::io::ErrorKind::StorageFull => Error::io(
            format!(
                "the disk is full, and {} cannot be written: what came of it stays, and the fetch goes on from there once there is room",
                path.display()
            ),
            e,
        ),
        _ => Error::io(format!("cannot write {}", path.display()), e),
    }
}

/// The SHA-256 of bytes, as `file_sha256` writes that of a file.
fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest;
    hex(&sha2::Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The SHA-256 of the first `bytes` bytes of a file, or none where
/// the file has fewer: what a part that was left is known by, since
/// a fetch that goes on with it only adds to it.
pub fn sha256_of_start(path: &Path, bytes: u64) -> std::io::Result<Option<String>> {
    use sha2::Digest;
    let mut file = File::open(path)?.take(bytes);
    let mut hash = sha2::Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    let mut read = 0u64;
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        read += n as u64;
    }
    Ok((read == bytes).then(|| hex(&hash.finalize())))
}

/// How a file is fetched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct How<'a> {
    /// A part that is there when the fetch begins is the one of a
    /// fetch before this one, which goes on from it. Without it the
    /// part is made, and one that is there, or that is put there
    /// before the first byte comes, is someone else's: an error, and
    /// it stays as it is.
    pub own: bool,
    /// The file that is written until the other is whole, where it
    /// is not the one beside it that `part` names: a file in a
    /// directory that no other program writes in, on the file system
    /// of the other, since it takes that name without being copied.
    pub part: Option<&'a Path>,
}

impl How<'static> {
    /// A file that is fetched with nothing of it there yet, by a
    /// part beside it: a part that is there is someone else's. A
    /// fetch goes on with a part only where what calls it says that
    /// the part is its own, since it knows it by more than its name.
    pub const NEW: Self = How {
        own: false,
        part: None,
    };
}

/// How a fetch ended, and what it left.
#[derive(Debug)]
pub struct Tried {
    /// Whether the file is there, whole: false when `stop` ended
    /// the fetch, and what was fetched stays for the next time.
    pub ended: Result<bool>,
    /// Whether the part of the file is there and is this fetch's: the
    /// one it went on with or made, which it neither gave the name
    /// of the file nor took away, and which has the name of the part
    /// still. A fetch that the server refused before a byte came,
    /// where no part was, and one whose bytes were not the file that
    /// is expected leave none; one that was stopped or interrupted
    /// leaves what came, but where the file it wrote was moved away
    /// or another has its name by then.
    pub part: bool,
}

/// The part of a file while it is fetched.
struct Part {
    path: PathBuf,
    /// The file that was opened under that name, or made.
    file: Option<File>,
    /// Whether the part is there, as far as the fetch did it.
    left: bool,
}

impl Part {
    /// Whether the name of the part is the one of the file that was
    /// opened: not where the file was moved away, or taken away, or
    /// another was put under its name.
    fn named(&self) -> bool {
        let Some(file) = &self.file else {
            return false;
        };
        let link = fs::symlink_metadata(&self.path).is_ok_and(|m| m.is_symlink());
        let opened = file.try_clone().and_then(same_file::Handle::from_file);
        let there = same_file::Handle::from_path(&self.path);
        !link && matches!((opened, there), (Ok(a), Ok(b)) if a == b)
    }

    /// What is said of a part whose name another file has.
    fn another(&self) -> Error {
        Error::invalid(format!(
            "{} is not the file that was fetched any more: it was left as it is",
            self.path.display()
        ))
    }
}

/// The file at `to` fetched as `how` says, where nothing has that
/// name, and whether its part is there after it: what lists the
/// part as its own asks that, and no file for it. A file that is
/// there, also one with that SHA-256, is an error before anything
/// is fetched, and one that is put there while the file is fetched
/// is an error once it is, and stays as it is; what was fetched
/// then stays in its part for the next time. `progress` is given
/// the bytes that are there and their number in all, 0 where the
/// server does not say it.
pub fn tried(
    remote: &Remote,
    to: &Path,
    how: How,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Tried {
    tried_marking(remote, to, how, stop, progress, &mut |_, _| {})
}

/// `tried`, which says what a part that it begins is known by before
/// it writes the first bytes of it: their number and their SHA-256.
/// A process that is ended while the file is fetched leaves a part
/// that begins with them, and what listed the part knows it again
/// by them. A fetch that goes on with a part from where it ended
/// says nothing, since what the part began with is as it was.
pub fn tried_marking(
    remote: &Remote,
    to: &Path,
    how: How,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
    mark: &mut dyn FnMut(u64, &str),
) -> Tried {
    let mut part = Part {
        path: how.part.map_or_else(|| part(to), Path::to_path_buf),
        file: None,
        left: false,
    };
    let ended = begin(&mut part, how.own)
        .and_then(|()| new_file(remote, to, stop, progress, mark, &mut part));
    // a part that was opened is this fetch's only while its name is
    // the one of that file
    let left = part.left && (part.file.is_none() || part.named());
    Tried { ended, part: left }
}

/// Whether something has this name, a link that leads nowhere too.
fn there(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// The part that is there opened, where it is this fetch's to go on
/// with. One that is someone else's is an error.
fn begin(part: &mut Part, own: bool) -> Result<()> {
    if !there(&part.path) {
        return Ok(());
    }
    if !own {
        return Err(taken(&part.path));
    }
    part.left = true;
    let file = OpenOptions::new()
        .write(true)
        .open(&part.path)
        .map_err(|e| Error::io(format!("cannot write {}", part.path.display()), e))?;
    part.file = Some(file);
    Ok(())
}

/// What is said of a name that a file has and that was to be made.
fn taken(to: &Path) -> Error {
    Error::invalid(format!(
        "{} is there already and is no file that was fetched here: it was left as it is",
        to.display()
    ))
}

fn new_file(
    remote: &Remote,
    to: &Path,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
    mark: &mut dyn FnMut(u64, &str),
    part: &mut Part,
) -> Result<bool> {
    if there(to) {
        return Err(taken(to));
    }
    if !whole(remote, stop, progress, mark, part)? {
        return Ok(false);
    }
    let wrote = |e| Error::io(format!("cannot write {}", to.display()), e);
    // a second name of the file is made only where nothing has that
    // name, on every system, which a file that is renamed does not
    // promise: the name of the part goes once the file has the other
    match fs::hard_link(&part.path, to) {
        Ok(()) => {
            part.left = fs::remove_file(&part.path).is_err();
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(taken(to)),
        // a file system that gives a file no second name: the name is
        // looked at and the file renamed, which a file that is put
        // there between the two does not stop
        Err(_) => {
            if there(to) {
                return Err(taken(to));
            }
            fs::rename(&part.path, to).map_err(wrote)?;
            part.left = false;
            Ok(true)
        }
    }
}

/// The part made whole, with the SHA-256 that is expected, and still
/// under its name. It returns false when `stop` ended it. A part
/// that was not opened is made, and never written over: a file that
/// was put under its name since the fetch began is an error, and
/// stays as it is.
fn whole(
    remote: &Remote,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
    mark: &mut dyn FnMut(u64, &str),
    part: &mut Part,
) -> Result<bool> {
    let path = part.path.clone();
    let wrote = |e| not_written(&path, e);
    let mut have = match &part.file {
        Some(file) => file.metadata().map_err(wrote)?.len(),
        None => 0,
    };
    if have == 0 || have != remote.bytes {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .user_agent(concat!("aildb-installer/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        let mut response = loop {
            // no server is asked for a fetch that was ended, the
            // first time or again: the part stays as it is
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let mut request = agent.get(&remote.url).header("Accept-Encoding", "identity");
            if have > 0 {
                request = request.header("Range", format!("bytes={have}-"));
            }
            let response = request.call().map_err(|e| failed(&remote.url, e))?;
            match response.status().as_u16() {
                206 => break response,
                200 => {
                    have = 0;
                    break response;
                }
                // what is there is not a start of the file
                416 if have > 0 => have = 0,
                status => return Err(failed(&remote.url, format!("status {status}"))),
            }
        };
        let all = match (remote.bytes, response.body().content_length()) {
            (0, Some(rest)) => have + rest,
            (bytes, _) => bytes,
        };
        let file = match &mut part.file {
            // the part of a fetch before this one, from where it
            // ended or from its start
            Some(file) => {
                if have == 0 {
                    file.set_len(0).map_err(wrote)?;
                }
                file.seek(SeekFrom::Start(have)).map_err(wrote)?;
                file
            }
            // a new one, which is made only where no file has its
            // name: the server took its time to answer, and what
            // someone put there meanwhile is theirs
            None => {
                let made = OpenOptions::new().write(true).create_new(true).open(&path);
                let file = match made {
                    Ok(file) => file,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        return Err(taken(&path));
                    }
                    Err(e) => return Err(wrote(e)),
                };
                part.left = true;
                part.file.insert(file)
            }
        };
        let mut body = response.body_mut().as_reader();
        let mut buffer = vec![0u8; 1 << 16];
        progress(have, all);
        loop {
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let n = body.read(&mut buffer).map_err(|e| failed(&remote.url, e))?;
            if n == 0 {
                break;
            }
            if have == 0 {
                // what the part begins with, said before it is there:
                // a part that has fewer bytes is not known by it
                mark(n as u64, &sha256(&buffer[..n]));
            }
            file.write_all(&buffer[..n]).map_err(wrote)?;
            have += n as u64;
            progress(have, all);
        }
        file.sync_all().map_err(wrote)?;
    }
    // the sum is read by the name, and the name is given on: it is
    // the one of the file that was written, or nothing is done with
    // what is there
    if !part.named() {
        part.left = false;
        return Err(part.another());
    }
    let sha256 = file_sha256(&path)?;
    if !part.named() {
        part.left = false;
        return Err(part.another());
    }
    if sha256 != remote.sha256 {
        part.left = fs::remove_file(&path).is_err() && there(&path);
        return Err(Error::invalid(format!(
            "{} is not the file that is expected: its SHA-256 is {sha256}, not {}",
            remote.url, remote.sha256
        )));
    }
    Ok(true)
}
