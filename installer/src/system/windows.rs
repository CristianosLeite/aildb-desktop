//! Windows, for the user and with no administrator: the files under
//! `%LOCALAPPDATA%\Programs\aildb`, that directory in the value
//! `Path` of the user, a shortcut in the Start menu, and the entry by
//! which the settings of Windows list the program and take it away.

use std::io;
use std::path::{Path, PathBuf};

use aildb::error::{Error, Result};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, RegType};
use winreg::types::FromRegValue;
use winreg::{RegKey, RegValue};

use super::{EXECUTABLES, Env, Places, UNINSTALLER, Wanted, executable, path_value};
use crate::manifest::{Entry, Manifest};

/// The key of the variables of the user's environment.
const ENVIRONMENT: &str = "Environment";

/// The key by which Windows lists the program among the installed.
pub const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\aildb";

pub fn places(env: &Env, dir: Option<&Path>) -> Result<Places> {
    let files = match dir {
        Some(dir) => dir.to_path_buf(),
        None => env
            .path("LOCALAPPDATA")
            .ok_or_else(|| {
                Error::Usage("LOCALAPPDATA is not set: name a directory with --dir".to_string())
            })?
            .join("Programs")
            .join("aildb"),
    };
    Ok(Places {
        models: files.join("models"),
        files,
    })
}

/// The commands are found by a directory and not by links, so no
/// other program has their place.
pub fn in_the_way(_: &Env, _: &Places) -> Vec<PathBuf> {
    Vec::new()
}

fn registry(what: &str, e: io::Error) -> Error {
    Error::io(format!("cannot {what} in the registry"), e)
}

/// The value `Path` of the user and its type, which stays what it
/// was; a value that is not there is an empty one that expands.
fn path_value() -> io::Result<(String, RegType)> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(ENVIRONMENT, KEY_READ)?;
    match key.get_raw_value("Path") {
        Ok(raw) => Ok((String::from_reg_value(&raw)?, raw.vtype)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Ok((String::new(), RegType::REG_EXPAND_SZ))
        }
        Err(e) => Err(e),
    }
}

fn set_path_value(text: &str, vtype: RegType) -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(ENVIRONMENT)?;
    let bytes: Vec<u8> = text
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    key.set_raw_value(
        "Path",
        &RegValue {
            bytes: bytes.into(),
            vtype,
        },
    )?;
    changed();
    Ok(())
}

/// The programs that are running are told that the environment of
/// the user changed, so that a terminal opened afterwards has the
/// new `Path`. One that does not answer is not waited for.
fn changed() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };
    let what: Vec<u16> = "Environment".encode_utf16().chain([0]).collect();
    // SAFETY: `what` is a string of UTF-16 that ends with 0 and lives
    // through the call, which reads it and keeps no pointer to it;
    // the result pointer may be null, and no other argument is a
    // pointer.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            what.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            2000,
            std::ptr::null_mut(),
        );
    }
}

/// The bytes that the user can still write on the disk of a
/// directory that is there, or nothing where the system does not
/// say.
pub fn room(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let name: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    // SAFETY: `name` is a string of 16 bits that ends with 0 and
    // lives through the call, which reads it and keeps no pointer to
    // it; `free` is a number of 64 bits that the call writes while
    // it runs; the two other pointers may be null.
    let said = unsafe {
        GetDiskFreeSpaceExW(
            name.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (said != 0).then_some(free)
}

/// `dir` taken out of the value `Path` of the user, which an entry
/// of the manifest asks for.
pub fn undo_path(dir: &Path) -> std::result::Result<(), String> {
    let failed = |e: io::Error| format!("cannot take {} out of Path: {e}", dir.display());
    let (value, vtype) = path_value().map_err(failed)?;
    match path_value::removed(&value, &dir.to_string_lossy()) {
        Some(without) => set_path_value(&without, vtype).map_err(failed),
        None => Ok(()),
    }
}

/// A key of the user taken away with what is under it.
pub fn undo_key(key: &str) -> std::result::Result<(), String> {
    match RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(key) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(format!("cannot remove the key {key} of the registry: {e}"))
        }
        _ => Ok(()),
    }
}

/// A file that cannot be removed because it is the program that is
/// running, which is the uninstaller: it is given a name in the
/// directory of temporary files, where it stays, and its directory
/// can then be removed.
pub fn aside(path: &Path) -> io::Result<()> {
    let to = std::env::temp_dir().join(format!(
        "aildb-installer-{}.removed.exe",
        std::process::id()
    ));
    std::fs::rename(path, to)
}

/// An argument of a command line as Windows reads one.
fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

pub fn integrate(
    env: &Env,
    places: &Places,
    wanted: Wanted,
    manifest: &mut Manifest,
    notes: &mut Vec<String>,
) -> Result<()> {
    let window = places.files.join(executable(EXECUTABLES[0]));
    let uninstaller = places.files.join(executable(UNINSTALLER));
    if wanted.path {
        let dir = places.files.to_string_lossy().into_owned();
        let (value, vtype) = path_value().map_err(|e| registry("read Path", e))?;
        let entry = Entry::Path(places.files.clone());
        if path_value::added(&value, &dir).is_none() && manifest.owned(&entry) {
            // the directory an installation in the same place added
            manifest.add(entry)?;
        } else if let Some(with) = path_value::added(&value, &dir) {
            // the entry first, so that what was written is taken out
            manifest.add(Entry::Path(places.files.clone()))?;
            set_path_value(&with, vtype).map_err(|e| registry("write Path", e))?;
            notes.push(
                "the commands are found by their names in a terminal that is opened from now on"
                    .to_string(),
            );
        }
    }
    if wanted.shortcut {
        match env.path("APPDATA") {
            Some(data) => {
                let menu = data
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs");
                manifest.directory(&menu)?;
                let at = menu.join("aildb.lnk");
                let failed = |e| {
                    Error::io(
                        format!("cannot write the shortcut {}", at.display()),
                        io::Error::other(format!("{e:?}")),
                    )
                };
                let mut link = mslnk::ShellLink::new(&window).map_err(failed)?;
                link.set_name(Some("Index a directory and search it in words".to_string()));
                manifest.claim(&at)?;
                link.create_lnk(&at).map_err(failed)?;
            }
            None => notes.push(
                "APPDATA is not set, so the window has no shortcut in the Start menu".to_string(),
            ),
        }
    }
    // the settings of Windows list the program and start its removal
    if uninstaller.is_file() {
        manifest.add(Entry::Key(UNINSTALL.to_string()))?;
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey_with_flags(UNINSTALL, KEY_WRITE)
            .map_err(|e| registry("write the entry of the installed programs", e))?;
        let text = [
            ("DisplayName", "aildb".to_string()),
            ("DisplayVersion", manifest.version.clone()),
            ("Publisher", "aildb".to_string()),
            ("InstallLocation", places.files.display().to_string()),
            ("DisplayIcon", window.display().to_string()),
            (
                "UninstallString",
                format!("{} --uninstall", quoted(&uninstaller)),
            ),
            (
                "QuietUninstallString",
                format!("{} --uninstall --silent", quoted(&uninstaller)),
            ),
        ];
        for (name, value) in text {
            key.set_value(name, &value)
                .map_err(|e| registry("write the entry of the installed programs", e))?;
        }
        for name in ["NoModify", "NoRepair"] {
            key.set_value(name, &1u32)
                .map_err(|e| registry("write the entry of the installed programs", e))?;
        }
    }
    Ok(())
}
