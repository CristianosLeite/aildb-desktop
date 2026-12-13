//! The manifest of an installation, the file `installed.json` beside
//! the executables: everything the installer wrote on the machine, in
//! the order it was written. The uninstaller takes away what it
//! lists, from the last entry to the first, and nothing else.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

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

#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// The installation this one is written over, while it is
    /// written. It is no part of the file.
    over: Over,
}

/// What an installation over another knows of the other until it
/// is whole: what the other wrote, which is the only thing that may
/// be written over, and where each file that was written over is
/// kept, so that the other is put back if this one fails.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Over {
    owned: Vec<Entry>,
    /// The directory of the files that were written over.
    aside: Option<PathBuf>,
    /// Each of them: where it was, and where it is kept.
    saved: Vec<(PathBuf, PathBuf)>,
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
            over: Over::default(),
        }
    }

    /// This installation is written over `old`. It begins with what
    /// the other keeps for every version: the files that are kept,
    /// the directories that are still there and the MCP servers that
    /// clients were given. Nothing of the other is taken away yet:
    /// a file of it that this one writes is first moved into
    /// `aside`, and what this one did not write again is taken away
    /// by `settle`, once it is whole.
    pub fn over(&mut self, old: &Manifest, aside: PathBuf) {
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
        self.over = Over {
            owned: old.entries.clone(),
            aside: Some(aside),
            saved: Vec::new(),
        };
    }

    /// Whether the installation that is written over wrote this.
    pub fn owned(&self, entry: &Entry) -> bool {
        self.over.owned.contains(entry)
    }

    /// A file that is about to be written, which becomes an entry
    /// before it is there. A file of that name that the installation
    /// written over wrote is moved aside first; any other file of
    /// that name is someone else's, and it is an error to write it.
    pub fn claim(&mut self, path: &Path) -> Result<()> {
        text(path)?;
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
        self.entries.push(entry);
        Ok(())
    }

    fn set_aside(&mut self, path: &Path) -> Result<()> {
        let failed = |e| Error::io(format!("cannot keep a copy of {}", path.display()), e);
        // without a directory for them nothing is put back, so
        // nothing is written over
        let Some(aside) = self.over.aside.clone() else {
            return Err(failed(std::io::Error::other("no directory was named")));
        };
        fs::create_dir_all(&aside).map_err(failed)?;
        let to = aside.join(self.over.saved.len().to_string());
        // a rename where the two are on one file system, which also
        // moves a program that is running; a copy otherwise
        if fs::rename(path, &to).is_err() {
            fs::copy(path, &to).map_err(failed)?;
            fs::remove_file(path).map_err(failed)?;
        }
        self.over.saved.push((path.to_path_buf(), to));
        Ok(())
    }

    /// The installation is whole: what the one it was written over
    /// wrote, and this one did not write again, is taken away, and so
    /// are the files that were kept aside. It returns a line for each
    /// entry that could not be undone.
    pub fn settle(&mut self) -> Vec<String> {
        let over = std::mem::take(&mut self.over);
        let mut left = Vec::new();
        for entry in over.owned.iter().rev() {
            if self.entries.contains(entry) || matches!(entry, Entry::Directory(_)) {
                continue;
            }
            // a file that is kept and gone, and nothing else, is
            // not among the entries by now
            if let Err(line) = undo(entry) {
                left.push(line);
            }
        }
        if let Some(aside) = over.aside {
            let _ = fs::remove_dir_all(aside);
        }
        left
    }

    /// The installation failed: what it wrote is taken away, the
    /// last entry first, but what the installation it was written
    /// over wrote too, and each file of that one that was written
    /// over is put back. Without another installation it is `undo`.
    pub fn rollback(&mut self) -> Vec<String> {
        let over = std::mem::take(&mut self.over);
        let mut left = Vec::new();
        for entry in self.entries.iter().rev() {
            if over.owned.contains(entry) {
                continue;
            }
            if let Err(line) = undo(entry) {
                left.push(line);
            }
        }
        for (path, kept) in over.saved.iter().rev() {
            let back = fs::rename(kept, path).or_else(|_| {
                fs::copy(kept, path)
                    .map(|_| ())
                    .and_then(|()| fs::remove_file(kept))
            });
            if let Err(e) = back {
                left.push(format!(
                    "cannot put {} back from {}: {e}",
                    path.display(),
                    kept.display()
                ));
            }
        }
        if let Some(aside) = over.aside {
            // it stays if a file could not be put back
            let _ = fs::remove_dir(aside);
        }
        self.entries.clear();
        left
    }

    pub fn load(path: &Path) -> Result<Manifest> {
        let not_one = || Error::invalid(format!("{} is no manifest", path.display()));
        let bytes =
            fs::read(path).map_err(|e| Error::io(format!("cannot read {}", path.display()), e))?;
        let v: Json = serde_json::from_slice(&bytes).map_err(|_| not_one())?;
        let mut entries = Vec::new();
        for e in v["entries"].as_array().ok_or_else(not_one)? {
            let path = |v: &Json| v.as_str().map(PathBuf::from).ok_or_else(not_one);
            let entry = if !e["directory"].is_null() {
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
                    text: e["line"]["text"].as_str().ok_or_else(not_one)?.to_string(),
                }
            } else if !e["path"].is_null() {
                Entry::Path(path(&e["path"])?)
            } else if let Some(key) = e["key"].as_str() {
                Entry::Key(key.to_string())
            } else if !e["server"].is_null() {
                Entry::Server {
                    command: path(&e["server"]["command"])?,
                    remove: e["server"]["remove"]
                        .as_array()
                        .ok_or_else(not_one)?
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
                return Err(not_one());
            };
            entries.push(entry);
        }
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
            entries,
            over: Over::default(),
        })
    }

    /// The manifest written, by a file beside it that takes its name.
    pub fn save(&self, path: &Path) -> Result<()> {
        let mut entries = Vec::new();
        for e in &self.entries {
            entries.push(match e {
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
            });
        }
        let v = json!({
            "version": self.version,
            "variant": self.variant,
            "agreed": {"at": self.agreed_at, "licences": self.agreed},
            "entries": entries,
        });
        let beside = path.with_extension("json.tmp");
        fs::write(&beside, format!("{v:#}\n"))
            .and_then(|()| fs::rename(&beside, path))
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
        fs::create_dir(path)
            .map_err(|e| Error::io(format!("cannot make {}", path.display()), e))?;
        self.entries.push(Entry::Directory(path.to_path_buf()));
        Ok(())
    }

    /// A file of the installer's own that is about to be written, at
    /// a name that only it writes: it is an entry before it is
    /// there, so that a part of it is taken away too.
    pub fn written(&mut self, path: &Path) {
        let entry = Entry::File(path.to_path_buf());
        if !self.entries.contains(&entry) {
            self.entries.push(entry);
        }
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
            if self.owned(&entry) && !self.entries.contains(&entry) {
                self.entries.push(entry);
            }
            return Ok(());
        }
        if !all.is_empty() && !all.ends_with('\n') {
            all.push('\n');
        }
        all.push_str(line);
        all.push('\n');
        self.entries.push(entry);
        fs::write(file, all).map_err(failed)
    }

    /// A file of the user given another name, over whatever has that
    /// name.
    pub fn moved(&mut self, from: &Path, to: &Path) -> Result<()> {
        text(from)?;
        text(to)?;
        fs::rename(from, to)
            .map_err(|e| Error::io(format!("cannot move {}", from.display()), e))?;
        self.entries.push(Entry::Moved {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
        });
        Ok(())
    }

    /// A file that is about to be written and that an installation
    /// over this one keeps.
    pub fn kept(&mut self, path: &Path) -> Result<()> {
        text(path)?;
        let entry = Entry::Kept(path.to_path_buf());
        if !self.entries.contains(&entry) {
            self.entries.push(entry);
        }
        Ok(())
    }

    /// Everything the manifest lists taken away, the last entry
    /// first. It goes on after an entry that cannot be undone, and
    /// returns a line for each of those.
    pub fn undo(&self) -> Vec<String> {
        let mut left = Vec::new();
        for entry in self.entries.iter().rev() {
            if let Err(line) = undo(entry) {
                left.push(line);
            }
        }
        left
    }
}

fn undo(entry: &Entry) -> std::result::Result<(), String> {
    let gone = |done: std::io::Result<()>, path: &Path| match done {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(format!("cannot remove {}: {e}", path.display()))
        }
        _ => Ok(()),
    };
    match entry {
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
