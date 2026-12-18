//! The manifest of an installation, the file `installed.json` beside
//! the executables: everything the installer wrote on the machine, in
//! the order it was written. The uninstaller takes away what it
//! lists, from the last entry to the first, and nothing else.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use std::collections::BTreeMap;

use aildb::error::{Error, Result};
use serde_json::{Value as Json, json};

/// One thing that was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A directory that was made; it is taken away when it is empty.
    Directory(PathBuf),
    /// A file that was written.
    File(PathBuf),
    /// A symbolic link that was made.
    Link(PathBuf),
    /// A line that was added to a file of the user.
    Line { file: PathBuf, text: String },
    /// A file that an installation over this one keeps, since it
    /// is the same for every version: a model that was fetched.
    Kept(PathBuf),
    /// A directory that was added to the value `Path` of a user of
    /// Windows.
    Path(PathBuf),
    /// A key of the registry of a user of Windows, with what is
    /// under it.
    Key(String),
    /// An MCP server that was added to a client; the command of the
    /// client with these arguments removes it.
    Server {
        command: PathBuf,
        remove: Vec<String>,
    },
    /// A file of the user that was in the way and was given another
    /// name; it gets its name back.
    Moved { from: PathBuf, to: PathBuf },
}

/// What the manifest says of the part of a file that is being
/// fetched: a number of bytes and their SHA-256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub bytes: u64,
    pub sha256: String,
    /// Whether they are the whole part, as an installation that
    /// returned left it: the part is that file only with this length
    /// and this sum, so that what was said of a part with no byte is
    /// said of no other file. Otherwise they are what the part began
    /// with when its first bytes were written, and the installer was
    /// ended before it said more: the part has these and what came
    /// after them.
    pub whole: bool,
}

#[derive(Clone, Debug)]
pub struct Manifest {
    /// The version of the installer that wrote it.
    pub version: String,
    /// The variant that was installed.
    pub variant: String,
    /// The licences that were agreed to for it, by their names, and
    /// when, in seconds since 1970.
    pub agreed: Vec<String>,
    pub agreed_at: u64,
    pub entries: Vec<Entry>,
    /// The SHA-256 of each file that is kept and whose bytes the
    /// installation knew when it listed it: the files of a model,
    /// and not the part of one that is being fetched. A file that
    /// has another sum by the time it would be removed or written
    /// over was changed since, and is someone's: it stays. The file
    /// of the manifest has them as the member `sums`, which a
    /// manifest of before 2026-12-16 has not and an installer of
    /// before does not read.
    pub sums: BTreeMap<PathBuf, String>,
    /// What is known of the part of a file that is being fetched,
    /// for each part that is kept: see `Left`. A fetch says what the
    /// part begins with before it writes the first bytes, and an
    /// installation that returns with the part there says the whole
    /// of it. The part is gone on with, and taken away, only while
    /// it is in the directory of the parts and is as the manifest
    /// says: another file under its name is someone's, and stays.
    /// The file of the manifest has them as the member `parts`,
    /// which a manifest of before 2026-12-16 has not and an
    /// installer of before does not read.
    pub parts: BTreeMap<PathBuf, Left>,
    /// The sums of the files of the models that this installer
    /// offers, for a file that is kept and has no sum in a manifest
    /// of before: it is taken away where it is one of them, and
    /// stays otherwise. It is no part of the file.
    pub offered: Vec<String>,
    /// The installation this one is written over, until it is
    /// whole and what is left of the other is taken away.
    over: Option<Over>,
    /// The file the manifest is kept in while it grows, which `add`
    /// writes after each entry. It is no part of the file.
    at: Option<PathBuf>,
    /// The directory of the installation, once the manifest is read
    /// from it or kept in it: what is listed below it is touched
    /// only where it is in it still. See `inside`.
    root: Option<PathBuf>,
}

/// Whether a path that is below the directory of the installation by
/// its name is in it in fact: a directory on the way to it that is a
/// link by now leads out of the installation, and what has that name
/// there is someone else's. The error is the line that says so. A
/// path that is not below the directory by its name is one of the
/// places outside it that an installation writes, a link to a
/// command or a line of a profile, and is not asked about.
fn inside(root: Option<&Path>, path: &Path) -> std::result::Result<(), String> {
    let Some(root) = root else {
        return Ok(());
    };
    let Some(parent) = path.parent().filter(|_| path != root) else {
        return Ok(());
    };
    if !path.starts_with(root) {
        return Ok(());
    }
    match (fs::canonicalize(root), fs::canonicalize(parent)) {
        (Ok(root), Ok(parent)) if !parent.starts_with(&root) => Err(format!(
            "{} is not in {} any more, since a directory on the way to it leads elsewhere: it was left as it is",
            path.display(),
            root.display()
        )),
        // in it, or not there at all
        _ => Ok(()),
    }
}

/// What an installation over another knows of the other until it
/// is whole: what the other wrote, which is the only thing that may
/// be written over, and where each file that was written over is
/// kept, so that the other is put back if this one fails. It is
/// written with the manifest, in a file beside the manifest of the
/// other, so that an installation that was ended is undone by the
/// next start: see `open`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Over {
    owned: Vec<Entry>,
    /// The file this manifest is written to until it is whole, and
    /// which then takes the name of the manifest of the other.
    journal: Option<PathBuf>,
    /// The directory of the files that were written over, which
    /// this installation made.
    aside: Option<PathBuf>,
    /// Each of them: where it was, and where it is kept.
    saved: Vec<(PathBuf, PathBuf)>,
}

/// A file made under a name that nothing had, beside `path`, with
/// these bytes, which then takes the name `path`: what was at a
/// name of its own is never written, and a file that could not be
/// given the name is taken away.
pub fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(format!(".{}", std::process::id()));
    for n in 0u32.. {
        let mut name = name.clone();
        name.push(format!("-{n}.tmp"));
        let beside = path.with_file_name(name);
        let mut file = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&beside)
        {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let done = file
            .write_all(bytes)
            .and_then(|()| file.sync_all())
            .and_then(|()| {
                drop(file);
                fs::rename(&beside, path)
            });
        if done.is_err() {
            let _ = fs::remove_file(&beside);
        }
        return done;
    }
    Err(std::io::Error::other("no name is free"))
}

/// A directory made in `dir` under a name that nothing had.
fn new_directory(dir: &Path, prefix: &str) -> std::io::Result<PathBuf> {
    for n in 0u32.. {
        let path = dir.join(format!("{prefix}-{}-{n}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("no name is free"))
}

/// A file given another name, over what has that name; a copy
/// where the two are not on one file system.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::rename(from, to).or_else(|_| {
        // a program that runs is not written over on every system
        let _ = fs::remove_file(to);
        fs::rename(from, to).or_else(|_| fs::copy(from, to).and_then(|_| fs::remove_file(from)))
    })
}

fn entry_json(e: &Entry) -> Result<Json> {
    Ok(match e {
        Entry::Directory(p) => json!({"directory": text(p)?}),
        Entry::File(p) => json!({"file": text(p)?}),
        Entry::Kept(p) => json!({"kept": text(p)?}),
        Entry::Link(p) => json!({"link": text(p)?}),
        Entry::Line { file, text: line } => {
            json!({"line": {"file": text(file)?, "text": line}})
        }
        Entry::Moved { from, to } => {
            json!({"moved": {"from": text(from)?, "to": text(to)?}})
        }
        Entry::Path(path) => json!({"path": text(path)?}),
        Entry::Key(key) => json!({"key": key}),
        Entry::Server { command, remove } => {
            json!({"server": {"command": text(command)?, "remove": remove}})
        }
    })
}

fn entry_of(e: &Json) -> Option<Entry> {
    let path = |v: &Json| v.as_str().map(PathBuf::from);
    Some(if !e["directory"].is_null() {
        Entry::Directory(path(&e["directory"])?)
    } else if !e["file"].is_null() {
        Entry::File(path(&e["file"])?)
    } else if !e["kept"].is_null() {
        Entry::Kept(path(&e["kept"])?)
    } else if !e["link"].is_null() {
        Entry::Link(path(&e["link"])?)
    } else if !e["line"].is_null() {
        Entry::Line {
            file: path(&e["line"]["file"])?,
            text: e["line"]["text"].as_str()?.to_string(),
        }
    } else if !e["path"].is_null() {
        Entry::Path(path(&e["path"])?)
    } else if let Some(key) = e["key"].as_str() {
        Entry::Key(key.to_string())
    } else if !e["server"].is_null() {
        Entry::Server {
            command: path(&e["server"]["command"])?,
            remove: e["server"]["remove"]
                .as_array()?
                .iter()
                .filter_map(|a| a.as_str().map(str::to_string))
                .collect(),
        }
    } else if !e["moved"].is_null() {
        Entry::Moved {
            from: path(&e["moved"]["from"])?,
            to: path(&e["moved"]["to"])?,
        }
    } else {
        return None;
    })
}

/// Two manifests are the same when they say the same: the file one
/// is kept in is no part of it.
impl PartialEq for Manifest {
    fn eq(&self, other: &Manifest) -> bool {
        (
            &self.version,
            &self.variant,
            &self.agreed,
            self.agreed_at,
            &self.entries,
            &self.over,
        ) == (
            &other.version,
            &other.variant,
            &other.agreed,
            other.agreed_at,
            &other.entries,
            &other.over,
        )
    }
}

fn text(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| {
        Error::invalid(format!(
            "the path {} is not UTF-8 and cannot be kept in the manifest",
            path.display()
        ))
    })
}

impl Manifest {
    /// The name of the file, in the directory of the executables.
    pub const NAME: &str = "installed.json";

    pub fn new(version: &str, variant: &str) -> Manifest {
        Manifest {
            version: version.to_string(),
            variant: variant.to_string(),
            agreed: Vec::new(),
            agreed_at: 0,
            entries: Vec::new(),
            sums: BTreeMap::new(),
            parts: BTreeMap::new(),
            offered: crate::model::sums(),
            over: None,
            at: None,
            root: None,
        }
    }

    /// The file beside a manifest in which an installation over it
    /// is kept until it is whole.
    pub fn journal(at: &Path) -> PathBuf {
        let mut name = at.as_os_str().to_os_string();
        name.push(".upgrade");
        PathBuf::from(name)
    }

    /// The manifest of an installation that is to be written over or
    /// taken away, once what an installation over it left unfinished
    /// is settled. One that was ended before it was whole is undone
    /// by the file it kept beside the manifest: what it wrote is
    /// taken away and each file it wrote over is put back. One that
    /// was ended once it was whole, before what was left of the other
    /// was taken away, is finished. The lines are what could not be
    /// undone. What it lists below its directory is given the name
    /// of the directory of `at`: see `rebase`. Where a file that was written over cannot be put
    /// back it is an error, and the file beside the manifest stays,
    /// so that the next start tries again.
    pub fn open(at: &Path) -> Result<(Manifest, Vec<String>)> {
        let mut left = Vec::new();
        let journal = Manifest::journal(at);
        if fs::symlink_metadata(&journal).is_ok() {
            let ours = Manifest::read(&journal)
                .ok()
                .filter(|unfinished| unfinished.over.is_some());
            let Some(mut unfinished) = ours else {
                return Err(Error::invalid(format!(
                    "{} is there already and is no file of an installation of aildb: nothing was written",
                    journal.display()
                )));
            };
            unfinished.rebase(at);
            unfinished.root = at.parent().map(Path::to_path_buf);
            if let Some(over) = &mut unfinished.over {
                over.journal = Some(journal);
            }
            left.extend(unfinished.rollback()?);
        }
        let mut manifest = Manifest::read(at)?;
        manifest.rebase(at);
        manifest.root = at.parent().map(Path::to_path_buf);
        if manifest.over.is_some() {
            left.extend(manifest.clean());
            manifest.save(at)?;
        }
        Ok((manifest, left))
    }

    /// The manifest is kept in this file from now on: each entry
    /// that `add` takes is written before what it names is.
    pub fn bind(&mut self, at: &Path) {
        self.at = Some(at.to_path_buf());
        self.root = at.parent().map(Path::to_path_buf);
    }

    /// An entry, which is in the file of the manifest before what it
    /// names is written.
    pub fn add(&mut self, entry: Entry) -> Result<()> {
        if !self.entries.contains(&entry) {
            self.entries.push(entry);
            self.persist()?;
        }
        Ok(())
    }

    fn persist(&self) -> Result<()> {
        match &self.at {
            Some(at) => self.save(at),
            None => Ok(()),
        }
    }

    /// This installation is written over `old`, whose manifest is
    /// the file `at`. It begins with what the other keeps for every
    /// version: the files that are kept, the directories that are
    /// still there and the MCP servers that clients were given.
    /// Nothing of the other is taken away yet, and its manifest
    /// stays as it is: this one is written beside it, a file of the
    /// other that this one writes is first moved aside, and what
    /// this one did not write again is taken away by `settle`, once
    /// it is whole.
    pub fn over(&mut self, old: &Manifest, at: &Path) {
        self.entries = old
            .entries
            .iter()
            .filter(|entry| match entry {
                Entry::Kept(path) => path.is_file(),
                Entry::Directory(path) => path.is_dir(),
                Entry::Server { .. } => true,
                _ => false,
            })
            .cloned()
            .collect();
        // every sum of the other, also of a file that is not there
        // now: what is under its name when the rest of the other is
        // taken away is compared with it
        self.sums = old.sums.clone();
        self.parts = old.parts.clone();
        self.over = Some(Over {
            owned: old.entries.clone(),
            journal: Some(Manifest::journal(at)),
            aside: None,
            saved: Vec::new(),
        });
    }

    /// The paths below the directory of the installation given the
    /// name of the directory the manifest was read from. A manifest
    /// lists itself, and so says by which name its directory was
    /// known when it was written: through a link, in an installer
    /// of before, or where it was before it was moved. That name may
    /// lead elsewhere by now, and what is undone or written over is
    /// what is in the directory of the manifest and nothing else.
    /// What is outside that directory, the links to the commands,
    /// a desktop entry, a line of a profile, stays as it was
    /// written.
    fn rebase(&mut self, at: &Path) {
        let Some(files) = at.parent() else {
            return;
        };
        let listed = |entry: &Entry| match entry {
            Entry::File(path) if path.file_name() == at.file_name() => {
                path.parent().map(Path::to_path_buf)
            }
            _ => None,
        };
        let known = self.entries.iter().find_map(listed).or_else(|| {
            self.over
                .as_ref()
                .and_then(|over| over.owned.iter().find_map(listed))
        });
        let Some(then) = known.filter(|then| then != files) else {
            return;
        };
        let name = |path: &mut PathBuf| {
            if let Ok(below) = path.strip_prefix(&then) {
                *path = files.join(below);
            }
        };
        let all = |entries: &mut Vec<Entry>| {
            for entry in entries {
                match entry {
                    Entry::Directory(path)
                    | Entry::File(path)
                    | Entry::Link(path)
                    | Entry::Kept(path)
                    | Entry::Line { file: path, .. } => name(path),
                    Entry::Moved { from, to } => {
                        name(from);
                        name(to);
                    }
                    Entry::Path(_) | Entry::Key(_) | Entry::Server { .. } => {}
                }
            }
        };
        all(&mut self.entries);
        self.sums = std::mem::take(&mut self.sums)
            .into_iter()
            .map(|(mut path, sum)| {
                name(&mut path);
                (path, sum)
            })
            .collect();
        self.parts = std::mem::take(&mut self.parts)
            .into_iter()
            .map(|(mut path, begins)| {
                name(&mut path);
                (path, begins)
            })
            .collect();
        if let Some(over) = &mut self.over {
            all(&mut over.owned);
            for (from, to) in &mut over.saved {
                name(from);
                name(to);
            }
            if let Some(aside) = &mut over.aside {
                name(aside);
            }
        }
    }

    /// Whether this installation is written over another and is not
    /// yet the one of the directory.
    pub fn replaces(&self) -> bool {
        self.over.is_some()
    }

    /// What the installation that is written over did when it gave
    /// the file `from` another name, if it did.
    pub fn moved_by_the_other(&self, from: &Path) -> Option<Entry> {
        self.over
            .as_ref()?
            .owned
            .iter()
            .find_map(|entry| match entry {
                Entry::Moved { from: was, .. } if was == from => Some(entry.clone()),
                _ => None,
            })
    }

    /// Whether the installation that is written over wrote this.
    pub fn owned(&self, entry: &Entry) -> bool {
        self.over
            .as_ref()
            .is_some_and(|over| over.owned.contains(entry))
    }

    /// A file that is about to be written, which becomes an entry
    /// before it is there. A file of that name that the installation
    /// written over wrote is moved aside first; any other file of
    /// that name is someone else's, and it is an error to write it.
    pub fn claim(&mut self, path: &Path) -> Result<()> {
        text(path)?;
        inside(self.root.as_deref(), path).map_err(Error::invalid)?;
        let entry = Entry::File(path.to_path_buf());
        if self.entries.contains(&entry) {
            return Ok(());
        }
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(format!("cannot look at {}", path.display()), e)),
            Ok(_) if self.owned(&entry) => self.set_aside(path)?,
            Ok(_) => {
                return Err(Error::invalid(format!(
                    "{} is there already and is no file of an installation of aildb: it was left as it is",
                    path.display()
                )));
            }
        }
        self.add(entry)
    }

    fn set_aside(&mut self, path: &Path) -> Result<()> {
        let failed = |e| Error::io(format!("cannot keep a copy of {}", path.display()), e);
        // without a directory for them nothing is put back, so
        // nothing is written over
        let nowhere = || failed(std::io::Error::other("no directory was named"));
        let over = self.over.as_mut().ok_or_else(nowhere)?;
        let aside = match &over.aside {
            Some(aside) => aside.clone(),
            None => {
                // a directory of this installation alone, beside the
                // manifest
                let dir = over.journal.as_deref().and_then(Path::parent);
                let aside = new_directory(dir.ok_or_else(nowhere)?, ".replaced").map_err(failed)?;
                over.aside = Some(aside.clone());
                aside
            }
        };
        let to = aside.join(over.saved.len().to_string());
        // where it goes is written first, so that it is put back
        // from there by whoever finds this installation unfinished
        over.saved.push((path.to_path_buf(), to.clone()));
        self.persist()?;
        rename(path, &to).map_err(failed)
    }

    /// The installation is whole: over another, its manifest takes
    /// the name of the manifest of the other, which is the moment
    /// from which it is the one installed. Until then `rollback`
    /// puts the other back.
    pub fn publish(&mut self, at: &Path) -> Result<()> {
        let Some(journal) = self.over.as_ref().and_then(|over| over.journal.clone()) else {
            return Ok(());
        };
        self.save(at)?;
        fs::rename(&journal, at)
            .map_err(|e| Error::io(format!("cannot write {}", at.display()), e))?;
        if let Some(over) = &mut self.over {
            over.journal = None;
        }
        Ok(())
    }

    /// After `publish`: what the other installation wrote, and this
    /// one did not write again, is taken away, and so are the files
    /// that were kept aside. It returns a line for each entry that
    /// could not be undone.
    pub fn settle(&mut self, at: &Path) -> Result<Vec<String>> {
        if self.over.is_none() {
            return Ok(Vec::new());
        }
        let left = self.clean();
        let entries = &self.entries;
        self.sums
            .retain(|path, _| entries.contains(&Entry::Kept(path.clone())));
        self.parts
            .retain(|path, _| entries.contains(&Entry::Kept(path.clone())));
        self.save(at)?;
        Ok(left)
    }

    /// What is left of the installation that this one was written
    /// over is taken away. It can be done again after it was ended.
    fn clean(&mut self) -> Vec<String> {
        let Some(over) = self.over.take() else {
            return Vec::new();
        };
        let mut left = Vec::new();
        for entry in over.owned.iter().rev() {
            if self.entries.contains(entry) || matches!(entry, Entry::Directory(_)) {
                continue;
            }
            // a file that is kept and gone, and nothing else, is
            // not among the entries by now
            if let Err(line) = undo(self.root.as_deref(), entry, self.known()) {
                left.push(line);
            }
        }
        // the files this installation put aside, and the directory
        // it made for them, which stays if it has anything else
        for (_, kept) in &over.saved {
            if inside(self.root.as_deref(), kept).is_ok() {
                let _ = fs::remove_file(kept);
            }
        }
        if let Some(aside) = over.aside
            && inside(self.root.as_deref(), &aside).is_ok()
        {
            let _ = fs::remove_dir(aside);
        }
        left
    }

    /// The installation failed: what it wrote is taken away, the
    /// last entry first, but what the installation it was written
    /// over wrote too, and each file of that one that was written
    /// over is put back. Without another installation it is `undo`.
    ///
    /// The lines are what this installation wrote and could not be
    /// taken away. A file of the other that cannot be put back is an
    /// error: what says where each of them is kept, the file beside
    /// the manifest and the directory of those files, then stays, and
    /// whoever opens the manifest next puts them back, or fails as
    /// this did. It can be done again: what is back already is left.
    pub fn rollback(&mut self) -> Result<Vec<String>> {
        let over = self.over.take().unwrap_or_default();
        self.at = None;
        let mut left = Vec::new();
        for entry in self.entries.iter().rev() {
            if over.owned.contains(entry) {
                continue;
            }
            if let Err(line) = undo(self.root.as_deref(), entry, self.known()) {
                left.push(line);
            }
        }
        let mut not_back = None;
        for (path, kept) in over.saved.iter().rev() {
            // one that was named and not yet moved is where it was
            if fs::symlink_metadata(kept).is_err() {
                continue;
            }
            let root = self.root.as_deref();
            let back = inside(root, path)
                .and_then(|()| inside(root, kept))
                .map_err(std::io::Error::other)
                .and_then(|()| rename(kept, path));
            if let Err(e) = back {
                not_back.get_or_insert((path, kept, e));
            }
        }
        self.entries.clear();
        if let Some((path, kept, e)) = not_back {
            return Err(Error::io(
                format!(
                    "the installation that was there is not whole: cannot put {} back from {}",
                    path.display(),
                    kept.display()
                ),
                e,
            ));
        }
        if let Some(aside) = over.aside {
            let _ = fs::remove_dir(aside);
        }
        if let Some(journal) = over.journal {
            let _ = fs::remove_file(journal);
        }
        Ok(left)
    }

    /// The manifest of a file, as an installation wrote it.
    pub fn load(path: &Path) -> Result<Manifest> {
        let mut manifest = Manifest::read(path)?;
        manifest.over = None;
        Ok(manifest)
    }

    fn read(path: &Path) -> Result<Manifest> {
        let not_one = || Error::invalid(format!("{} is no manifest", path.display()));
        let bytes =
            fs::read(path).map_err(|e| Error::io(format!("cannot read {}", path.display()), e))?;
        let v: Json = serde_json::from_slice(&bytes).map_err(|_| not_one())?;
        let entries_of = |v: &Json| -> Result<Vec<Entry>> {
            v.as_array()
                .ok_or_else(not_one)?
                .iter()
                .map(|e| entry_of(e).ok_or_else(not_one))
                .collect()
        };
        let over = match &v["over"] {
            Json::Null => None,
            over => {
                let path = |v: &Json| v.as_str().map(PathBuf::from).ok_or_else(not_one);
                let mut saved = Vec::new();
                for pair in over["saved"].as_array().ok_or_else(not_one)? {
                    saved.push((path(&pair["from"])?, path(&pair["to"])?));
                }
                Some(Over {
                    owned: entries_of(&over["owned"])?,
                    journal: None,
                    aside: match &over["aside"] {
                        Json::Null => None,
                        aside => Some(path(aside)?),
                    },
                    saved,
                })
            }
        };
        Ok(Manifest {
            version: v["version"].as_str().ok_or_else(not_one)?.to_string(),
            variant: v["variant"].as_str().ok_or_else(not_one)?.to_string(),
            agreed: v["agreed"]["licences"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|name| name.as_str().map(str::to_string))
                .collect(),
            agreed_at: v["agreed"]["at"].as_u64().unwrap_or(0),
            entries: entries_of(&v["entries"])?,
            sums: v["sums"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(path, sum)| Some((PathBuf::from(path), sum.as_str()?.to_string())))
                .collect(),
            parts: v["parts"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(path, left)| {
                    // what says not whether it is the whole part is
                    // of a manifest of before the parts had a
                    // directory of their own, and says nothing
                    let left = Left {
                        bytes: left["bytes"].as_u64()?,
                        sha256: left["sha256"].as_str()?.to_string(),
                        whole: left["whole"].as_bool()?,
                    };
                    Some((PathBuf::from(path), left))
                })
                .collect(),
            offered: crate::model::sums(),
            over,
            at: None,
            root: None,
        })
    }

    /// The manifest written, by a file beside it that takes its
    /// name. Over another installation, and until `settle`, it is
    /// written beside the manifest of the other, with what puts
    /// the other back.
    pub fn save(&self, path: &Path) -> Result<()> {
        let all = |entries: &[Entry]| entries.iter().map(entry_json).collect::<Result<Vec<_>>>();
        let mut v = json!({
            "version": self.version,
            "variant": self.variant,
            "agreed": {"at": self.agreed_at, "licences": self.agreed},
            "entries": all(&self.entries)?,
        });
        if !self.sums.is_empty() {
            let mut sums = serde_json::Map::new();
            for (path, sum) in &self.sums {
                sums.insert(text(path)?.to_string(), json!(sum));
            }
            v["sums"] = Json::Object(sums);
        }
        if !self.parts.is_empty() {
            let mut parts = serde_json::Map::new();
            for (path, left) in &self.parts {
                parts.insert(
                    text(path)?.to_string(),
                    json!({"bytes": left.bytes, "sha256": left.sha256, "whole": left.whole}),
                );
            }
            v["parts"] = Json::Object(parts);
        }
        let mut path = path;
        if let Some(over) = &self.over {
            let mut saved = Vec::new();
            for (from, to) in &over.saved {
                saved.push(json!({"from": text(from)?, "to": text(to)?}));
            }
            v["over"] = json!({
                "owned": all(&over.owned)?,
                "aside": match &over.aside {
                    Some(aside) => json!(text(aside)?),
                    None => Json::Null,
                },
                "saved": saved,
            });
            if let Some(journal) = &over.journal {
                path = journal;
            }
        }
        replace(path, format!("{v:#}\n").as_bytes())
            .map_err(|e| Error::io(format!("cannot write {}", path.display()), e))
    }

    /// The directory made, with those above it that are missing; each
    /// that was made is an entry.
    pub fn directory(&mut self, path: &Path) -> Result<()> {
        if path.is_dir() {
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            self.directory(parent)?;
        }
        text(path)?;
        inside(self.root.as_deref(), path).map_err(Error::invalid)?;
        fs::create_dir(path)
            .map_err(|e| Error::io(format!("cannot make {}", path.display()), e))?;
        self.add(Entry::Directory(path.to_path_buf()))
    }

    /// A file written with these bytes, in a directory that is made
    /// if it is missing, where `claim` lets it be written.
    pub fn file(&mut self, path: &Path, bytes: &[u8]) -> Result<()> {
        text(path)?;
        if let Some(parent) = path.parent() {
            self.directory(parent)?;
        }
        self.claim(path)?;
        fs::write(path, bytes).map_err(|e| Error::io(format!("cannot write {}", path.display()), e))
    }

    /// A line added at the end of a file of the user, which is made if
    /// it is missing. A file that has the line already is left, and
    /// nothing is an entry.
    pub fn line(&mut self, file: &Path, line: &str) -> Result<()> {
        text(file)?;
        let failed = |e| Error::io(format!("cannot change {}", file.display()), e);
        let mut all = match fs::read_to_string(file) {
            Ok(all) => all,
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            Err(e) => return Err(failed(e)),
        };
        let entry = Entry::Line {
            file: file.to_path_buf(),
            text: line.to_string(),
        };
        if all.lines().any(|l| l == line) {
            // the line of the installation that is written over is
            // this one's now
            if self.owned(&entry) {
                self.add(entry)?;
            }
            return Ok(());
        }
        if !all.is_empty() && !all.ends_with('\n') {
            all.push('\n');
        }
        all.push_str(line);
        all.push('\n');
        self.add(entry)?;
        fs::write(file, all).map_err(failed)
    }

    /// A file of the user given another name, over whatever has that
    /// name.
    pub fn moved(&mut self, from: &Path, to: &Path) -> Result<()> {
        text(from)?;
        text(to)?;
        // the entry first: one whose file was not moved yet undoes
        // nothing
        self.add(Entry::Moved {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
        })?;
        fs::rename(from, to).map_err(|e| Error::io(format!("cannot move {}", from.display()), e))
    }

    /// A file that is about to be written and that an installation
    /// over this one keeps.
    pub fn kept(&mut self, path: &Path) -> Result<()> {
        text(path)?;
        inside(self.root.as_deref(), path).map_err(Error::invalid)?;
        self.add(Entry::Kept(path.to_path_buf()))
    }

    /// A file that is kept and whose bytes have this SHA-256, as
    /// the installation just read them: it is taken away, or written
    /// over, only while it has that sum.
    pub fn kept_as(&mut self, path: &Path, sha256: &str) -> Result<()> {
        text(path)?;
        inside(self.root.as_deref(), path).map_err(Error::invalid)?;
        let entry = Entry::Kept(path.to_path_buf());
        let sum = self.sums.insert(path.to_path_buf(), sha256.to_string());
        if sum.as_deref() != Some(sha256) || !self.entries.contains(&entry) {
            self.entries.retain(|e| *e != entry);
            self.entries.push(entry);
            self.persist()?;
        }
        Ok(())
    }

    /// The part of a file that is being fetched, which is kept, and
    /// what it begins with: so many bytes, with this SHA-256.
    pub fn part_as(&mut self, path: &Path, bytes: u64, sha256: &str) -> Result<()> {
        self.part_known(path, bytes, sha256, false)
    }

    /// The part of a file whose fetch ended before the file was
    /// whole, which is kept, and the whole of it: its bytes, with
    /// this SHA-256.
    pub fn part_left(&mut self, path: &Path, bytes: u64, sha256: &str) -> Result<()> {
        self.part_known(path, bytes, sha256, true)
    }

    fn part_known(&mut self, path: &Path, bytes: u64, sha256: &str, whole: bool) -> Result<()> {
        text(path)?;
        inside(self.root.as_deref(), path).map_err(Error::invalid)?;
        let entry = Entry::Kept(path.to_path_buf());
        let begins = Left {
            bytes,
            sha256: sha256.to_string(),
            whole,
        };
        let listed = self.entries.contains(&entry);
        if !listed || self.parts.get(path) != Some(&begins) {
            self.parts.insert(path.to_path_buf(), begins);
            if !listed {
                self.entries.push(entry);
            }
            self.persist()?;
        }
        Ok(())
    }

    /// Whether the file under the name of a part that is kept is the
    /// part that an installation left: a file in the directory of
    /// the parts that is the whole of what the manifest says was
    /// left, by its length and its sum, or, where the installer was
    /// ended while it fetched, one that begins with what the
    /// manifest says the part began with; or a file that has no
    /// byte, which nothing is lost with. A part beside its file, as
    /// an installer of before left it, is not, whatever a manifest
    /// says of it, nor is one that cannot be read.
    pub fn own_part(&self, path: &Path) -> bool {
        self.known().own_part(path)
    }

    /// A file that was kept is no file of this installation any
    /// more: what has its name is not taken away with it.
    pub fn release(&mut self, path: &Path) -> Result<()> {
        let entry = Entry::Kept(path.to_path_buf());
        let sum = self.sums.remove(path).is_some() | self.parts.remove(path).is_some();
        if sum || self.entries.contains(&entry) {
            self.entries.retain(|e| *e != entry);
            self.persist()?;
        }
        Ok(())
    }

    /// Whether the file that is kept under this name is the one
    /// that an installation listed, as far as the manifest says:
    /// it has the sum that was kept of it, or, in a manifest of
    /// before, which kept none, the sum of a model that this
    /// installer offers. A file that cannot be read is not.
    pub fn same(&self, path: &Path) -> bool {
        self.known().same(path)
    }

    fn known(&self) -> Known<'_> {
        Known {
            sums: &self.sums,
            parts: &self.parts,
            offered: &self.offered,
        }
    }

    /// Everything the manifest lists taken away, the last entry
    /// first. It goes on after an entry that cannot be undone, and
    /// returns a line for each of those.
    pub fn undo(&self) -> Vec<String> {
        let mut left = Vec::new();
        for entry in self.entries.iter().rev() {
            if let Err(line) = undo(self.root.as_deref(), entry, self.known()) {
                left.push(line);
            }
        }
        left
    }
}

/// What a manifest knows of the bytes of the files it keeps.
#[derive(Clone, Copy)]
struct Known<'a> {
    sums: &'a BTreeMap<PathBuf, String>,
    parts: &'a BTreeMap<PathBuf, Left>,
    offered: &'a [String],
}

impl Known<'_> {
    fn same(&self, path: &Path) -> bool {
        if self.part(path) {
            return self.own_part(path);
        }
        let Ok(sum) = aildb::embed::file_sha256(path) else {
            return false;
        };
        match self.sums.get(path) {
            Some(kept) => *kept == sum,
            None => self.offered.contains(&sum),
        }
    }

    /// Whether a file that is kept is the part of a file that is
    /// being fetched: one that the manifest says the start of, or,
    /// in a manifest of before, one that has the name of a part and
    /// no sum.
    fn part(&self, path: &Path) -> bool {
        self.parts.contains_key(path)
            || (path.extension().is_some_and(|e| e == "part") && !self.sums.contains_key(path))
    }

    fn own_part(&self, path: &Path) -> bool {
        let Ok(file) = fs::symlink_metadata(path) else {
            return false;
        };
        if !file.is_file() {
            return false;
        }
        if file.len() == 0 {
            return true;
        }
        // only where no other program writes: a name beside the
        // file of a model is one that another fetch of that file
        // takes too, and what is there is not known by its start
        if !crate::model::fetching(path) {
            return false;
        }
        let begins = |left: &Left| {
            matches!(
                crate::fetch::sha256_of_start(path, left.bytes),
                Ok(Some(now)) if now == left.sha256
            )
        };
        match self.parts.get(path) {
            Some(left) if left.whole => file.len() == left.bytes && begins(left),
            // what a part began with says nothing of a file where
            // it is no byte
            Some(left) => left.bytes > 0 && begins(left),
            None => false,
        }
    }

    /// Whether a file that is kept is taken away as every file is,
    /// with no look at its bytes: what is no file.
    fn unread(&self, path: &Path) -> bool {
        !fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
    }
}

fn undo(root: Option<&Path>, entry: &Entry, known: Known) -> std::result::Result<(), String> {
    match entry {
        Entry::Directory(path)
        | Entry::File(path)
        | Entry::Kept(path)
        | Entry::Link(path)
        | Entry::Line { file: path, .. } => inside(root, path)?,
        Entry::Moved { from, to } => {
            inside(root, from)?;
            inside(root, to)?;
        }
        Entry::Path(_) | Entry::Key(_) | Entry::Server { .. } => {}
    }
    let gone = |done: std::io::Result<()>, path: &Path| match done {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(format!("cannot remove {}: {e}", path.display()))
        }
        _ => Ok(()),
    };
    match entry {
        // a file of a model is taken away while it is the file that
        // was listed: one that was changed since, or that someone
        // put under the name, stays, and a line says so
        // and so is the part of a file that was being fetched,
        // which is the installation's while it begins as the
        // manifest says
        Entry::Kept(path) if !known.unread(path) && !known.same(path) => {
            Err(match known.part(path) {
                true => format!(
                    "{} is not the part of a file that an installation left any more, or is not where this installer keeps the parts of a fetch: it was left where it is",
                    path.display()
                ),
                false => format!(
                    "{} is not the file that was installed any more, or cannot be read: it was left where it is",
                    path.display()
                ),
            })
        }
        Entry::File(path) | Entry::Kept(path) => gone(
            // the uninstaller is among the files, and on a system
            // that removes no program while it runs it is put aside
            fs::remove_file(path).or_else(|e| match e.kind() {
                ErrorKind::NotFound => Err(e),
                _ => crate::system::aside(path, e),
            }),
            path,
        ),
        Entry::Link(path) => match fs::symlink_metadata(path) {
            Ok(m) if m.is_symlink() => gone(fs::remove_file(path), path),
            // what has the name now is not the link that was made
            _ => Ok(()),
        },
        Entry::Directory(path) => {
            // a directory that still has something in it was given
            // that by another program, and stays
            let _ = fs::remove_dir(path);
            Ok(())
        }
        Entry::Line { file, text } => {
            let failed = |e| format!("cannot change {}: {e}", file.display());
            let all = match fs::read_to_string(file) {
                Ok(all) => all,
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(failed(e)),
            };
            let kept: String = all
                .split_inclusive('\n')
                .filter(|l| l.trim_end_matches('\n') != text)
                .collect();
            if kept.is_empty() {
                // the file was made for the line
                gone(fs::remove_file(file), file)
            } else if kept != all {
                fs::write(file, kept).map_err(failed)
            } else {
                Ok(())
            }
        }
        Entry::Path(dir) => crate::system::undo_path(dir),
        Entry::Key(key) => crate::system::undo_key(key),
        Entry::Server { command, remove } => {
            let failed = |why: String| {
                format!(
                    "the MCP server was not removed from its client ({} {}): {why}",
                    command.display(),
                    remove.join(" ")
                )
            };
            match crate::detect::run(std::process::Command::new(command).args(remove)) {
                Ok(ran) if ran.status.success() => Ok(()),
                Ok(ran) => Err(failed(
                    String::from_utf8_lossy(&ran.stderr)
                        .lines()
                        .next()
                        .unwrap_or("its command failed")
                        .trim()
                        .to_string(),
                )),
                // a client that is gone has no server to remove
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
                Err(e) => Err(failed(e.to_string())),
            }
        }
        Entry::Moved { from, to } => {
            if fs::symlink_metadata(from).is_ok() || fs::symlink_metadata(to).is_err() {
                // the name is taken again, or what was moved is gone
                return Ok(());
            }
            fs::rename(to, from).map_err(|e| format!("cannot move {} back: {e}", to.display()))
        }
    }
}
