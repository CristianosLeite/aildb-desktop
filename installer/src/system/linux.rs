//! Linux, by the directories of XDG: the files under
//! `$XDG_DATA_HOME/aildb`, links to the commands in `~/.local/bin`,
//! and a desktop entry with its icon.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use aildb::error::{Error, Result};

use super::{EXECUTABLES, Env, Places, UNINSTALLER, Wanted};
use crate::manifest::{Entry, Manifest};

const ICON: &[u8] = include_bytes!("../../assets/aildb.svg");

/// The line that puts `~/.local/bin` among the directories of the
/// commands, for a shell that reads the profile of the user.
pub const PROFILE_LINE: &str = "export PATH=\"$HOME/.local/bin:$PATH\" # added by aildb-installer";

fn home(env: &Env) -> Result<PathBuf> {
    env.path("HOME")
        .ok_or_else(|| Error::Usage("HOME is not set: name a directory with --dir".to_string()))
}

fn data(env: &Env) -> Result<PathBuf> {
    match env.path("XDG_DATA_HOME") {
        Some(data) => Ok(data),
        None => Ok(home(env)?.join(".local").join("share")),
    }
}

pub fn places(env: &Env, dir: Option<&Path>) -> Result<Places> {
    let files = match dir {
        Some(dir) => dir.to_path_buf(),
        None => data(env)?.join("aildb"),
    };
    Ok(Places {
        models: files.join("models"),
        files,
    })
}

/// An argument of the key `Exec` of a desktop entry: in quotes, with
/// what a quoted argument must escape, and then what a string of the
/// file must.
fn exec_argument(path: &str) -> String {
    let mut quoted = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' => quoted.extend(['\\', '\\', c]),
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// The desktop entry of the window, with an action that takes the
/// installation away.
pub fn desktop_entry(files: &Path) -> String {
    let exec = |name: &str| exec_argument(&files.join(name).to_string_lossy());
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=aildb\n\
         Comment=Index a directory and search it in words\n\
         Exec={}\n\
         Icon=aildb-desktop\n\
         Terminal=false\n\
         Categories=Utility;Development;\n\
         Actions=uninstall;\n\
         \n\
         [Desktop Action uninstall]\n\
         Name=Uninstall aildb\n\
         Exec={} --uninstall\n",
        exec(EXECUTABLES[0]),
        exec(UNINSTALLER),
    )
}

/// A link at `link` to `to`. What has the name already is replaced if
/// it is a link to that file, given another name if that is asked
/// for, and otherwise left: the line says so.
fn link(link: &Path, to: &Path, wanted: Wanted, manifest: &mut Manifest) -> Result<Option<String>> {
    match fs::symlink_metadata(link) {
        Ok(m) if m.is_symlink() && fs::read_link(link).ok().as_deref() == Some(to) => {
            fs::remove_file(link)
                .map_err(|e| Error::io(format!("cannot remove {}", link.display()), e))?;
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

pub fn integrate(
    env: &Env,
    places: &Places,
    wanted: Wanted,
    manifest: &mut Manifest,
    notes: &mut Vec<String>,
) -> Result<()> {
    if wanted.path {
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
            let zsh = env
                .path("SHELL")
                .is_some_and(|shell| shell.file_name().is_some_and(|name| name == "zsh"));
            let profile = home.join(if zsh { ".zprofile" } else { ".profile" });
            manifest.line(&profile, PROFILE_LINE)?;
            notes.push(format!(
                "{} was not among the directories of the commands: a line of {} adds it from the next login on",
                bin.display(),
                profile.display()
            ));
        }
    }
    if wanted.shortcut {
        let data = data(env)?;
        manifest.file(
            &data
                .join("icons")
                .join("hicolor")
                .join("scalable")
                .join("apps")
                .join("aildb-desktop.svg"),
            ICON,
        )?;
        manifest.file(
            &data.join("applications").join("aildb-desktop.desktop"),
            desktop_entry(&places.files).as_bytes(),
        )?;
    }
    Ok(())
}
