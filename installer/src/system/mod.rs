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

/// The file of a lock opened, and made if it is not there. On
/// Windows it is opened so that no one takes it away while it is
/// open: who lets a lock go there closes the file first, and then
/// takes it away only if no one else has it.
fn open_lock(path: &Path) -> std::io::Result<File> {
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ and FILE_SHARE_WRITE, without
        // FILE_SHARE_DELETE
        options.share_mode(1 | 2);
    }
    options.open(path)
}

/// Whether the file that was locked is still the one of the name.
/// Where a file that is open can be taken away, whoever held the
/// lock before may have done so between the moment this one was
/// opened and the moment it was locked.
fn named(file: &File, path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (file.metadata(), fs::metadata(path)) {
            (Ok(held), Ok(there)) => held.dev() == there.dev() && held.ino() == there.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (file, path);
        true
    }
}

/// The lock of the directory `files` taken, or the error that
/// another installer has it: nothing waits. Every installation and
/// removal holds it from before it reads the manifest of the
/// directory until after it last writes it.
pub fn lock(files: &Path) -> Result<Lock> {
    let path = lock_path(files)?;
    let failed = |e| Error::io(format!("cannot lock {}", path.display()), e);
    let mut made = Vec::new();
    // more than once only while others let the lock go at this
    // moment
    for _ in 0..64 {
        if let Some(parent) = path.parent() {
            make(parent, &mut made).map_err(failed)?;
        }
        let file = match open_lock(&path) {
            Ok(file) => file,
            // the directory was taken away by who made it
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(failed(e)),
        };
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => break,
            Err(TryLockError::Error(e)) => return Err(failed(e)),
        }
        if !named(&file, &path) {
            continue;
        }
        // the file of a lock has nothing in it: one that has is of
        // someone else, and is neither a lock nor taken away
        if file.metadata().map_err(failed)?.len() != 0 {
            return Err(Error::invalid(format!(
                "{} is there already and is no file of an installation of aildb: nothing was written",
                path.display()
            )));
        }
        return Ok(Lock {
            file: Some(file),
            path,
            made,
            after: Vec::new(),
        });
    }
    // what was made for a lock that was not taken goes
    for dir in made.iter().rev() {
        let _ = fs::remove_dir(dir);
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
    pub fn after(&mut self, dirs: impl IntoIterator<Item = PathBuf>) {
        self.after.extend(dirs);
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
pub fn places(env: &Env, dir: Option<&Path>) -> Result<Places> {
    // a directory that is named from the working directory is the
    // same one for the manifest, the links and the removal, which
    // may be started from another
    match dir {
        Some(dir) => this::places(env, Some(&absolute(dir)?)),
        None => this::places(env, None),
    }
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
