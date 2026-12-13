//! macOS: the files in a bundle of the user, `~/Applications/aildb.app`,
//! which is the window among the applications, and links to the
//! commands in `~/.local/bin`. It writes files and links only, so it
//! is compiled on every Unix and its tests run there.

use std::path::{Path, PathBuf};

use aildb::error::Result;

pub use super::unix::in_the_way;
use super::unix::{self, home};
use super::{EXECUTABLES, Env, Places, Wanted};
use crate::manifest::Manifest;

/// The bundle, in the directory of the applications of a user.
pub const BUNDLE: &str = "aildb.app";

pub fn places(env: &Env, dir: Option<&Path>) -> Result<Places> {
    Ok(match dir {
        Some(dir) => Places {
            files: dir.to_path_buf(),
            models: dir.join("models"),
        },
        None => {
            let home = home(env)?;
            Places {
                // the executables of a bundle are in Contents/MacOS
                files: home
                    .join("Applications")
                    .join(BUNDLE)
                    .join("Contents")
                    .join("MacOS"),
                // and what is fetched later is no part of a bundle
                models: home
                    .join("Library")
                    .join("Application Support")
                    .join("aildb")
                    .join("models"),
            }
        }
    })
}

/// The directory `Contents` of the bundle that `files` is in, if it
/// is in one.
fn contents(files: &Path) -> Option<PathBuf> {
    let contents = files.parent()?;
    let bundle = contents.parent()?;
    (files.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app")
        .then(|| contents.to_path_buf())
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `Info.plist`, which makes the directory an application whose
/// executable is the window.
pub fn info(version: &str) -> String {
    let version = escaped(version);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
         \t<key>CFBundleName</key>\n\t<string>aildb</string>\n\
         \t<key>CFBundleDisplayName</key>\n\t<string>aildb</string>\n\
         \t<key>CFBundleIdentifier</key>\n\t<string>io.github.cristianosleite.aildb-desktop</string>\n\
         \t<key>CFBundleExecutable</key>\n\t<string>{}</string>\n\
         \t<key>CFBundlePackageType</key>\n\t<string>APPL</string>\n\
         \t<key>CFBundleInfoDictionaryVersion</key>\n\t<string>6.0</string>\n\
         \t<key>CFBundleShortVersionString</key>\n\t<string>{version}</string>\n\
         \t<key>CFBundleVersion</key>\n\t<string>{version}</string>\n\
         \t<key>NSHighResolutionCapable</key>\n\t<true/>\n\
         </dict>\n\
         </plist>\n",
        EXECUTABLES[0],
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
        // zsh is the shell of a user of macOS where none is named
        unix::commands(env, places, wanted, true, manifest, notes)?;
    }
    if wanted.shortcut {
        match contents(&places.files) {
            Some(contents) => {
                manifest.file(
                    &contents.join("Info.plist"),
                    info(&manifest.version).as_bytes(),
                )?;
            }
            None => notes.push(format!(
                "{} is in no bundle, so the window is not among the applications",
                places.files.display()
            )),
        }
    }
    Ok(())
}
