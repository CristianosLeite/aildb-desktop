//! A file fetched from a server, to a file beside its place that
//! takes its name once it is whole and its SHA-256 is the one that is
//! expected. A fetch that was interrupted goes on from where it was.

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
    if to.is_file() && file_sha256(to)? == remote.sha256 {
        return Ok(true);
    }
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
        let _ = fs::remove_file(&part);
        return Err(Error::invalid(format!(
            "{} is not the file that is expected: its SHA-256 is {sha256}, not {}",
            remote.url, remote.sha256
        )));
    }
    fs::rename(&part, to).map_err(|e| Error::io(format!("cannot write {}", to.display()), e))?;
    Ok(true)
}
