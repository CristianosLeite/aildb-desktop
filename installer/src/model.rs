//! The embedding model the installer offers: nomic-embed-text v1.5 as
//! a GGUF file of 4 bits, at the revision of its repository that its
//! SHA-256 was read from, and the prefixes it asks for.

use std::path::PathBuf;

use crate::fetch::Remote;

/// The name the file is kept by.
pub const FILE: &str = "nomic-embed-text-v1.5.Q4_K_M.gguf";

/// What the model asks to stand before a document and before a query.
pub const DOCUMENT_PREFIX: &str = "search_document: ";
pub const QUERY_PREFIX: &str = "search_query: ";

/// The file where its authors publish it.
pub fn remote() -> Remote {
    Remote {
        url: "https://huggingface.co/nomic-ai/nomic-embed-text-v1.5-GGUF/resolve/\
              0188c9bf409793f810680a5a431e7b899c46104c/nomic-embed-text-v1.5.Q4_K_M.gguf"
            .to_string(),
        sha256: "d4e388894e09cf3816e8b0896d81d265b55e7a9fff9ab03fe8bf4ef5e11295ac".to_string(),
        bytes: 84106624,
    }
}

/// The model of an installation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Model {
    /// This file is fetched into the directory of the models.
    Fetch(Remote),
    /// A file that is on the disk already, which stays where it is.
    File(PathBuf),
}
