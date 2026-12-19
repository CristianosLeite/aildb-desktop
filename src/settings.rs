//! What the window keeps between two runs: the file `gui.json` of the
//! user's configuration (`docs/desktop.md`).

use std::path::{Path, PathBuf};

use serde_json::{Value as Json, json};

/// A directory that was indexed, or is to be, or the file of an index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub path: PathBuf,
    pub pinned: bool,
}

impl Target {
    pub fn is_directory(&self) -> bool {
        self.path.is_dir()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Search,
    Index,
    Browser,
    Build,
    Mcp,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Search, Tab::Index, Tab::Browser, Tab::Build, Tab::Mcp];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Search => "Search",
            Tab::Index => "Index",
            Tab::Browser => "Browser",
            Tab::Build => "Build",
            Tab::Mcp => "MCP",
        }
    }

    fn from_name(name: &str) -> Tab {
        Tab::ALL
            .into_iter()
            .find(|t| t.name() == name)
            .unwrap_or_default()
    }
}

/// The model that the index of a directory is given when it has none
/// yet: its file and the prefixes it asks for. The installer of
/// aildb writes it for the model it fetched, with the name of the
/// model and what it chose it for, and with its projector for the
/// model that embeds pictures; the window writes the one of the
/// directory that was indexed last, which has no name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    pub file: PathBuf,
    pub document_prefix: String,
    pub query_prefix: String,
    /// The projector by which the model embeds pictures, or nothing.
    pub projector: String,
    /// The model of speech by which what is said in a recording is
    /// heard, or nothing: it is no part of the model, and is kept
    /// with it as what the directory that was indexed last had.
    pub speech_model: String,
    /// What the model is called, or nothing.
    pub name: String,
    /// Whether it was chosen for an installation that computes on a
    /// graphics card, or for one of the processor alone; nothing for
    /// a file that a person named.
    pub card: Option<bool>,
}

impl Model {
    fn read(v: &Json) -> Option<Model> {
        let text = |name: &str| v[name].as_str().unwrap_or("").to_string();
        Some(Model {
            file: PathBuf::from(v["file"].as_str()?),
            document_prefix: text("document_prefix"),
            query_prefix: text("query_prefix"),
            projector: text("projector"),
            speech_model: text("speech_model"),
            name: text("name"),
            card: v["card"].as_bool(),
        })
    }

    fn written(&self) -> Option<Json> {
        let mut v = json!({
            "file": self.file.to_str()?,
            "document_prefix": self.document_prefix,
            "query_prefix": self.query_prefix,
        });
        if !self.projector.is_empty() {
            v["projector"] = json!(self.projector);
        }
        if !self.speech_model.is_empty() {
            v["speech_model"] = json!(self.speech_model);
        }
        if !self.name.is_empty() {
            v["name"] = json!(self.name);
        }
        if let Some(card) = self.card {
            v["card"] = json!(card);
        }
        Some(v)
    }
}

/// The most targets that are kept without a pin.
pub const RECENT: usize = 12;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub light: bool,
    pub tab: Tab,
    /// The pinned targets first, then the others, the last used first.
    pub targets: Vec<Target>,
    /// The target that was open.
    pub selected: Option<PathBuf>,
    /// The model of a new index, where the installer wrote one.
    pub model: Option<Model>,
    /// The model and the prefixes of the directory that was indexed
    /// last from this window.
    pub last: Option<Model>,
    /// The device the engine computes on, by its name; without one
    /// llama.cpp chooses.
    pub device: Option<String>,
}

impl Settings {
    /// The file of the settings: `aildb/gui.json` in the directory of
    /// the user's configuration, or nothing where no such directory is
    /// known.
    pub fn default_path() -> Option<PathBuf> {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        let base = if cfg!(windows) {
            var("APPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
        } else {
            var("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".config")))
        };
        base.map(|b| b.join("aildb").join("gui.json"))
    }

    /// The settings of the file, or those of a first run for a file
    /// that is not there or is not what this wrote.
    pub fn load(path: &Path) -> Settings {
        let Some(v) = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Json>(&b).ok())
        else {
            return Settings::default();
        };
        let targets = v["targets"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|t| {
                        Some(Target {
                            path: PathBuf::from(t["path"].as_str()?),
                            pinned: t["pinned"].as_bool().unwrap_or(false),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Settings {
            light: v["theme"] == json!("light"),
            tab: Tab::from_name(v["tab"].as_str().unwrap_or("")),
            targets,
            selected: v["selected"].as_str().map(PathBuf::from),
            model: Model::read(&v["model"]),
            last: Model::read(&v["last"]),
            device: v["device"].as_str().map(str::to_string),
        }
    }

    /// The settings written to the file, by a file beside it that
    /// takes its name. A path that is not UTF-8 is not kept.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let targets: Vec<Json> = self
            .targets
            .iter()
            .filter_map(|t| Some(json!({"path": t.path.to_str()?, "pinned": t.pinned})))
            .collect();
        let v = json!({
            "theme": if self.light { "light" } else { "dark" },
            "tab": self.tab.name(),
            "targets": targets,
            "selected": self.selected.as_ref().and_then(|p| p.to_str()),
            "model": self.model.as_ref().and_then(Model::written),
            "last": self.last.as_ref().and_then(Model::written),
            "device": self.device,
        });
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let beside = path.with_extension("json.tmp");
        std::fs::write(&beside, format!("{v:#}\n"))?;
        std::fs::rename(&beside, path)
    }

    /// `path` as the target in use: the first of those without a pin,
    /// of which the oldest leave when there are too many.
    pub fn open(&mut self, path: &Path) {
        let pinned = match self.targets.iter().position(|t| t.path == path) {
            Some(at) => self.targets.remove(at).pinned,
            None => false,
        };
        let first = self.targets.iter().take_while(|t| t.pinned).count();
        let at = if pinned { 0 } else { first };
        self.targets.insert(
            at,
            Target {
                path: path.to_path_buf(),
                pinned,
            },
        );
        let pins = self.targets.iter().filter(|t| t.pinned).count();
        self.targets.truncate(pins + RECENT);
        self.selected = Some(path.to_path_buf());
    }

    pub fn pin(&mut self, path: &Path) {
        if let Some(at) = self.targets.iter().position(|t| t.path == path) {
            let mut t = self.targets.remove(at);
            t.pinned = !t.pinned;
            let pins = self.targets.iter().take_while(|t| t.pinned).count();
            self.targets.insert(pins, t);
        }
    }

    pub fn remove(&mut self, path: &Path) {
        self.targets.retain(|t| t.path != path);
        if self.selected.as_deref() == Some(path) {
            self.selected = None;
        }
    }
}
