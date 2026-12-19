//! What is another thing on each system: where the programs of a user
//! are kept, how a command is found by its name, and what makes a
//! program appear among the applications. Each system has a file
//! here, and nothing outside this module asks which system it is.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use aildb::error::{Error, Result};

use crate::manifest::Manifest;

#[cfg(unix)]
mod unix;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as this;

/// Public for its tests, which a machine of any Unix runs: it writes
/// files and links, and calls nothing of macOS.
#[cfg(unix)]
pub mod macos;
#[cfg(target_os = "macos")]
use macos as this;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as this;

/// Public for its tests: the value `Path` of Windows as text.
pub mod path_value;

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod other;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
use other as this;

/// The variables of the environment that say where things go. A test
/// gives its own, so that it writes into a directory of its own.
#[derive(Clone, Debug, Default)]
pub struct Env(HashMap<String, OsString>);

impl Env {
    /// The variables of this process.
    pub fn process() -> Env {
        Env(std::env::vars_os()
            .filter_map(|(name, value)| Some((name.into_string().ok()?, value)))
            .collect())
    }

    pub fn of<V: AsRef<OsStr>>(pairs: &[(&str, V)]) -> Env {
        Env(pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.as_ref().to_os_string()))
            .collect())
    }

    /// A variable that is set to something.
    pub fn var(&self, name: &str) -> Option<&OsStr> {
        self.0
            .get(name)
            .map(OsString::as_os_str)
            .filter(|v| !v.is_empty())
    }

    pub fn path(&self, name: &str) -> Option<PathBuf> {
        self.var(name).map(PathBuf::from)
    }
}

/// Where an installation is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    /// The directory of the executables, with the manifest.
    pub files: PathBuf,
    /// The directory of the model files that the installer fetches.
    pub models: PathBuf,
}

/// What an installation does beside writing its files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// The commands found by their names.
    pub path: bool,
    /// The window among the applications of the system.
    pub shortcut: bool,
    /// Another program that has the name of a command is given
    /// another name; without it that program stays and the command is
    /// not found by its name.
    pub replace: bool,
}

/// The name of an executable on this system.
pub fn executable(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// A command as a shell would find it by its name: the first file of
/// that name in the directories of `PATH`.
pub fn find(env: &Env, name: &str) -> Option<PathBuf> {
    // on Windows a command is also a script of the command processor,
    // as those that npm installs are
    let names: Vec<String> = if cfg!(windows) {
        ["exe", "cmd", "bat"]
            .iter()
            .map(|extension| format!("{name}.{extension}"))
            .collect()
    } else {
        vec![name.to_string()]
    };
    std::env::split_paths(env.var("PATH")?)
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|file| file.is_file())
}

/// A directory taken out of the directories of the commands of the
/// user, where the system keeps them as a setting: Windows.
pub fn undo_path(dir: &Path) -> std::result::Result<(), String> {
    #[cfg(windows)]
    return windows::undo_path(dir);
    #[cfg(not(windows))]
    Err(format!(
        "{} is taken out of Path only on Windows",
        dir.display()
    ))
}

/// A key of the registry of the user taken away: Windows.
pub fn undo_key(key: &str) -> std::result::Result<(), String> {
    #[cfg(windows)]
    return windows::undo_key(key);
    #[cfg(not(windows))]
    Err(format!("the key {key} is removed only on Windows"))
}

/// A file that could not be removed is put out of the way, where the
/// system lets that be done to a program that is running: Windows.
/// Elsewhere the error stays what it was.
pub fn aside(path: &Path, e: std::io::Error) -> std::io::Result<()> {
    #[cfg(windows)]
    return windows::aside(path).map_err(|_| e);
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(e)
    }
}

/// The lock of whoever installs into a directory or takes its
/// installation away: one at a time. It is a file beside the
/// directory, which the system unlocks when the process ends,
/// however it ends, and which is taken away when the lock is let go.
#[derive(Debug)]
pub struct Lock {
    file: Option<File>,
    path: PathBuf,
    /// The directories above the file that were made for it: the
    /// installation lists them as its own.
    made: Vec<PathBuf>,
    /// Directories to take away, if they are empty, once the file is
    /// gone.
    after: Vec<PathBuf>,
}

/// The file that is the lock of the directory `files`: beside it,
/// and not in it, since the directory is made and taken away under
/// the lock.
pub fn lock_path(files: &Path) -> Result<PathBuf> {
    let named = files.parent().zip(files.file_name());
    let (parent, name) = named.ok_or_else(|| {
        Error::Usage(format!(
            "{} is no directory to install into",
            files.display()
        ))
    })?;
    let mut lock = OsString::from(".");
    lock.push(name);
    lock.push(".lock");
    Ok(parent.join(lock))
}

/// The directory made, with those above it that are missing; the
/// ones that were made are added to `made`, the highest first.
fn make(dir: &Path, made: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    if let Some(parent) = dir.parent() {
        make(parent, made)?;
    }
    match fs::create_dir(dir) {
        Ok(()) => {
            made.push(dir.to_path_buf());
            Ok(())
        }
        // another installer made it at this moment
        Err(e) if e.kind() == ErrorKind::AlreadyExists && dir.is_dir() => Ok(()),
        Err(e) => Err(e),
    }
}

/// What the file of a lock has in it, by which one that an installer
/// left when it was ended is known from a file of someone else.
/// Public for its tests.
pub const LOCK: &[u8] = b"the lock of an installer of aildb\n";

fn lock_options() -> fs::OpenOptions {
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true);
    // on Windows it is opened so that no one takes it away while it
    // is open: who lets a lock go there closes the file first, and
    // then takes it away only if no one else has it
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ and FILE_SHARE_WRITE, without
        // FILE_SHARE_DELETE
        options.share_mode(1 | 2);
    }
    options
}

/// Whether the file that was locked is the one of the name, and the
/// name is of a file and of no link. Where a file that is open can
/// be taken away, whoever held the lock before may have done so
/// between the moment this one was opened and the moment it was
/// locked, and anything may have the name by then.
fn named(file: &File, path: &Path) -> bool {
    let Ok(there) = fs::symlink_metadata(path) else {
        return false;
    };
    if !there.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        file.metadata()
            .is_ok_and(|held| held.dev() == there.dev() && held.ino() == there.ino())
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        true
    }
}

/// The file of a lock made at `path`, whole: its words are written
/// to a file of another name, which nothing had, and that file is
/// then given the name `path` as well, which the system does only
/// if nothing has it and without following a link. So the name is
/// never that of a file without its words, whenever the installer is
/// ended and whatever fails; a failure leaves nothing. `Ok(false)`
/// says that something has the name already.
///
/// A file system that gives a file no second name has no lock, and
/// nothing is installed there: it is an error, which leaves nothing.
fn publish(path: &Path) -> std::io::Result<bool> {
    use std::io::Write;
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(format!(".{}", std::process::id()));
    for n in 0u32.. {
        let mut name = name.clone();
        name.push(format!("-{n}.tmp"));
        let beside = path.with_file_name(name);
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&beside)
        {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let written = file.write_all(LOCK).and_then(|()| file.flush());
        drop(file);
        let named = match written {
            Ok(()) => fs::hard_link(&beside, path),
            Err(e) => {
                let _ = fs::remove_file(&beside);
                return Err(e);
            }
        };
        let _ = fs::remove_file(&beside);
        return match named {
            Ok(()) => Ok(true),
            // the name is taken, however the system said it
            Err(_) if fs::symlink_metadata(path).is_ok() => Ok(false),
            // no second name is given here: the file is not made
            // under the name and then written, since an installer
            // that is ended between the two would leave one that
            // is no lock and that nothing may take away
            Err(e) => Err(std::io::Error::new(
                e.kind(),
                format!("the file system gives a file no second name, which the lock needs: {e}"),
            )),
        };
    }
    Err(std::io::Error::other("no name is free"))
}

/// The lock of the directory `files` taken, or the error that
/// another installer has it: nothing waits. Every installation and
/// removal holds it from before it reads the manifest of the
/// directory until after it last writes it.
///
/// The file is made under a name that nothing has, with its words in
/// it from the moment it has the name. One that is there is a lock
/// only if it is a file with those words, which an installer that
/// was ended left; anything else of that name, a link among them, is
/// someone else's: it is not followed, not written and not taken
/// away, and nothing is installed. A lock that is not taken, for
/// whatever reason, leaves nothing that was made for it.
pub fn lock(files: &Path) -> Result<Lock> {
    let path = lock_path(files)?;
    let mut made = Vec::new();
    match locked(files, &path, &mut made) {
        Ok(file) => Ok(Lock {
            file: Some(file),
            path,
            made,
            after: Vec::new(),
        }),
        Err(e) => {
            for dir in made.iter().rev() {
                let _ = fs::remove_dir(dir);
            }
            Err(e)
        }
    }
}

fn locked(files: &Path, path: &Path, made: &mut Vec<PathBuf>) -> Result<File> {
    use std::io::Read;
    let failed = |e| Error::io(format!("cannot lock {}", path.display()), e);
    let foreign = || {
        Error::invalid(format!(
            "{} is there already and is no file of an installation of aildb: nothing was written",
            path.display()
        ))
    };
    // more than once only while others take the lock or let it go
    // at this moment
    for _ in 0..64 {
        if let Some(parent) = path.parent() {
            make(parent, made).map_err(failed)?;
        }
        match fs::symlink_metadata(path) {
            Ok(there) if there.is_file() => {}
            Ok(_) => return Err(foreign()),
            Err(e) if e.kind() == ErrorKind::NotFound => match publish(path) {
                // made, or made by another at this moment
                Ok(_) => {}
                // the directory was taken away by who made it
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(failed(e)),
            },
            Err(e) => return Err(failed(e)),
        }
        let file = match lock_options().open(path) {
            Ok(file) => file,
            // it went at this moment
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(failed(e)),
        };
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => break,
            Err(TryLockError::Error(e)) => return Err(failed(e)),
        }
        if !named(&file, path) {
            continue;
        }
        // no more of it than tells it from a lock
        let mut has = Vec::new();
        (&file)
            .take(LOCK.len() as u64 + 1)
            .read_to_end(&mut has)
            .map_err(failed)?;
        if has != LOCK {
            return Err(foreign());
        }
        return Ok(file);
    }
    Err(Error::Busy(format!(
        "another installer of aildb is at work in {}: {} is locked",
        files.display(),
        path.display()
    )))
}

impl Lock {
    /// The directories that were made for the file of the lock.
    pub fn made(&self) -> &[PathBuf] {
        &self.made
    }

    /// Directories that are taken away, if they are empty, when the
    /// lock is let go, in this order: those that an installation
    /// listed and that only the file of the lock kept there.
    ///
    /// Only a directory that the file of the lock is in is taken:
    /// every other one was taken away with the entries, where it
    /// could be, and what is left of them is not touched again.
    pub fn after(&mut self, dirs: impl IntoIterator<Item = PathBuf>) {
        let above = dirs.into_iter().filter(|dir| self.path.starts_with(dir));
        self.after.extend(above);
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // the name goes while the file is still locked, so that no
        // one locks a file that is about to go; on Windows a file
        // that is open is not taken away, and the order is the other
        #[cfg(not(windows))]
        let _ = fs::remove_file(&self.path);
        drop(self.file.take());
        #[cfg(windows)]
        let _ = fs::remove_file(&self.path);
        for dir in self.after.iter().chain(self.made.iter().rev()) {
            let _ = fs::remove_dir(dir);
        }
    }
}

/// The executables that every payload has.
pub const EXECUTABLES: [&str; 2] = ["aildb-desktop", "aildb"];

/// The name of the installer where it is kept as the uninstaller.
pub const UNINSTALLER: &str = "aildb-installer";

/// Where an installation goes: `dir` if one is given, and otherwise
/// where the system keeps the programs of a user.
///
/// The directory of the files is named as the system itself names
/// it, with every link on the way followed: whatever name it was
/// given by, it has one lock, one manifest and one set of paths in
/// that manifest.
pub fn places(env: &Env, dir: Option<&Path>) -> Result<Places> {
    // a directory that is named from the working directory is the
    // same one for the manifest, the links and the removal, which
    // may be started from another
    let mut places = match dir {
        Some(dir) => this::places(env, Some(&absolute(dir)?))?,
        None => this::places(env, None)?,
    };
    let files = resolved(&places.files)?;
    places.models = match places.models.strip_prefix(&places.files) {
        Ok(below) => files.join(below),
        Err(_) => resolved(&places.models)?,
    };
    places.files = files;
    Ok(places)
}

/// A path with every link on its way followed, as far as it is
/// there: what is not there yet keeps its names, below what is.
pub fn resolved(path: &Path) -> Result<PathBuf> {
    let path = absolute(path)?;
    let mut below = Vec::new();
    let mut there = path.as_path();
    loop {
        if let Ok(real) = fs::canonicalize(there) {
            let mut real = plain(real);
            real.extend(below.iter().rev());
            return Ok(real);
        }
        match (there.parent(), there.file_name()) {
            (Some(parent), Some(name)) => {
                below.push(name);
                there = parent;
            }
            // nothing of it is there, or it has a name that is none
            _ => return Ok(path),
        }
    }
}

/// On Windows a path that the system resolved begins with `\\?\`,
/// which the programs that read `Path` and a shortcut do not all
/// take: it is written as a person writes it.
fn plain(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    if let Some(rest) = path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        if let Some(share) = rest.strip_prefix(r"UNC\") {
            return PathBuf::from(format!(r"\\{share}"));
        }
        if rest.as_bytes().get(1) == Some(&b':') {
            return PathBuf::from(rest);
        }
    }
    path
}

/// A path from the root, with the working directory before it if it
/// has none; no link is followed and nothing needs to be there.
pub fn absolute(path: &Path) -> Result<PathBuf> {
    std::path::absolute(path).map_err(|e| {
        aildb::error::Error::io(format!("cannot name {} from the root", path.display()), e)
    })
}

/// The file of the settings of the window, `aildb/gui.json` in the
/// directory of the user's configuration, as `docs/desktop.md` has
/// it; nothing where no such directory is known.
pub fn settings(env: &Env) -> Option<PathBuf> {
    let base = if cfg!(windows) {
        env.path("APPDATA")
    } else if cfg!(target_os = "macos") {
        env.path("HOME")
            .map(|home| home.join("Library").join("Application Support"))
    } else {
        env.path("XDG_CONFIG_HOME")
            .or_else(|| env.path("HOME").map(|home| home.join(".config")))
    };
    base.map(|base| base.join("aildb").join("gui.json"))
}

/// The directory in which the installer keeps what it fetches
/// before it installs, the payload of CUDA: one of its own among the
/// caches of the user, which no other program writes in; nothing
/// where no such directory is known.
pub fn cache(env: &Env) -> Option<PathBuf> {
    let base = if cfg!(windows) {
        env.path("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        env.path("HOME")
            .map(|home| home.join("Library").join("Caches"))
    } else {
        env.path("XDG_CACHE_HOME")
            .or_else(|| env.path("HOME").map(|home| home.join(".cache")))
    };
    base.map(|base| base.join("aildb-installer"))
}

/// A directory made, with those above it, that only the user reads
/// and writes where the system has such a thing for a directory: on
/// Windows it is as the directory it is made in, which is the user's.
/// One that is there stays as it is.
pub fn private_directory(dir: &Path) -> std::io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    if let Some(above) = dir.parent() {
        fs::create_dir_all(above)?;
    }
    let mut builder = fs::DirBuilder::new();
    only_the_user(&mut builder);
    match builder.create(dir) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => Err(e),
        _ => Ok(()),
    }
}

#[cfg(unix)]
fn only_the_user(builder: &mut fs::DirBuilder) {
    use std::os::unix::fs::DirBuilderExt;
    builder.mode(0o700);
}

#[cfg(not(unix))]
fn only_the_user(_: &mut fs::DirBuilder) {}

/// The bytes that the user can still write where `dir` is, or will
/// be: on the file system of the nearest directory above it that is
/// there. Nothing where the system does not say, or is not known.
pub fn room(dir: &Path) -> Option<u64> {
    let mut at = dir;
    while !at.is_dir() {
        at = at.parent()?;
    }
    this_room(at)
}

#[cfg(unix)]
fn this_room(dir: &Path) -> Option<u64> {
    unix::room(dir)
}

#[cfg(windows)]
fn this_room(dir: &Path) -> Option<u64> {
    windows::room(dir)
}

#[cfg(not(any(unix, windows)))]
fn this_room(_: &Path) -> Option<u64> {
    None
}

/// What makes the window of the installer have an icon while it is
/// open, taken away when this is let go of. On Linux a shell shows a
/// window with the icon of the desktop entry of its name, and the
/// installer has none before it installs: an entry and its icon are
/// written for the time of the window (`aildb-installer.desktop`,
/// which is among no applications). An installer that is killed
/// leaves the two, which the next one writes again and takes away.
/// On the other systems the icon is of the executable, and this is
/// nothing.
#[derive(Debug, Default)]
pub struct Shown(Vec<PathBuf>);

impl Shown {
    /// The files that were written, for a test.
    pub fn files(&self) -> &[PathBuf] {
        &self.0
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        for file in &self.0 {
            let _ = fs::remove_file(file);
        }
    }
}

/// The name the window of the installer gives of itself to the
/// desktop of Linux, the name of the entry of `shown`.
pub const INSTALLER_ID: &str = "aildb-installer";

pub fn shown(env: &Env) -> Shown {
    #[cfg(target_os = "linux")]
    return Shown(linux::shown(env));
    #[cfg(not(target_os = "linux"))]
    {
        let _ = env;
        Shown::default()
    }
}

/// The programs that have the name of a command where the installer
/// would put it, and are not of an installation in these places.
pub fn in_the_way(env: &Env, places: &Places) -> Vec<PathBuf> {
    this::in_the_way(env, places)
}

/// The links, lines and files that make the installed executables
/// found, each an entry of the manifest. `notes` gets a line for what
/// a person should know of it.
pub fn integrate(
    env: &Env,
    places: &Places,
    wanted: Wanted,
    manifest: &mut Manifest,
    notes: &mut Vec<String>,
) -> Result<()> {
    this::integrate(env, places, wanted, manifest, notes)
}
