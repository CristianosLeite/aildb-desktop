//! An installation made and taken away: the files of a payload, the
//! installer itself as the uninstaller, and what the system needs to
//! find them, all listed in the manifest. An installation that fails
//! takes away what it wrote.

use std::fs;
use std::path::{Path, PathBuf};

use aildb::error::{Error, Result};

use crate::VERSION;
use crate::detect;
use crate::manifest::Manifest;
use crate::payload::Payload;
use crate::system::{self, EXECUTABLES, Env, Places, UNINSTALLER, Wanted};

/// What is asked of an installation.
#[derive(Clone, Debug)]
pub struct Asked {
    /// The name of the variant, which the manifest keeps.
    pub variant: String,
    pub payload: Payload,
    /// The directory of the files, where it is not the one of the
    /// system.
    pub dir: Option<PathBuf>,
    pub wanted: Wanted,
    /// The executable of the installer, which is copied beside the
    /// others as the uninstaller.
    pub uninstaller: Option<PathBuf>,
    /// The payload of the processor, which is installed in the place
    /// of a variant for a card that turns out not to compute on one.
    pub fallback: Option<Payload>,
}

/// An installation that was made.
#[derive(Clone, Debug)]
pub struct Done {
    pub places: Places,
    pub manifest: Manifest,
    /// What a person should know of it, a line each.
    pub notes: Vec<String>,
}

/// The name of the variant that needs no card.
pub const PROCESSOR: &str = "cpu";

/// The payload installed. An installation that is there already is
/// taken away first, once the payload is known to be whole. `said` is
/// given the name of each part as it begins.
///
/// A variant for a card is then asked for its devices. If it does not
/// start, or lists no card, the payload of the processor is installed
/// in its place where one was given, and a note says why.
pub fn install(env: &Env, asked: &Asked, said: &mut dyn FnMut(&str)) -> Result<Done> {
    let mut done = write(env, asked, said)?;
    if asked.variant == PROCESSOR {
        return Ok(done);
    }
    said("Asking the installed aildb for its devices");
    let Err(why) = detect::check(&done.places.files) else {
        return Ok(done);
    };
    match &asked.fallback {
        Some(processor) => {
            let again = Asked {
                variant: PROCESSOR.to_string(),
                payload: processor.clone(),
                fallback: None,
                ..asked.clone()
            };
            let mut done = write(env, &again, said)?;
            done.notes.insert(
                0,
                format!(
                    "the variant {} does not compute on a card here, and the one of the processor was installed: {why}",
                    asked.variant
                ),
            );
            Ok(done)
        }
        None => {
            done.notes.insert(
                0,
                format!(
                    "the variant {} does not compute on a card here: {why}",
                    asked.variant
                ),
            );
            Ok(done)
        }
    }
}

fn write(env: &Env, asked: &Asked, said: &mut dyn FnMut(&str)) -> Result<Done> {
    let places = system::places(env, asked.dir.as_deref())?;
    said("Reading the payload");
    let names = asked.payload.names()?;
    for name in EXECUTABLES {
        let name = system::executable(name);
        if !names.iter().any(|n| n == Path::new(&name)) {
            return Err(Error::invalid(format!("the payload has no {name}")));
        }
    }
    let at = places.files.join(Manifest::NAME);
    let mut notes = Vec::new();
    if at.is_file() {
        said("Removing the installation that was there");
        notes.extend(Manifest::load(&at)?.undo());
    }
    let mut manifest = Manifest::new(VERSION, &asked.variant);
    let mut write = || -> Result<()> {
        manifest.directory(&places.files)?;
        manifest.written(&at);
        manifest.save(&at)?;
        said("Writing the files");
        asked.payload.unpack(&places.files, &mut manifest)?;
        if let Some(installer) = &asked.uninstaller {
            let copy = places.files.join(system::executable(UNINSTALLER));
            manifest.written(&copy);
            fs::copy(installer, &copy)
                .map_err(|e| Error::io(format!("cannot write {}", copy.display()), e))?;
        }
        manifest.save(&at)?;
        said("Making the commands and the shortcut");
        system::integrate(env, &places, asked.wanted, &mut manifest, &mut notes)?;
        manifest.save(&at)
    };
    if let Err(e) = write() {
        manifest.undo();
        return Err(e);
    }
    Ok(Done {
        places,
        manifest,
        notes,
    })
}

/// The installation of a directory, or of where the system keeps one,
/// taken away by its manifest. It returns a line for each thing that
/// could not be removed.
pub fn uninstall(env: &Env, dir: Option<&Path>) -> Result<Vec<String>> {
    let places = system::places(env, dir)?;
    let at = places.files.join(Manifest::NAME);
    if !at.is_file() {
        return Err(Error::invalid(format!(
            "nothing is installed in {}",
            places.files.display()
        )));
    }
    Ok(Manifest::load(&at)?.undo())
}
