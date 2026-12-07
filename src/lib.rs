//! The desktop client of aildb (`docs/desktop.md`): a window in which
//! a directory is indexed and searched and the file of an index is
//! built, checked and searched. `App` is its state and `update` what a
//! message does to it; the work itself is in `work`, on a thread of
//! its own, and comes back as a message. Nothing here starts another
//! process: the window calls the library of aildb.

pub mod settings;
mod view;
pub mod work;

use std::path::{Path, PathBuf};

use iced::Task;
use iced::futures::StreamExt;

use aildb::error::{Error, Result};
use aildb::index::Progress;
use settings::{Settings, Tab};
use work::{Asked, Browsed, Building, Engines, Indexing, Row};

/// What the line at the foot of the window says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Working(String),
    Done(String),
    Failed(String),
}

#[derive(Clone, Debug)]
pub enum Message {
    Tab(Tab),
    Light(bool),
    // the targets
    Entry(String),
    AddEntry,
    PickDirectory,
    PickFile,
    Picked(Option<PathBuf>),
    Open(PathBuf),
    Pin(PathBuf),
    Remove(PathBuf),
    // a search
    Query(String),
    Limit(String),
    Filters(String),
    Recall(String),
    Stale(bool),
    Search,
    Found(std::result::Result<Vec<Row>, String>),
    Select(usize),
    // the index of a directory
    Model(String),
    PickModel,
    PickedModel(Option<PathBuf>),
    DocumentPrefix(String),
    QueryPrefix(String),
    Lines(String),
    Bytes(String),
    Store(bool),
    Groups(bool),
    Integers(bool),
    RunIndex,
    StopIndex,
    Progress(Progress),
    Indexed(std::result::Result<Vec<(String, String)>, String>),
    // the browser
    Browse,
    /// The page after the one that is shown, or the one before it.
    BrowsePage(bool),
    Browsed(std::result::Result<Browsed, String>),
    SelectRecord(usize),
    // a build
    BuildOut(String),
    BuildRecords(String),
    BuildVectors(String),
    BuildDimension(String),
    BuildMeasure(&'static str),
    BuildIntegers(bool),
    BuildGroups(bool),
    RunBuild,
    Built(std::result::Result<String, String>),
    // the MCP server
    Copy(usize),
}

pub struct App {
    pub settings: Settings,
    settings_path: Option<PathBuf>,
    engines: Engines,
    pub entry: String,
    pub asked: Asked,
    pub results: Vec<Row>,
    pub selected: Option<usize>,
    pub indexing: Indexing,
    pub progress: Option<Progress>,
    /// What ends the run of the index that is under way.
    pub stop: Option<work::Stop>,
    pub summary: Vec<(String, String)>,
    pub browsed: Browsed,
    pub record: Option<usize>,
    pub building: Building,
    pub copied: Option<usize>,
    pub status: Status,
}

/// `work` done on a thread of its own; its result is the message. The
/// thread is started when the task is run, so a task that is let go
/// did nothing.
fn job<T: Send + 'static>(
    work: impl FnOnce() -> std::result::Result<T, String> + Send + 'static,
    done: impl FnOnce(std::result::Result<T, String>) -> Message + Send + 'static,
) -> Task<Message> {
    Task::perform(
        async move {
            let (tx, rx) = iced::futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(work());
            });
            rx.await
                .unwrap_or_else(|_| Err("the work ended without a result".to_string()))
        },
        done,
    )
}

impl App {
    /// The window with the settings of the file `settings_path`, to
    /// which they are written when they change; without a path nothing
    /// is kept.
    pub fn new(settings_path: Option<PathBuf>) -> App {
        let settings = settings_path
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        let indexing = match settings.selected.as_deref() {
            Some(p) if p.is_dir() => Indexing::of(p),
            _ => Indexing::of(Path::new("")),
        };
        App {
            settings,
            settings_path,
            engines: Engines::default(),
            entry: String::new(),
            asked: Asked::default(),
            results: Vec::new(),
            selected: None,
            indexing,
            progress: None,
            stop: None,
            summary: Vec::new(),
            browsed: Browsed::default(),
            record: None,
            building: Building::default(),
            copied: None,
            status: Status::Idle,
        }
    }

    /// The target in use.
    pub fn target(&self) -> Option<&Path> {
        self.settings.selected.as_deref()
    }

    pub fn busy(&self) -> bool {
        matches!(self.status, Status::Working(_))
    }

    /// The engine that searches of this window keep loaded, for a test
    /// that does the work of a message itself.
    pub fn engines(&self) -> &Engines {
        &self.engines
    }

    fn save(&mut self) {
        if let Some(path) = &self.settings_path
            && let Err(e) = self.settings.save(path)
        {
            self.status = Status::Failed(format!("cannot write {}: {e}", path.display()));
        }
    }

    fn open(&mut self, path: &Path) {
        self.settings.open(path);
        self.indexing = Indexing::of(path);
        self.results.clear();
        self.selected = None;
        self.summary.clear();
        self.progress = None;
        self.browsed = Browsed::default();
        self.record = None;
        self.copied = None;
        self.status = Status::Idle;
        self.save();
    }

    fn browse(&mut self) -> Task<Message> {
        let Some(target) = self.target() else {
            return Task::none();
        };
        let file = work::file_of(target);
        self.status = Status::Working(format!("checking {}", file.display()));
        job(move || work::browse(&file), Message::Browsed)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tab(tab) => {
                self.settings.tab = tab;
                self.save();
                if tab == Tab::Browser && self.browsed.report.is_empty() && !self.busy() {
                    return self.browse();
                }
            }
            Message::Light(light) => {
                self.settings.light = light;
                self.save();
            }
            Message::Entry(text) => self.entry = text,
            Message::AddEntry => {
                let path = PathBuf::from(self.entry.trim());
                if path.as_os_str().is_empty() {
                    return Task::none();
                }
                if !path.exists() {
                    self.status = Status::Failed(format!("{} is not there", path.display()));
                    return Task::none();
                }
                self.entry.clear();
                self.open(&path);
            }
            Message::PickDirectory => {
                return Task::perform(rfd::AsyncFileDialog::new().pick_folder(), |h| {
                    Message::Picked(h.map(|h| h.path().to_path_buf()))
                });
            }
            Message::PickFile => {
                return Task::perform(rfd::AsyncFileDialog::new().pick_file(), |h| {
                    Message::Picked(h.map(|h| h.path().to_path_buf()))
                });
            }
            Message::Picked(path) => {
                if let Some(path) = path {
                    self.open(&path);
                }
            }
            Message::Open(path) => self.open(&path),
            Message::Pin(path) => {
                self.settings.pin(&path);
                self.save();
            }
            Message::Remove(path) => {
                self.settings.remove(&path);
                self.save();
            }
            Message::Query(text) => self.asked.query = text,
            Message::Limit(text) => self.asked.limit = text,
            Message::Filters(text) => self.asked.filters = text,
            Message::Recall(text) => self.asked.recall = text,
            Message::Stale(stale) => self.asked.stale = stale,
            Message::Search => {
                let Some(target) = self.target().map(Path::to_path_buf) else {
                    self.status = Status::Failed("no directory or file is open".into());
                    return Task::none();
                };
                if self.busy() {
                    return Task::none();
                }
                self.status = Status::Working("searching".into());
                let asked = self.asked.clone();
                let engines = self.engines.clone();
                return job(
                    move || match target.is_dir() {
                        true => work::search_directory(&engines, &target, &asked),
                        false => work::search_file(&target, &asked),
                    },
                    Message::Found,
                );
            }
            Message::Found(found) => match found {
                Ok(rows) => {
                    self.status = Status::Done(format!("{} records", rows.len()));
                    self.selected = (!rows.is_empty()).then_some(0);
                    self.results = rows;
                }
                Err(e) => {
                    self.status = Status::Failed(e);
                    self.results.clear();
                    self.selected = None;
                }
            },
            Message::Select(i) => self.selected = (i < self.results.len()).then_some(i),
            Message::Model(text) => self.indexing.model = text,
            Message::PickModel => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("GGUF", &["gguf"])
                        .add_filter("Every file", &["*"])
                        .pick_file(),
                    |h| Message::PickedModel(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedModel(path) => {
                if let Some(path) = path {
                    self.indexing.model = path.display().to_string();
                }
            }
            Message::DocumentPrefix(text) => self.indexing.document_prefix = text,
            Message::QueryPrefix(text) => self.indexing.query_prefix = text,
            Message::Lines(text) => self.indexing.lines = text,
            Message::Bytes(text) => self.indexing.bytes = text,
            Message::Store(on) => self.indexing.store = on,
            Message::Groups(on) => self.indexing.groups = on,
            Message::Integers(on) => self.indexing.integers = on,
            Message::RunIndex => {
                let Some(dir) = self.target().filter(|t| t.is_dir()).map(Path::to_path_buf) else {
                    self.status = Status::Failed("an index is of a directory".into());
                    return Task::none();
                };
                if self.busy() {
                    return Task::none();
                }
                self.status = Status::Working(format!("indexing {}", dir.display()));
                self.progress = None;
                self.summary.clear();
                let asked = self.indexing.clone();
                let stop = work::Stop::default();
                self.stop = Some(stop.clone());
                // the messages of the run as they come: how far it is,
                // and at last what it did
                let run = async move {
                    let (tx, rx) = iced::futures::channel::mpsc::unbounded();
                    std::thread::spawn(move || {
                        let during = tx.clone();
                        let done = work::index(&dir, &asked, &stop, &mut |p| {
                            let _ = during.unbounded_send(Message::Progress(p));
                        });
                        let _ = tx.unbounded_send(Message::Indexed(done));
                    });
                    rx
                };
                return Task::stream(iced::futures::stream::once(run).flatten());
            }
            Message::StopIndex => {
                if let Some(stop) = &self.stop {
                    stop.store(true, std::sync::atomic::Ordering::Relaxed);
                    self.status = Status::Working("stopping the run".into());
                }
            }
            Message::Progress(p) => self.progress = Some(p),
            Message::Indexed(done) => {
                self.progress = None;
                self.stop = None;
                match done {
                    Ok(summary) => {
                        let stopped = summary
                            .iter()
                            .any(|(k, v)| k == work::STOPPED && v == "true");
                        self.status = Status::Done(
                            match stopped {
                                true => "the run was stopped: the index is what it published",
                                false => "the index is as the directory is",
                            }
                            .into(),
                        );
                        self.summary = summary;
                        if let Some(dir) = self.target().map(Path::to_path_buf) {
                            self.indexing = Indexing::of(&dir);
                        }
                        self.browsed = Browsed::default();
                    }
                    Err(e) => self.status = Status::Failed(e),
                }
            }
            Message::Browse => {
                if !self.busy() {
                    return self.browse();
                }
            }
            Message::BrowsePage(next) => {
                let Some(target) = self.target().filter(|_| !self.busy()) else {
                    return Task::none();
                };
                let first = match next {
                    true => self.browsed.first + work::BROWSED,
                    false => self.browsed.first.saturating_sub(work::BROWSED),
                };
                let file = work::file_of(target);
                self.status = Status::Working(format!("reading {}", file.display()));
                return job(move || work::page(&file, first, false), Message::Browsed);
            }
            Message::Browsed(done) => match done {
                Ok(mut b) => {
                    // a page that was read without a check keeps the
                    // report of the check before it
                    self.status = Status::Done(
                        match b.report.is_empty() {
                            true => "the records were read",
                            false => "the file is valid",
                        }
                        .into(),
                    );
                    if b.report.is_empty() {
                        b.report = std::mem::take(&mut self.browsed.report);
                    }
                    self.record = (!b.records.is_empty()).then_some(0);
                    self.browsed = b;
                }
                Err(e) => {
                    self.status = Status::Failed(e);
                    self.browsed = Browsed::default();
                    self.record = None;
                }
            },
            Message::SelectRecord(i) => {
                self.record = (i < self.browsed.records.len()).then_some(i);
            }
            Message::BuildOut(text) => self.building.out = text,
            Message::BuildRecords(text) => self.building.records = text,
            Message::BuildVectors(text) => self.building.vectors = text,
            Message::BuildDimension(text) => self.building.dimension = text,
            Message::BuildMeasure(name) => self.building.measure = name,
            Message::BuildIntegers(on) => self.building.integers = on,
            Message::BuildGroups(on) => self.building.groups = on,
            Message::RunBuild => {
                if self.busy() {
                    return Task::none();
                }
                self.status = Status::Working("building".into());
                let asked = self.building.clone();
                return job(move || work::build(&asked), Message::Built);
            }
            Message::Built(done) => match done {
                Ok(said) => {
                    // the file that was built is the target in use
                    let out = PathBuf::from(self.building.out.trim());
                    self.open(&out);
                    self.status = Status::Done(said);
                }
                Err(e) => self.status = Status::Failed(e),
            },
            Message::Copy(i) => {
                if let Some((_, text)) = self.exports().into_iter().nth(i) {
                    self.copied = Some(i);
                    return iced::clipboard::write(text);
                }
            }
        }
        Task::none()
    }

    /// How the MCP server of the target is added to each client.
    pub fn exports(&self) -> Vec<(&'static str, String)> {
        match self.target() {
            Some(t) => work::export(t, &work::engine()),
            None => Vec::new(),
        }
    }

    pub fn theme(&self) -> iced::Theme {
        match self.settings.light {
            true => iced::Theme::Light,
            false => iced::Theme::Dark,
        }
    }
}

/// The window opened; it returns when the window is closed.
pub fn run() -> Result<()> {
    iced::application(
        || App::new(Settings::default_path()),
        App::update,
        App::view,
    )
    .title("aildb")
    .theme(App::theme)
    .window_size((1180.0, 760.0))
    .run()
    .map_err(|e| {
        Error::io(
            "cannot open the window",
            std::io::Error::other(e.to_string()),
        )
    })
}
