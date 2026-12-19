//! The desktop client of aildb (`docs/desktop.md`): a window in which
//! a directory is indexed and searched and the file of an index is
//! built, checked and searched. `App` is its state and `update` what a
//! message does to it; the work itself is in `work`, on a thread of
//! its own, and comes back as a message. The window calls the library
//! of aildb and starts no command of it; the one program it starts is
//! the one of the system that opens a file (`work::opener`).

pub mod icons;
pub mod settings;
pub mod theme;
mod view;
pub mod work;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use iced::Task;
use iced::futures::StreamExt;
use iced::widget::operation;
use iced::widget::scrollable::AbsoluteOffset;

use aildb::error::{Error, Result};
use aildb::index::Progress;
use settings::{Settings, Tab};
use work::{Asked, Browsed, Building, Engines, Found, Indexing, Kind, Origin, Ran, Row, Shown};

/// The version of this program, the revision of its sources, and the
/// revision of the engine that is built into it, as `build.rs` read
/// them; the version of the engine is `aildb::VERSION`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REVISION: &str = env!("AILDB_DESKTOP_REVISION");
pub const ENGINE_REVISION: &str = env!("AILDB_ENGINE_REVISION");

/// What `aildb-desktop --version` prints and the window shows: this
/// program and the engine in it, each with its version and the
/// revision of its sources.
pub fn versions() -> [String; 2] {
    [
        format!("aildb-desktop {VERSION} ({REVISION})"),
        format!("engine aildb {} ({ENGINE_REVISION})", aildb::VERSION),
    ]
}

/// The names by which the window finds two of its widgets.
pub const FEED: &str = "feed";
pub const COMPOSER: &str = "composer-input";

/// The space between two turns of the feed and the space after the
/// last, by which the place of a new turn is known.
pub(crate) const FEED_GAP: f32 = 22.0;
pub(crate) const FEED_END: f32 = 20.0;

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
    Results(Found),
    /// The directory has no index: nothing was searched.
    NoIndex,
    Error(String),
}

/// One prompt-and-results turn in the main text interaction feed.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub query: String,
    /// What was asked beside the words, as `Asked::set` names it.
    pub set: Vec<(&'static str, String)>,
    /// Whether the records below the least score are shown too.
    pub below_shown: bool,
    /// Why the search was not on the device that was chosen, if it
    /// was not: `App::device_gone` as this search found it.
    pub note: Option<String>,
    pub outcome: TurnOutcome,
}

impl Turn {
    fn of(asked: &Asked, outcome: TurnOutcome) -> Turn {
        Turn {
            query: asked.query.clone(),
            set: asked.set(),
            below_shown: false,
            note: None,
            outcome,
        }
    }

    /// The records of the turn that are shown.
    pub fn rows(&self) -> Vec<Row> {
        match &self.outcome {
            TurnOutcome::Results(found) => {
                let mut rows = found.rows.clone();
                if self.below_shown {
                    rows.extend(found.below.iter().cloned());
                }
                rows
            }
            _ => Vec::new(),
        }
    }
}

/// Where the feed is: how far it is scrolled, how high its window is
/// and how high what it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub offset: f32,
    pub height: f32,
    pub content: f32,
}

/// The questions asked of a source that is not the one in use, kept
/// until it is opened again.
#[derive(Clone, Debug, Default)]
struct Session {
    turns: Vec<Turn>,
    active_turn: Option<usize>,
    selected: Option<usize>,
    preview_open: bool,
    place: Option<Place>,
}

/// The record a preview is read for: the state of the index it is
/// read from, by the number that is counted up whenever the index may
/// be another, the view it is in, the name of the record, and the
/// version of its file, which tells a record of an earlier search
/// from one of the same name of a later one. What was read for
/// another than the one in view is let go.
pub type Previewing = (u64, Tab, String, String);

#[derive(Clone, Debug)]
pub enum Message {
    Tab(Tab),
    Light(bool),
    ToggleSidebar,
    ToggleOptions,
    /// Every option of a search as it is when nothing was asked.
    ClearOptions,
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
    Least(String),
    Stale(bool),
    Search,
    /// A search ended: the session it was started in, and what it
    /// found.
    Found(u64, std::result::Result<Found, String>),
    /// The records of a turn that are below the least score, shown.
    ShowBelow(usize),
    /// The feed was scrolled, or is of another height.
    Scrolled(Place),
    Select(usize),
    SelectResult(usize, usize),
    ClosePreview,
    /// The record of the preview, copied with where it is from.
    CopyExcerpt,
    /// The file of the record of the preview, opened by the system.
    OpenFile,
    // the index of a directory
    Model(String),
    PickModel,
    PickedModel(Option<PathBuf>),
    Projector(String),
    PickProjector,
    PickedProjector(Option<PathBuf>),
    SpeechModel(String),
    PickSpeechModel,
    PickedSpeechModel(Option<PathBuf>),
    DocumentPrefix(String),
    QueryPrefix(String),
    Lines(String),
    Bytes(String),
    Store(bool),
    Groups(bool),
    Integers(bool),
    Device(work::Device),
    RunIndex,
    StopIndex,
    /// How far a run of the index is, and how it ended: the run, by
    /// its number, and what it said.
    Progress(u64, Progress),
    Indexed(u64, std::result::Result<Ran, String>),
    // the browser
    Browse,
    /// The page after the one that is shown, or the one before it.
    BrowsePage(bool),
    /// A check or a page of the browser ended: the target it was
    /// started for, by its number, and what it found.
    Browsed(u64, std::result::Result<Browsed, String>),
    SelectRecord(usize),
    /// What the preview of a record shows beside its text, read from
    /// the index: the record it was read for, and what was read.
    Previewed(Previewing, Shown),
    /// A preview that was told to end has ended, with nothing.
    PreviewStopped,
    /// A cell of the grid of the preview pressed, by the number of
    /// its row and its column from 0: its whole text is shown under
    /// the grid, and no more when it is pressed again.
    Cell(u64, usize),
    /// The text of that cell put away.
    CloseCell,
    /// The picture of the preview zoomed and panned, or fitted to
    /// the pane again.
    Zoom(bool),
    /// The pictures of the results made small, each by its path, from
    /// the index as it was at this number of `index_seen`.
    Thumbs(u64, Vec<(work::Filed, work::Pixels)>),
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
    /// The turns of the sources that are not in use, each by its
    /// path: a source that is opened again has its own back.
    kept: HashMap<PathBuf, Session>,
    /// Counted up when the turns are cleared, for a new session or
    /// another target: a search belongs to the one it began in.
    pub session: u64,
    /// Whether a search of this session is running.
    searching: bool,
    /// The source that each search under way was begun for, by its
    /// session: a search of a session that was cleared is not shown,
    /// and has refreshed the index of its directory all the same.
    /// And the sources that were opened while it was under way and
    /// were then other names of the file of its index: a run that
    /// writes the index again as a new file, when it has published,
    /// leaves such a name with the file it wrote before, which is the
    /// index of the search no longer when the search ends.
    searches: HashMap<u64, (PathBuf, Vec<PathBuf>)>,
    pub active_turn: Option<usize>,
    pub preview_open: bool,
    pub results: Vec<Row>,
    pub selected: Option<usize>,
    /// Whether the record of the preview was copied.
    pub excerpt_copied: bool,
    /// Where the feed is, as it said last; nothing while all of it
    /// is seen.
    pub place: Option<Place>,
    /// Where the feed is scrolled to when the search under way ends:
    /// the top of its turn, if the feed was at its end when the
    /// search began.
    follow: Option<f32>,
    pub indexing: Indexing,
    /// Where the model of `indexing` is from.
    pub origin: Origin,
    /// The devices of the engine, once the Index view asked for them.
    pub devices: Vec<work::Device>,
    /// Why the device of the settings was let go, if it was: the
    /// engine of this executable does not compute on it. It is said
    /// until a device is chosen.
    pub device_gone: Option<String>,
    pub progress: Option<Progress>,
    /// What ends the run of the index that is under way.
    pub stop: Option<work::Stop>,
    /// The number of the last run of the index that was started.
    /// What a run says belongs to the target it was started for:
    /// see `close_run`.
    pub run: u64,
    pub summary: Option<Ran>,
    pub browsed: Browsed,
    /// Counted up when the browser is emptied for another target:
    /// what it reads belongs to the target it was started for.
    pub opened: u64,
    /// Whether a check or a page of this target is being read.
    browsing: bool,
    pub record: Option<usize>,
    /// The page and the record that the browser had when it was
    /// emptied for an index that may be another, by how many records
    /// are before the page and by the name of the record: it reads
    /// that page again and has that record selected if it is there
    /// still, so a search that changed nothing of the page changes
    /// nothing of what is selected.
    back: Option<(usize, String)>,
    /// The record whose preview is read from the index or was, and
    /// what was read of it; nothing of the two for a record whose
    /// text is its preview.
    previewing: Option<Previewing>,
    shown: Option<Shown>,
    /// The picture of the preview as the renderer takes it, and
    /// whether it is zoomed and panned and not fitted to the pane.
    picture: Option<iced::widget::image::Handle>,
    pub zoomed: bool,
    /// The cell of the grid of the preview whose whole text is shown
    /// under it, by the number of its row and its column from 0.
    pub cell: Option<(u64, usize)>,
    /// The pictures of the results that are drawn small on their
    /// cards, by their path, those that were asked for, and the
    /// state of the index they were read from.
    thumbs: std::collections::HashMap<work::Filed, iced::widget::image::Handle>,
    thumbs_asked: std::collections::HashSet<work::Filed>,
    thumbs_of: u64,
    /// Counted up whenever the index in view may be another: a target
    /// opened, a search done, which refreshes the index of a
    /// directory, a run of the Index view ended, a file checked. What
    /// was read of the index before is of that number, and is neither
    /// shown nor kept after it.
    index_seen: u64,
    /// Whether a preview is being read, and whether small pictures
    /// are being made: one of each at a time, so that records
    /// selected one after another quickly do not have as many
    /// pictures made their points at once. And how many previews
    /// were begun, for a test.
    reading: bool,
    /// What tells the preview that is being read to end: set when
    /// the record in view is another or none, so that the frame of a
    /// late scene of a long video does not keep the next preview
    /// waiting for the whole of it.
    let_go: std::sync::Arc<std::sync::atomic::AtomicBool>,
    making: bool,
    pub previews_begun: u64,
    pub building: Building,
    pub copied: Option<usize>,
    pub status: Status,
    /// The tool the status is of: what ended is said in its view
    /// alone, and what is under way in every view.
    pub status_of: Tab,
}

/// The points of a picture as the renderer takes them.
fn handle(pixels: &work::Pixels) -> iced::widget::image::Handle {
    iced::widget::image::Handle::from_rgba(pixels.width, pixels.height, pixels.rgba.to_vec())
}

/// The pictures among the results of these turns, each by its path
/// and the version of its file.
fn pictures(turns: &[Turn]) -> impl Iterator<Item = work::Filed> + '_ {
    turns
        .iter()
        .filter_map(|t| match &t.outcome {
            TurnOutcome::Results(found) => Some(found),
            _ => None,
        })
        .flat_map(|f| f.rows.iter().chain(f.below.iter()))
        .filter(|r| r.kind() == Kind::Picture)
        .filter_map(Row::filed)
}

/// Whether two sources have one index: the same file, also where one
/// is the directory and the other the file of its index, or the two
/// are two names of one file, written in two ways, a symbolic link or
/// a hard link, which the system is asked. Where it cannot say, the
/// two are taken for two.
fn same_index(one: &Path, other: &Path) -> bool {
    let (one, other) = (work::file_of(one), work::file_of(other));
    one == other || same_file::is_same_file(&one, &other).unwrap_or(false)
}

/// Whether a search of this source wrote its index: one of a
/// directory refreshes it, unless it was told not to or another
/// writer had it. One that failed may have, and is taken to.
fn refreshed(source: &Option<PathBuf>, found: &std::result::Result<Found, String>) -> bool {
    source.as_deref().is_some_and(Path::is_dir)
        && !matches!(
            found,
            Ok(f) if matches!(f.refresh, work::Refresh::LeftOut | work::Refresh::Busy)
        )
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
        let (indexing, origin) = Indexing::of(
            settings
                .selected
                .as_deref()
                .filter(|p| p.is_dir())
                .unwrap_or(Path::new("")),
            settings.model.as_ref(),
            settings.last.as_ref(),
        );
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
            kept: HashMap::new(),
            session: 0,
            searches: HashMap::new(),
            searching: false,
            active_turn: None,
            preview_open: false,
            results: Vec::new(),
            selected: None,
            excerpt_copied: false,
            place: None,
            follow: None,
            indexing,
            origin,
            devices: Vec::new(),
            device_gone: None,
            progress: None,
            stop: None,
            run: 0,
            summary: None,
            browsed: Browsed::default(),
            opened: 0,
            browsing: false,
            record: None,
            back: None,
            previewing: None,
            shown: None,
            picture: None,
            zoomed: false,
            cell: None,
            thumbs: Default::default(),
            thumbs_asked: Default::default(),
            thumbs_of: 0,
            index_seen: 0,
            reading: false,
            let_go: Default::default(),
            making: false,
            previews_begun: 0,
            building: Building::default(),
            copied: None,
            status: Status::Idle,
            status_of: Tab::Search,
        }
    }

    /// The status as the view in use shows it: what is under way, and
    /// what ended in this view.
    pub fn shown_status(&self) -> &Status {
        const IDLE: &Status = &Status::Idle;
        match &self.status {
            Status::Working(_) => &self.status,
            _ if self.status_of == self.settings.tab => &self.status,
            _ => IDLE,
        }
    }

    /// The device the engine computes on, as the list of the Index
    /// view has it.
    pub fn device(&self) -> Option<&work::Device> {
        self.devices.iter().find(|d| d.name == self.settings.device)
    }

    /// Whether the directory in use has no index.
    pub fn unindexed(&self) -> bool {
        self.target()
            .is_some_and(|t| t.is_dir() && !work::indexed(t))
    }

    /// Where the feed goes when the search under way ends, for a
    /// test: the top of the turn of that search, or nothing for a
    /// feed that is left where it is.
    pub fn following(&self) -> Option<f32> {
        self.follow
    }

    /// The sources whose questions are kept while another is in use.
    pub fn kept_sources(&self) -> usize {
        self.kept.len()
    }

    fn load_devices(&mut self) {
        if self.devices.is_empty() {
            self.devices = work::devices();
        }
        self.fit_device();
    }

    /// The device of the settings let go where the engine of this
    /// executable does not compute on it, as after an installation
    /// of another variant, which keeps the settings: the engine then
    /// chooses, as it does where none was chosen, and `device_gone`
    /// says why. It is asked before the engine is given the device,
    /// by a search and by a run of the index, and when the Index view
    /// shows it; a device that the engine takes stays.
    fn fit_device(&mut self) {
        let Some(why) = self.settings.device.as_deref().and_then(work::unavailable) else {
            return;
        };
        self.settings.device = None;
        self.engines.forget();
        self.device_gone = Some(why);
        self.save();
    }

    /// The feed where it was, and the keys given to the composer.
    fn back_to_search(&self) -> Task<Message> {
        let focus = operation::focus(COMPOSER);
        match self.place {
            Some(p) => Task::batch([
                operation::scroll_to(
                    FEED,
                    AbsoluteOffset {
                        x: 0.0,
                        y: p.offset,
                    },
                ),
                focus,
            ]),
            None => focus,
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
        self.results.get(row)
    }

    /// What was found in the turn whose record is in the preview.
    pub fn selected_found(&self) -> Option<&Found> {
        match &self.turns.get(self.active_turn?)?.outcome {
            TurnOutcome::Results(found) => Some(found),
            _ => None,
        }
    }

    /// Whether any search option differs from its default.
    pub fn has_custom_options(&self) -> bool {
        !self.asked.set().is_empty()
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
        self.excerpt_copied = false;
        self.place = None;
        self.follow = None;
        self.prune_thumbs();
    }

    /// The small pictures that no result has any more let go, and
    /// those that are asked for with them: a picture is kept for the
    /// turns in view and for those that are put away for a source,
    /// and for no longer, or the window would hold every picture it
    /// ever drew.
    fn prune_thumbs(&mut self) {
        let used: std::collections::HashSet<work::Filed> = self
            .kept
            .values()
            .flat_map(|s| pictures(&s.turns))
            .chain(pictures(&self.turns))
            .collect();
        self.thumbs.retain(|filed, _| used.contains(filed));
        self.thumbs_asked.retain(|filed| used.contains(filed));
    }

    /// What the browser read of the index let go, since the index is
    /// another: it reads again now if it is in view and nothing else
    /// is under way, and when it is opened next otherwise. What it is
    /// still reading was begun before the index changed, and is not
    /// shown.
    fn browser_again(&mut self) -> Option<Task<Message>> {
        if self.browsing {
            self.opened += 1;
            self.browsing = false;
            self.status = Status::Idle;
        }
        let selected = self.record.and_then(|i| self.browsed.records.get(i));
        if let Some(row) = selected {
            self.back = Some((self.browsed.first, row.name.clone()));
        }
        self.browsed = Browsed::default();
        self.record = None;
        self.browser_wanted()
    }

    /// The browser read, if it is in view with nothing read and
    /// nothing is under way.
    fn browser_wanted(&mut self) -> Option<Task<Message>> {
        (self.settings.tab == Tab::Browser && self.browsed.report.is_empty() && !self.busy())
            .then(|| self.browse())
    }

    /// The turns of the source in use put away, for when it is opened
    /// again. A search that is still under way is not among them:
    /// what it finds is not shown.
    fn keep_session(&mut self) {
        let Some(target) = self.target().map(Path::to_path_buf) else {
            return;
        };
        let mut turns = std::mem::take(&mut self.turns);
        turns.retain(|t| t.outcome != TurnOutcome::Searching);
        if turns.is_empty() {
            self.kept.remove(&target);
            return;
        }
        let active_turn = self.active_turn.filter(|i| *i < turns.len());
        self.kept.insert(
            target,
            Session {
                turns,
                active_turn,
                selected: active_turn.and(self.selected),
                preview_open: active_turn.is_some() && self.preview_open,
                place: self.place,
            },
        );
    }

    /// The turns that were put away for the source in use, back.
    fn restore_session(&mut self) {
        let selected = self.settings.selected.as_deref();
        let Some(kept) = selected.and_then(|t| self.kept.remove(t)) else {
            return;
        };
        self.turns = kept.turns;
        self.active_turn = kept.active_turn;
        self.selected = kept.selected;
        self.preview_open = kept.preview_open;
        self.place = kept.place;
        self.results = self
            .active_turn
            .and_then(|i| self.turns.get(i))
            .map(Turn::rows)
            .unwrap_or_default();
    }

    /// The browser emptied for another target. What is still being
    /// read was of the one before: it is not shown, and the window
    /// does not wait for it.
    fn close_browser(&mut self) {
        self.opened += 1;
        self.index_seen += 1;
        if self.browsing {
            self.browsing = false;
            self.status = Status::Idle;
        }
        self.browsed = Browsed::default();
        self.record = None;
        self.back = None;
    }

    /// What the last run of the Index view said, let go when a
    /// search wrote the index since, or failed and may have: the
    /// index is not as that run left it, and the files it said it
    /// could not read may be read by now.
    fn report_let_go(&mut self, found: &std::result::Result<Found, String>) {
        if found.as_ref().map_or(true, |f| f.wrote) {
            self.summary = None;
        }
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
        self.summary = None;
        self.progress = None;
    }

    /// The inputs of the Index view for the target in use.
    fn read_indexing(&mut self) {
        let dir = self.target().map(Path::to_path_buf).unwrap_or_default();
        (self.indexing, self.origin) = Indexing::of(
            &dir,
            self.settings.model.as_ref(),
            self.settings.last.as_ref(),
        );
    }

    /// `path` as the target in use. The questions asked of the one
    /// before are kept for when it is opened again, and those of this
    /// one are back. A directory that has no index is opened in the
    /// Index view, since nothing of it can be searched yet.
    fn open(&mut self, path: &Path) -> Task<Message> {
        self.keep_session();
        self.settings.open(path);
        // whether it names the file that a search under way writes
        // is asked now: the search may put another file in the place
        // of its index before it ends
        for (source, shared) in self.searches.values_mut() {
            if source != path && same_index(source, path) {
                shared.push(path.to_path_buf());
            }
        }
        self.read_indexing();
        self.clear_search_session();
        self.restore_session();
        self.close_run();
        self.close_browser();
        self.copied = None;
        self.path_input_open = false;
        self.status = Status::Idle;
        if self.unindexed() {
            self.settings.tab = Tab::Index;
            self.load_devices();
        } else if self.settings.tab == Tab::Index && !path.is_dir() {
            self.settings.tab = Tab::Search;
        }
        self.save();
        match self.settings.tab {
            Tab::Search => self.back_to_search(),
            _ => Task::none(),
        }
    }

    fn browse(&mut self) -> Task<Message> {
        let Some(target) = self.target() else {
            return Task::none();
        };
        let file = work::file_of(target);
        self.status = Status::Working(format!("checking {}", file.display()));
        let opened = self.opened;
        self.browsing = true;
        // the page it had before it was emptied, or the first
        let first = self.back.as_ref().map_or(0, |(first, _)| *first);
        job(
            move || work::page(&file, first, true),
            move |done| Message::Browsed(opened, done),
        )
    }

    /// What a message does to the window. A status that the message
    /// set is of the tool the message is of, whichever view is open
    /// when it comes.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let of = match &message {
            Message::Search | Message::Found(..) => Some(Tab::Search),
            Message::RunIndex | Message::StopIndex | Message::Indexed(..) => Some(Tab::Index),
            Message::Browse | Message::BrowsePage(_) | Message::Browsed(..) => Some(Tab::Browser),
            Message::RunBuild | Message::Built(_) => Some(Tab::Build),
            _ => None,
        };
        let before = self.status.clone();
        let task = self.step(message);
        if self.status != before {
            self.status_of = of.unwrap_or(self.settings.tab);
        }
        // whatever the message did, the record in view may be another
        // and the results may have other pictures
        let tasks: Vec<Task<Message>> = [Some(task), self.preview(), self.small()]
            .into_iter()
            .flatten()
            .collect();
        Task::batch(tasks)
    }

    /// The number of the state of the index in view, which what is
    /// read of it is of.
    pub fn index_seen(&self) -> u64 {
        self.index_seen
    }

    /// The picture of the preview, as the renderer takes it.
    pub fn picture(&self) -> Option<&iced::widget::image::Handle> {
        self.picture.as_ref()
    }

    /// The picture of a result made small, by its path.
    pub fn thumb(&self, row: &Row) -> Option<&iced::widget::image::Handle> {
        self.thumbs.get(&row.filed()?)
    }

    /// How many small pictures the window holds, for a test.
    pub fn thumbs_held(&self) -> usize {
        self.thumbs.len()
    }

    /// The paths of the pictures that are being made small, for a
    /// test that does the work of the task itself.
    pub fn thumbs_asked(&self) -> Vec<work::Filed> {
        let mut asked: Vec<work::Filed> = self.thumbs_asked.iter().cloned().collect();
        asked.sort();
        asked
    }

    /// The pictures of the results in view that no card has yet,
    /// made small on a thread of their own.
    fn small(&mut self) -> Option<Task<Message>> {
        if self.thumbs_of != self.index_seen {
            // a picture of a version that is known stays that of its
            // version, whatever the index has now; one of no version
            // may be another
            self.thumbs.retain(|(_, version), _| !version.is_empty());
            self.thumbs_asked.clear();
            self.thumbs_of = self.index_seen;
        }
        let mut wanted: Vec<work::Filed> = pictures(&self.turns)
            .filter(|p| !self.thumbs.contains_key(p) && !self.thumbs_asked.contains(p))
            .collect();
        wanted.sort();
        wanted.dedup();
        if wanted.is_empty() || self.making {
            return None;
        }
        let file = work::file_of(self.target()?);
        self.thumbs_asked.extend(wanted.iter().cloned());
        self.making = true;
        let seen = self.index_seen;
        Some(job(
            move || Ok(work::thumbs(&file, &wanted)),
            move |made| Message::Thumbs(seen, made.unwrap_or_default()),
        ))
    }

    /// The record whose preview is in view: that of the search, or
    /// that of the browser.
    pub fn previewed_row(&self) -> Option<&Row> {
        match self.settings.tab {
            Tab::Search if self.preview_open => self.selected_row(),
            Tab::Browser => self.record.and_then(|i| self.browsed.records.get(i)),
            _ => None,
        }
    }

    /// The record whose preview is read from the index, for a test
    /// that does the work of the task itself.
    /// What tells the preview that was begun last to end, for a
    /// test, which reads that preview itself as the thread would.
    pub fn let_go(&self) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
        self.let_go.clone()
    }

    pub fn previewing(&self) -> Option<&Previewing> {
        self.previewing.as_ref()
    }

    /// What was read for the preview of the record in view; nothing
    /// while it is read and for a record whose text is its preview.
    pub fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// The preview of the record in view read from the index, on a
    /// thread of its own, if it is another record than the one that
    /// was read: a picture, the cells of a sheet or the rows of a
    /// table, of which the record has the place alone.
    fn preview(&mut self) -> Option<Task<Message>> {
        let wanted = self
            .previewed_row()
            .filter(|r| {
                matches!(
                    r.kind(),
                    Kind::Picture | Kind::Cells | Kind::Table | Kind::Scene
                )
            })
            .map(|r| {
                (
                    self.index_seen,
                    self.settings.tab,
                    r.name.clone(),
                    r.version.clone(),
                )
            });
        if wanted != self.previewing {
            // what is being read is of a record that is not in view
            self.let_go
                .store(true, std::sync::atomic::Ordering::Relaxed);
            self.previewing = wanted;
            self.shown = None;
            self.picture = None;
            self.zoomed = false;
            self.cell = None;
        }
        // one is read at a time: the record in view when that one
        // ends is read then, and those between the two never are
        if self.reading || self.shown.is_some() {
            return None;
        }
        let key = self.previewing.clone()?;
        let file = work::file_of(self.target()?);
        let row = self.previewed_row()?.clone();
        self.reading = true;
        self.previews_begun += 1;
        // a flag of its own, which the one before it does not set
        self.let_go = Default::default();
        let stop = self.let_go.clone();
        Some(job(
            move || {
                let reading = work::Reading {
                    stop: &stop,
                    summed: &|| {},
                };
                Ok(work::shown_until(&file, &row, &reading))
            },
            move |read| match read {
                Ok(Some(shown)) => Message::Previewed(key, shown),
                Ok(None) => Message::PreviewStopped,
                Err(why) => Message::Previewed(key, Shown::Missing(why)),
            },
        ))
    }

    fn step(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tab(tab) => {
                self.settings.tab = tab;
                self.save();
                match tab {
                    Tab::Browser if self.browsed.report.is_empty() && !self.busy() => {
                        return self.browse();
                    }
                    Tab::Index => self.load_devices(),
                    Tab::Search => return self.back_to_search(),
                    _ => {}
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
            Message::ClearOptions => {
                self.asked.clear();
                return operation::focus(COMPOSER);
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
                return operation::focus(COMPOSER);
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
                return self.open(&path);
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
                    return self.open(&path);
                }
            }
            Message::Open(path) => {
                if self.target() != Some(path.as_path()) {
                    return self.open(&path);
                }
            }
            Message::Pin(path) => {
                self.settings.pin(&path);
                self.save();
            }
            Message::Remove(path) => {
                let was_active = self.target() == Some(path.as_path());
                self.settings.remove(&path);
                self.kept.remove(&path);
                self.prune_thumbs();
                if was_active {
                    self.clear_search_session();
                    self.close_run();
                    self.close_browser();
                    self.read_indexing();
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
            Message::Least(text) => self.asked.least = text,
            Message::Stale(stale) => self.asked.stale = stale,
            Message::Search => {
                let Some(target) = self.target().map(Path::to_path_buf) else {
                    // When no target is open yet, pasting an existing path directly
                    // into the composer opens it immediately.
                    let candidate = PathBuf::from(self.asked.query.trim());
                    if !candidate.as_os_str().is_empty() && candidate.exists() {
                        self.asked.query.clear();
                        return self.open(&candidate);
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
                let asked = self.asked.clone();
                // the turn that is added now begins where the feed
                // ends: the feed goes there if it is at its end, and
                // stays where it is for a person who reads above
                let top = match self.place {
                    None => Some(0.0),
                    Some(p) if p.offset + p.height >= p.content - 2.0 * FEED_GAP => {
                        Some(p.content - FEED_END + FEED_GAP / 2.0)
                    }
                    Some(_) => None,
                };
                let to_top = match top {
                    Some(y) => operation::scroll_to(FEED, AbsoluteOffset { x: 0.0, y }),
                    None => Task::none(),
                };
                if target.is_dir() && !work::indexed(&target) {
                    // nothing of it can be searched, and the engine
                    // is not asked: the window says so itself
                    self.turns.push(Turn::of(&asked, TurnOutcome::NoIndex));
                    self.asked.query.clear();
                    self.status = Status::Idle;
                    return to_top;
                }
                // of a directory alone: the file of an index is
                // searched with its vectors, and no device is asked
                let fitted = target.is_dir() && self.settings.device.is_some();
                if fitted {
                    self.fit_device();
                }
                self.status = Status::Working("searching".into());
                let mut turn = Turn::of(&asked, TurnOutcome::Searching);
                if fitted && self.settings.device.is_none() {
                    turn.note = self.device_gone.clone();
                }
                self.turns.push(turn);
                self.follow = top;
                let engines = self.engines.clone();
                let device = self.settings.device.clone();
                let session = self.session;
                self.searching = true;
                self.searches.insert(session, (target.clone(), Vec::new()));
                return Task::batch([
                    to_top,
                    job(
                        move || match target.is_dir() {
                            true => {
                                work::search_directory(&engines, &target, &asked, device.as_deref())
                            }
                            false => work::search_file(&target, &asked),
                        },
                        move |found| Message::Found(session, found),
                    ),
                ]);
            }
            // of a target that was closed or a session that was
            // cleared since: what it found is not shown. If the index
            // of its source is that of the one in use, which a
            // directory and the file of its index both are sources
            // of, it was refreshed all the same, and what was read of
            // it is of before then
            Message::Found(session, found) if session != self.session => {
                let (source, shared) = self.searches.remove(&session).unzip();
                let same = match (source.as_deref(), self.target()) {
                    (Some(of), Some(open)) => {
                        same_index(of, open) || shared.is_some_and(|s| s.iter().any(|p| p == open))
                    }
                    _ => false,
                };
                if same && refreshed(&source, &found) {
                    self.report_let_go(&found);
                    self.index_seen += 1;
                    return self.browser_again().unwrap_or_else(Task::none);
                }
            }
            Message::Found(session, found) => {
                let source = self.searches.remove(&session).map(|(source, _)| source);
                let source = source.or_else(|| self.target().map(Path::to_path_buf));
                self.index_seen += 1;
                self.searching = false;
                let follow = self.follow.take();
                let refreshed = refreshed(&source, &found);
                if refreshed {
                    self.report_let_go(&found);
                }
                match found {
                    Ok(found) => {
                        self.status = Status::Done(match found.rows.len() {
                            0 => "no record".to_string(),
                            n => work::counted(n as u64, "record"),
                        });
                        let rows = found.rows.clone();
                        let turn_idx = if let Some(last) = self.turns.last_mut()
                            && matches!(last.outcome, TurnOutcome::Searching)
                        {
                            last.outcome = TurnOutcome::Results(found);
                            self.turns.len() - 1
                        } else {
                            self.turns
                                .push(Turn::of(&self.asked, TurnOutcome::Results(found)));
                            self.turns.len() - 1
                        };
                        self.active_turn = Some(turn_idx);
                        self.selected = (!rows.is_empty()).then_some(0);
                        self.preview_open = !rows.is_empty();
                        self.excerpt_copied = false;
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
                // the browser reads the index again: now if it is in
                // view, and when it is opened next otherwise
                let mut tasks = Vec::new();
                tasks.extend(match refreshed {
                    true => self.browser_again(),
                    // or it was emptied while this search was under
                    // way, by one of a session before
                    false => self.browser_wanted(),
                });
                // the feed at the top of the turn that ended, which
                // is higher now than it was while it was searched
                if let Some(y) = follow {
                    tasks.push(operation::scroll_to(FEED, AbsoluteOffset { x: 0.0, y }));
                }
                return Task::batch(tasks);
            }
            Message::ShowBelow(turn_idx) => {
                if let Some(turn) = self.turns.get_mut(turn_idx) {
                    turn.below_shown = true;
                    if self.active_turn == Some(turn_idx) {
                        self.results = turn.rows();
                    }
                }
            }
            Message::Scrolled(place) => self.place = Some(place),
            Message::Select(i) => {
                self.excerpt_copied = false;
                if i < self.results.len() {
                    self.selected = Some(i);
                    self.preview_open = true;
                } else {
                    self.selected = None;
                }
            }
            Message::SelectResult(turn_idx, row_idx) => {
                let rows = self.turns.get(turn_idx).map(Turn::rows).unwrap_or_default();
                if row_idx < rows.len() {
                    self.active_turn = Some(turn_idx);
                    self.results = rows;
                    self.selected = Some(row_idx);
                    self.preview_open = true;
                    self.excerpt_copied = false;
                }
            }
            Message::ClosePreview => {
                self.preview_open = false;
            }
            Message::CopyExcerpt => {
                if let Some(row) = self.selected_row() {
                    let text = row.excerpt();
                    self.excerpt_copied = true;
                    return iced::clipboard::write(text);
                }
            }
            Message::OpenFile => {
                if let (Some(dir), Some(row)) = (self.target(), self.selected_row())
                    && let Err(e) = work::open_file(dir, row)
                {
                    self.status = Status::Failed(e);
                }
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
            Message::Projector(text) => self.indexing.projector = text,
            Message::PickProjector => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("GGUF", &["gguf"])
                        .add_filter("Every file", &["*"])
                        .pick_file(),
                    |h| Message::PickedProjector(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedProjector(path) => {
                if let Some(path) = path {
                    self.indexing.projector = path.display().to_string();
                }
            }
            Message::SpeechModel(text) => self.indexing.speech_model = text,
            Message::PickSpeechModel => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .add_filter("Model of whisper.cpp", &["bin"])
                        .add_filter("Every file", &["*"])
                        .pick_file(),
                    |h| Message::PickedSpeechModel(h.map(|h| h.path().to_path_buf())),
                );
            }
            Message::PickedSpeechModel(path) => {
                if let Some(path) = path {
                    self.indexing.speech_model = path.display().to_string();
                }
            }
            Message::DocumentPrefix(text) => self.indexing.document_prefix = text,
            Message::QueryPrefix(text) => self.indexing.query_prefix = text,
            Message::Lines(text) => self.indexing.lines = text,
            Message::Bytes(text) => self.indexing.bytes = text,
            Message::Store(on) => self.indexing.store = on,
            Message::Groups(on) => self.indexing.groups = on,
            Message::Integers(on) => self.indexing.integers = on,
            Message::Device(device) => {
                self.device_gone = None;
                if self.settings.device != device.name {
                    self.settings.device = device.name;
                    // the model that is loaded is on the device of
                    // before: it goes now if no search has it, and
                    // otherwise when the next search finds it on
                    // another device than its own
                    self.engines.forget();
                    self.save();
                }
            }
            Message::RunIndex => {
                let Some(dir) = self.target().filter(|t| t.is_dir()).map(Path::to_path_buf) else {
                    self.status = Status::Failed("an index is of a directory".into());
                    return Task::none();
                };
                if self.busy() {
                    return Task::none();
                }
                self.fit_device();
                self.status = Status::Working(format!("indexing {}", dir.display()));
                self.progress = None;
                self.summary = None;
                let asked = self.indexing.clone();
                let device = self.settings.device.clone();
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
                        let done = work::index(&dir, &asked, device.as_deref(), &stop, &mut |p| {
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
                self.index_seen += 1;
                self.progress = None;
                self.stop = None;
                match done {
                    Ok(ran) => {
                        self.status = Status::Done(
                            match ran.summary.stopped {
                                true => "the run was stopped: the index is what it published",
                                false => "the index is as the directory is",
                            }
                            .into(),
                        );
                        self.summary = Some(ran);
                        // a directory that has no index yet is
                        // offered what this one was indexed with:
                        // what its index says, as it is published,
                        // and not the inputs, which may have been
                        // written in while the run went, or be of a
                        // run that was stopped before it published
                        self.read_indexing();
                        if self.origin == Origin::Index
                            && work::indexed(self.target().unwrap_or(Path::new("")))
                        {
                            self.settings.last = Some(self.indexing.model());
                            self.save();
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
                self.index_seen += 1;
                self.browsing = false;
                let back = self.back.take();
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
                        self.record = back
                            .and_then(|(_, name)| b.records.iter().position(|r| r.name == name))
                            .or((!b.records.is_empty()).then_some(0));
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
            // what was read for a record that is not in view any more
            // is let go
            Message::Previewed(of, shown) => {
                self.reading = false;
                if Some(&of) == self.previewing.as_ref() {
                    self.picture = match &shown {
                        Shown::Picture(p) => Some(handle(p)),
                        _ => None,
                    };
                    self.shown = Some(shown);
                }
            }
            // the record in view is read next, by `preview`
            Message::PreviewStopped => self.reading = false,
            Message::Zoom(zoomed) => self.zoomed = zoomed,
            Message::Cell(row, column) => {
                let pressed = Some((row, column));
                self.cell = (self.cell != pressed).then_some(pressed).flatten();
            }
            Message::CloseCell => self.cell = None,
            // the pictures of a target that is not open any more are
            // let go
            Message::Thumbs(seen, made) => {
                self.making = false;
                if seen == self.index_seen {
                    for (filed, pixels) in made {
                        self.thumbs.insert(filed, handle(&pixels));
                    }
                    // one whose result was cleared while it was made
                    // is of no card
                    self.prune_thumbs();
                }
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
                    let task = self.open(&out);
                    self.status = Status::Done(said);
                    return task;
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

    /// Whether a client that is given those lines finds the command
    /// they name.
    pub fn engine_found(&self) -> bool {
        work::engine_found(&work::engine())
    }

    pub fn theme(&self) -> iced::Theme {
        theme::iced_theme(self.settings.light)
    }
}

/// The name the window gives of itself to the desktop of Linux, which
/// is the name of the desktop entry that the installer writes
/// (`aildb-desktop.desktop`): a shell finds the entry of a window by
/// it, and with the entry the icon it shows in its dock and its list
/// of windows. A window without it is shown with no icon.
pub const APPLICATION_ID: &str = "aildb-desktop";

/// The settings of the window: its size, and on Linux its name.
pub fn window_settings() -> iced::window::Settings {
    iced::window::Settings {
        size: iced::Size::new(1200.0, 780.0),
        #[cfg(target_os = "linux")]
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: APPLICATION_ID.to_string(),
            ..Default::default()
        },
        ..Default::default()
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
    .window(window_settings())
    .run()
    .map_err(|e| {
        Error::io(
            "cannot open the window",
            std::io::Error::other(e.to_string()),
        )
    })
}
