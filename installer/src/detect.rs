//! Which variant fits the machine. The variant of Vulkan is tried
//! where it is: its `aildb devices` is run from a directory of its
//! own, and a card that it lists is one it computes on. A card of
//! NVIDIA is known by `nvidia-smi`, which comes with its driver, and
//! then the variant of CUDA is the one to take. A variant for a card
//! is taken without a choice only for a card of `CARD_MEMORY` or
//! more: a smaller one does not hold the model that is fetched for
//! it.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use aildb::error::{Error, Result};
use serde_json::Value as Json;

use crate::manifest::Manifest;
use crate::payload::Payload;
use crate::system::{self, Env};

/// A device that `aildb devices` lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    /// `cpu`, `gpu`, `igpu`, `accelerator` or `unknown`.
    pub kind: String,
    pub description: String,
    /// Its memory in bytes, as the device says it.
    pub memory: u64,
}

impl Device {
    /// A device that is no processor.
    pub fn is_card(&self) -> bool {
        self.kind != "cpu"
    }
}

/// The least memory of a card, in bytes, for which its variant is
/// taken without a choice: 4 GiB.
pub const CARD_MEMORY: u64 = 4 << 30;

/// Whether a card of this memory is one a variant is taken for. One
/// that does not say its memory, 0, is: nothing says it is too small.
pub fn enough(memory: u64) -> bool {
    memory == 0 || memory >= CARD_MEMORY
}

/// A card of NVIDIA as its driver says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    /// Its memory in bytes; 0 where the driver does not say.
    pub memory: u64,
}

/// What a line says of a card that is too small, after its name
/// and of that card alone: its memory. Which variant is taken is said by its
/// mark, and is not always the processor: a small card of NVIDIA
/// can be beside a large one that Vulkan lists.
const SMALL: &str = "less than 4 GiB of memory";

/// A card that is too small as a line names it.
fn small(name: &str) -> String {
    format!("{name} ({SMALL})")
}

/// A command run to its end, with what it printed. A file that was
/// just written can still be open for writing in a process that
/// another thread started at that moment, and the system then refuses
/// to run it: it is tried again for a second.
pub fn run(command: &mut Command) -> std::io::Result<Output> {
    let mut tries = 0;
    loop {
        match command.stdin(Stdio::null()).output() {
            Err(e) if e.kind() == ErrorKind::ExecutableFileBusy && tries < 100 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            done => return done,
        }
    }
}

/// The devices of an executable `aildb`, which is run for them. The
/// error is a line that says why it has none to give.
pub fn devices(aildb: &Path) -> std::result::Result<Vec<Device>, String> {
    let ran = run(Command::new(aildb).arg("devices"))
        .map_err(|e| format!("{} does not start: {e}", aildb.display()))?;
    if !ran.status.success() {
        let said = String::from_utf8_lossy(&ran.stderr);
        let said = said.lines().next().unwrap_or("").trim();
        return Err(format!(
            "{} devices ended with {}{}{said}",
            aildb.display(),
            ran.status,
            if said.is_empty() { "" } else { ": " },
        ));
    }
    let mut all = Vec::new();
    for line in String::from_utf8_lossy(&ran.stdout).lines() {
        let v: Json = serde_json::from_str(line)
            .map_err(|_| format!("{} devices printed {line:?}", aildb.display()))?;
        let text = |name: &str| v[name].as_str().unwrap_or("").to_string();
        all.push(Device {
            name: text("name"),
            kind: text("kind"),
            description: text("description"),
            memory: v["memory"].as_u64().unwrap_or(0),
        });
    }
    Ok(all)
}

/// The devices of a payload, which is unpacked into a directory of
/// its own under the one of temporary files and taken away again.
pub fn probe(payload: &Payload) -> Result<std::result::Result<Vec<Device>, String>> {
    // a directory for each call, also for two in one process
    static CALLS: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "aildb-installer-{}-{}",
        std::process::id(),
        CALLS.fetch_add(1, Ordering::Relaxed)
    ));
    let mut manifest = Manifest::new("", "");
    let unpacked = manifest
        .directory(&dir)
        .and_then(|()| payload.unpack(&dir, &mut manifest));
    let found = unpacked.map(|()| devices(&dir.join(system::executable("aildb"))));
    manifest.undo();
    found
}

/// The cards of NVIDIA that the driver of the machine knows, with
/// their memory: what `nvidia-smi` answers when it is asked for the
/// name and the memory of each. None where the command is not found
/// or does not answer.
pub fn nvidia(env: &Env) -> Vec<Card> {
    let Some(command) = system::find(env, "nvidia-smi") else {
        return Vec::new();
    };
    let Ok(ran) = run(Command::new(command).args([
        "--query-gpu=name,memory.total",
        "--format=csv,noheader,nounits",
    ])) else {
        return Vec::new();
    };
    if !ran.status.success() {
        return Vec::new();
    }
    // NVIDIA GeForce RTX 3050 Laptop GPU, 4096
    String::from_utf8_lossy(&ran.stdout)
        .lines()
        .filter_map(card)
        .collect()
}

/// The card that a line of `nvidia-smi` is of: its name, a comma and
/// its memory in MiB, which is a number, or `[N/A]` where the driver
/// does not say it. The memory is the last value: a name has no
/// comma of its own, and one that had is kept whole. Any other line
/// is of no card, as a warning that the driver prints before its
/// answer: taken for a card that says no memory, it would be one that
/// a variant is taken for.
fn card(line: &str) -> Option<Card> {
    let (name, memory) = line.rsplit_once(',')?;
    let name = name.trim();
    let memory = match memory.trim() {
        "[N/A]" => 0,
        mebibytes => mebibytes.parse::<u64>().ok()?,
    };
    (!name.is_empty()).then(|| Card {
        name: name.to_string(),
        memory: memory.saturating_mul(1 << 20),
    })
}

/// What was found of the machine.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The variants the installer has or can fetch.
    pub offered: Vec<String>,
    /// What the variant of Vulkan lists, or why it lists nothing;
    /// nothing where the installer has no such variant.
    pub vulkan: Option<std::result::Result<Vec<Device>, String>>,
    /// The cards of NVIDIA, with their memory.
    pub nvidia: Vec<Card>,
}

/// The machine looked at: the variant of Vulkan tried, if it is one
/// of those offered, and the cards of NVIDIA asked for.
pub fn look(env: &Env, offered: &[&str], vulkan: Option<&Payload>) -> Result<Found> {
    Ok(Found {
        offered: offered.iter().map(|v| v.to_string()).collect(),
        vulkan: match vulkan {
            Some(payload) => Some(probe(payload)?),
            None => None,
        },
        nvidia: nvidia(env),
    })
}

/// A variant as the installer offers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub variant: String,
    /// Whether it computes on this machine.
    pub works: bool,
    /// The one variant the installer takes when it is not told.
    pub recommended: bool,
    /// A line for a person: what it computes on, or why it does not.
    pub said: String,
}

impl Found {
    /// The variants in the order they are shown, the one to take
    /// marked. CUDA is taken for a card of NVIDIA; Vulkan for a card
    /// of its own that the variant lists; the processor otherwise,
    /// also beside a card that is a part of it, which Vulkan is
    /// offered for and not chosen. A card of less than `CARD_MEMORY`
    /// is as one that is a part of the processor: its variant works
    /// and can be chosen, and the processor is taken.
    pub fn choices(&self) -> Vec<Choice> {
        let mut choices = Vec::new();
        let offered = |name: &str| self.offered.iter().any(|v| v == name);
        if offered("metal") {
            choices.push(Choice {
                variant: "metal".to_string(),
                works: true,
                recommended: false,
                said: "The processor, and the graphics card by Metal".to_string(),
            });
        }
        // whether a card of NVIDIA has the memory CUDA is taken for
        let large = self.nvidia.iter().any(|c| enough(c.memory));
        if offered("cuda") {
            choices.push(Choice {
                variant: "cuda".to_string(),
                works: !self.nvidia.is_empty(),
                recommended: false,
                said: match self.nvidia.as_slice() {
                    [] => "No card of NVIDIA was found".to_string(),
                    // each card that has not the memory is said to
                    // be small, also beside one that CUDA is taken
                    // for
                    cards => cards
                        .iter()
                        .map(|c| match enough(c.memory) {
                            true => c.name.clone(),
                            false => small(&c.name),
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                },
            });
        }
        let mut own = false;
        if offered("vulkan") {
            let (works, said) = match &self.vulkan {
                Some(Ok(devices)) => {
                    let cards: Vec<&Device> = devices.iter().filter(|d| d.is_card()).collect();
                    own = cards.iter().any(|d| d.kind == "gpu" && enough(d.memory));
                    // each card of its own that has not the memory is
                    // said to be small, also beside one that Vulkan
                    // is taken for, and not a card that is a part of
                    // the processor, which is not taken whatever its
                    // memory
                    let names = cards
                        .iter()
                        .map(|d| match d.kind == "gpu" && !enough(d.memory) {
                            true => small(&d.description),
                            false => d.description.clone(),
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    match cards.as_slice() {
                        [] => (false, "Vulkan lists no graphics card".to_string()),
                        _ => (true, names),
                    }
                }
                Some(Err(why)) => (false, why.clone()),
                None => (false, "It was not tried".to_string()),
            };
            choices.push(Choice {
                variant: "vulkan".to_string(),
                works,
                recommended: false,
                said,
            });
        }
        if offered("cpu") {
            choices.push(Choice {
                variant: "cpu".to_string(),
                works: true,
                recommended: false,
                said: "It works on every machine".to_string(),
            });
        }
        let works = |name: &str| choices.iter().any(|c| c.variant == name && c.works);
        let take = if works("metal") {
            "metal"
        } else if works("cuda") && large {
            "cuda"
        } else if works("vulkan") && own {
            "vulkan"
        } else if works("cpu") {
            "cpu"
        } else {
            ""
        };
        for choice in &mut choices {
            choice.recommended = choice.variant == take;
        }
        choices
    }

    /// The variant to take, where the installer offers one that works.
    pub fn recommended(&self) -> Option<String> {
        self.choices()
            .into_iter()
            .find(|c| c.recommended)
            .map(|c| c.variant)
    }
}

/// Why an installed variant does not compute on a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfit {
    /// Whether its `aildb` started and listed its devices: one that
    /// did computes on the processor, and one that did not does
    /// nothing at all.
    pub starts: bool,
    pub why: String,
}

/// Whether an installed variant computes on a card, as it was
/// installed for: its `aildb devices` lists one. The error says why
/// it does not.
pub fn check(files: &Path) -> std::result::Result<Vec<Device>, Unfit> {
    let aildb: PathBuf = files.join(system::executable("aildb"));
    let all = devices(&aildb).map_err(|why| Unfit { starts: false, why })?;
    if all.iter().any(Device::is_card) {
        Ok(all)
    } else {
        Err(Unfit {
            starts: true,
            why: format!("{} lists no graphics card", aildb.display()),
        })
    }
}

/// A variant that is not one the installer offers.
pub fn unknown(variant: &str, offered: &[&str]) -> Error {
    Error::Usage(format!(
        "this installer has no variant {variant}: it has {}",
        if offered.is_empty() {
            "none".to_string()
        } else {
            offered.join(", ")
        }
    ))
}
