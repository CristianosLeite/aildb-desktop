//! A file fetched from a server, to a file beside its place that
//! takes its name once it is whole and its SHA-256 is the one that is
//! expected. A fetch that was interrupted goes on from where it was.
//! A file that is fetched as a new one takes its name only where no
//! file has it: one that another program put there meanwhile stays.
//! A fetch says whether the file it writes until the other is whole
//! is there when it ends.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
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

/// The file at `to`: nothing is fetched if it is there with that
/// SHA-256, and otherwise it is, after what a fetch before this one
/// left. `progress` is given the bytes that are there and their
/// number in all, 0 where the server does not say it. It returns
/// false when `stop` ended it, and what was fetched stays for the
/// next time.
pub fn fetch(
    remote: &Remote,
    to: &Path,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<bool> {
    tried(remote, to, false, stop, progress).ended
}

/// How a fetch ended, and what it left.
#[derive(Debug)]
pub struct Tried {
    /// What `fetch` returns, or `fetch_new`.
    pub ended: Result<bool>,
    /// Whether the part of the file is there, as far as this fetch
    /// knows: one that was there when it began, or that it wrote,
    /// and that it neither gave the name of the file nor took away.
    /// A fetch that the server refused before a byte came, where no
    /// part was, and one whose bytes were not the file that is
    /// expected leave none; one that was stopped or interrupted
    /// leaves what came.
    pub part: bool,
}

/// The file at `to` fetched as `fetch` does it, or with `new` as
/// `fetch_new` does, and whether its part is there after it: what
/// lists the part as its own asks that, and no file for it.
pub fn tried(
    remote: &Remote,
    to: &Path,
    new: bool,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Tried {
    let mut left = there(&part(to));
    let ended = match new {
        true => new_file(remote, to, stop, progress, &mut left),
        false => again(remote, to, stop, progress, &mut left),
    };
    Tried { ended, part: left }
}

/// Whether something has this name, a link that leads nowhere too.
fn there(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn again(
    remote: &Remote,
    to: &Path,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
    left: &mut bool,
) -> Result<bool> {
    if to.is_file() && file_sha256(to)? == remote.sha256 {
        return Ok(true);
    }
    if !whole(remote, to, stop, progress, left)? {
        return Ok(false);
    }
    fs::rename(part(to), to).map_err(|e| Error::io(format!("cannot write {}", to.display()), e))?;
    *left = false;
    Ok(true)
}

/// What `fetch_new` says of a name that a file has.
fn taken(to: &Path) -> Error {
    Error::invalid(format!(
        "{} is there already and is no file that was fetched here: it was left as it is",
        to.display()
    ))
}

/// The file fetched to `to` as `fetch` does it, where nothing has
/// that name: a file that is there, also one with that SHA-256, is
/// an error before anything is fetched, and one that is put there
/// while the file is fetched is an error once it is, and stays as it
/// is. What was fetched then stays beside it for the next time.
pub fn fetch_new(
    remote: &Remote,
    to: &Path,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<bool> {
    tried(remote, to, true, stop, progress).ended
}

fn new_file(
    remote: &Remote,
    to: &Path,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
    left: &mut bool,
) -> Result<bool> {
    if there(to) {
        return Err(taken(to));
    }
    if !whole(remote, to, stop, progress, left)? {
        return Ok(false);
    }
    let part = part(to);
    let wrote = |e| Error::io(format!("cannot write {}", to.display()), e);
    // a second name of the file is made only where nothing has that
    // name, on every system, which a file that is renamed does not
    // promise: the name of the part goes once the file has the other
    match fs::hard_link(&part, to) {
        Ok(()) => {
            *left = fs::remove_file(&part).is_err();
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
            fs::rename(&part, to).map_err(wrote)?;
            *left = false;
            Ok(true)
        }
    }
}

/// The part of `to` made whole, with the SHA-256 that is expected.
/// It returns false when `stop` ended it. `left` is set once the
/// part is written, and not set once it is taken away.
fn whole(
    remote: &Remote,
    to: &Path,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
    left: &mut bool,
) -> Result<bool> {
    let part = part(to);
    let wrote = |e| Error::io(format!("cannot write {}", part.display()), e);
    let mut have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have == 0 || have != remote.bytes {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .user_agent(concat!("aildb-installer/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        let mut response = loop {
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
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(have > 0)
            .truncate(have == 0)
            .open(&part)
            .map_err(wrote)?;
        *left = true;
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
            file.write_all(&buffer[..n]).map_err(wrote)?;
            have += n as u64;
            progress(have, all);
        }
        file.sync_all().map_err(wrote)?;
    }
    let sha256 = file_sha256(&part)?;
    if sha256 != remote.sha256 {
        *left = fs::remove_file(&part).is_err() && there(&part);
        return Err(Error::invalid(format!(
            "{} is not the file that is expected: its SHA-256 is {sha256}, not {}",
            remote.url, remote.sha256
        )));
    }
    Ok(true)
}
