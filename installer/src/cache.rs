//! The payload of CUDA from when its fetch begins until it is
//! installed. It is too large to carry, so the installer fetches it
//! before it installs anything, and keeps it in a directory of its
//! own, which no other program writes in: under a name in the
//! directory of temporary files, which every program of the machine
//! writes in, a file that was there was gone on with, or written
//! over, whoever had put it there.
//!
//! The directory has three names for a payload, each with the first
//! characters of the SHA-256 of its archive: the archive, once it is
//! whole; its part, while it is fetched; and a record, which says
//! the sum of the archive that the part is of and what the part is
//! known by, as the manifest of an installation says it of the part
//! of a model. A part is gone on with only where the record says
//! that it is the one that was left. An archive that is there is
//! used only once it was read to its end and has the sum that is
//! expected. What is under one of the names and is neither is
//! someone's: it stays as it is, and an error names it. The archive
//! takes its name only where nothing has it.
//!
//! A fourth name is the lock of the payload, a file with no byte
//! that an installer holds locked by the system from before it reads
//! the record until the archive is needed no more: while it is
//! locked, the three other names are of an installer that is at
//! work, and nothing else fetches under them or takes them away. The
//! system gives the lock up when the process ends, however it ends,
//! so what an installer that was ended left is nobody's again.
//!
//! An installation that was made takes the archive and the record
//! away, and the directory where nothing is left in it. A fetch that
//! was stopped, or an installation that failed, leaves what came for
//! the next time.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use aildb::embed::file_sha256;
use aildb::error::{Error, Result};
use serde_json::{Value as Json, json};

use crate::fetch::{self, Remote};
use crate::manifest::Left;
use crate::system::{self, Env};

/// The names of a payload in the directory of the installer.
struct Names {
    dir: PathBuf,
    archive: PathBuf,
    part: PathBuf,
    record: PathBuf,
    lock: PathBuf,
}

fn names(env: &Env, remote: &Remote) -> Result<Names> {
    let dir = system::cache(env).ok_or_else(|| {
        Error::Usage(
            "the directory of the user is not known, so the variant of CUDA has no place to be fetched to: name its file"
                .to_string(),
        )
    })?;
    Ok(names_in(dir, &remote.sha256))
}

/// The names of the payload whose archive has this sum, in `dir`.
fn names_in(dir: PathBuf, sha256: &str) -> Names {
    let short = sha256.get(..12).unwrap_or(sha256);
    let archive = dir.join(format!("cuda-{short}.tar.gz"));
    Names {
        part: fetch::part(&archive),
        record: dir.join(format!("cuda-{short}.json")),
        lock: dir.join(format!("cuda-{short}.lock")),
        archive,
        dir,
    }
}

/// Where the archive of a payload is once it is fetched.
pub fn place(env: &Env, remote: &Remote) -> Result<PathBuf> {
    Ok(names(env, remote)?.archive)
}

/// The lock of a payload while this process holds it. When it is
/// given up its file is taken away first, while it is still locked,
/// so that no name is left in the directory.
#[derive(Debug)]
struct Held {
    file: fs::File,
    path: PathBuf,
}

impl Drop for Held {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = self.file.unlock();
    }
}

/// The lock of a payload taken, or nothing where an installer that
/// is at work has it: nothing waits. The file is made where it is
/// missing, in a directory that is there. A lock is held only while
/// its name is still the one of the file that was locked: one who
/// held it takes the file away as it gives the lock up, and a file
/// that was opened before that is no lock any more. A link under the
/// name is someone's and is not followed.
fn hold(path: &Path) -> std::io::Result<Option<Held>> {
    // as often as someone gives the lock up between the file being
    // opened and locked, which is seldom twice
    for _ in 0..16 {
        if fs::symlink_metadata(path).is_ok_and(|file| !file.is_file()) {
            return Err(std::io::Error::other(
                "it is no file that this installer made",
            ));
        }
        let file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => return Ok(None),
            Err(fs::TryLockError::Error(e)) => return Err(e),
        }
        let locked = same_file::Handle::from_file(file.try_clone()?)?;
        if same_file::Handle::from_path(path).is_ok_and(|named| named == locked) {
            return Ok(Some(Held {
                file,
                path: path.to_path_buf(),
            }));
        }
    }
    Ok(None)
}

/// What is said where an installer that is at work has the lock.
fn busy(names: &Names) -> Error {
    Error::invalid(format!(
        "another installer is fetching the variant of CUDA into {}: it is left to it, and the variant is fetched here once that one has ended",
        names.dir.display()
    ))
}

/// Whether a text is a SHA-256 as the installer writes one.
fn is_sum(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// What the bytes of a record say, where they are a record as this
/// installer writes one and nothing else: the sum of the archive,
/// and its part. A file with other members, or with a member of
/// another kind, is no record of the installer.
fn said_by(bytes: &[u8]) -> Option<(String, Option<Left>)> {
    let all: Json = serde_json::from_slice(bytes).ok()?;
    let all = all.as_object().filter(|all| all.len() == 2)?;
    let sum = all.get("sha256")?.as_str().filter(|sum| is_sum(sum))?;
    let left = match all.get("part")? {
        Json::Null => None,
        part => {
            let part = part.as_object().filter(|part| part.len() == 3)?;
            Some(Left {
                bytes: part.get("bytes")?.as_u64()?,
                sha256: part
                    .get("sha256")?
                    .as_str()
                    .filter(|sum| is_sum(sum))?
                    .to_string(),
                whole: part.get("whole")?.as_bool()?,
            })
        }
    };
    Some((sum.to_string(), left))
}

/// The record of a payload, as this installer last read or wrote
/// it. It is written only where no file has its name, or where the
/// file under its name is still, byte for byte, the record that was
/// read or written last: what is there otherwise is someone's.
struct Record<'a> {
    path: &'a Path,
    remote: &'a Remote,
    /// Its bytes, or none while no file has its name.
    bytes: Option<Vec<u8>>,
}

impl<'a> Record<'a> {
    /// The record that is there, and the part it says, where it is
    /// one of this installer for the archive that is fetched, by the
    /// whole of its sum, or where nothing has its name. A file that
    /// cannot be read, that is no record, or that is the record of
    /// an archive with another sum whose first characters are the
    /// same is someone's: an error that names it, and it stays.
    fn open(path: &'a Path, remote: &'a Remote) -> Result<(Record<'a>, Option<Left>)> {
        if !there(path) {
            let none = Record {
                path,
                remote,
                bytes: None,
            };
            return Ok((none, None));
        }
        let bytes = fs::read(path).ok();
        match bytes.as_deref().and_then(said_by) {
            Some((sum, left)) if sum == remote.sha256 => Ok((
                Record {
                    path,
                    remote,
                    bytes,
                },
                left,
            )),
            _ => Err(someone(path, "the record of the payload that is fetched")),
        }
    }

    /// The record written: that the part is `left`, or that there is
    /// none.
    fn write(&mut self, left: Option<&Left>) -> Result<()> {
        let part = match left {
            Some(left) => json!({"bytes": left.bytes, "sha256": left.sha256, "whole": left.whole}),
            None => Json::Null,
        };
        let all = json!({"sha256": self.remote.sha256, "part": part});
        let new = format!("{all:#}\n").into_bytes();
        let wrote = |e| Error::io(format!("cannot write {}", self.path.display()), e);
        match &self.bytes {
            // made, and only where nothing has its name
            None => {
                let made = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(self.path);
                let mut file = match made {
                    Ok(file) => file,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        return Err(someone(self.path, "the record of this installer"));
                    }
                    Err(e) => return Err(wrote(e)),
                };
                file.write_all(&new)
                    .and_then(|()| file.sync_all())
                    .map_err(wrote)?;
            }
            // written again while it is the one that was written
            Some(was) => {
                if fs::read(self.path).ok().as_ref() != Some(was) {
                    return Err(someone(self.path, "the record that this installer wrote"));
                }
                crate::manifest::replace(self.path, &new).map_err(wrote)?;
            }
        }
        self.bytes = Some(new);
        Ok(())
    }
}

/// Whether the file under the name of the part is the part that a
/// fetch left, as its record says: the whole of what was left, by
/// its length and its sum, or, where the installer was ended while
/// it fetched, a file that begins with what the part began with; or
/// a file with no byte, which nothing is lost with.
fn left(part: &Path, said: Option<&Left>) -> bool {
    let Ok(file) = fs::symlink_metadata(part) else {
        return false;
    };
    if !file.is_file() {
        return false;
    }
    if file.len() == 0 {
        return true;
    }
    let begins = |left: &Left| {
        matches!(
            fetch::sha256_of_start(part, left.bytes),
            Ok(Some(now)) if now == left.sha256
        )
    };
    match said {
        Some(left) if left.whole => file.len() == left.bytes && begins(left),
        Some(left) => left.bytes > 0 && begins(left),
        None => false,
    }
}

fn there(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn someone(path: &Path, what: &str) -> Error {
    Error::invalid(format!(
        "{} is there already and is not {what}: it was left as it is. Move it away, and the variant of CUDA is fetched",
        path.display()
    ))
}

/// The archive of a payload that is whole, with what it and its
/// record are known by until the payload is installed: the file
/// that was read for its sum, which is held open so that no other
/// file is taken for it, and its length; and the bytes of the
/// record. What has one of the two names by then and is another
/// file is someone's. It has the lock of the payload, so that the
/// archive is not taken away while it is installed from.
#[derive(Debug)]
pub struct Whole {
    pub archive: PathBuf,
    file: Option<same_file::Handle>,
    bytes: u64,
    record: Option<Vec<u8>>,
    lock: Option<Held>,
}

impl Whole {
    fn of(
        archive: PathBuf,
        file: Option<same_file::Handle>,
        record: Option<Vec<u8>>,
        lock: Held,
    ) -> Whole {
        Whole {
            bytes: fs::metadata(&archive).map_or(0, |file| file.len()),
            archive,
            file,
            record,
            lock: Some(lock),
        }
    }

    /// Whether the name of the archive is still the one of the file
    /// that was read: no link, the same file, of the same length.
    fn named(&self) -> bool {
        let now = fs::symlink_metadata(&self.archive);
        let same = match (&self.file, same_file::Handle::from_path(&self.archive)) {
            (Some(was), Ok(now)) => *was == now,
            _ => false,
        };
        same && now.is_ok_and(|now| now.is_file() && now.len() == self.bytes)
    }
}

/// The archive of the payload fetched, or found there with its sum,
/// or nothing when `stop` ended the fetch, and what came stays for
/// the next time. `progress` is as that of a fetch. The lock of the
/// payload is held from before the record is read, and an installer
/// that finds it held fetches nothing and changes nothing.
pub fn fetched(
    env: &Env,
    remote: &Remote,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Option<Whole>> {
    let names = names(env, remote)?;
    system::private_directory(&names.dir)
        .map_err(|e| Error::io(format!("cannot make {}", names.dir.display()), e))?;
    // a name that leads elsewhere is someone's, the directory too
    for path in [
        &names.dir,
        &names.archive,
        &names.part,
        &names.record,
        &names.lock,
    ] {
        if fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink()) {
            return Err(someone(path, "a file of this installer"));
        }
    }
    let lock = hold(&names.lock)
        .map_err(|e| Error::io(format!("cannot lock {}", names.lock.display()), e))?
        .ok_or_else(|| busy(&names))?;
    // the record is of this archive, or nothing has its name: one
    // that is someone's is in the way of the one that is written
    let (mut record, said) = Record::open(&names.record, remote)?;
    if there(&names.archive) {
        // used only as the archive that is expected, read to its
        // end, and while its name is the one of the file that was
        // read
        let file = same_file::Handle::from_path(&names.archive).ok();
        let is_it = names.archive.is_file() && file_sha256(&names.archive)? == remote.sha256;
        let whole = Whole::of(names.archive, file, record.bytes, lock);
        return match is_it && whole.named() {
            true => Ok(Some(whole)),
            false => Err(someone(&whole.archive, "the payload that is fetched")),
        };
    }
    let own = there(&names.part);
    if own && !left(&names.part, said.as_ref()) {
        return Err(someone(
            &names.part,
            "the part of a fetch that this installer left",
        ));
    }
    // nothing is asked of the server where the disk has no room for
    // what is still to come
    let have = fs::metadata(&names.part).map_or(0, |part| part.len());
    fetch::room_for(
        remote.bytes.saturating_sub(have),
        system::room(&names.dir),
        &names.dir,
    )?;
    // from its first byte the part has more than was left: what the
    // record knew as the whole part is what the part begins with
    let begins = said.filter(|_| own).map(|left| Left {
        whole: false,
        ..left
    });
    record.write(begins.as_ref())?;
    let how = fetch::How {
        own,
        part: Some(&names.part),
    };
    let mut marked = Ok(());
    let tried = fetch::tried_marking(
        remote,
        &names.archive,
        how,
        stop,
        progress,
        &mut |bytes, sum| {
            let begins = Left {
                bytes,
                sha256: sum.to_string(),
                whole: false,
            };
            let wrote = record.write(Some(&begins));
            if marked.is_ok() {
                marked = wrote;
            }
        },
    );
    // the whole of what is left, or that nothing is
    let whole = match tried.part {
        true => match (fs::metadata(&names.part), file_sha256(&names.part)) {
            (Ok(file), Ok(sum)) => Some(Left {
                bytes: file.len(),
                sha256: sum,
                whole: true,
            }),
            _ => None,
        },
        false => None,
    };
    if tried.part == whole.is_some() {
        record.write(whole.as_ref())?;
    }
    marked?;
    if !tried.ended? {
        return Ok(None);
    }
    // the file that the fetch read for its sum and gave this name
    let file = same_file::Handle::from_path(&names.archive).ok();
    Ok(Some(Whole::of(names.archive, file, record.bytes, lock)))
}

/// The archive and its record taken away once the payload is
/// installed, and the directory where nothing is left in it. Each
/// goes only while it is the file that `whole` knows: the archive
/// while its name is the one of the file that was read, and the
/// record while its bytes are the ones that were written last. One
/// that is another file by now was put there by someone since: it
/// stays, and a line names it. A part is left: there is none after
/// a fetch that came to its end, and one that is there is not of
/// this fetch.
pub fn installed(env: &Env, mut whole: Whole) -> Vec<String> {
    let mut left = Vec::new();
    let mut another = |path: &Path| {
        left.push(format!(
            "{} is not the file that this installer fetched or wrote any more: it was left as it is",
            path.display()
        ));
    };
    if there(&whole.archive) {
        match whole.named() {
            true => drop(fs::remove_file(&whole.archive)),
            false => another(&whole.archive),
        }
    }
    let record = whole
        .archive
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(".tar.gz"))
        .map(|name| whole.archive.with_file_name(format!("{name}.json")));
    if let Some(record) = record.filter(|record| there(record)) {
        let same = whole.record.is_some() && fs::read(&record).ok() == whole.record;
        match same {
            true => drop(fs::remove_file(&record)),
            false => another(&record),
        }
    }
    // the lock goes before the directory, which is taken away only
    // where nothing is in it
    drop(whole.lock.take());
    if let Some(dir) = system::cache(env) {
        let _ = fs::remove_dir(dir);
    }
    left
}

/// The part of this payload that a fetch left and that is there,
/// with its bytes, where it has any: the part that its record says,
/// which the next fetch goes on from. A file of someone under the
/// name of the part is none, and so is the part of an installer
/// that is at work, which is not left yet.
pub fn kept(env: &Env, remote: &Remote) -> Option<(PathBuf, u64)> {
    let names = names(env, remote).ok()?;
    if !there(&names.record) {
        return None;
    }
    let _lock = hold(&names.lock).ok()??;
    let (sum, said) = said_by(&fs::read(&names.record).ok()?)?;
    if sum != remote.sha256 || !left(&names.part, said.as_ref()) {
        return None;
    }
    let bytes = fs::metadata(&names.part).ok()?.len();
    (bytes > 0).then_some((names.part, bytes))
}

/// What fetches of a payload left in the directory of the installer
/// taken away, where it is the installer's by what is in it: a
/// record as the installer writes one, under the name that its sum
/// gives; the part that the record says was left; and an archive
/// that has the sum of the record, read to its end. Every other
/// file stays: one that is no record, a part that no record says or
/// that is another file, an archive with another sum. A line says
/// what was taken away, with its bytes, and what was left and why.
/// The directory goes where nothing is left in it.
///
/// Each record is read and its files are taken away under the lock
/// of its payload. Where an installer that is at work holds it,
/// nothing of that payload is read or touched, and a line says so:
/// the part it writes is not one that a fetch left. A lock that
/// nothing holds, as an installer that was ended leaves one, goes.
pub fn clean(env: &Env) -> Vec<String> {
    let mut lines = Vec::new();
    let Some(dir) = system::cache(env) else {
        return lines;
    };
    if fs::symlink_metadata(&dir).is_ok_and(|dir| dir.is_symlink()) {
        return vec![format!(
            "left {}: it is a link, and no directory of this installer",
            dir.display()
        )];
    }
    let Ok(entries) = fs::read_dir(&dir) else {
        return lines;
    };
    let mut all: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    all.sort();
    // the records first, each with the files that it says
    let mut seen: Vec<PathBuf> = Vec::new();
    let removed = |path: &Path, lines: &mut Vec<String>| {
        let bytes = fs::metadata(path).map_or(0, |file| file.len());
        match fs::remove_file(path) {
            Ok(()) => lines.push(format!("removed {}, {bytes} bytes", path.display())),
            Err(e) => lines.push(format!("left {}: {e}", path.display())),
        }
    };
    for record in all
        .iter()
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
    {
        let link = fs::symlink_metadata(record).is_ok_and(|file| !file.is_file());
        let said = fs::read(record).ok().filter(|_| !link);
        let Some((sum, _)) = said.as_deref().and_then(said_by) else {
            continue;
        };
        let names = names_in(dir.clone(), &sum);
        if names.record != *record {
            continue;
        }
        seen.push(record.clone());
        seen.push(names.lock.clone());
        let _lock = match hold(&names.lock) {
            Ok(Some(lock)) => lock,
            Ok(None) => {
                seen.extend([names.part.clone(), names.archive.clone()]);
                lines.push(format!(
                    "left {}: an installer is fetching it, and it is taken away once that one has ended",
                    names.part.display()
                ));
                continue;
            }
            Err(e) => {
                seen.extend([names.part.clone(), names.archive.clone()]);
                lines.push(format!("left {}: {e}", names.lock.display()));
                continue;
            }
        };
        // the record as it is under the lock: an installer may have
        // written it, or taken it away, since it was read
        let said = fs::read(record).ok();
        let Some((_, part)) = said
            .as_deref()
            .and_then(said_by)
            .filter(|(now, _)| *now == sum)
        else {
            continue;
        };
        if there(&names.part) {
            seen.push(names.part.clone());
            match left(&names.part, part.as_ref()) {
                true => removed(&names.part, &mut lines),
                false => lines.push(format!(
                    "left {}: it is not the part of a fetch that this installer left",
                    names.part.display()
                )),
            }
        }
        if there(&names.archive) {
            seen.push(names.archive.clone());
            let is_it = names.archive.is_file()
                && !fs::symlink_metadata(&names.archive).is_ok_and(|file| file.is_symlink())
                && file_sha256(&names.archive).is_ok_and(|now| now == sum);
            match is_it {
                true => removed(&names.archive, &mut lines),
                false => lines.push(format!(
                    "left {}: it is not the payload that its record says",
                    names.archive.display()
                )),
            }
        }
        removed(record, &mut lines);
    }
    for path in all.iter().filter(|path| !seen.contains(path)) {
        // the lock of a payload that has no record: one that nothing
        // holds, with no byte, was left by an installer that was
        // ended before it wrote one
        let lock = path.extension().is_some_and(|e| e == "lock")
            && fs::symlink_metadata(path).is_ok_and(|file| file.is_file() && file.len() == 0);
        if lock {
            match hold(path) {
                Ok(Some(_)) => {}
                Ok(None) => lines.push(format!(
                    "left {}: an installer is at work with it",
                    path.display()
                )),
                Err(e) => lines.push(format!("left {}: {e}", path.display())),
            }
            continue;
        }
        lines.push(format!(
            "left {}: nothing says that it is a file of this installer",
            path.display()
        ));
    }
    let _ = fs::remove_dir(&dir);
    lines
}
