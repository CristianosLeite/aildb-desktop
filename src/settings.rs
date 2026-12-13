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
/// aildb writes it for the model it fetched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    pub file: PathBuf,
    pub document_prefix: String,
    pub query_prefix: String,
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
    /// The model of a new index, where one was chosen.
    pub model: Option<Model>,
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
            model: v["model"]["file"].as_str().map(|file| Model {
                file: PathBuf::from(file),
                document_prefix: v["model"]["document_prefix"]
                    .as_str()
                    .unwrap_or("")
                    .to_string(),
                query_prefix: v["model"]["query_prefix"]
                    .as_str()
                    .unwrap_or("")
                    .to_string(),
            }),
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
            "model": self.model.as_ref().and_then(|m| Some(json!({
                "file": m.file.to_str()?,
                "document_prefix": m.document_prefix,
                "query_prefix": m.query_prefix,
            }))),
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
