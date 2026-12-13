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

pub fn home(env: &Env) -> Result<PathBuf> {
    env.path("HOME")
        .ok_or_else(|| Error::Usage("HOME is not set: name a directory with --dir".to_string()))
}

/// A link at `link` to `to`. What has the name already is replaced if
/// it is a link to that file, given another name if that is asked
/// for, and otherwise left: the line says so.
fn link(link: &Path, to: &Path, wanted: Wanted, manifest: &mut Manifest) -> Result<Option<String>> {
    match fs::symlink_metadata(link) {
        Ok(m) if m.is_symlink() && fs::read_link(link).ok().as_deref() == Some(to) => {
            // the link of an installation in the same place: it
            // stays, and is this one's
            let entry = Entry::Link(link.to_path_buf());
            if !manifest.entries.contains(&entry) {
                manifest.entries.push(entry);
            }
            return Ok(None);
        }
        Ok(_) if wanted.replace => {
            let mut kept = link.as_os_str().to_os_string();
            kept.push(".before-aildb-installer");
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
    manifest.entries.push(Entry::Link(link.to_path_buf()));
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
