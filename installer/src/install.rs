//! An installation made and taken away: the files of a payload, the
//! installer itself as the uninstaller, what the system needs to
//! find them and a model, all listed in the manifest. An
//! installation that fails takes away what it wrote.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use aildb::error::{Error, Result};
use serde_json::{Value as Json, json};

use crate::VERSION;
use crate::detect;
use crate::fetch;
use crate::licences::{self, Agreed};
use crate::manifest::{Entry, Manifest};
use crate::mcp::{self, Client};
use crate::model::{self, Model};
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
    /// The model that the window gives a new index.
    pub model: Option<Model>,
    /// The model that is fetched in the place of `model` where that
    /// one is offered for a card and the variant turns out not to
    /// compute on one here. Without it such a model is not fetched.
    pub processor_model: Option<Model>,
    /// The model of speech that is fetched beside the model, for
    /// what is said in a recording or a video, and the one that is
    /// fetched in its place where it is offered for a card and the
    /// variant turns out not to compute on one here.
    pub speech: Option<model::Offered>,
    pub processor_speech: Option<model::Offered>,
    /// The settings of the window, where the model is written.
    pub settings: Option<PathBuf>,
    /// The files of a model that an installation before this one
    /// kept, and that the settings name no more once this one named
    /// its own, are taken away. Without it they stay, listed still,
    /// since an index that was made with one names its path and is
    /// refreshed with it.
    pub drop_old_models: bool,
    /// Set, it ends the fetch of the model.
    pub stop: Arc<AtomicBool>,
    /// A directory whose MCP server is added to these clients.
    pub mcp: Option<(PathBuf, Vec<Client>)>,
    /// The licences that were agreed to. Nothing is written while
    /// one that this installation needs is not among them.
    pub agreed: Agreed,
}

/// What an installation says while it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// A part of it begins.
    Part(&'static str),
    /// This model is about to be fetched, and what is fetched of it
    /// is about so much, as `about 84 MB`: the one that is fetched,
    /// which is another than the one that was asked for where the
    /// variant turned out not to compute on a card. It is said once
    /// the files of the model that are there were looked at, and
    /// read for their sums, so the size is of the files that are
    /// missing, which are named where the others are there.
    Model { name: String, size: String },
    /// Every file of this model is there already and has the sum of
    /// the model: nothing is fetched.
    There { name: String },
    /// So many bytes of a file that is fetched are there, of so many,
    /// or of 0 where the server does not say.
    Fetched { done: u64, of: u64 },
    /// A file of a model that is there is read to its end for its
    /// SHA-256, which takes seconds of a gigabyte: once when it is
    /// found, and once right before the settings name it. The read
    /// that a fetch makes of the part it wrote is not said.
    Read(PathBuf),
}

/// The SHA-256 of the files of a model as an installation read
/// them, each file once: what is asked of a file again while the
/// installation goes on is answered from here, and not by another
/// read of a gigabyte. What is found here may be of a file that was
/// changed since, so nothing is written or named on its word alone:
/// the last look, before the settings are written, reads every file
/// anew.
#[derive(Default)]
struct Sums(std::collections::BTreeMap<PathBuf, String>);

impl Sums {
    /// The sum of a file, read now.
    fn read(&mut self, path: &Path, said: &mut dyn FnMut(Said)) -> Result<String> {
        said(Said::Read(path.to_path_buf()));
        self.0.remove(path);
        let sum = aildb::embed::file_sha256(path)?;
        self.0.insert(path.to_path_buf(), sum.clone());
        Ok(sum)
    }

    /// The sum of a file as this installation read it, or read now.
    fn of(&mut self, path: &Path, said: &mut dyn FnMut(Said)) -> Result<String> {
        match self.0.get(path) {
            Some(sum) => Ok(sum.clone()),
            None => self.read(path, said),
        }
    }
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
/// kept until this one is whole, and then what this one did not write
/// again is taken away, but for a model it fetched.
///
/// A variant for a card is asked for its devices once its files are
/// written. If it does not start, or lists no card, and a payload of
/// the processor was given, what was written is taken away and that
/// payload is installed in its place, and a note says why. Without
/// such a payload a variant that starts and lists no card stays,
/// with a note, since it computes on the processor; one that does
/// not start is taken away, and the installation fails. Only then
/// is the installation the one of the directory: until the variant
/// that stays is chosen and written, an installation that was there
/// is the one that a failure leaves.
///
/// The model comes last, and an installation without it is whole: a
/// model that cannot be fetched is a note. A model that is fetched
/// for a card is the one of the variant that was asked for, and not
/// of an installation that computes on the processor: there the
/// model of the processor is fetched in its place, or none where the
/// installer was given none, and a note says which. A file that was
/// chosen is the model whatever the variant.
pub fn install(env: &Env, asked: &Asked, said: &mut dyn FnMut(Said)) -> Result<Done> {
    let fetches = matches!(asked.model, Some(Model::Fetch(_)));
    let missing = asked
        .agreed
        .missing(&asked.variant, fetches, asked.speech.is_some());
    if !missing.is_empty() {
        return Err(Error::Usage(format!(
            "nothing is installed before these are agreed to: {}",
            missing.join(", ")
        )));
    }
    // one installer at a time in a directory, from before its
    // manifest is read until it is last written
    // where it goes is asked once: the directory that is locked is
    // the one that is written, also when the name it was given by
    // leads elsewhere by then
    let places = system::places(env, asked.dir.as_deref())?;
    let lock = system::lock(&places.files)?;
    let mut done = write(env, asked, &places, lock.made(), said)?;
    let mut model = asked.model.as_ref();
    let mut speech = asked.speech.as_ref();
    if asked.variant != PROCESSOR {
        said(Said::Part("Asking the installed aildb for its devices"));
        if let Err(detect::Unfit { starts, why }) = detect::check(&done.places.files) {
            let processor = match &asked.fallback {
                Some(processor) => {
                    let again = Asked {
                        variant: PROCESSOR.to_string(),
                        payload: processor.clone(),
                        fallback: None,
                        ..asked.clone()
                    };
                    // what was there is back before the other is
                    // written: it is what stays if that fails
                    done.manifest.rollback()?;
                    done = write(env, &again, &places, lock.made(), said)?;
                    ", and the one of the processor was installed"
                }
                // it computes on the processor, and stays
                None if starts => "",
                // it does nothing at all, and nothing is put in
                // its place: what was there is the installation
                None => {
                    let e = Error::invalid(format!(
                        "the variant {} does not start here, and this installer has none of the processor to install in its place: {why}",
                        asked.variant
                    ));
                    return Err(undone(&mut done.manifest, e));
                }
            };
            done.notes.insert(
                0,
                format!(
                    "the variant {} does not compute on a card here{processor}: {why}",
                    asked.variant
                ),
            );
            if let Some(Model::Fetch(of_card)) = model
                && of_card.card
            {
                model = asked.processor_model.as_ref();
                // which model it is now, and not that it is there:
                // it is fetched last, and a note says so if it is not
                done.notes.push(match model {
                    Some(Model::Fetch(other)) => format!(
                        "the model {} is the one for a card, and {} was chosen in its place",
                        of_card.name, other.name
                    ),
                    Some(Model::File(file)) => format!(
                        "the model {} is the one for a card, and {} was chosen in its place",
                        of_card.name,
                        file.display()
                    ),
                    None => format!(
                        "the model {} is the one for a card and was not fetched: one is chosen in the window",
                        of_card.name
                    ),
                });
            }
            // and so is the model of speech for a card
            if let Some(of_card) = speech
                && of_card.card
            {
                speech = asked.processor_speech.as_ref();
                done.notes.push(match speech {
                    Some(other) => format!(
                        "the model of speech {} is the one for a card, and {} was chosen in its place",
                        of_card.name, other.name
                    ),
                    None => format!(
                        "the model of speech {} is the one for a card and was not fetched: one is named in the Index view of the window",
                        of_card.name
                    ),
                });
            }
        }
    }
    // whole: its manifest is the one of the directory now, and what
    // the installation before it had and this one has not goes
    let at = done.places.files.join(Manifest::NAME);
    if done.manifest.replaces() {
        said(Said::Part("Removing the installation that was there"));
    }
    if let Err(e) = done.manifest.publish(&at) {
        return Err(undone(&mut done.manifest, e));
    }
    let left = done.manifest.settle(&at)?;
    done.notes.extend(left);
    if let Some((directory, clients)) = &asked.mcp {
        said(Said::Part("Adding the MCP server to its clients"));
        let added = mcp::add(
            clients,
            &done.places.files,
            directory,
            &mut done.manifest,
            &mut done.notes,
        );
        if let Err(e) = added {
            done.notes
                .push(format!("the MCP server was not added: {e}"));
        }
        done.manifest
            .save(&done.places.files.join(Manifest::NAME))?;
    }
    if let Some(model) = model {
        if let Err(e) = the_model(asked, model, &mut done, said) {
            let mut note =
                format!("the model was not installed, and one is chosen in the window: {e}");
            // what a fetch left for the next time, and where: in an
            // installation whose directory was named, which the
            // command that takes it away is to be given too
            let dir = asked.dir.as_ref().map(|_| done.places.files.clone());
            // of this model, and not what the fetch of another left
            let its = match model {
                Model::Fetch(offered) => parts_of(&done, offered),
                Model::File(_) => Vec::new(),
            };
            for (part, bytes) in its {
                note.push_str(&format!(
                    "; {}",
                    fetch::kept_line(&part, bytes, dir.as_deref())
                ));
            }
            done.notes.push(note);
        }
        done.manifest
            .save(&done.places.files.join(Manifest::NAME))?;
    }
    // after the model, which the settings keep it with
    if let Some(speech) = speech {
        // a fetch that was ended ends this one too, before any of it
        // begins: no server is asked, and what is there of the model
        // of speech is not looked at
        let ended = || asked.stop.load(std::sync::atomic::Ordering::Relaxed);
        let fetched = match ended() {
            true => Err(None),
            false => the_speech(asked, speech, &mut done, said).map_err(Some),
        };
        if let Err(why) = fetched {
            // ended by a person, which is no failure, or why it failed
            let mut note = match (ended(), why) {
                (true, _) => SPEECH_STOPPED.to_string(),
                (false, Some(e)) => format!(
                    "the model of speech was not installed, and one is named in the Index view of the window: {e}"
                ),
                (false, None) => SPEECH_STOPPED.to_string(),
            };
            // what its fetch left for the next time, and not what
            // the fetch of the model did, which its note has
            let dir = asked.dir.as_ref().map(|_| done.places.files.clone());
            for (part, bytes) in parts_of(&done, speech) {
                note.push_str(&format!(
                    "; {}",
                    fetch::kept_line(&part, bytes, dir.as_deref())
                ));
            }
            done.notes.push(note);
        }
        done.manifest
            .save(&done.places.files.join(Manifest::NAME))?;
    }
    Ok(done)
}

/// What an installation says of a model of speech whose fetch a
/// person ended, or that was not begun because the fetch of the
/// model was ended: nothing failed, and the installation is whole.
pub const SPEECH_STOPPED: &str = "the model of speech was not fetched, since the fetch was stopped: one is named in the Index view of the window, or fetched by the next installation";

/// The parts that the fetch of the files of this model left, those
/// of this revision of each file, with their bytes: what a note of
/// the model names, and not the part of another model or of another
/// revision, which may be fetched to its end later in the same
/// installation.
fn parts_of(done: &Done, offered: &model::Offered) -> Vec<(PathBuf, u64)> {
    let its: Vec<PathBuf> = offered
        .files()
        .iter()
        .map(|(name, remote)| model::part(&done.places.models, name, &remote.sha256))
        .collect();
    parts_kept(&done.manifest)
        .into_iter()
        .filter(|(part, _)| its.contains(part))
        .collect()
}

/// What an installation says when it begins to fetch the model of
/// speech, which is one file, and once the file is there.
pub const FETCHING_SPEECH: [&str; 2] = ["Fetching the model of speech"; 2];
pub const NAMING_SPEECH: &str = "Naming the model of speech in the settings";

/// The model of speech fetched and named in the settings of the
/// window, beside the model that they name: the file is fetched,
/// read for its sum and kept as the files of a model are
/// (`the_model`), and what an installation kept of it under other
/// names goes the same way. Settings that name no model keep none of
/// speech either: the file stays, listed, and the error says where
/// it is.
fn the_speech(
    asked: &Asked,
    offered: &model::Offered,
    done: &mut Done,
    said: &mut dyn FnMut(Said),
) -> Result<()> {
    let (files, newly) = files_of(asked, offered, FETCHING_SPEECH, done, said)?;
    if let Some(at) = &asked.settings {
        said(Said::Part(NAMING_SPEECH));
        name_the_speech(at, &files[0])?;
    }
    retire(done, &files, asked.drop_old_models, newly)
}

/// The files of a model that is offered, each fetched where it is
/// not there, read for its sum and listed in the manifest: the
/// paths of the files, and whether one of them is a file that no
/// installation kept until this one. `parts` is what is said when
/// the fetch of the first file begins and when that of the second
/// does.
fn files_of(
    asked: &Asked,
    offered: &model::Offered,
    parts: [&'static str; 2],
    done: &mut Done,
    said: &mut dyn FnMut(Said),
) -> Result<(Vec<PathBuf>, bool)> {
    // what is fetched is said once the files that are there
    // were looked at: until then it reads them, if any is
    if offered
        .files()
        .iter()
        .any(|(name, remote)| found(&done.places.models, name, remote))
    {
        said(Said::Part(CHECKING));
    }
    done.manifest.directory(&done.places.models)?;
    let mut sums = Sums::default();
    let files: Vec<(PathBuf, &fetch::Remote)> = offered
        .files()
        .into_iter()
        .map(|(name, remote)| (place_of(done, name, remote, &mut sums, said), remote))
        .collect();
    // whether a file of now is one that no installation kept
    // until this one: the files that stay of the model are
    // then others than the last installation said
    let listed = |to: &PathBuf| done.manifest.entries.contains(&Entry::Kept(to.clone()));
    let newly = files.iter().any(|(to, _)| !listed(to));
    let fetched = the_files(asked, done, said, offered, &files, &mut sums, parts);
    // the directory of the parts is there only while a part
    // is, and the one of a revision only while a file is: one
    // that someone has a file in stays
    tidy(done, &done.places.models.join(model::FETCHING));
    for (to, _) in &files {
        if let Some(dir) = to.parent().filter(|dir| *dir != done.places.models) {
            tidy(done, dir);
        }
    }
    // whatever came of it, the manifest lists no file that
    // is not the one of the model by now: when nothing
    // failed every file is read, and the window is told of
    // files that are there and are the ones of the model,
    // whoever put them there
    let lost = claims(done, &files, fetched.is_ok(), &mut sums, said)?;
    fetched?;
    if let Some(to) = lost {
        return Err(Error::invalid(format!(
            "{} is not the file of the model any more: it was left as it is",
            to.display()
        )));
    }
    Ok((files.into_iter().map(|(to, _)| to).collect(), newly))
}

/// What an installation says when it begins to fetch the model, and
/// then its projector, where the model has one.
pub const FETCHING: [&str; 2] = ["Fetching the model", "Fetching the projector of the model"];

/// What it says while it looks at the files of a model that are
/// there already, before it knows whether one is fetched: each is
/// read to its end for its sum.
pub const CHECKING: &str = "Checking the model that is installed";

/// What it says once every file of a model that it fetches is there,
/// before it names the model in the settings of the window.
pub const NAMING: &str = "Naming the model in the settings";

/// The model fetched, if it is to be, and named in the settings of
/// the window with its prefixes and, where it has one, its
/// projector.
///
/// A file of a model has a name that is of its revision, the
/// directory of the first characters of its sum, so that another
/// revision of the model is never written over the one that is
/// installed: every file of it is fetched beside that one, each is
/// read for its sum, and only then are the settings written, once,
/// and the files of the revision before taken away. Whenever the
/// installer is ended, the settings name files that are there and
/// are of one revision, those of before or those of now. A model
/// whose second file is not fetched is as one that was not fetched:
/// the settings stay as they were, and the first file stays in the
/// manifest, so that the next installation does not fetch it again
/// and a removal takes it away.
fn the_model(
    asked: &Asked,
    model: &Model,
    done: &mut Done,
    said: &mut dyn FnMut(Said),
) -> Result<()> {
    let (file, named, fetched) = match model {
        Model::Fetch(offered) => {
            let (all, newly) = files_of(asked, offered, FETCHING, done, said)?;
            let named = Named {
                document_prefix: offered.document_prefix.clone(),
                query_prefix: offered.query_prefix.clone(),
                name: offered.name.clone(),
                // a model with a projector was chosen for what it
                // embeds, with whatever variant
                card: offered.projector.is_none().then_some(offered.card),
                projector: all.get(1).cloned(),
            };
            (all[0].clone(), named, Some((all, newly)))
        }
        Model::File(file) => {
            // the prefixes are those of the model that the file
            // says it is, whatever its name
            let identity = model::identity(file);
            let (document_prefix, query_prefix) = identity.prefixes();
            let named = Named {
                document_prefix: document_prefix.to_string(),
                query_prefix: query_prefix.to_string(),
                name: identity.name,
                card: None,
                projector: None,
            };
            (file.clone(), named, None)
        }
    };
    if let Some(at) = &asked.settings {
        if fetched.is_some() {
            said(Said::Part(NAMING));
        }
        name_the_model(at, &file, &named)?;
    }
    // the settings name the files of now, or there are none to name
    // them: what an installation kept of the same files under other
    // names goes
    if let Some((files, newly)) = fetched {
        retire(done, &files, asked.drop_old_models, newly)?;
    }
    Ok(())
}

/// Where the file `name` of a model is kept: in the directory of the
/// models, in a directory that has the name of its revision. Where
/// an installation listed the file there and it is there, that is
/// its place, whatever else has its bytes: an index that was made
/// with the model names that path. Otherwise a file with the sum
/// that is asked for under the name alone is the file, as an
/// installer of before 2026-12-16 kept it and as a person may have
/// put it there: it is used where it is, and nothing is fetched or
/// moved. One that no installation listed is used so only while
/// nothing is in the place of the revision.
fn place_of(
    done: &Done,
    name: &str,
    remote: &fetch::Remote,
    sums: &mut Sums,
    said: &mut dyn FnMut(Said),
) -> PathBuf {
    let models = &done.places.models;
    let flat = models.join(name);
    let revision = model::place(models, name, &remote.sha256);
    let file = |path: &Path| fs::symlink_metadata(path).is_ok_and(|m| m.is_file());
    let listed = |path: &Path| {
        done.manifest
            .entries
            .contains(&Entry::Kept(path.to_path_buf()))
    };
    if file(&revision) && (listed(&revision) || !listed(&flat)) {
        return revision;
    }
    let is_it = file(&flat) && sums.of(&flat, said).is_ok_and(|sum| sum == remote.sha256);
    match is_it {
        true => flat,
        false => revision,
    }
}

/// A directory that an installation made for a fetch taken away, and
/// listed no more, where nothing is in it.
fn tidy(done: &mut Done, dir: &Path) {
    let made = Entry::Directory(dir.to_path_buf());
    if done.manifest.entries.contains(&made) && fs::remove_dir(dir).is_ok() {
        done.manifest.entries.retain(|entry| *entry != made);
    }
}

/// The files of a model fetched, each where it is this
/// installation's to fetch.
fn the_files(
    asked: &Asked,
    done: &mut Done,
    said: &mut dyn FnMut(Said),
    offered: &model::Offered,
    files: &[(PathBuf, &fetch::Remote)],
    sums: &mut Sums,
    parts: [&'static str; 2],
) -> Result<()> {
    // every file is looked at before one is fetched, so that nothing
    // is fetched for a model whose other file cannot be written
    let mut needed = 0u64;
    let mut there = Vec::new();
    let mut looked = Ok(());
    for (to, remote) in files {
        match ours(done, to, remote, sums, said) {
            Ok(true) => {
                // what its part has is there already
                let part = part_of(done, to, remote);
                let have = fs::metadata(&part).map_or(0, |part| part.len());
                needed += remote.bytes.saturating_sub(have);
                there.push(false);
            }
            Ok(false) => there.push(true),
            Err(e) => {
                looked = Err(e);
                break;
            }
        }
    }
    // a model that cannot be fetched is said as one that would have
    // been, whole: the error says why it is not
    if looked.is_err() {
        there = Vec::new();
    }
    // now it is known what is fetched, and it is said before any of
    // it is: the files that are missing, or nothing
    let fetches = match offered.still(&there) {
        Some(size) => {
            said(Said::Model {
                name: offered.name.clone(),
                size,
            });
            said(Said::Part(parts[0]));
            true
        }
        None => {
            said(Said::There {
                name: offered.name.clone(),
            });
            false
        }
    };
    looked?;
    // nor where the disk has no room for what is still to come: the
    // files that are missing, less what a part has of each. A file
    // takes its name as a second name of its part, which needs none
    let models = &done.places.models;
    fetch::room_for(needed, system::room(models), models)?;
    // and again when its turn comes, since the fetch of the file
    // before it takes minutes: what is under its name by then is
    // what is used, fetched or left. A file that was read for its
    // sum is not read again for that: the last look reads it
    for (at, (to, remote)) in files.iter().enumerate() {
        if fetches && at > 0 {
            said(Said::Part(parts[1]));
        }
        if ours(done, to, remote, sums, said)? {
            // a file that was there at the first look and is gone
            // by now is fetched after all, and that is said
            if !fetches {
                said(Said::Part(parts[at.min(1)]));
            }
            fetched(asked, done, said, to, remote)?;
        }
    }
    Ok(())
}

/// Whether something that may be the file `name` of a model is in
/// the directory of the models, under the name of its revision or
/// under its name alone: it is read then, before anything is
/// fetched.
fn found(models: &Path, name: &str, remote: &fetch::Remote) -> bool {
    let file = |path: &Path| fs::symlink_metadata(path).is_ok_and(|m| m.is_file());
    file(&model::place(models, name, &remote.sha256)) || file(&models.join(name))
}

/// Of each file of a model that is offered, whether the installation
/// in these places has it already, as far as that is known without
/// reading it: the manifest lists it, under the name of its revision
/// or under its name alone, and a file of the length of the model's
/// is there. It is what a person is told before an installation,
/// which reads each file for its sum and fetches the one that is
/// another after all.
pub fn there(places: &Places, offered: &model::Offered) -> Vec<bool> {
    let manifest = Manifest::load(&places.files.join(Manifest::NAME)).ok();
    let listed = |path: &Path| {
        manifest
            .as_ref()
            .is_some_and(|m| m.entries.contains(&Entry::Kept(path.to_path_buf())))
    };
    let whole = |path: &Path, remote: &fetch::Remote| {
        fs::symlink_metadata(path)
            .is_ok_and(|m| m.is_file() && (remote.bytes == 0 || m.len() == remote.bytes))
    };
    offered
        .files()
        .into_iter()
        .map(|(name, remote)| {
            let revision = model::place(&places.models, name, &remote.sha256);
            let flat = places.models.join(name);
            [revision, flat]
                .iter()
                .any(|path| listed(path) && whole(path, remote))
        })
        .collect()
}

/// The manifest lists a file of a model only while the file under
/// that name is the one of the model. One that is gone, or that is
/// another file by now, was taken away or put there by someone else
/// since it was fetched, and is no file of this installation any
/// more, so that no removal takes it away. A file that cannot be
/// read is as one that is another, and a note says where it is,
/// since it may be a gigabyte that nothing takes away. With `all` the
/// files that are not listed are read as well. It returns the first
/// file that is not the one of the model, listed still or not: the
/// model is installed only where there is none.
fn claims(
    done: &mut Done,
    files: &[(PathBuf, &fetch::Remote)],
    all: bool,
    sums: &mut Sums,
    said: &mut dyn FnMut(Said),
) -> Result<Option<PathBuf>> {
    let mut lost = None;
    for (to, remote) in files {
        let listed = done.manifest.entries.contains(&Entry::Kept(to.clone()));
        if !all && !listed {
            continue;
        }
        let sum = match fs::symlink_metadata(to).is_ok_and(|m| m.is_file()) {
            // anew, whatever was read of it before
            true => Some(sums.read(to, said)),
            false => None,
        };
        if matches!(&sum, Some(Ok(sum)) if *sum == remote.sha256) {
            continue;
        }
        if listed {
            done.manifest.release(to)?;
            // a file that cannot be read may be the one that was
            // fetched, and nothing takes it away any more: a person
            // is told where it is
            if let Some(Err(e)) = &sum {
                done.notes.push(format!(
                    "{} cannot be read and is no file of this installation any more, so a removal leaves it where it is: {e}",
                    to.display()
                ));
            }
        }
        lost.get_or_insert_with(|| to.clone());
    }
    Ok(lost)
}

/// What an installation kept of the files of a model under other
/// names than those of now, once the settings name the files of
/// now: the file of another revision, the file under the name alone
/// that an installer of before 2026-12-16 fetched, and the part of
/// a fetch of another revision.
///
/// A file stays, listed still, so that a removal takes it away: an
/// index names the path of the model it was made with, and a
/// refresh of it reads that file, which the installer cannot know
/// of. One note says how many files stay and about how much they
/// are, as they are on the disk now and without a read of them, so
/// a file that was changed since is counted though `drop` would
/// leave it; it names the files only where `newly` says that this
/// installation is the one that made them the files of before, and
/// not at every installation after it. With
/// `drop` they are taken away, each while it is the file that was
/// listed, by the sum that the manifest kept of it or, in a
/// manifest of before, the sum of a model that is offered. A part
/// is of no index, and goes either way while it is the part that
/// was left. One that was changed since, or that the manifest knows
/// no sum of, is someone's by now: it stays, is listed no more, and
/// a note names it. The files of other models are not looked at.
fn retire(done: &mut Done, files: &[PathBuf], drop: bool, newly: bool) -> Result<()> {
    let names: Vec<String> = files
        .iter()
        .filter_map(|to| to.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    let kept: Vec<PathBuf> = done
        .manifest
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Kept(path) if !files.contains(path) => Some(path.clone()),
            _ => None,
        })
        .collect();
    let mut stay: Vec<(PathBuf, u64)> = Vec::new();
    for path in kept {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let part = model::fetching(&path);
        let of_the_model = match part {
            true => names
                .iter()
                .any(|file| name.ends_with(&format!("-{file}.part"))),
            false => names.contains(&name),
        };
        if !of_the_model {
            continue;
        }
        let there = fs::symlink_metadata(&path);
        if let (Ok(file), false, false) = (&there, part, drop) {
            stay.push((path, file.len()));
            continue;
        }
        let same = match part {
            true => done.manifest.own_part(&path),
            false => done.manifest.same(&path),
        };
        if there.is_ok() && !(same && fs::remove_file(&path).is_ok()) {
            done.notes.push(format!(
                "{} is not the file that an installation left any more, or cannot be read or removed: it was left where it is and is no file of this installation now",
                path.display()
            ));
        }
        done.manifest.release(&path)?;
        if let Some(dir) = path.parent().filter(|dir| *dir != done.places.models) {
            tidy(done, dir);
        }
    }
    if !stay.is_empty() {
        let all = stay.iter().map(|(_, bytes)| bytes).sum();
        let size = model::about(all);
        let mut note = match stay.len() {
            1 => format!(
                "1 file of this model that was installed before is kept, {size} as it is on the disk now, since an index that was made with it reads it where it is. A removal takes it away, and so does an installation with --drop-old-models, while it is the file that was installed; an index of it is then given its model again"
            ),
            files => format!(
                "{files} files of this model that were installed before are kept, {size} as they are on the disk now, since an index that was made with them reads them where they are. A removal takes them away, and so does an installation with --drop-old-models, each while it is the file that was installed; an index of them is then given its model again"
            ),
        };
        // which files, where this installation made them so
        if newly {
            let paths: Vec<String> = stay
                .iter()
                .map(|(path, _)| path.display().to_string())
                .collect();
            note.push_str(&format!(": {}", paths.join(", ")));
        }
        done.notes.push(note);
    }
    Ok(())
}

/// The part of the file `to` of a model while it is fetched: a file
/// in the directory of the parts of this installation, named for the
/// file and for the sum of the one that is fetched.
fn part_of(done: &Done, to: &Path, remote: &fetch::Remote) -> PathBuf {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    model::part(&done.places.models, &name, &remote.sha256)
}

/// Whether the file `to` of a model is this installation's to fetch.
/// It is not where the file is there under its name: one that an
/// installation listed stays listed, with its sum, and one of
/// someone else is used and is never written, nor listed, so that
/// no removal takes it away. Any other file under the name, or one
/// of someone else under the name of its part, is an error, and so
/// is a name that leads elsewhere: the name is of the sum of the
/// file, and what has it and is another file was changed, or put
/// there, by someone. One that an installation listed is listed no
/// more then.
///
/// A part beside the file, as an installer of before left it, is no
/// file of this installation any more: it is left where it is, a
/// note names it, and it is not in the way of the fetch, whose part
/// has another name.
fn ours(
    done: &mut Done,
    to: &Path,
    remote: &fetch::Remote,
    sums: &mut Sums,
    said: &mut dyn FnMut(Said),
) -> Result<bool> {
    let part = part_of(done, to, remote);
    let beside = fetch::part(&done.places.models.join(to.file_name().unwrap_or_default()));
    if done.manifest.entries.contains(&Entry::Kept(beside.clone())) {
        // one with no byte goes, since nothing is lost with it
        let empty = fs::symlink_metadata(&beside).is_ok_and(|m| m.is_file() && m.len() == 0);
        let left =
            fs::symlink_metadata(&beside).is_ok() && !(empty && fs::remove_file(&beside).is_ok());
        done.manifest.release(&beside)?;
        if left {
            done.notes.push(format!(
                "{} is what an installer of before left of a fetch, beside the file it fetched, where another program may have written since: it was left as it is and is no file of this installation now. Move it away or remove it; the model is fetched without it",
                beside.display()
            ));
        }
    }
    // the directory of the models is where the system said it is
    // when the installation began, in the directory of the files or
    // beside the settings: if its name leads elsewhere by now, or
    // the name of the model, of its part or of the directory of the
    // parts is a link, what is there is someone else's, and nothing
    // is fetched over it
    let models = &done.places.models;
    let parts = models.join(model::FETCHING);
    let dir = to.parent().unwrap_or(models);
    let leads_elsewhere = system::resolved(models)? != *models
        || [to, dir, &part, &parts]
            .iter()
            .any(|path| fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink()));
    if leads_elsewhere {
        return Err(Error::invalid(format!(
            "{} is not where the models of this installation are any more, since a name on the way to it leads elsewhere: it was left as it is",
            to.display()
        )));
    }
    let there = |path: &Path| fs::symlink_metadata(path).is_ok();
    let listed = |path: &Path| {
        done.manifest
            .entries
            .contains(&Entry::Kept(path.to_path_buf()))
    };
    let (file_listed, part_listed) = (listed(to), listed(&part));
    if there(to) {
        let same = to.is_file() && sums.of(to, said).is_ok_and(|sum| sum == remote.sha256);
        return match (same, file_listed) {
            (true, true) => {
                done.manifest.kept_as(to, &remote.sha256)?;
                Ok(false)
            }
            (true, false) => Ok(false),
            (false, true) => {
                done.manifest.release(to)?;
                Err(Error::invalid(format!(
                    "{} is not the file that was installed any more, or cannot be read, and is no file of this installation now: it was left as it is. Move it away, and the model is fetched",
                    to.display()
                )))
            }
            (false, false) => Err(Error::invalid(format!(
                "{} is there already and is not the model that is fetched: it was left as it is. Move it away, and the model is fetched",
                to.display()
            ))),
        };
    }
    if file_listed {
        // gone: the name is taken again as any name that is free
        done.manifest.release(to)?;
    }
    if there(&part) && !part_listed {
        return Err(Error::invalid(format!(
            "{} is there already and is no file of an installation of aildb: it was left as it is. Move it away, and the model is fetched",
            part.display()
        )));
    }
    // a part that an installation listed is gone on with only while
    // it is the part that was left: the whole of what the manifest
    // says of it, or, after an installer that was ended, a file that
    // begins as the manifest says. Another file under its name was
    // put there since
    if there(&part) && !done.manifest.own_part(&part) {
        done.manifest.release(&part)?;
        return Err(Error::invalid(format!(
            "{} is not the part of a file that an installation left any more: it was left as it is and is no file of this installation now. Move it away, and the model is fetched",
            part.display()
        )));
    }
    Ok(true)
}

/// A file of the model fetched to `to` and listed in the manifest.
fn fetched(
    asked: &Asked,
    done: &mut Done,
    said: &mut dyn FnMut(Said),
    to: &Path,
    remote: &fetch::Remote,
) -> Result<()> {
    let part = part_of(done, to, remote);
    // the directory of the parts is made by the installation, and
    // goes with it once nothing is in it
    done.manifest
        .directory(&done.places.models.join(model::FETCHING))?;
    // and so is the directory of the revision of the file
    if let Some(dir) = to.parent() {
        done.manifest.directory(dir)?;
    }
    // a part that an installation listed is this one's to go on
    // with, and any other is made by the fetch, which writes over
    // no file that is put under that name before its first byte;
    // and the file takes its name only while no file has it: what
    // someone puts there while the file is fetched stays
    let how = fetch::How {
        own: done.manifest.entries.contains(&Entry::Kept(part.clone())),
        part: Some(&part),
    };
    // the part is listed before it is written, and the file only
    // once it is whole: a fetch that fails lists no file that
    // someone may put there later
    done.manifest.kept(&part)?;
    // a part that is gone on with was just found to be the whole of
    // what the manifest says, and has more bytes than that from the
    // first that is added: before one is, the manifest says that the
    // part begins with what it is now, as it does of a part that is
    // begun, so that an installer that is ended while it adds to the
    // part leaves one that is known again. An installation that
    // returns with the part says the whole of it once more
    if let Some(left) = done.manifest.parts.get(&part).filter(|left| left.whole)
        && how.own
    {
        let left = left.clone();
        done.manifest.part_as(&part, left.bytes, &left.sha256)?;
    }
    // and what it begins with is in the manifest before its first
    // bytes are written, so that a process that is ended while the
    // file is fetched leaves a part that is known again
    let mut marked = Ok(());
    let manifest = &mut done.manifest;
    let tried = fetch::tried_marking(
        remote,
        to,
        how,
        &asked.stop,
        &mut |done, of| said(Said::Fetched { done, of }),
        &mut |bytes, sum| {
            let wrote = manifest.part_as(&part, bytes, sum);
            if marked.is_ok() {
                marked = wrote;
            }
        },
    );
    // nor a part that is not there, or that is not the file that
    // was written: a fetch that the server refused, or whose bytes
    // were not the file, leaves none, one that found the name taken
    // made none, and one whose part was moved away has none under
    // that name. What someone puts there, then or later, is theirs
    if !tried.part {
        done.manifest.release(&part)?;
    } else if let (Ok(file), Ok(sum)) = (fs::metadata(&part), aildb::embed::file_sha256(&part)) {
        // the whole of what is left, by which the next installation
        // and a removal know it: a file of another length, or with
        // another sum, is another file, and so is every file that
        // has a byte where the part was left with none
        done.manifest.part_left(&part, file.len(), &sum)?;
    }
    marked?;
    let whole = tried.ended?;
    if !whole {
        return Err(Error::Usage("its fetch was stopped".to_string()));
    }
    // with the sum that the fetch just read of it
    done.manifest.kept_as(to, &remote.sha256)
}

/// The member `speech_model` of the member `model` of the settings
/// of the window, which the Index view offers as the model of speech
/// of a new index; what else the file has stays. Settings that name
/// no model have no place for it, and that is an error that says
/// where the file is.
fn name_the_speech(at: &Path, file: &Path) -> Result<()> {
    let Some(text) = file.to_str() else {
        return Err(Error::invalid(format!(
            "the path {} is not UTF-8 and cannot be kept in the settings",
            file.display()
        )));
    };
    let mut all = fs::read(at)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Json>(&bytes).ok())
        .filter(Json::is_object)
        .unwrap_or_else(|| json!({}));
    if !all["model"]["file"].is_string() {
        return Err(Error::invalid(format!(
            "the settings name no model that it is kept with: it is {text}"
        )));
    }
    all["model"]["speech_model"] = json!(text);
    let wrote = |e| Error::io(format!("cannot write {}", at.display()), e);
    crate::manifest::replace(at, format!("{all:#}\n").as_bytes()).map_err(wrote)
}

/// What the window is told of a model beside its file.
struct Named {
    document_prefix: String,
    query_prefix: String,
    name: String,
    card: Option<bool>,
    /// The projector that was fetched with it.
    projector: Option<PathBuf>,
}

/// The member `model` of the settings of the window, `gui.json`, as
/// `docs/desktop.md` has it; what else the file has stays. It is
/// written here, and not by the code of the window, so that what
/// installs without a window has nothing of one in it:
/// `tests/model.rs` has the window read it.
fn name_the_model(at: &Path, file: &Path, named: &Named) -> Result<()> {
    let text = |file: &Path| {
        file.to_str().map(str::to_string).ok_or_else(|| {
            Error::invalid(format!(
                "the path {} is not UTF-8 and cannot be kept in the settings",
                file.display()
            ))
        })
    };
    let file = text(file)?;
    let projector = named.projector.as_deref().map(text).transpose()?;
    let mut all = fs::read(at)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Json>(&bytes).ok())
        .filter(Json::is_object)
        .unwrap_or_else(|| json!({}));
    // the model of speech is no part of the model, and stays with
    // the one that takes its place
    let speech = all["model"]["speech_model"].as_str().map(str::to_string);
    all["model"] = json!({
        "file": file,
        "document_prefix": named.document_prefix,
        "query_prefix": named.query_prefix,
    });
    if let Some(speech) = speech {
        all["model"]["speech_model"] = json!(speech);
    }
    // the name a person reads, whether the model was chosen for a
    // graphics card, and its projector, where they are known
    if !named.name.is_empty() {
        all["model"]["name"] = json!(named.name);
    }
    if let Some(card) = named.card {
        all["model"]["card"] = json!(card);
    }
    if let Some(projector) = projector {
        all["model"]["projector"] = json!(projector);
    }
    let wrote = |e| Error::io(format!("cannot write {}", at.display()), e);
    if let Some(dir) = at.parent() {
        fs::create_dir_all(dir).map_err(wrote)?;
    }
    crate::manifest::replace(at, format!("{all:#}\n").as_bytes()).map_err(wrote)
}

/// The files of the payload written, with what makes them found.
/// Over another installation nothing of the other is taken away, and
/// its manifest is still the one of the directory: `install` gives
/// this one the name once it is to stay. One that fails takes away
/// what it wrote.
///
/// `places` is where it goes, the directory whose lock is held, and
/// `made` is the directories that were made for that lock, which are
/// of this installation as those it makes.
fn write(
    env: &Env,
    asked: &Asked,
    places: &Places,
    made: &[PathBuf],
    said: &mut dyn FnMut(Said),
) -> Result<Done> {
    said(Said::Part("Reading the payload"));
    let files = asked.payload.files()?;
    let names: Vec<PathBuf> = files.iter().map(|(name, _)| name.clone()).collect();
    for name in EXECUTABLES {
        let name = system::executable(name);
        if !names.iter().any(|n| n == Path::new(&name)) {
            return Err(Error::invalid(format!("the payload has no {name}")));
        }
    }
    let at = places.files.join(Manifest::NAME);
    let mut notes = Vec::new();
    let mut manifest = Manifest::new(VERSION, &asked.variant);
    let fetches = matches!(asked.model, Some(Model::Fetch(_)));
    manifest.agreed = asked
        .agreed
        .needed(&asked.variant, fetches, asked.speech.is_some())
        .into_iter()
        .map(|(name, _)| name.to_string())
        .collect();
    manifest.agreed_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let replaces = at.is_file();
    if replaces {
        // nothing of it is taken away before this one is whole,
        // and what an installation that was ended left is settled
        // first
        let (old, left) = Manifest::open(&at)?;
        notes.extend(left);
        manifest.over(&old, &at);
    }
    // what is in the directory under a name that is to be written,
    // and is of no installation, is someone else's: nothing is
    // written then
    let mut writes: Vec<PathBuf> = names.clone();
    writes.push(PathBuf::from(Manifest::NAME));
    writes.push(PathBuf::from("THIRD-PARTY"));
    if asked.variant == "cuda" {
        writes.push(PathBuf::from("NVIDIA-CUDA-LICENCE"));
    }
    if asked.uninstaller.is_some() {
        writes.push(PathBuf::from(system::executable(UNINSTALLER)));
    }
    for name in &writes {
        let path = places.files.join(name);
        if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_dir())
            && !manifest.owned(&Entry::File(path.clone()))
        {
            return Err(Error::invalid(format!(
                "{} is there already and is no file of an installation of aildb: nothing was written",
                path.display()
            )));
        }
    }
    // nor where the disk of the directory has no room for the files:
    // those of the payload, as the archive says their bytes, which
    // is on another disk where it was fetched, and the uninstaller.
    // An installation that is there stays until this one is whole,
    // so the room is asked for all of them
    let uninstaller = asked
        .uninstaller
        .as_ref()
        .and_then(|installer| fs::metadata(installer).ok())
        .map_or(0, |installer| installer.len());
    let unpacked = files
        .iter()
        .fold(uninstaller, |all, (_, bytes)| all.saturating_add(*bytes));
    crate::payload::room_for(unpacked, system::room(&places.files), &places.files)?;
    let mut write = || -> Result<()> {
        for dir in made.iter().filter(|dir| dir.is_dir()) {
            manifest.add(Entry::Directory(dir.clone()))?;
        }
        manifest.directory(&places.files)?;
        // from here on each entry is on the disk before what it
        // names: over another installation in a file beside its
        // manifest, which stays as it is until this one is whole
        manifest.bind(&at);
        if replaces {
            manifest.add(Entry::File(at.clone()))?;
        } else {
            manifest.claim(&at)?;
        }
        manifest.save(&at)?;
        said(Said::Part("Writing the files"));
        asked.payload.unpack(&places.files, &mut manifest)?;
        // the licences of what the executables are compiled from
        // stay with them, as the texts this installer showed
        manifest.file(
            &places.files.join("THIRD-PARTY"),
            licences::THIRD_PARTY.as_bytes(),
        )?;
        if asked.variant == "cuda" {
            let text = licences::cuda().texts[0].1;
            manifest.file(&places.files.join("NVIDIA-CUDA-LICENCE"), text.as_bytes())?;
        }
        if let Some(installer) = &asked.uninstaller {
            let copy = places.files.join(system::executable(UNINSTALLER));
            manifest.claim(&copy)?;
            fs::copy(installer, &copy)
                .map_err(|e| Error::io(format!("cannot write {}", copy.display()), e))?;
        }
        manifest.save(&at)?;
        said(Said::Part("Making the commands and the shortcut"));
        system::integrate(env, places, asked.wanted, &mut manifest, &mut notes)?;
        manifest.save(&at)
    };
    if let Err(e) = write() {
        return Err(undone(&mut manifest, e));
    }
    Ok(Done {
        places: places.clone(),
        manifest,
        notes,
    })
}

/// What an installation that failed for `e` wrote is taken away, and
/// the error is `e`; where a file of the installation that was there
/// cannot be put back, the error says that as well.
fn undone(manifest: &mut Manifest, e: Error) -> Error {
    match manifest.rollback() {
        Ok(_) => e,
        Err(Error::Io(text, io)) => Error::Io(format!("{e}; and {text}"), io),
        Err(other) => other,
    }
}

/// The installation of a directory, or of where the system keeps one,
/// taken away by its manifest. It returns a line for each thing that
/// could not be removed.
pub fn uninstall(env: &Env, dir: Option<&Path>) -> Result<Vec<String>> {
    uninstall_knowing(env, dir, &model::sums())
}

/// The parts of fetches that the manifest keeps and that are there
/// with a byte, each with its bytes.
fn parts_kept(manifest: &Manifest) -> Vec<(PathBuf, u64)> {
    manifest
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Kept(path) if model::fetching(path) => Some(path),
            _ => None,
        })
        .filter_map(|path| {
            let file = fs::symlink_metadata(path).ok()?;
            (file.is_file() && file.len() > 0).then(|| (path.clone(), file.len()))
        })
        .collect()
}

/// What fetches that did not come to their end left, taken away:
/// in the directory of the installer, what `cache::clean` says, and
/// in the installation of `dir`, or of the place of the system, the
/// parts of the files of a model that its manifest keeps, each
/// while it is the part that was left, by what the manifest says of
/// it. A part that is another file by now stays and is listed no
/// more. No file of a model that is whole is touched, and nothing
/// that no record or manifest says is the installer's. The lines
/// say what was taken away and what was left, and why. After it a
/// fetch begins from its first byte.
pub fn clean(env: &Env, dir: Option<&Path>) -> Result<Vec<String>> {
    let mut lines = crate::cache::clean(env);
    // where the place of the system is not known and none is named,
    // there is no installation to look at, and what was taken away
    // is still said
    let places = match system::places(env, dir) {
        Ok(places) => places,
        Err(_) if dir.is_none() => return Ok(lines),
        Err(e) => return Err(e),
    };
    let at = places.files.join(Manifest::NAME);
    if !at.is_file() {
        return Ok(lines);
    }
    // an installer that is at work in the directory is left to it
    let _lock = system::lock(&places.files)?;
    let (mut manifest, left) = Manifest::open(&at)?;
    lines.extend(left);
    let parts: Vec<PathBuf> = manifest
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Kept(path) if model::fetching(path) => Some(path.clone()),
            _ => None,
        })
        .collect();
    for part in parts {
        if let Ok(file) = fs::symlink_metadata(&part) {
            if !manifest.own_part(&part) {
                lines.push(format!(
                    "left {}: it is not the part that an installation left any more, and is no file of this installation now",
                    part.display()
                ));
            } else if let Err(e) = fs::remove_file(&part) {
                lines.push(format!("left {}: {e}", part.display()));
                continue;
            } else {
                lines.push(format!("removed {}, {} bytes", part.display(), file.len()));
            }
        }
        manifest.release(&part)?;
    }
    let fetching = Entry::Directory(places.models.join(model::FETCHING));
    if let Entry::Directory(dir) = &fetching
        && manifest.entries.contains(&fetching)
        && fs::remove_dir(dir).is_ok()
    {
        manifest.entries.retain(|entry| *entry != fetching);
    }
    manifest.save(&at)?;
    Ok(lines)
}

/// `uninstall`, with other sums than those of the models that the
/// installer offers for a file that a manifest of before lists with
/// no sum: a test has no file with a sum that is pinned.
pub fn uninstall_knowing(env: &Env, dir: Option<&Path>, offered: &[String]) -> Result<Vec<String>> {
    let places = system::places(env, dir)?;
    let at = places.files.join(Manifest::NAME);
    // before anything is asked of the directory: an installer that
    // is at work in it is neither undone nor taken away
    let mut lock = system::lock(&places.files)?;
    if !at.is_file() {
        return Err(Error::invalid(format!(
            "nothing is installed in {}",
            places.files.display()
        )));
    }
    // an installation over it that was ended is settled first
    let (mut manifest, mut left) = Manifest::open(&at)?;
    manifest.offered = offered.to_vec();
    left.extend(manifest.undo());
    // a directory that only the file of the lock kept there goes
    // with the lock: of those the manifest lists, the ones the file
    // is in, which are above the directory of the installation
    lock.after(
        manifest
            .entries
            .iter()
            .rev()
            .filter_map(|entry| match entry {
                Entry::Directory(dir) => Some(dir.clone()),
                _ => None,
            }),
    );
    Ok(left)
}
