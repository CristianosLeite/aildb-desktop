//! What Linux and macOS do alike: links to the commands in
//! `~/.local/bin`, and a line of the profile of the user's shell
//! where that directory is not among those of the commands.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use aildb::error::{Error, Result};

use super::{EXECUTABLES, Env, Places, Wanted};
use crate::manifest::{Entry, Manifest};

/// The line that puts `~/.local/bin` among the directories of the
/// commands, for a shell that reads the profile of the user.
pub const PROFILE_LINE: &str = "export PATH=\"$HOME/.local/bin:$PATH\" # added by aildb-installer";

/// The bytes that a user can still write on the file system of a
/// directory that is there, or nothing where the system does not
/// say.
pub fn room(dir: &Path) -> Option<u64> {
    let disk = rustix::fs::statvfs(dir).ok()?;
    disk.f_bavail.checked_mul(disk.f_frsize)
}

pub fn home(env: &Env) -> Result<PathBuf> {
    env.path("HOME")
        .ok_or_else(|| Error::Usage("HOME is not set: name a directory with --dir".to_string()))
}

/// A link at `link` to `to`. A link to that file that is there
/// already stays: the one of an installation in the same place is
/// this one's now, with the program that the other moved out of its
/// way, and one that someone else made is left to them. Anything
/// else that has the name is given another name if that is asked
/// for, and otherwise left: the line says so. A link that the other
/// installation made and that leads elsewhere, as one that was
/// installed through a link has it by the name of that link, is its
/// link all the same, and is made again.
fn link(link: &Path, to: &Path, wanted: Wanted, manifest: &mut Manifest) -> Result<Option<String>> {
    let entry = Entry::Link(link.to_path_buf());
    match fs::symlink_metadata(link) {
        Ok(m) if m.is_symlink() && fs::read_link(link).ok().as_deref() == Some(to) => {
            if manifest.owned(&entry) {
                // what was moved is moved back after the link is
                // gone, so its entry is before the one of the link
                if let Some(moved) = manifest.moved_by_the_other(link) {
                    manifest.add(moved)?;
                }
                manifest.add(entry)?;
            }
            return Ok(None);
        }
        Ok(m) if m.is_symlink() && manifest.owned(&entry) => {
            if let Some(moved) = manifest.moved_by_the_other(link) {
                manifest.add(moved)?;
            }
            fs::remove_file(link)
                .map_err(|e| Error::io(format!("cannot remove {}", link.display()), e))?;
        }
        Ok(_) if wanted.replace => {
            let mut kept = link.as_os_str().to_os_string();
            kept.push(".before-aildb-installer");
            if fs::symlink_metadata(Path::new(&kept)).is_ok() {
                return Ok(Some(format!(
                    "{} is another program and was left as it is, since {} is there too: {} is not found by its name",
                    link.display(),
                    Path::new(&kept).display(),
                    to.display()
                )));
            }
            manifest.moved(link, Path::new(&kept))?;
        }
        Ok(_) => {
            return Ok(Some(format!(
                "{} is another program and was left as it is: {} is not found by its name",
                link.display(),
                to.display()
            )));
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(Error::io(format!("cannot look at {}", link.display()), e)),
    }
    // the entry first, so that a link that was made is taken away
    manifest.add(entry)?;
    std::os::unix::fs::symlink(to, link)
        .map_err(|e| Error::io(format!("cannot make the link {}", link.display()), e))?;
    Ok(None)
}

pub fn in_the_way(env: &Env, places: &Places) -> Vec<PathBuf> {
    let Ok(home) = home(env) else {
        return Vec::new();
    };
    let bin = home.join(".local").join("bin");
    EXECUTABLES
        .iter()
        .map(|name| (bin.join(name), places.files.join(name)))
        .filter(|(link, to)| {
            fs::symlink_metadata(link).is_ok() && fs::read_link(link).ok().as_ref() != Some(to)
        })
        .map(|(link, _)| link)
        .collect()
}

/// The links to the commands, and the line of the profile where it
/// is needed: `.zprofile` for zsh, which is also the shell where
/// none is named and `zsh` says so, and `.profile` otherwise.
pub fn commands(
    env: &Env,
    places: &Places,
    wanted: Wanted,
    zsh: bool,
    manifest: &mut Manifest,
    notes: &mut Vec<String>,
) -> Result<()> {
    let home = home(env)?;
    let bin = home.join(".local").join("bin");
    manifest.directory(&bin)?;
    for name in EXECUTABLES {
        notes.extend(link(
            &bin.join(name),
            &places.files.join(name),
            wanted,
            manifest,
        )?);
    }
    let found = env
        .var("PATH")
        .is_some_and(|path| std::env::split_paths(path).any(|dir| dir == bin));
    if !found {
        let zsh = match env.path("SHELL") {
            Some(shell) => shell.file_name().is_some_and(|name| name == "zsh"),
            None => zsh,
        };
        let profile = home.join(if zsh { ".zprofile" } else { ".profile" });
        manifest.line(&profile, PROFILE_LINE)?;
        notes.push(format!(
            "{} was not among the directories of the commands: a line of {} adds it from the next login on",
            bin.display(),
            profile.display()
        ));
    }
    Ok(())
}
