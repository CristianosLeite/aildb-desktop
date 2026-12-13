//! What is another thing on each system: where the programs of a user
//! are kept, how a command is found by its name, and what makes a
//! program appear among the applications. Each system has a file
//! here, and nothing outside this module asks which system it is.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use aildb::error::Result;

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
