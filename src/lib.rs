//! The desktop client of aildb (`docs/desktop.md`): a window in which
//! a directory is indexed and searched and the file of an index is
//! built, checked and searched. `App` is its state and `update` what a
//! message does to it; the work itself is in `work`, on a thread of
//! its own, and comes back as a message. Nothing here starts another
//! process: the window calls the library of aildb.

pub mod icons;
pub mod settings;
pub mod theme;
mod view;
pub mod work;

use std::path::{Path, PathBuf};

use iced::Task;
use iced::futures::StreamExt;

use aildb::error::{Error, Result};
use aildb::index::Progress;
use settings::{Settings, Tab};
use work::{Asked, Browsed, Building, Engines, Indexing, Row};

/// What the status indicator says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Working(String),
    Done(String),
    Failed(String),
}

/// The outcome of one query turn in the main search feed.
#[derive(Clone, Debug, PartialEq)]
pub enum TurnOutcome {
    Searching,
    Results(Vec<Row>),
    Error(String),
}

/// One prompt-and-results turn in the main text interaction feed.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub query: String,
    pub filters: String,
    pub limit: String,
    pub recall: String,
    pub stale: bool,
    pub outcome: TurnOutcome,
}

#[derive(Clone, Debug)]
pub enum Message {
    Tab(Tab),
    Light(bool),
    ToggleSidebar,
    ToggleOptions,
    TogglePathEntry,
    NewSession,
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
    /// A search ended: the session it was started in, and what it
    /// found.
    Found(u64, std::result::Result<Vec<Row>, String>),
    Select(usize),
    SelectResult(usize, usize),
    ClosePreview,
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
    /// How far a run of the index is, and how it ended: the run, by
    /// its number, and what it said.
    Progress(u64, Progress),
    Indexed(u64, std::result::Result<Vec<(String, String)>, String>),
    // the browser
    Browse,
    /// The page after the one that is shown, or the one before it.
    BrowsePage(bool),
    /// A check or a page of the browser ended: the target it was
    /// started for, by its number, and what it found.
    Browsed(u64, std::result::Result<Browsed, String>),
    SelectRecord(usize),
    // a build
    BuildOut(String),
    BuildRecords(String),
    BuildVectors(String),
    PickBuildRecords,
    PickedBuildRecords(Option<PathBuf>),
    PickBuildVectors,
    PickedBuildVectors(Option<PathBuf>),
    PickBuildOut,
    PickedBuildOut(Option<PathBuf>),
    BuildDimension(String),
    BuildMeasure(&'static str),
    BuildIntegers(bool),
    BuildGroups(bool),
    RunBuild,
    /// A build ended: the file it wrote and what it said.
    Built(std::result::Result<(PathBuf, String), String>),
    // the MCP server
    Copy(usize),
}

pub struct App {
    pub settings: Settings,
    settings_path: Option<PathBuf>,
    engines: Engines,
    pub sidebar_open: bool,
    pub options_open: bool,
    pub path_input_open: bool,
    pub entry: String,
    pub asked: Asked,
    pub turns: Vec<Turn>,
    /// Counted up when the turns are cleared, for a new session or
    /// another target: a search belongs to the one it began in.
    pub session: u64,
    /// Whether a search of this session is running.
    searching: bool,
    pub active_turn: Option<usize>,
    pub preview_open: bool,
    pub results: Vec<Row>,
    pub selected: Option<usize>,
    pub indexing: Indexing,
    pub progress: Option<Progress>,
    /// What ends the run of the index that is under way.
    pub stop: Option<work::Stop>,
    /// The number of the last run of the index that was started.
    /// What a run says belongs to the target it was started for:
    /// see `close_run`.
    pub run: u64,
    pub summary: Vec<(String, String)>,
    pub browsed: Browsed,
    /// Counted up when the browser is emptied for another target:
    /// what it reads belongs to the target it was started for.
    pub opened: u64,
    /// Whether a check or a page of this target is being read.
    browsing: bool,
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
    /// is kept. Always opens on the main text interaction view.
    pub fn new(settings_path: Option<PathBuf>) -> App {
        let mut settings = settings_path
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        // Always launch directly into the text interaction screen.
        settings.tab = Tab::Search;
        let indexing = match settings.selected.as_deref() {
            Some(p) if p.is_dir() => Indexing::of(p, settings.model.as_ref()),
            _ => Indexing::of(Path::new(""), settings.model.as_ref()),
        };
        App {
            settings,
            settings_path,
            engines: Engines::default(),
            sidebar_open: true,
            options_open: false,
            path_input_open: false,
            entry: String::new(),
            asked: Asked::default(),
            turns: Vec::new(),
            session: 0,
            searching: false,
            active_turn: None,
            preview_open: false,
            results: Vec::new(),
            selected: None,
            indexing,
            progress: None,
            stop: None,
            run: 0,
            summary: Vec::new(),
            browsed: Browsed::default(),
            opened: 0,
            browsing: false,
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

    /// The record currently open in the search preview panel.
    pub fn selected_row(&self) -> Option<&Row> {
        let row = self.selected?;
        if let Some(turn_idx) = self.active_turn
            && let Some(Turn {
                outcome: TurnOutcome::Results(rows),
                ..
            }) = self.turns.get(turn_idx)
        {
            return rows.get(row);
        }
        self.results.get(row)
    }

    /// Whether any search option differs from its default.
    pub fn has_custom_options(&self) -> bool {
        !self.asked.limit.trim().is_empty()
            || !self.asked.filters.trim().is_empty()
            || !self.asked.recall.trim().is_empty()
            || self.asked.stale
    }

    fn save(&mut self) {
        if let Some(path) = &self.settings_path
            && let Err(e) = self.settings.save(path)
        {
            self.status = Status::Failed(format!("cannot write {}: {e}", path.display()));
        }
    }

    fn clear_search_session(&mut self) {
        // a search that is still running was of the target and the
        // turns that go now: what it finds is of another session and
        // is not shown, and the window does not wait for it
        self.session += 1;
        if self.searching {
            self.searching = false;
            self.status = Status::Idle;
        }
        self.turns.clear();
        self.active_turn = None;
        self.preview_open = false;
        self.results.clear();
        self.selected = None;
    }

    /// The browser emptied for another target. What is still being
    /// read was of the one before: it is not shown, and the window
    /// does not wait for it.
    fn close_browser(&mut self) {
        self.opened += 1;
        if self.browsing {
            self.browsing = false;
            self.status = Status::Idle;
        }
        self.browsed = Browsed::default();
        self.record = None;
    }

    /// The run of the index let go for another target. One that is
    /// under way was of the target before: it is told to stop, since
    /// nothing in the window shows it or stops it from now on, and
    /// what it still says is not shown.
    fn close_run(&mut self) {
        self.run += 1;
        if let Some(stop) = self.stop.take() {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            self.status = Status::Idle;
        }
        self.summary.clear();
        self.progress = None;
    }

    fn open(&mut self, path: &Path) {
        self.settings.open(path);
        self.indexing = Indexing::of(path, self.settings.model.as_ref());
        self.clear_search_session();
        self.close_run();
        self.close_browser();
        self.copied = None;
        self.path_input_open = false;
        self.status = Status::Idle;
        self.save();
    }

    fn browse(&mut self) -> Task<Message> {
        let Some(target) = self.target() else {
            return Task::none();
        };
        let file = work::file_of(target);
        self.status = Status::Working(format!("checking {}", file.display()));
        let opened = self.opened;
        self.browsing = true;
        job(
            move || work::browse(&file),
            move |done| Message::Browsed(opened, done),
        )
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
            Message::ToggleSidebar => {
                self.sidebar_open = !self.sidebar_open;
            }
            Message::ToggleOptions => {
                self.options_open = !self.options_open;
            }
            Message::TogglePathEntry => {
                self.path_input_open = !self.path_input_open;
            }
            Message::NewSession => {
                self.settings.tab = Tab::Search;
                self.clear_search_session();
                self.asked.query.clear();
                if !self.busy() {
                    self.status = Status::Idle;
                }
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
                let was_active = self.target() == Some(path.as_path());
                self.settings.remove(&path);
                if was_active {
                    self.clear_search_session();
                    self.close_run();
                    self.close_browser();
                    if !self.busy() {
                        self.status = Status::Idle;
                    }
                }
                self.save();
            }
            Message::Query(text) => self.asked.query = text,
            Message::Limit(text) => self.asked.limit = text,
            Message::Filters(text) => self.asked.filters = text,
            Message::Recall(text) => self.asked.recall = text,
            Message::Stale(stale) => self.asked.stale = stale,
            Message::Search => {
                let Some(target) = self.target().map(Path::to_path_buf) else {
                    // When no target is open yet, pasting an existing path directly
                    // into the composer opens it immediately.
                    let candidate = PathBuf::from(self.asked.query.trim());
                    if !candidate.as_os_str().is_empty() && candidate.exists() {
                        self.asked.query.clear();
                        self.open(&candidate);
                        return Task::none();
                    }
                    self.status = Status::Failed("no directory or file is open".into());
                    return Task::none();
                };
                if self.busy() {
                    return Task::none();
                }
                if self.asked.query.trim().is_empty()
                    && let Some(prev) = self.turns.last()
                {
                    self.asked.query = prev.query.clone();
                }
                self.status = Status::Working("searching".into());
                let asked = self.asked.clone();
                self.turns.push(Turn {
                    query: asked.query.clone(),
                    filters: asked.filters.clone(),
                    limit: asked.limit.clone(),
                    recall: asked.recall.clone(),
                    stale: asked.stale,
                    outcome: TurnOutcome::Searching,
                });
                let engines = self.engines.clone();
                let session = self.session;
                self.searching = true;
                return job(
                    move || match target.is_dir() {
                        true => work::search_directory(&engines, &target, &asked),
                        false => work::search_file(&target, &asked),
                    },
                    move |found| Message::Found(session, found),
                );
            }
            // of a target that was closed or a session that was
            // cleared since
            Message::Found(session, _) if session != self.session => {}
            Message::Found(_, found) => {
                self.searching = false;
                match found {
                    Ok(rows) => {
                        self.status = Status::Done(format!("{} records", rows.len()));
                        let turn_idx = if let Some(last) = self.turns.last_mut()
                            && matches!(last.outcome, TurnOutcome::Searching)
                        {
                            last.outcome = TurnOutcome::Results(rows.clone());
                            self.turns.len() - 1
                        } else {
                            self.turns.push(Turn {
                                query: self.asked.query.clone(),
                                filters: self.asked.filters.clone(),
                                limit: self.asked.limit.clone(),
                                recall: self.asked.recall.clone(),
                                stale: self.asked.stale,
                                outcome: TurnOutcome::Results(rows.clone()),
                            });
                            self.turns.len() - 1
                        };
                        self.active_turn = Some(turn_idx);
                        self.selected = (!rows.is_empty()).then_some(0);
                        self.preview_open = !rows.is_empty();
                        self.results = rows;
                        self.asked.query.clear();
                    }
                    Err(e) => {
                        if let Some(last) = self.turns.last_mut()
                            && matches!(last.outcome, TurnOutcome::Searching)
                        {
                            last.outcome = TurnOutcome::Error(e.clone());
                        }
                        self.status = Status::Failed(e);
                        self.results.clear();
                        self.selected = None;
                        self.preview_open = false;
                    }
                }
            }
            Message::Select(i) => {
                if i < self.results.len() {
                    self.selected = Some(i);
                    self.preview_open = true;
                } else {
                    self.selected = None;
                }
            }
            Message::SelectResult(turn_idx, row_idx) => {
                if let Some(Turn {
                    outcome: TurnOutcome::Results(rows),
                    ..
                }) = self.turns.get(turn_idx)
                    && row_idx < rows.len()
                {
                    self.active_turn = Some(turn_idx);
                    self.results = rows.clone();
                    self.selected = Some(row_idx);
                    self.preview_open = true;
                }
            }
            Message::ClosePreview => {
                self.preview_open = false;
            }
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
                self.run += 1;
                let run = self.run;
                // the messages of the run as they come: how far it is,
                // and at last what it did
                let run = async move {
                    let (tx, rx) = iced::futures::channel::mpsc::unbounded();
                    std::thread::spawn(move || {
                        let during = tx.clone();
                        let done = work::index(&dir, &asked, &stop, &mut |p| {
                            let _ = during.unbounded_send(Message::Progress(run, p));
                        });
                        let _ = tx.unbounded_send(Message::Indexed(run, done));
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
            // of a run that was let go for another target: its counts
            // are not those of the run that is shown
            Message::Progress(run, _) | Message::Indexed(run, _) if run != self.run => {}
            Message::Progress(_, p) => self.progress = Some(p),
            Message::Indexed(_, done) => {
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
                            self.indexing = Indexing::of(&dir, self.settings.model.as_ref());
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
                let opened = self.opened;
                self.browsing = true;
                return job(
                    move || work::page(&file, first, false),
                    move |done| Message::Browsed(opened, done),
                );
            }
            // of a target that was closed since: its records are not
            // those of the one that is open
            Message::Browsed(opened, _) if opened != self.opened => {}
            Message::Browsed(_, done) => {
                self.browsing = false;
                match done {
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
                }
            }
            Message::SelectRecord(i) => {
                self.record = (i < self.browsed.records.len()).then_some(i);
            }
            Message::BuildOut(text) => self.building.out = text,
            Message::BuildRecords(text) => self.building.records = text,
            Message::BuildVectors(text) => self.building.vectors = text,
            Message::PickBuildRecords => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("JSON Lines", &["jsonl", "ndjson"])
                        .add_filter("Every file", &["*"])
                        .pick_file(),
                    |h| Message::PickedBuildRecords(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedBuildRecords(path) => {
                if let Some(path) = path {
                    self.building.records = path.display().to_string();
                }
            }
            Message::PickBuildVectors => {
                return Task::perform(rfd::AsyncFileDialog::new().pick_file(), |h| {
                    Message::PickedBuildVectors(h.map(|h| h.path().to_path_buf()))
                });
            }
            Message::PickedBuildVectors(path) => {
                if let Some(path) = path {
                    self.building.vectors = path.display().to_string();
                }
            }
            Message::PickBuildOut => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("aildb index", &["aildb"])
                        .save_file(),
                    |h| Message::PickedBuildOut(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedBuildOut(path) => {
                if let Some(path) = path {
                    self.building.out = path.display().to_string();
                }
            }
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
                // the file as the form named it when the build began:
                // the field can be typed in while the build runs
                let out = PathBuf::from(asked.out.trim());
                return job(
                    move || work::build(&asked).map(|said| (out, said)),
                    Message::Built,
                );
            }
            Message::Built(done) => match done {
                Ok((out, said)) => {
                    // the file that was built is the target in use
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
        theme::iced_theme(self.settings.light)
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
    .window_size((1200.0, 780.0))
    .run()
    .map_err(|e| {
        Error::io(
            "cannot open the window",
            std::io::Error::other(e.to_string()),
        )
    })
}
