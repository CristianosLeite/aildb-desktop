//! The embedding models the installer offers, each as a GGUF file at
//! the revision of its repository that its SHA-256 was read from,
//! with the prefixes it asks for: nomic-embed-text v1.5 of 4 bits
//! for a machine that computes on its processor, and
//! Qwen3-Embedding-0.6B of 8 bits for one that has a graphics card.
//! In the place of either a person may take Qwen3-VL-Embedding-2B,
//! which embeds pictures as well as texts and is two files, the
//! model and its projector. What is fetched of each is said from the
//! sizes of its files. And what a GGUF file says of itself, by which the prefixes of a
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

/// The names the two files of Qwen3-VL-Embedding-2B are kept by:
/// the model, of 4 bits, and its projector, of 16.
pub const PICTURE_FILE: &str = "Qwen3-VL-Embedding-2B-Q4_K_M.gguf";
pub const PICTURE_PROJECTOR: &str = "mmproj-Qwen3-VL-Embedding-2B-F16.gguf";

/// The directory, in the one of the models, of the files that are
/// being fetched: a file is written there until it is whole and has
/// the sum that is expected, and only then takes its name among the
/// models. No other program writes there, so that a part that the
/// manifest lists is the installation's to go on with and to take
/// away; a name beside the file of a model, as an installer of
/// before 2026-12-16 gave a part, is one that another fetch of that
/// file takes too. It is in the directory of the models so that the
/// file takes its name without being copied.
pub const FETCHING: &str = "fetching";

/// The first characters of a sum, which tell the files of two
/// revisions apart in a name.
fn short(sha256: &str) -> &str {
    sha256.get(..12).unwrap_or(sha256)
}

/// The part of the file `name` of a model while it is fetched, for
/// the file with this SHA-256: the part of another revision of the
/// file has another name, and is not gone on with for this one.
pub fn part(models: &Path, name: &str, sha256: &str) -> PathBuf {
    models
        .join(FETCHING)
        .join(format!("{}-{name}.part", short(sha256)))
}

/// Where the file `name` of a model is kept, for the file with this
/// SHA-256: in a directory of the one of the models that has the
/// first characters of the sum for its name. Another revision of the
/// file is another path, so that none is written over another, and
/// the name of the file is as its authors publish it.
pub fn place(models: &Path, name: &str, sha256: &str) -> PathBuf {
    models.join(short(sha256)).join(name)
}

/// Whether a path is in a directory of the parts, by its name.
pub fn fetching(path: &Path) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .is_some_and(|dir| dir == FETCHING)
}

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

/// The repository of the two files of Qwen3-VL-Embedding-2B, and the
/// revision their SHA-256 were read at. Its authors publish no file
/// of GGUF: these are a conversion that gorse-io publishes.
const PICTURE_REPOSITORY: &str = "https://huggingface.co/gorse-io/Qwen3-VL-Embedding-2B-GGUF/resolve/\
                                  608fc16365b286124e1f908e2603a981a3759994/";

/// The file of Qwen3-VL-Embedding-2B.
pub fn picture_remote() -> Remote {
    Remote {
        url: format!("{PICTURE_REPOSITORY}{PICTURE_FILE}"),
        sha256: "feec6d40b22cacd3860863fb2e2fa2c3d20e4842dd6a65f290a3d501ab44ed1e".to_string(),
        bytes: 1107410656,
    }
}

/// The projector of Qwen3-VL-Embedding-2B.
pub fn picture_projector_remote() -> Remote {
    Remote {
        url: format!("{PICTURE_REPOSITORY}{PICTURE_PROJECTOR}"),
        sha256: "d35b24beca8f743ed2ebd56fb357881b90457d2509fea5521cd71a28378f790a".to_string(),
        bytes: 819395200,
    }
}

/// The names the files of the two models of speech are kept by: the
/// one for the processor and the one for a graphics card, both of
/// every language that Whisper hears.
pub const SPEECH_FILE: &str = "ggml-small.bin";
pub const SPEECH_CARD_FILE: &str = "ggml-large-v3-turbo-q5_0.bin";

/// The repository of the models of speech, and the revision their
/// SHA-256 were read at: the models of OpenAI as the files of ggml
/// that the project whisper.cpp publishes.
const SPEECH_REPOSITORY: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/\
                                 5359861c739e955e79d9a303bcbc70fb988958b1/";

/// The file of Whisper small.
pub fn speech_remote() -> Remote {
    Remote {
        url: format!("{SPEECH_REPOSITORY}{SPEECH_FILE}"),
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b".to_string(),
        bytes: 487601967,
    }
}

/// The file of Whisper large-v3-turbo, of 5 bits.
pub fn speech_card_remote() -> Remote {
    Remote {
        url: format!("{SPEECH_REPOSITORY}{SPEECH_CARD_FILE}"),
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2".to_string(),
        bytes: 574041195,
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
    /// The projector by which the model embeds pictures, a second
    /// file that is fetched beside the first: the name it is kept
    /// by, and where it is fetched from. A model of texts has none.
    pub projector: Option<(String, Remote)>,
    pub document_prefix: String,
    pub query_prefix: String,
    /// Whether it is the one for a graphics card.
    pub card: bool,
}

/// The sums of the files of every model that the installer offers,
/// by which a file that an installer of before listed with no sum is
/// known for one of them.
pub fn sums() -> Vec<String> {
    [
        remote(),
        card_remote(),
        picture_remote(),
        picture_projector_remote(),
        speech_remote(),
        speech_card_remote(),
    ]
    .into_iter()
    .map(|remote| remote.sha256)
    .collect()
}

/// nomic-embed-text v1.5, for the processor.
pub fn nomic() -> Offered {
    Offered {
        name: "nomic-embed-text v1.5".to_string(),
        file: FILE.to_string(),
        remote: remote(),
        projector: None,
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
        projector: None,
        document_prefix: String::new(),
        query_prefix: CARD_QUERY_PREFIX.to_string(),
        card: true,
    }
}

/// Qwen3-VL-Embedding-2B with its projector, which embeds pictures
/// of PNG and of JPEG as well as texts. It is fetched only where a
/// person chose it, with any variant, and so it is not the model
/// for a card that another takes the place of. It is given no
/// prefix: `docs/evaluation.md` and `docs/index.md` of aildb measured
/// it with none.
pub fn pictures() -> Offered {
    Offered {
        name: "Qwen3-VL-Embedding-2B".to_string(),
        file: PICTURE_FILE.to_string(),
        remote: picture_remote(),
        projector: Some((PICTURE_PROJECTOR.to_string(), picture_projector_remote())),
        document_prefix: String::new(),
        query_prefix: String::new(),
        card: false,
    }
}

/// Whisper small, the model of speech for the processor: it hears
/// what is said in a recording or a video, in any language of
/// Whisper. A model of speech embeds nothing, has no prefix and is
/// fetched beside the model of an installation, where a person
/// chose it.
pub fn speech() -> Offered {
    Offered {
        name: "Whisper small".to_string(),
        file: SPEECH_FILE.to_string(),
        remote: speech_remote(),
        projector: None,
        document_prefix: String::new(),
        query_prefix: String::new(),
        card: false,
    }
}

/// Whisper large-v3-turbo of 5 bits, the model of speech for a
/// graphics card: it hears better and is slow on a processor.
pub fn speech_card() -> Offered {
    Offered {
        name: "Whisper large-v3-turbo".to_string(),
        file: SPEECH_CARD_FILE.to_string(),
        remote: speech_card_remote(),
        projector: None,
        document_prefix: String::new(),
        query_prefix: String::new(),
        card: true,
    }
}

/// The model of speech that is offered with a variant, as `offered`
/// is the model of texts.
pub fn speech_offered(variant: &str) -> Offered {
    if for_card(variant) {
        speech_card()
    } else {
        speech()
    }
}

impl Offered {
    /// The files that are fetched for it, each with the name it is
    /// kept by: the model, and its projector where it has one.
    pub fn files(&self) -> Vec<(&str, &Remote)> {
        let mut all = vec![(self.file.as_str(), &self.remote)];
        if let Some((file, remote)) = &self.projector {
            all.push((file.as_str(), remote));
        }
        all
    }

    /// What is fetched for it, as a person is told before anything
    /// is: `about 84 MB`, `about 1.9 GB, in two files`. It is
    /// computed from the sizes of its files, and says that it is not
    /// known where one of them is not.
    pub fn size(&self) -> String {
        let files = self.files();
        if files.iter().any(|(_, remote)| remote.bytes == 0) {
            return "of a size that is not known".to_string();
        }
        let all = about(files.iter().map(|(_, remote)| remote.bytes).sum());
        match files.len() {
            1 => all,
            _ => format!("{all}, in two files"),
        }
    }

    /// What is still fetched for it where some of its files are
    /// there already, `there` saying of each file, in the order of
    /// `files`, whether it is: nothing where every file is, what
    /// `size` says where none is, and otherwise the size of the
    /// files that are missing with their names, as `about 819 MB,
    /// the file mmproj.gguf: its other file is installed already`.
    pub fn still(&self, there: &[bool]) -> Option<String> {
        let files = self.files();
        let is_there = |at: usize| there.get(at).copied().unwrap_or(false);
        let missing: Vec<&(&str, &Remote)> = files
            .iter()
            .enumerate()
            .filter(|(at, _)| !is_there(*at))
            .map(|(_, file)| file)
            .collect();
        if missing.is_empty() {
            return None;
        }
        if missing.len() == files.len() {
            return Some(self.size());
        }
        let size = match missing.iter().any(|(_, remote)| remote.bytes == 0) {
            true => "of a size that is not known".to_string(),
            false => about(missing.iter().map(|(_, remote)| remote.bytes).sum()),
        };
        let names: Vec<&str> = missing.iter().map(|(name, _)| *name).collect();
        Some(format!(
            "{size}, the file {}: its other file is installed already",
            names.join(", ")
        ))
    }
}

/// A number of bytes that are to be fetched, rounded as a person
/// weighs a download: megabytes without a fraction below a hundred
/// of them, and gigabytes with one decimal from there on, both of
/// powers of ten.
pub fn about(bytes: u64) -> String {
    match bytes {
        b if b < 1_000_000 => "less than 1 MB".to_string(),
        b if b < 100_000_000 => format!("about {:.0} MB", b as f64 / 1e6),
        b => format!("about {:.1} GB", b as f64 / 1e9),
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

/// What the command line says before it fetches a model: which, and
/// about how much.
pub fn fetched_line(name: &str, size: &str) -> String {
    format!("the model {name} is fetched: {size}")
}

/// What the command line says where every file of the model is
/// there already, and was read for its sum: nothing is fetched.
pub fn there_line(name: &str) -> String {
    format!("the model {name} is installed already: nothing is fetched")
}

/// What `--help` says of the models: which is fetched with which
/// variant or option, and about how much each is.
pub fn help() -> String {
    let (texts, card, pictures) = (nomic(), qwen3(), pictures());
    let (speech, speech_card) = (speech(), speech_card());
    format!(
        "A model is fetched unless --no-model or --model FILE says otherwise:\n  \
         {}, {}, with the variant {PROCESSOR}\n  \
         {}, {}, with a variant for a graphics card\n  \
         {}, {}, with --picture-model\n    \
         and any variant: it embeds pictures and the scenes of videos as well as texts,\n    \
         and is larger and slower than a model of texts\n\
         With --speech-model a model of speech is fetched beside the model, which hears\n\
         what is said in a recording or a video, in any language of Whisper:\n  \
         {}, {}, with the variant {PROCESSOR}\n  \
         {}, {}, with a variant for a graphics card\n\
         The files of a model that was installed before stay, since an index that was\n\
         made with them reads them where they are. --drop-old-models takes away those\n\
         of the model that is installed, each while it is the file that was installed;\n\
         an index that was made with one is then given its model again in the window:\n\
         with the same bytes it keeps its records, and with another revision its\n\
         files are embedded again\n\
         A fetch that did not come to its end leaves what came, and the next goes on\n\
         from it: --clean-cache takes that away, of a model and of the variant of CUDA",
        texts.name,
        texts.size(),
        card.name,
        card.size(),
        pictures.name,
        pictures.size(),
        speech.name,
        speech.size(),
        speech_card.name,
        speech_card.size()
    )
}

/// The model of an installation.
// an installation has one of these, made once: the bytes that a
// model with a projector has more than a path are not worth a box
// at every place that makes or reads one
#[allow(clippy::large_enum_variant)]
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
