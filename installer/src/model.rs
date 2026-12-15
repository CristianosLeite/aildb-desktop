//! The embedding models the installer offers, each as a GGUF file at
//! the revision of its repository that its SHA-256 was read from,
//! with the prefixes it asks for: nomic-embed-text v1.5 of 4 bits
//! for a machine that computes on its processor, and
//! Qwen3-Embedding-0.6B of 8 bits for one that has a graphics card.
//! And what a GGUF file says of itself, by which the prefixes of a
//! file that a person names are chosen.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use crate::fetch::Remote;

/// The name the file of nomic-embed-text is kept by.
pub const FILE: &str = "nomic-embed-text-v1.5.Q4_K_M.gguf";

/// What nomic-embed-text asks to stand before a document and before
/// a query.
pub const DOCUMENT_PREFIX: &str = "search_document: ";
pub const QUERY_PREFIX: &str = "search_query: ";

/// The name the file of Qwen3-Embedding is kept by.
pub const CARD_FILE: &str = "Qwen3-Embedding-0.6B-Q8_0.gguf";

/// What Qwen3-Embedding asks to stand before a query; a document has
/// nothing before it. `docs/embedding.md` of aildb has it.
pub const CARD_QUERY_PREFIX: &str =
    "Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery:";

/// The variant that computes on the processor alone.
const PROCESSOR: &str = "cpu";

/// The file of nomic-embed-text where its authors publish it.
pub fn remote() -> Remote {
    Remote {
        url: "https://huggingface.co/nomic-ai/nomic-embed-text-v1.5-GGUF/resolve/\
              0188c9bf409793f810680a5a431e7b899c46104c/nomic-embed-text-v1.5.Q4_K_M.gguf"
            .to_string(),
        sha256: "d4e388894e09cf3816e8b0896d81d265b55e7a9fff9ab03fe8bf4ef5e11295ac".to_string(),
        bytes: 84106624,
    }
}

/// The file of Qwen3-Embedding-0.6B where its authors publish it.
pub fn card_remote() -> Remote {
    Remote {
        url: "https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF/resolve/\
              370f27d7550e0def9b39c1f16d3fbaa13aa67728/Qwen3-Embedding-0.6B-Q8_0.gguf"
            .to_string(),
        sha256: "06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439".to_string(),
        bytes: 639150592,
    }
}

/// A model that is offered: where it is fetched from, the name its
/// file is kept by, and what the window is told of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    /// The name a person reads.
    pub name: String,
    pub file: String,
    pub remote: Remote,
    pub document_prefix: String,
    pub query_prefix: String,
    /// Whether it is the one for a graphics card.
    pub card: bool,
}

/// nomic-embed-text v1.5, for the processor.
pub fn nomic() -> Offered {
    Offered {
        name: "nomic-embed-text v1.5".to_string(),
        file: FILE.to_string(),
        remote: remote(),
        document_prefix: DOCUMENT_PREFIX.to_string(),
        query_prefix: QUERY_PREFIX.to_string(),
        card: false,
    }
}

/// Qwen3-Embedding-0.6B, for a graphics card.
pub fn qwen3() -> Offered {
    Offered {
        name: "Qwen3-Embedding-0.6B".to_string(),
        file: CARD_FILE.to_string(),
        remote: card_remote(),
        document_prefix: String::new(),
        query_prefix: CARD_QUERY_PREFIX.to_string(),
        card: true,
    }
}

/// Whether a variant is one for a graphics card. A variant is
/// installed for a card that its `aildb devices` listed, or because
/// a person named it.
pub fn for_card(variant: &str) -> bool {
    !variant.is_empty() && variant != PROCESSOR
}

/// The model that is offered with a variant: the one for a card with
/// a variant for a card, and the one for the processor otherwise.
pub fn offered(variant: &str) -> Offered {
    if for_card(variant) { qwen3() } else { nomic() }
}

/// The model of an installation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Model {
    /// This file is fetched into the directory of the models.
    Fetch(Offered),
    /// A file that is on the disk already, which stays where it is.
    File(PathBuf),
}

/// What a GGUF file says of itself: `general.architecture` and
/// `general.name`, each empty where the file has none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identity {
    pub architecture: String,
    pub name: String,
}

impl Identity {
    /// What the model asks to stand before a document and before a
    /// query: those of nomic-embed-text for the architecture
    /// `nomic-bert`, those of Qwen3-Embedding for the architecture
    /// `qwen3` of a model whose name has `embedding`, and nothing
    /// for a model that is not known.
    pub fn prefixes(&self) -> (&'static str, &'static str) {
        let name = self.name.to_lowercase();
        match self.architecture.as_str() {
            "nomic-bert" => (DOCUMENT_PREFIX, QUERY_PREFIX),
            "qwen3" if name.contains("embedding") => ("", CARD_QUERY_PREFIX),
            _ => ("", ""),
        }
    }
}

/// The keys of a file that are read at the most, and the bytes of a
/// string: the two that are looked for are among the first.
const KEYS: u64 = 64;
const STRING: u64 = 4096;

/// What a GGUF file says of itself. A file that cannot be read, or
/// that is no GGUF file, says nothing: the prefixes are then none,
/// and the window shows them to be written.
pub fn identity(file: &Path) -> Identity {
    read_identity(file).unwrap_or_default()
}

fn read_identity(file: &Path) -> Option<Identity> {
    let mut from = BufReader::new(File::open(file).ok()?);
    let mut bytes = |n: u64| -> Option<Vec<u8>> {
        let mut read = Vec::new();
        (&mut from).take(n).read_to_end(&mut read).ok()?;
        (read.len() as u64 == n).then_some(read)
    };
    if bytes(4)? != b"GGUF" {
        return None;
    }
    // the version, the number of tensors, the number of keys
    let _version = bytes(4)?;
    let _tensors = bytes(8)?;
    let keys = u64::from_le_bytes(bytes(8)?.try_into().ok()?);
    let mut found = Identity::default();
    for _ in 0..keys.min(KEYS) {
        let length = u64::from_le_bytes(bytes(8)?.try_into().ok()?);
        if length > STRING {
            break;
        }
        let key = String::from_utf8(bytes(length)?).ok()?;
        let kind = u32::from_le_bytes(bytes(4)?.try_into().ok()?);
        // the bytes of a value of a fixed length, by its type
        let fixed = match kind {
            0 | 1 | 7 => 1,
            2 | 3 => 2,
            4..=6 => 4,
            10..=12 => 8,
            8 => 0,
            // an array, or a type that is not known: what is looked
            // for stands before the arrays of a file
            _ => break,
        };
        if kind != 8 {
            bytes(fixed)?;
            continue;
        }
        let length = u64::from_le_bytes(bytes(8)?.try_into().ok()?);
        if length > STRING {
            break;
        }
        let value = String::from_utf8_lossy(&bytes(length)?).into_owned();
        match key.as_str() {
            "general.architecture" => found.architecture = value,
            "general.name" => found.name = value,
            _ => {}
        }
        if !found.architecture.is_empty() && !found.name.is_empty() {
            break;
        }
    }
    Some(found)
}
