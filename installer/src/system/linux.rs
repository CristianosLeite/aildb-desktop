//! Linux, by the directories of XDG: the files under
//! `$XDG_DATA_HOME/aildb`, links to the commands in `~/.local/bin`,
//! and a desktop entry with its icon.

use std::path::{Path, PathBuf};

use aildb::error::Result;

pub use super::unix::in_the_way;
use super::unix::{self, home};
use super::{EXECUTABLES, Env, Places, UNINSTALLER, Wanted};
use crate::manifest::Manifest;

const ICON: &[u8] = include_bytes!("../../assets/aildb.svg");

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

/// The name the window gives of itself to the desktop
/// (`APPLICATION_ID` of aildb-desktop), which is the name of the
/// desktop entry and of the icon: a shell finds the entry of a window
/// by it, and shows the window with the icon of the entry.
const APPLICATION_ID: &str = "aildb-desktop";

/// The desktop entry of the window, with an action that takes the
/// installation away. `StartupWMClass` is for X11, where the window
/// has its name as its class; on Wayland the name of the file is what
/// is compared.
pub fn desktop_entry(files: &Path) -> String {
    let exec = |name: &str| exec_argument(&files.join(name).to_string_lossy());
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=aildb\n\
         Comment=Index a directory and search it in words\n\
         Exec={}\n\
         Icon=aildb-desktop\n\
         StartupWMClass={}\n\
         Terminal=false\n\
         Categories=Utility;Development;\n\
         Actions=uninstall;\n\
         \n\
         [Desktop Action uninstall]\n\
         Name=Uninstall aildb\n\
         Exec={} --uninstall\n",
        exec(EXECUTABLES[0]),
        APPLICATION_ID,
        exec(UNINSTALLER),
    )
}

pub fn integrate(
    env: &Env,
    places: &Places,
    wanted: Wanted,
    manifest: &mut Manifest,
    notes: &mut Vec<String>,
) -> Result<()> {
    if wanted.path {
        unix::commands(env, places, wanted, false, manifest, notes)?;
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
