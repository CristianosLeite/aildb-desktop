//! What the window has the library do, each a function that blocks
//! and gives back what is shown: no widget and no message is here, so
//! a test calls them as the window does.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use aildb::build::{Input, build as build_index};
use aildb::embed;
use aildb::error::Error;
use aildb::format::Measure;
use aildb::format::record::ValueRef;
use aildb::index::{self, Progress, Texts};
use aildb::search::filter::Filter;
use aildb::search::{Query, search};
use aildb::store::Index;

use crate::settings::Model;

/// An error as the window shows it: the line of the command and its
/// exit status.
fn said(e: Error) -> String {
    format!("{e} (status {})", e.status())
}

/// The model of the directory that was searched last, kept loaded.
#[derive(Clone, Default)]
pub struct Engines(Arc<Mutex<Option<(PathBuf, Texts)>>>);

impl Engines {
    /// The model let go, so that the next search loads one.
    pub fn forget(&self) {
        if let Ok(mut held) = self.0.lock() {
            *held = None;
        }
    }
}

/// A record of a result.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub rank: usize,
    pub score: f32,
    pub name: String,
    pub fields: Vec<(String, String)>,
    pub text: Option<String>,
}

/// What a search is asked for, as the window has it in its inputs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    /// Words for a directory, numbers with commas for a file.
    pub query: String,
    pub limit: String,
    /// Filters with spaces between them.
    pub filters: String,
    /// A share for an approximate search, or nothing.
    pub recall: String,
    /// For a directory: no refresh before the search.
    pub stale: bool,
}

fn rows(index: &Index, vector: &[f32], asked: &Asked) -> Result<Vec<Row>, Error> {
    let limit = match asked.limit.trim() {
        "" => 10,
        n => n
            .parse()
            .map_err(|_| Error::Usage(format!("{n:?} is no number of results")))?,
    };
    let filters = asked
        .filters
        .split_whitespace()
        .map(Filter::parse)
        .collect::<Result<Vec<Filter>, Error>>()?;
    let recall = match asked.recall.trim() {
        "" => None,
        r => Some(
            r.parse::<f32>()
                .map_err(|_| Error::Usage(format!("{r:?} is no share")))?,
        ),
    };
    let hits = search(
        index,
        &Query {
            vector,
            limit,
            filters: &filters,
            threads: 0,
            integers: true,
            probes: None,
            recall,
        },
    )?;
    let mut out = Vec::with_capacity(hits.len());
    for (rank, hit) in hits.iter().enumerate() {
        let s = &index.segments()[hit.segment];
        let record = index.records(s)?.get(hit.record as usize)?;
        let fields = record
            .fields
            .iter()
            .map(|(k, v)| {
                let v = match *v {
                    ValueRef::Text(t) => t.to_string(),
                    ValueRef::Integer(n) => n.to_string(),
                    ValueRef::Real(x) => x.to_string(),
                };
                (k.to_string(), v)
            })
            .collect();
        let text = match index.data(s)? {
            Some(d) => std::str::from_utf8(d.get(hit.record as usize)?)
                .ok()
                .map(str::to_string),
            None => None,
        };
        out.push(Row {
            rank: rank + 1,
            score: hit.score,
            name: record.name.to_string(),
            fields,
            text,
        });
    }
    Ok(out)
}

/// A search of an indexed directory for words. The index is refreshed
/// first unless `asked.stale`; the model stays loaded in `engines`.
pub fn search_directory(engines: &Engines, dir: &Path, asked: &Asked) -> Result<Vec<Row>, String> {
    let run = || -> Result<Vec<Row>, Error> {
        if asked.query.trim().is_empty() {
            return Err(Error::Usage("a search needs words".into()));
        }
        let options = embed::Options::default();
        let mut held = engines
            .0
            .lock()
            .map_err(|_| Error::Embedding("a search before this one failed badly".into()))?;
        if !held.as_ref().is_some_and(|(d, _)| d == dir) {
            *held = None;
            *held = Some((dir.to_path_buf(), Texts::open(dir, &options)?));
        }
        let Some((_, texts)) = held.as_mut() else {
            return Err(Error::Embedding("the model is not loaded".into()));
        };
        if asked.stale {
            texts.reload(dir, &options)?;
        } else {
            match texts.refresh(dir, &options) {
                Ok(_) | Err(Error::Busy(_)) => {}
                Err(e) => return Err(e),
            }
        }
        let vector = texts.query(&asked.query)?;
        drop(held);
        let index = Index::open(&index::index_path(dir))?;
        rows(&index, &vector, asked)
    };
    run().map_err(said)
}

/// A search of the file of an index for a vector, numbers with commas
/// between them.
pub fn search_file(path: &Path, asked: &Asked) -> Result<Vec<Row>, String> {
    let run = || -> Result<Vec<Row>, Error> {
        let vector = asked
            .query
            .split(',')
            .map(|t| {
                t.trim()
                    .parse::<f32>()
                    .map_err(|_| Error::Usage(format!("{t:?} in the query is not a number")))
            })
            .collect::<Result<Vec<f32>, Error>>()?;
        let index = Index::open(path)?;
        rows(&index, &vector, asked)
    };
    run().map_err(said)
}

/// What the window asks of `aildb index`, as it has it in its inputs:
/// an input that is empty leaves what the index has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Indexing {
    pub model: String,
    pub document_prefix: String,
    pub query_prefix: String,
    pub lines: String,
    pub bytes: String,
    pub store: bool,
    pub groups: bool,
    pub integers: bool,
}

impl Indexing {
    /// The inputs of a directory: what its index has, or what a new
    /// index gets, which is the model of the settings if its file is
    /// there.
    pub fn of(dir: &Path, model: Option<&Model>) -> Indexing {
        let path = index::index_path(dir);
        let config = Index::open(&path)
            .ok()
            .and_then(|i| index::state(&i.root().sections, &path).ok())
            .map(|(c, _)| c);
        match config {
            Some(c) => Indexing {
                model: c.model,
                document_prefix: c.document_prefix,
                query_prefix: c.query_prefix,
                lines: c.limits.lines.to_string(),
                bytes: c.limits.bytes.to_string(),
                store: c.store,
                groups: c.groups,
                integers: c.integers,
            },
            None => {
                let model = model.filter(|m| m.file.is_file());
                let of = |text: fn(&Model) -> String| model.map(text).unwrap_or_default();
                Indexing {
                    model: of(|m| m.file.to_string_lossy().into_owned()),
                    document_prefix: of(|m| m.document_prefix.clone()),
                    query_prefix: of(|m| m.query_prefix.clone()),
                    store: true,
                    groups: true,
                    ..Default::default()
                }
            }
        }
    }

    fn options(&self) -> Result<index::Options, Error> {
        let number = |text: &str, what: &str| match text.trim() {
            "" => Ok(None),
            n => n
                .parse::<usize>()
                .map(Some)
                .map_err(|_| Error::Usage(format!("{n:?} is no number of {what}"))),
        };
        Ok(index::Options {
            model: Some(self.model.trim().to_string()).filter(|m| !m.is_empty()),
            document_prefix: Some(self.document_prefix.clone()),
            query_prefix: Some(self.query_prefix.clone()),
            lines: number(&self.lines, "lines")?,
            bytes: number(&self.bytes, "bytes")?,
            store: Some(self.store),
            groups: Some(self.groups),
            integers: Some(self.integers),
            engine: embed::Options::default(),
            stop: None,
        })
    }
}

/// What a run of the index is told to end by: it is set, and the run
/// ends before its next part.
pub type Stop = std::sync::Arc<std::sync::atomic::AtomicBool>;

/// The name of the pair that says whether a run was stopped.
pub const STOPPED: &str = "stopped";

/// The index of a directory made or refreshed; what the run did, a
/// name and a number each. A run that `stop` ended leaves the index
/// as it published it last.
pub fn index(
    dir: &Path,
    asked: &Indexing,
    stop: &Stop,
    progress: &mut dyn FnMut(Progress),
) -> Result<Vec<(String, String)>, String> {
    let mut run = || -> Result<Vec<(String, String)>, Error> {
        let mut options = asked.options()?;
        options.stop = Some(stop.clone());
        let s = index::run(dir, &options, progress)?;
        let pairs: [(&str, String); 12] = [
            (STOPPED, s.stopped.to_string()),
            ("files", s.files.to_string()),
            ("records", s.records.to_string()),
            ("added", s.added.to_string()),
            ("changed", s.changed.to_string()),
            ("removed", s.removed.to_string()),
            ("unchanged", s.unchanged.to_string()),
            ("embedded", s.embedded.to_string()),
            ("passed over", s.passed_over.to_string()),
            ("made anew", s.rebuilt.to_string()),
            ("compacted", s.compacted.to_string()),
            ("bytes", s.bytes.to_string()),
        ];
        Ok(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    };
    run().map_err(said)
}

/// The file of a target: the index of a directory, or the file.
pub fn file_of(target: &Path) -> PathBuf {
    match target.is_dir() {
        true => index::index_path(target),
        false => target.to_path_buf(),
    }
}

/// What the browser shows of a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Browsed {
    /// What `aildb check` says, a name and a value each.
    pub report: Vec<(String, String)>,
    /// The records of one page, of those that were not taken out.
    pub records: Vec<Row>,
    /// How many records are before those, and how many there are.
    pub first: usize,
    pub total: usize,
}

/// The records of a page of the browser.
pub const BROWSED: usize = 200;

/// The file checked whole, as `aildb check` does it, and its first
/// records.
pub fn browse(path: &Path) -> Result<Browsed, String> {
    page(path, 0, true)
}

/// The page of the records of a file that starts after `first`
/// records, or the last page if there are not so many. With `check`
/// the file is checked whole first; without it the report is empty.
pub fn page(path: &Path, first: usize, check: bool) -> Result<Browsed, String> {
    let run = || -> Result<Browsed, Error> {
        let index = Index::open(path)?;
        let total = usize::try_from(index.root().live()).unwrap_or(usize::MAX);
        let first = first.min(total.saturating_sub(1)) / BROWSED * BROWSED;
        let mut report = Vec::new();
        if check {
            report = checked(&index)?;
        }
        let mut records = Vec::new();
        let mut before = 0;
        'all: for s in index.segments() {
            let all = index.records(s)?;
            let data = index.data(s)?;
            for (a, n) in s.live_ranges() {
                let (a, n) = (a as usize, n as usize);
                // the runs before the page are passed without a read
                if before + n <= first {
                    before += n;
                    continue;
                }
                for i in a + (first.saturating_sub(before))..a + n {
                    if records.len() == BROWSED {
                        break 'all;
                    }
                    let record = all.get(i)?;
                    records.push(Row {
                        rank: first + records.len() + 1,
                        score: 0.0,
                        name: record.name.to_string(),
                        fields: record
                            .fields
                            .iter()
                            .map(|(k, v)| {
                                let v = match *v {
                                    ValueRef::Text(t) => t.to_string(),
                                    ValueRef::Integer(n) => n.to_string(),
                                    ValueRef::Real(x) => x.to_string(),
                                };
                                (k.to_string(), v)
                            })
                            .collect(),
                        text: match &data {
                            Some(d) => std::str::from_utf8(d.get(i)?).ok().map(str::to_string),
                            None => None,
                        },
                    });
                }
                before += n;
            }
        }
        Ok(Browsed {
            report,
            records,
            first,
            total,
        })
    };
    run().map_err(said)
}

/// What `aildb check` says of a file, a name and a value each.
fn checked(index: &Index) -> Result<Vec<(String, String)>, Error> {
    {
        let r = index.verify()?;
        let mut report: Vec<(String, String)> = [
            ("dimension", r.dimension.to_string()),
            ("measure", r.measure.to_string()),
            ("records", r.records.to_string()),
            ("taken out", r.removed.to_string()),
            ("segments", r.segments.to_string()),
            ("groups", r.groups.to_string()),
            ("segments with int8", r.integers.to_string()),
            ("sequence", r.sequence.to_string()),
            ("bytes", r.bytes.to_string()),
            ("bytes after the root", r.tail.to_string()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        for (name, bytes) in &r.sections {
            report.push((format!("section {name}"), format!("{bytes} bytes")));
        }
        Ok(report)
    }
}

/// What the window asks of `aildb build`.
#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    pub out: String,
    pub records: String,
    pub vectors: String,
    pub dimension: String,
    pub measure: &'static str,
    pub integers: bool,
    pub groups: bool,
}

impl Default for Building {
    fn default() -> Building {
        Building {
            out: String::new(),
            records: String::new(),
            vectors: String::new(),
            dimension: String::new(),
            measure: "cosine",
            integers: false,
            groups: false,
        }
    }
}

pub const MEASURES: [&str; 3] = ["cosine", "l2", "dot"];

/// An index built from a file of records; what was written.
pub fn build(asked: &Building) -> Result<String, String> {
    let run = || -> Result<String, Error> {
        if asked.out.trim().is_empty() || asked.records.trim().is_empty() {
            return Err(Error::Usage(
                "a build needs the file of the records and the file to write".into(),
            ));
        }
        let dimension = match asked.dimension.trim() {
            "" => None,
            d => Some(
                d.parse::<u32>()
                    .map_err(|_| Error::Usage(format!("{d:?} is no dimension")))?,
            ),
        };
        let vectors = Some(asked.vectors.trim())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        let built = build_index(
            Path::new(asked.out.trim()),
            &Input {
                records: Path::new(asked.records.trim()),
                vectors: vectors.as_deref(),
                dimension,
                measure: Measure::from_name(asked.measure).unwrap_or(Measure::Cosine),
                integers: asked.integers,
                groups: asked.groups.then_some(0),
            },
        )?;
        Ok(format!(
            "{} records of the dimension {} in {} bytes",
            built.records, built.dimension, built.bytes
        ))
    };
    run().map_err(said)
}

/// The command `aildb`, whose `mcp` is the server: the executable of
/// that name beside this one, if one is there, as in a directory both
/// were unpacked into, and otherwise the name alone, which a client
/// then looks for where it looks for commands.
pub fn engine() -> PathBuf {
    let name = format!("aildb{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)));
    match beside {
        Some(path) if path.is_file() => path,
        _ => PathBuf::from("aildb"),
    }
}

/// A path as one argument of a command line that is typed: as it is
/// where no character of it means something to a shell, and in
/// single quotes otherwise, in which a shell of POSIX and PowerShell
/// both take every character for itself but the quote. A quote is
/// written as each of them reads one there: for a shell of POSIX
/// outside the quotes, and for PowerShell, which is the shell of
/// the line on Windows, twice. Double quotes would not do there: in
/// them PowerShell puts the value of a variable in the place of
/// `$name`.
pub fn shell_argument(text: &str, windows: bool) -> String {
    let plain = |c: char| {
        c.is_ascii_alphanumeric()
            || "_-.:/".contains(c)
            || if windows {
                "\\~".contains(c)
            } else {
                "@%+=,".contains(c)
            }
    };
    if !text.is_empty() && text.chars().all(plain) {
        text.to_string()
    } else if windows {
        format!("'{}'", text.replace('\'', "''"))
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

/// How the MCP server of a target is added to a client: a title and
/// the text to copy, for each client.
pub fn export(target: &Path, executable: &Path) -> Vec<(&'static str, String)> {
    let exe = executable.display().to_string();
    let path = target.display().to_string();
    let flag = if target.is_dir() { "-d" } else { "-s" };
    let quoted = |s: &str| serde_json::Value::from(s).to_string();
    vec![
        (
            // a line for a shell, which is not read as JSON is
            "Claude Code",
            format!(
                "claude mcp add aildb -- {} mcp {flag} {}",
                shell_argument(&exe, cfg!(windows)),
                shell_argument(&path, cfg!(windows))
            ),
        ),
        (
            "Codex (~/.codex/config.toml)",
            format!(
                "[mcp_servers.aildb]\ncommand = {}\nargs = [\"mcp\", \"{flag}\", {}]",
                quoted(&exe),
                quoted(&path)
            ),
        ),
        (
            "JSON (mcpServers)",
            format!(
                "{{\"mcpServers\":{{\"aildb\":{{\"command\":{},\"args\":[\"mcp\",\"{flag}\",{}]}}}}}}",
                quoted(&exe),
                quoted(&path)
            ),
        ),
    ]
}
