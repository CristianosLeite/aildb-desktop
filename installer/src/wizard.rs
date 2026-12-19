//! The window of the installer: its state, the messages that clicks
//! and keys send, and what each does to the state. The steps are the
//! welcome, the licences, the graphics card, the options, the
//! installation and its end; an installation that is there can be
//! taken away. What takes time is done on a thread of its own and
//! comes back as a message: a test does that work itself, by the
//! functions `look`, `perform` and `remove`.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use aildb::error::{Error, Result};
use aildb_desktop::theme;
use iced::Task;
use iced::futures::StreamExt;

use crate::cache;
use crate::detect::{self, Choice, Found};
use crate::fetch::{self, Remote};
use crate::install::{self, Asked, Done, PROCESSOR, Said};
use crate::licences::{self, Agreed, Licence};
use crate::manifest::Manifest;
use crate::mcp::{self, Client};
use crate::model::{self, Model, Offered};
use crate::payload::Payload;
use crate::system::{self, Env, Wanted};

/// What the installer has to install and where it writes, which a
/// test gives its own of.
#[derive(Clone, Debug)]
pub struct Setup {
    pub env: Env,
    /// The payloads of this executable, each by its variant.
    pub payloads: Vec<(String, Payload)>,
    /// The payload of CUDA of a release, where the build knows one.
    pub cuda: Option<Remote>,
    /// The models that are offered: the one for the processor, and
    /// the one for a variant that computes on a graphics card.
    pub model: Offered,
    pub card_model: Offered,
    /// The model that embeds pictures as well as texts, which is
    /// fetched in the place of either where a person chooses it.
    pub picture_model: Offered,
    /// The models of speech, which hear what is said in a recording
    /// or a video: the one for the processor, and the one for a
    /// variant that computes on a graphics card. One is fetched
    /// beside the model where a person chooses it.
    pub speech_model: Offered,
    pub speech_card_model: Offered,
    /// The settings of the window.
    pub settings: Option<PathBuf>,
    /// This executable, which is kept as the uninstaller.
    pub uninstaller: Option<PathBuf>,
    /// The directory of the installation the window is opened for:
    /// the one that was named, or the one this executable is the
    /// uninstaller of. Without it, the one of the system.
    pub dir: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Welcome,
    Licences,
    Card,
    /// What will be indexed, and the models that are fetched for it.
    Models,
    Options,
    Installing,
    Done,
    Failed,
    /// An installation is to be taken away.
    Remove,
    Removing,
    Removed,
}

impl Step {
    /// The steps of an installation that the top of the window names.
    pub const NAMED: [(Step, &'static str); 6] = [
        (Step::Welcome, "Welcome"),
        (Step::Licences, "Licences"),
        (Step::Card, "Graphics card"),
        (Step::Models, "Models"),
        (Step::Options, "Options"),
        (Step::Installing, "Install"),
    ];
}

/// A kind of file that is indexed only with a model that embeds it,
/// which the step of the options asks a person about. Texts and
/// documents are no kind: every model embeds them. A further kind is
/// a further line of the step, and a further question. The pictures
/// are those of a file of PNG or JPEG and those of a video, of which
/// a model of images embeds the frame of each scene. Speech is what
/// is said in a recording or a video, which a model of its own
/// hears: its answer chooses no model of the index, and fetches that
/// one beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pictures,
    Speech,
}

impl Kind {
    /// The kinds that are asked about, in the order of their lines.
    pub const ALL: [Kind; 2] = [Kind::Pictures, Kind::Speech];

    /// What a person reads of it: its name, and the formats of it
    /// that the engine reads.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Pictures => "Pictures and videos",
            Kind::Speech => "Speech",
        }
    }

    pub fn formats(self) -> &'static str {
        match self {
            Kind::Pictures => "PNG, JPEG, MP4, MOV, MKV and WebM",
            Kind::Speech => "what is said in WAV, MP3, FLAC, M4A, Ogg and in videos",
        }
    }

    /// The name of its line among the widgets, which a test finds
    /// its buttons by.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Pictures => "pictures",
            Kind::Speech => "speech",
        }
    }
}

/// What a person takes in the place of an answer: the question is
/// put aside then, and no model is chosen from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Other {
    /// A file that is on the disk.
    File,
    /// No model is fetched: the window asks for one.
    Nothing,
}

/// The model of an installation, as the answers and what was taken
/// in their place come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// The model of texts that is offered with the variant is
    /// fetched.
    Fetch,
    /// The model that embeds pictures as well as texts is fetched,
    /// with its projector.
    Pictures,
    /// A file that is on the disk.
    File,
    /// None: the window asks for one.
    Nothing,
}

#[derive(Clone, Debug)]
pub enum Message {
    Theme,
    Back,
    /// From an installation that failed to the step of the graphics
    /// card, where another variant or a file is chosen.
    ToCard,
    Next,
    /// The licence whose text is shown, by its place in the list.
    Shown(usize),
    Agree(bool),
    AgreeCuda(bool),
    AgreeModel(bool),
    AgreeSpeech(bool),
    /// The machine was looked at.
    Found(std::result::Result<Found, String>),
    Variant(String),
    Dir(String),
    PickDir,
    Path(bool),
    Shortcut(bool),
    Replace(bool),
    /// Whether a kind of file will be indexed, as a person says.
    Answer(Kind, bool),
    /// A file or no model is taken in the place of an answer, or the
    /// question is come back to.
    Other(Option<Other>),
    ModelFile(String),
    PickModel,
    /// The directory of the MCP server.
    McpDir(String),
    PickMcpDir,
    /// A client is given the server, or not.
    McpClient(usize, bool),
    /// A file that has the payload of CUDA, in the place of a fetch.
    PickCuda,
    Said(Said),
    Installed(std::result::Result<Box<Done>, String>),
    /// The fetch that is running is ended.
    Stop,
    /// The window that was installed is started, and this one closed.
    Open,
    Close,
    /// The installation that is there is taken away.
    Remove,
    Removed(std::result::Result<Vec<String>, String>),
}

pub struct Wizard {
    pub setup: Setup,
    pub step: Step,
    pub light: bool,
    /// The licences of the second step, and the one that is shown.
    pub licences: Vec<Licence>,
    pub shown: usize,
    pub agreed: Agreed,
    /// What was found of the machine, once it was looked at.
    pub found: Option<std::result::Result<Found, String>>,
    pub variant: String,
    /// A file of the payload of CUDA that was chosen.
    pub cuda_file: Option<PathBuf>,
    pub dir: String,
    pub wanted: Wanted,
    /// Whether each kind will be indexed: nothing until a person
    /// says, since the model is chosen from it.
    pub answers: Vec<(Kind, Option<bool>)>,
    /// What was taken in the place of an answer.
    pub other: Option<Other>,
    pub model_file: String,
    /// The clients of MCP that are on the machine, those that are
    /// given the server, and the directory it is of: none while it
    /// is empty.
    pub clients: Vec<Client>,
    pub mcp_clients: Vec<Client>,
    pub mcp_dir: String,
    /// The part of the installation that is running, and how far a
    /// fetch is.
    pub part: &'static str,
    pub fetched: Option<(u64, u64)>,
    /// The model that the installation said it fetches, with about
    /// how much it is: another than the step of the options chose
    /// where the variant turned out not to compute on a card.
    pub fetches: Option<String>,
    pub stop: Arc<AtomicBool>,
    pub done: Option<Done>,
    pub error: Option<String>,
    /// What a removal could not take away.
    pub left: Vec<String>,
}

fn said(e: Error) -> String {
    e.to_string()
}

impl Wizard {
    /// The window at its first step, or at the removal of the
    /// installation that is there.
    pub fn new(setup: Setup, remove: bool) -> Wizard {
        let dir = system::places(&setup.env, setup.dir.as_deref())
            .map(|p| p.files.display().to_string())
            .unwrap_or_default();
        let clients = mcp::clients(&setup.env);
        let mut licences = licences::own();
        licences.extend(licences::third_party().iter().cloned());
        Wizard {
            step: if remove { Step::Remove } else { Step::Welcome },
            light: false,
            licences,
            shown: 0,
            agreed: Agreed::default(),
            found: None,
            variant: String::new(),
            cuda_file: None,
            dir,
            wanted: Wanted {
                path: true,
                shortcut: true,
                replace: false,
            },
            answers: Kind::ALL.iter().map(|kind| (*kind, None)).collect(),
            other: None,
            model_file: String::new(),
            mcp_clients: clients.clone(),
            clients,
            mcp_dir: String::new(),
            part: "",
            fetched: None,
            fetches: None,
            stop: Arc::default(),
            done: None,
            error: None,
            left: Vec::new(),
            setup,
        }
    }

    /// The variants the installer has or can fetch.
    pub fn offered(&self) -> Vec<&str> {
        let mut all: Vec<&str> = self
            .setup
            .payloads
            .iter()
            .map(|(v, _)| v.as_str())
            .collect();
        if self.setup.cuda.is_some() || self.cuda_file.is_some() {
            all.push("cuda");
        }
        all
    }

    pub(crate) fn payload(&self, variant: &str) -> Option<&Payload> {
        self.setup
            .payloads
            .iter()
            .find(|(v, _)| v == variant)
            .map(|(_, payload)| payload)
    }

    /// The directory of the files as it is typed, or nothing for the
    /// one of the system.
    fn directory(&self) -> Option<PathBuf> {
        let typed = PathBuf::from(self.dir.trim());
        let usual = system::places(&self.setup.env, None).ok().map(|p| p.files);
        (usual.as_ref() != Some(&typed)).then_some(typed)
    }

    /// The installation that is in the directory of the files.
    pub fn installed(&self) -> Option<Manifest> {
        let places = system::places(&self.setup.env, self.directory().as_deref()).ok()?;
        Manifest::load(&places.files.join(Manifest::NAME)).ok()
    }

    /// Of each file of a model that is offered, whether the
    /// installation in the directory of the files has it already,
    /// by its manifest and the length of the file: no file is read
    /// for it, since the step is drawn from it.
    pub fn there(&self, offered: &Offered) -> Vec<bool> {
        system::places(&self.setup.env, self.directory().as_deref())
            .map(|places| crate::install::there(&places, offered))
            .unwrap_or_default()
    }

    /// The programs that have the name of a command already.
    pub fn in_the_way(&self) -> Vec<PathBuf> {
        if !self.wanted.path {
            return Vec::new();
        }
        match system::places(&self.setup.env, self.directory().as_deref()) {
            Ok(places) => system::in_the_way(&self.setup.env, &places),
            Err(_) => Vec::new(),
        }
    }

    /// The variants as they are offered, once the machine was looked
    /// at.
    pub fn choices(&self) -> Vec<Choice> {
        match &self.found {
            Some(Ok(found)) => {
                let mut found = found.clone();
                found.offered = self.offered().iter().map(|v| v.to_string()).collect();
                found.choices()
            }
            _ => Vec::new(),
        }
    }

    /// Whether the installation failed because the variant of CUDA
    /// could not be fetched: a person then names its file, or takes
    /// another variant.
    pub fn cuda_not_fetched(&self) -> bool {
        self.step == Step::Failed
            && self.variant == "cuda"
            && self.cuda_file.is_none()
            && self
                .error
                .as_deref()
                .is_some_and(|e| e.starts_with("cannot fetch"))
    }

    /// Whether the installation that was made named a model to the
    /// window.
    pub fn model_is_there(&self) -> bool {
        self.chosen() != Some(Chosen::Nothing)
            && self.done.as_ref().is_some_and(|done| {
                !done
                    .notes
                    .iter()
                    .any(|note| note.starts_with("the model was not installed"))
            })
    }

    /// The model of texts that is offered with the variant that is
    /// chosen.
    pub fn offered_model(&self) -> &Offered {
        if model::for_card(&self.variant) {
            &self.setup.card_model
        } else {
            &self.setup.model
        }
    }

    /// The model that is fetched as the steps have it: the one of
    /// texts of the variant, the one that embeds pictures where that
    /// was chosen, and none where a file or nothing was.
    pub fn fetched_model(&self) -> Option<&Offered> {
        match self.chosen()? {
            Chosen::Fetch => Some(self.offered_model()),
            Chosen::Pictures => Some(&self.setup.picture_model),
            Chosen::File | Chosen::Nothing => None,
        }
    }

    /// The model of speech that is offered with the variant that is
    /// chosen.
    pub fn offered_speech(&self) -> &Offered {
        if model::for_card(&self.variant) {
            &self.setup.speech_card_model
        } else {
            &self.setup.speech_model
        }
    }

    /// Whether what is said will be indexed, as a person says, or
    /// nothing while they did not. With no model fetched now, none of
    /// speech is either: the settings would name no model to keep it
    /// with.
    pub fn speech(&self) -> Option<bool> {
        match self.other {
            Some(Other::Nothing) => Some(false),
            _ => self.answer(Kind::Speech),
        }
    }

    /// The model of speech that is fetched as the steps have it.
    pub fn fetched_speech(&self) -> Option<&Offered> {
        (self.speech() == Some(true)).then(|| self.offered_speech())
    }

    /// What a person said of a kind, or nothing while they did not.
    pub fn answer(&self, kind: Kind) -> Option<bool> {
        self.answers
            .iter()
            .find(|(of, _)| *of == kind)
            .and_then(|(_, answer)| *answer)
    }

    /// The model as the step has it: what was taken in the place of
    /// an answer, and otherwise what the answer for pictures comes
    /// to, which is nothing while it is missing. The model that
    /// embeds pictures is for whoever will index them, and the model
    /// of texts of the variant for whoever will not. The answer for
    /// speech chooses nothing of it.
    pub fn chosen(&self) -> Option<Chosen> {
        match self.other {
            Some(Other::File) => return Some(Chosen::File),
            Some(Other::Nothing) => return Some(Chosen::Nothing),
            None => {}
        }
        Some(match self.answer(Kind::Pictures)? {
            true => Chosen::Pictures,
            false => Chosen::Fetch,
        })
    }

    /// What the step of the options still waits for before it
    /// installs, as a person is told beside the button, or nothing:
    /// the directory of the files, and then what the step of the
    /// models waits for, which that step let pass only when it had
    /// it.
    pub fn waits(&self) -> Option<String> {
        if self.dir.trim().is_empty() {
            return Some("Name the directory of the files.".to_string());
        }
        self.waits_models()
    }

    /// What the step of the models still waits for before the next
    /// one comes, as a person is told beside the button, or nothing.
    pub fn waits_models(&self) -> Option<String> {
        let chosen = self.chosen();
        if chosen.is_none() {
            return Some(
                "Say whether you will index pictures and videos, or take another model."
                    .to_string(),
            );
        }
        match chosen {
            Some(Chosen::Fetch | Chosen::Pictures) if !self.agreed.model => {
                return Some("Agree to the licence of the model.".to_string());
            }
            Some(Chosen::File) if self.model_file.trim().is_empty() => {
                return Some("Name the model file.".to_string());
            }
            _ => {}
        }
        // and then the model of speech, whose line is under those
        match self.speech() {
            None => Some("Say whether you will index speech.".to_string()),
            Some(true) if !self.agreed.speech => {
                Some("Agree to the licence of the model of speech.".to_string())
            }
            Some(_) => None,
        }
    }

    /// Whether the step that is shown lets the next one come.
    pub fn can_next(&self) -> bool {
        match self.step {
            Step::Welcome => true,
            Step::Licences => self.agreed.licences,
            Step::Card => {
                self.choices().iter().any(|c| c.variant == self.variant)
                    && (self.variant != "cuda" || self.agreed.cuda)
            }
            Step::Models => self.waits_models().is_none(),
            Step::Options => self.waits().is_none(),
            _ => false,
        }
    }

    /// What the installation is asked, as the steps have it. The
    /// payload of CUDA is the file that was chosen, and otherwise is
    /// still to be fetched: `perform` does that.
    pub fn asked(&self) -> Result<Asked> {
        let payload = match (self.payload(&self.variant), &self.cuda_file) {
            (Some(payload), _) => payload.clone(),
            (None, Some(file)) if self.variant == "cuda" => Payload::File(file.clone()),
            (None, _) if self.variant == "cuda" => match &self.setup.cuda {
                Some(remote) => Payload::File(cache::place(&self.setup.env, remote)?),
                None => return Err(detect::unknown(&self.variant, &self.offered())),
            },
            (None, _) => return Err(detect::unknown(&self.variant, &self.offered())),
        };
        Ok(Asked {
            variant: self.variant.clone(),
            payload,
            dir: self.directory(),
            wanted: self.wanted,
            uninstaller: self.setup.uninstaller.clone(),
            fallback: self.payload(PROCESSOR).cloned(),
            model: match (self.fetched_model(), self.chosen()) {
                (Some(offered), _) => Some(Model::Fetch(offered.clone())),
                (None, Some(Chosen::File)) => {
                    Some(Model::File(PathBuf::from(self.model_file.trim())))
                }
                (None, _) => None,
            },
            processor_model: matches!(self.chosen(), Some(Chosen::Fetch))
                .then(|| Model::Fetch(self.setup.model.clone())),
            speech: self.fetched_speech().cloned(),
            processor_speech: self
                .fetched_speech()
                .map(|_| self.setup.speech_model.clone()),
            settings: self.setup.settings.clone(),
            // the window has no way to ask for it yet: what was
            // installed before stays
            drop_old_models: false,
            stop: self.stop.clone(),
            agreed: self.agreed,
            mcp: (!self.mcp_dir.trim().is_empty() && !self.mcp_clients.is_empty())
                .then(|| (PathBuf::from(self.mcp_dir.trim()), self.mcp_clients.clone())),
        })
    }

    /// The machine looked at, which takes the time of a command or
    /// two.
    pub fn look(&self) -> std::result::Result<Found, String> {
        detect::look(&self.setup.env, &self.offered(), self.payload("vulkan")).map_err(said)
    }

    /// The work of an installation as the steps have it, which a
    /// thread takes with it.
    pub fn job(&self) -> Result<Job> {
        let asked = self.asked()?;
        let fetched =
            self.variant == "cuda" && self.payload("cuda").is_none() && self.cuda_file.is_none();
        let cuda = match (fetched, &self.setup.cuda, &asked.payload) {
            (true, Some(remote), Payload::File(to)) => Some((remote.clone(), to.clone())),
            _ => None,
        };
        Ok(Job {
            env: self.setup.env.clone(),
            asked,
            cuda,
        })
    }

    /// The installation made, on the thread that calls.
    pub fn perform(&self, hears: &mut dyn FnMut(Said)) -> std::result::Result<Done, String> {
        self.job().map_err(said)?.run(hears)
    }

    /// The installation of the directory taken away.
    pub fn remove(&self) -> std::result::Result<Vec<String>, String> {
        install::uninstall(&self.setup.env, self.directory().as_deref()).map_err(said)
    }

    fn start_looking(&mut self) -> Task<Message> {
        if self.found.is_some() {
            return Task::none();
        }
        let (env, offered, vulkan) = (
            self.setup.env.clone(),
            self.offered()
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>(),
            self.payload("vulkan").cloned(),
        );
        Task::perform(
            async move {
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let offered: Vec<&str> = offered.iter().map(String::as_str).collect();
                    let _ = tx.send(detect::look(&env, &offered, vulkan.as_ref()).map_err(said));
                });
                rx.await
                    .unwrap_or_else(|_| Err("the machine could not be looked at".to_string()))
            },
            Message::Found,
        )
    }

    fn start_installing(&mut self) -> Task<Message> {
        self.step = Step::Installing;
        self.part = "Starting";
        self.fetched = None;
        self.error = None;
        self.stop = Arc::default();
        let job = match self.job() {
            Ok(job) => job,
            Err(e) => return Task::done(Message::Installed(Err(said(e)))),
        };
        let run = async move {
            let (tx, rx) = iced::futures::channel::mpsc::unbounded();
            std::thread::spawn(move || {
                let during = tx.clone();
                let done = job.run(&mut |s| {
                    let _ = during.unbounded_send(Message::Said(s));
                });
                let _ = tx.unbounded_send(Message::Installed(done.map(Box::new)));
            });
            rx
        };
        Task::stream(iced::futures::stream::once(run).flatten())
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Theme => self.light = !self.light,
            Message::ToCard => {
                if self.step == Step::Failed {
                    self.error = None;
                    self.step = Step::Card;
                }
            }
            Message::Back => {
                self.step = match self.step {
                    Step::Licences => Step::Welcome,
                    Step::Card => Step::Licences,
                    Step::Models => Step::Card,
                    Step::Options => Step::Models,
                    Step::Failed => Step::Options,
                    Step::Remove => Step::Welcome,
                    step => step,
                }
            }
            Message::Next => {
                if !self.can_next() {
                    return Task::none();
                }
                match self.step {
                    Step::Welcome => self.step = Step::Licences,
                    Step::Licences => {
                        self.step = Step::Card;
                        return self.start_looking();
                    }
                    Step::Card => self.step = Step::Models,
                    Step::Models => self.step = Step::Options,
                    Step::Options => return self.start_installing(),
                    _ => {}
                }
            }
            Message::Shown(at) => {
                if at < self.licences.len() {
                    self.shown = at;
                }
            }
            Message::Agree(on) => self.agreed.licences = on,
            Message::AgreeCuda(on) => self.agreed.cuda = on,
            Message::AgreeModel(on) => self.agreed.model = on,
            Message::AgreeSpeech(on) => self.agreed.speech = on,
            Message::Found(found) => {
                self.found = Some(found);
                // the variant that fits is the one that is chosen
                // until another is
                if self.variant.is_empty() {
                    self.variant = self
                        .choices()
                        .into_iter()
                        .find(|c| c.recommended)
                        .map(|c| c.variant)
                        .unwrap_or_default();
                }
            }
            Message::Variant(variant) => {
                if self
                    .choices()
                    .iter()
                    .any(|c| c.variant == variant && c.works)
                {
                    // the licence that was agreed to is that of the
                    // model of the variant of before
                    if model::for_card(&variant) != model::for_card(&self.variant) {
                        self.agreed.model = false;
                    }
                    self.variant = variant;
                }
            }
            Message::Dir(text) => self.dir = text,
            Message::PickDir => {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    self.dir = path.display().to_string();
                }
            }
            Message::Path(on) => self.wanted.path = on,
            Message::Shortcut(on) => self.wanted.shortcut = on,
            Message::Replace(on) => self.wanted.replace = on,
            Message::Answer(kind, said) => {
                for (of, answer) in &mut self.answers {
                    if *of == kind && *answer != Some(said) {
                        *answer = Some(said);
                        // the licence that was agreed to is that of
                        // the model of the answer of before
                        match kind {
                            Kind::Pictures => self.agreed.model = false,
                            Kind::Speech => self.agreed.speech = false,
                        }
                    }
                }
            }
            Message::Other(other) => self.other = other,
            Message::ModelFile(text) => self.model_file = text,
            Message::PickModel => {
                let picked = rfd::FileDialog::new()
                    .add_filter("GGUF model", &["gguf"])
                    .pick_file();
                if let Some(path) = picked {
                    self.model_file = path.display().to_string();
                    self.other = Some(Other::File);
                }
            }
            Message::McpDir(text) => self.mcp_dir = text,
            Message::PickMcpDir => {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    self.mcp_dir = path.display().to_string();
                }
            }
            Message::McpClient(at, on) => {
                if let Some(client) = self.clients.get(at) {
                    self.mcp_clients.retain(|c| c != client);
                    if on {
                        self.mcp_clients.push(client.clone());
                    }
                }
            }
            Message::PickCuda => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Payload", &["gz"])
                    .pick_file();
                if let Some(path) = picked {
                    self.cuda_file = Some(path);
                }
            }
            Message::Said(Said::Part(part)) => {
                self.part = part;
                self.fetched = None;
            }
            Message::Said(Said::Fetched { done, of }) => self.fetched = Some((done, of)),
            // the part that is shown says what is done meanwhile
            Message::Said(Said::Read(_)) => {}
            Message::Said(Said::Model { name, size }) => {
                self.fetches = Some(format!("Download: {name}, {size}."));
            }
            Message::Said(Said::There { name }) => {
                self.fetches = Some(format!("{name} is installed already: nothing is fetched."));
            }
            Message::Stop => self.stop.store(true, Ordering::Relaxed),
            Message::Installed(done) => match done {
                Ok(done) => {
                    self.done = Some(*done);
                    self.step = Step::Done;
                }
                Err(why) => {
                    self.error = Some(why);
                    self.step = Step::Failed;
                }
            },
            Message::Open => {
                if let Some(done) = &self.done {
                    let window = done.places.files.join(system::executable("aildb-desktop"));
                    if let Err(e) = std::process::Command::new(&window).spawn() {
                        self.error = Some(format!("{} does not start: {e}", window.display()));
                        return Task::none();
                    }
                }
                return iced::exit();
            }
            Message::Close => return iced::exit(),
            Message::Remove => {
                if self.step != Step::Remove {
                    self.step = Step::Remove;
                    return Task::none();
                }
                self.step = Step::Removing;
                let (env, dir) = (self.setup.env.clone(), self.directory());
                return Task::perform(
                    async move {
                        let (tx, rx) = iced::futures::channel::oneshot::channel();
                        std::thread::spawn(move || {
                            let _ = tx.send(install::uninstall(&env, dir.as_deref()).map_err(said));
                        });
                        rx.await
                            .unwrap_or_else(|_| Err("the removal did not end".to_string()))
                    },
                    Message::Removed,
                );
            }
            Message::Removed(done) => {
                match done {
                    Ok(left) => self.left = left,
                    Err(why) => self.error = Some(why),
                }
                self.step = Step::Removed;
            }
        }
        Task::none()
    }

    pub fn theme(&self) -> iced::Theme {
        theme::iced_theme(self.light)
    }
}

/// The window opened; it returns when the window is closed.
pub fn run(setup: Setup, remove: bool) -> Result<()> {
    iced::application(
        move || Wizard::new(setup.clone(), remove),
        Wizard::update,
        Wizard::view,
    )
    .title("Install aildb")
    .theme(Wizard::theme)
    .window(iced::window::Settings {
        size: iced::Size::new(900.0, 720.0),
        // the name of the entry that `system::shown` writes
        #[cfg(target_os = "linux")]
        platform_specific: iced::window::settings::PlatformSpecific {
            application_id: crate::system::INSTALLER_ID.to_string(),
            ..Default::default()
        },
        ..Default::default()
    })
    .run()
    .map_err(|e| {
        Error::io(
            "cannot open the window",
            std::io::Error::other(e.to_string()),
        )
    })
}

/// An installation that is to be made: what is asked of it, and the
/// payload of CUDA where it is fetched first.
#[derive(Clone, Debug)]
pub struct Job {
    env: Env,
    asked: Asked,
    cuda: Option<(Remote, PathBuf)>,
}

impl Job {
    /// The payload of CUDA fetched where it is to be, then
    /// everything `install` does. Nothing is fetched before the
    /// licences are agreed to.
    pub fn run(&self, hears: &mut dyn FnMut(Said)) -> std::result::Result<Done, String> {
        let mut fetched = None;
        if let Some((remote, to)) = &self.cuda {
            let missing = self.asked.agreed.missing(&self.asked.variant, false, false);
            if !missing.is_empty() {
                return Err(format!(
                    "nothing is fetched before these are agreed to: {}",
                    missing.join(", ")
                ));
            }
            hears(Said::Part("Fetching the variant of CUDA"));
            // into the directory of the installer, where the
            // installation is asked to read it
            let whole = cache::fetched(&self.env, remote, &self.asked.stop, &mut |done, of| {
                hears(Said::Fetched { done, of })
            });
            // what a fetch that did not come to its end left there
            // for the next time, and how much
            let kept = |why: String| match cache::kept(&self.env, remote) {
                Some((part, bytes)) => format!("{why}; {}", fetch::kept_line(&part, bytes, None)),
                None => why,
            };
            match whole {
                Ok(Some(whole)) if whole.archive == *to => fetched = Some(whole),
                Ok(_) => {
                    return Err(kept(
                        "the fetch of the variant of CUDA was stopped".to_string(),
                    ));
                }
                Err(e) => return Err(kept(said(e))),
            }
        }
        let mut done = install::install(&self.env, &self.asked, hears).map_err(said)?;
        // installed: what was fetched for it goes, while it is the
        // file that was fetched
        if let Some(whole) = fetched {
            done.notes.extend(cache::installed(&self.env, whole));
        }
        Ok(done)
    }
}
