//! A payload: what one variant of aildb puts on a machine, as a tar
//! archive compressed by gzip whose files are at its top, the
//! executables `aildb-desktop` and `aildb` among them. The variants
//! of the processor and of Vulkan, or the one of macOS, are in the
//! installer itself; another is a file.

use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use aildb::error::{Error, Result};
use flate2::read::GzDecoder;
use tar::{Archive, EntryType};

use crate::fetch::Remote;
use crate::manifest::Manifest;

include!(concat!(env!("OUT_DIR"), "/carried.rs"));

/// The names of the variants that are in this executable.
pub fn carried() -> Vec<&'static str> {
    CARRIED.iter().map(|(name, _)| *name).collect()
}

/// The payload of CUDA, which is too large to carry: where a release
/// has it, with its SHA-256 and its size, as the build of the
/// installer was told them (`AILDB_CUDA_URL`, `AILDB_CUDA_SHA256`,
/// `AILDB_CUDA_BYTES`). An installer built without them knows none.
pub fn cuda() -> Option<Remote> {
    let url = option_env!("AILDB_CUDA_URL").filter(|v| !v.is_empty())?;
    let sha256 = option_env!("AILDB_CUDA_SHA256").filter(|v| !v.is_empty())?;
    let bytes = option_env!("AILDB_CUDA_BYTES").and_then(|v| v.parse().ok());
    Some(Remote {
        url: url.to_string(),
        sha256: sha256.to_ascii_lowercase(),
        bytes: bytes.unwrap_or(0),
    })
}

/// The variants this installer has or can fetch.
pub fn offered() -> Vec<&'static str> {
    let mut all = carried();
    if cuda().is_some() {
        all.push("cuda");
    }
    all
}

/// Where the bytes of a payload are.
#[derive(Clone, Debug)]
pub enum Payload {
    /// In this executable.
    Carried(&'static [u8]),
    /// In a file.
    File(PathBuf),
}

impl Payload {
    /// The payload of a variant that this executable carries.
    pub fn of(variant: &str) -> Option<Payload> {
        CARRIED
            .iter()
            .find(|(name, _)| *name == variant)
            .map(|(_, bytes)| Payload::Carried(bytes))
    }

    fn open(&self) -> Result<Archive<GzDecoder<Box<dyn Read + '_>>>> {
        let bytes: Box<dyn Read> = match self {
            Payload::Carried(bytes) => Box::new(*bytes),
            Payload::File(path) => Box::new(
                File::open(path)
                    .map_err(|e| Error::io(format!("cannot open {}", path.display()), e))?,
            ),
        };
        Ok(Archive::new(GzDecoder::new(bytes)))
    }

    /// The files of the payload, each by its path in it. A payload
    /// that is no such archive, or has in it anything but files and
    /// directories under its top, is not valid.
    pub fn names(&self) -> Result<Vec<PathBuf>> {
        let mut names = Vec::new();
        let mut archive = self.open()?;
        for entry in archive.entries().map_err(not_valid)? {
            let entry = entry.map_err(not_valid)?;
            let path = inside(&entry.path().map_err(not_valid)?)?;
            match entry.header().entry_type() {
                EntryType::Regular => names.push(path),
                EntryType::Directory => {}
                other => {
                    return Err(Error::invalid(format!(
                        "the payload has {} as {other:?}, which is no file",
                        path.display()
                    )));
                }
            }
        }
        Ok(names)
    }

    /// The files of the payload written under `into`, each named in
    /// the manifest before it is written.
    pub fn unpack(&self, into: &Path, manifest: &mut Manifest) -> Result<()> {
        let mut archive = self.open()?;
        for entry in archive.entries().map_err(not_valid)? {
            let mut entry = entry.map_err(not_valid)?;
            let path = into.join(inside(&entry.path().map_err(not_valid)?)?);
            match entry.header().entry_type() {
                EntryType::Directory => manifest.directory(&path)?,
                EntryType::Regular => {
                    if let Some(parent) = path.parent() {
                        manifest.directory(parent)?;
                    }
                    manifest.written(&path);
                    // the mode of the entry goes with it, so that an
                    // executable is one
                    entry
                        .unpack(&path)
                        .map_err(|e| Error::io(format!("cannot write {}", path.display()), e))?;
                }
                other => {
                    return Err(Error::invalid(format!(
                        "the payload has {} as {other:?}, which is no file",
                        path.display()
                    )));
                }
            }
        }
        Ok(())
    }
}

fn not_valid(e: std::io::Error) -> Error {
    Error::invalid(format!("the payload is not valid: {e}"))
}

/// The path of an entry, which stays under the directory the payload
/// is unpacked into: it has names alone.
fn inside(path: &Path) -> Result<PathBuf> {
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => clean.push(name),
            Component::CurDir => {}
            _ => {
                return Err(Error::invalid(format!(
                    "the payload has the path {}, which leaves its directory",
                    path.display()
                )));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(Error::invalid("the payload has an entry with no name"));
    }
    Ok(clean)
}
