//! The licences that an installation is agreed to under, and their
//! texts: the one of aildb and of its window, the notice that goes
//! with llama.cpp, those of the crates that are compiled into the
//! executables, and, for whoever takes them, the one of the libraries
//! of CUDA and the one of the model. Nothing is installed before the
//! agreement.

use std::sync::OnceLock;

use crate::model::Offered;
use crate::payload::CUDA_LICENCE;

/// The Apache License 2.0, which aildb, aildb-desktop and the model
/// are distributed under.
pub const APACHE: &str = include_str!("../../LICENSE");

/// The notice of aildb-desktop, with the licences of llama.cpp and
/// whisper.cpp, of Silero VAD, of Symphonia, of OpenH264 and of libvpx.
pub const NOTICE: &str = include_str!("../../NOTICE");

/// The file THIRD-PARTY as the build wrote it (`build.rs`): an
/// introduction, then for each crate four lines,
///
/// ```text
/// ==== crate NAME VERSION
/// licence: EXPRESSION
/// source: ADDRESS
/// texts: NUMBER NUMBER
/// ```
///
/// and then each text after a line `==== text NUMBER NAME-OF-ITS-FILE`.
pub const THIRD_PARTY: &str = include_str!(concat!(env!("OUT_DIR"), "/THIRD-PARTY"));

/// Where the agreement of NVIDIA is read.
pub const CUDA_ADDRESS: &str = "https://docs.nvidia.com/cuda/eula/index.html";

/// Something that is installed, and what it is distributed under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Licence {
    /// What it is: a name, and a version for a crate.
    pub of: String,
    /// The name of its licence, as an expression of SPDX where it
    /// has one.
    pub licence: String,
    /// Where it is from.
    pub source: String,
    /// Its texts, each with the name of the file it was in.
    pub texts: Vec<(&'static str, &'static str)>,
}

/// aildb and its window, llama.cpp, and what hears a recording and
/// reads a video: the notice has the text of each, and what it says
/// of the patents of H.264.
pub fn own() -> Vec<Licence> {
    vec![
        Licence {
            of: "aildb, aildb-desktop and this installer".to_string(),
            licence: "Apache-2.0".to_string(),
            source: "https://github.com/nighttware/aildb".to_string(),
            texts: vec![("LICENSE", APACHE)],
        },
        Licence {
            of: "llama.cpp, the embedding engine".to_string(),
            licence: "MIT".to_string(),
            source: "https://github.com/ggml-org/llama.cpp".to_string(),
            texts: vec![("NOTICE", NOTICE)],
        },
        Licence {
            of: "whisper.cpp, Silero VAD, Symphonia, OpenH264 and libvpx, which hear a recording and \
                 read a video"
                .to_string(),
            licence: "MIT AND MPL-2.0 AND BSD-2-Clause AND BSD-3-Clause".to_string(),
            source: "https://github.com/nighttware/aildb/blob/main/NOTICE".to_string(),
            texts: vec![("NOTICE", NOTICE)],
        },
    ]
}

/// The crates of THIRD-PARTY, in its order.
pub fn third_party() -> &'static [Licence] {
    static PARSED: OnceLock<Vec<Licence>> = OnceLock::new();
    PARSED.get_or_init(|| {
        let (list, texts) = match THIRD_PARTY.find("\n==== text ") {
            Some(at) => THIRD_PARTY.split_at(at),
            None => (THIRD_PARTY, ""),
        };
        // a text by its number, with the name of its file
        let texts: Vec<(usize, &str, &str)> = texts
            .split("\n==== text ")
            .skip(1)
            .filter_map(|part| {
                let (head, body) = part.split_once('\n')?;
                let (number, name) = head.split_once(' ')?;
                Some((number.parse().ok()?, name, body.trim_end()))
            })
            .collect();
        list.split("==== crate ")
            .skip(1)
            .map(|part| {
                let mut lines = part.lines();
                let of = lines.next().unwrap_or("").to_string();
                let mut licence = Licence {
                    of,
                    licence: String::new(),
                    source: String::new(),
                    texts: Vec::new(),
                };
                for line in lines {
                    if let Some(l) = line.strip_prefix("licence: ") {
                        licence.licence = l.to_string();
                    } else if let Some(s) = line.strip_prefix("source: ") {
                        licence.source = s.to_string();
                    } else if let Some(numbers) = line.strip_prefix("texts:") {
                        for number in numbers.split_whitespace() {
                            let found = number
                                .parse::<usize>()
                                .ok()
                                .and_then(|n| texts.iter().find(|(at, ..)| *at == n));
                            if let Some((_, name, body)) = found {
                                licence.texts.push((name, body));
                            }
                        }
                    }
                }
                licence
            })
            .collect()
    })
}

/// The libraries of CUDA that the variant of that name has in it.
/// The text is the one of the toolkit the variant was built with,
/// where the build of the installer was given it
/// (`AILDB_CUDA_LICENCE`), and otherwise says where it is read.
pub fn cuda() -> Licence {
    const WHERE: &str = "The variant of CUDA has in it libraries of the NVIDIA CUDA Toolkit. \
NVIDIA distributes them under its License Agreement for NVIDIA Software Development Kits, \
with the supplement for the CUDA Toolkit.\n\n\
This installer was built without the text of that agreement. It is read at\n\n\
https://docs.nvidia.com/cuda/eula/index.html\n\n\
and whoever takes this variant agrees to it as it is there.";
    Licence {
        of: "The libraries of NVIDIA CUDA".to_string(),
        licence: "License Agreement for NVIDIA Software Development Kits".to_string(),
        source: CUDA_ADDRESS.to_string(),
        texts: vec![("EULA", CUDA_LICENCE.unwrap_or(WHERE))],
    }
}

/// The model that the installer fetches for the processor.
pub fn model() -> Licence {
    Licence {
        of: "The model nomic-embed-text v1.5, by Nomic AI".to_string(),
        licence: "Apache-2.0".to_string(),
        source: "https://huggingface.co/nomic-ai/nomic-embed-text-v1.5-GGUF".to_string(),
        texts: vec![("LICENSE", APACHE)],
    }
}

/// The model that the installer fetches for a graphics card.
pub fn card_model() -> Licence {
    Licence {
        of: "The model Qwen3-Embedding-0.6B, by Alibaba Cloud".to_string(),
        licence: "Apache-2.0".to_string(),
        source: "https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF".to_string(),
        texts: vec![("LICENSE", APACHE)],
    }
}

/// The model that the installer fetches for whoever chose the one
/// that embeds pictures: the two files are a conversion to GGUF,
/// which is published under the licence of the model.
pub fn picture_model() -> Licence {
    Licence {
        of: "The model Qwen3-VL-Embedding-2B, by Alibaba Cloud, and its projector, \
             as the files of GGUF that gorse-io publishes of them"
            .to_string(),
        licence: "Apache-2.0".to_string(),
        source: "https://huggingface.co/gorse-io/Qwen3-VL-Embedding-2B-GGUF".to_string(),
        texts: vec![("LICENSE", APACHE)],
    }
}

/// The licence of the models of Whisper, by OpenAI.
pub const WHISPER: &str = include_str!("../assets/whisper-LICENSE");

/// The models of speech that the installer fetches for whoever
/// chose one: the models of OpenAI, as the files of ggml that the
/// project whisper.cpp publishes of them under the same licence.
pub fn speech_model() -> Licence {
    Licence {
        of: "The models Whisper small and Whisper large-v3-turbo, by OpenAI, as the files \
             of ggml that the project whisper.cpp publishes of them"
            .to_string(),
        licence: "MIT".to_string(),
        source: "https://huggingface.co/ggerganov/whisper.cpp".to_string(),
        texts: vec![("LICENSE", WHISPER)],
    }
}

/// The licence of a model that is offered: the one of the model
/// that embeds pictures for one that has a projector, and otherwise
/// the one for a card or the one for the processor.
pub fn of_model(offered: &Offered) -> Licence {
    match (&offered.projector, offered.card) {
        (Some(_), _) => picture_model(),
        (None, true) => card_model(),
        (None, false) => model(),
    }
}

/// What a person agreed to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Agreed {
    /// The licences of aildb, of llama.cpp and of the crates.
    pub licences: bool,
    /// The one of the libraries of CUDA.
    pub cuda: bool,
    /// The one of the model.
    pub model: bool,
    /// The one of the model of speech.
    pub speech: bool,
}

impl Agreed {
    pub const ALL: Agreed = Agreed {
        licences: true,
        cuda: true,
        model: true,
        speech: true,
    };

    /// What an installation of this variant needs agreed to, with
    /// the model and the model of speech fetched or not: each by a
    /// name, and whether it is.
    pub fn needed(
        &self,
        variant: &str,
        fetches_model: bool,
        fetches_speech: bool,
    ) -> Vec<(&'static str, bool)> {
        let mut all = vec![(
            "the licences of aildb, of llama.cpp and of the crates in them",
            self.licences,
        )];
        if variant == "cuda" {
            all.push(("the licence of the libraries of CUDA", self.cuda));
        }
        if fetches_model {
            all.push(("the licence of the model", self.model));
        }
        if fetches_speech {
            all.push(("the licence of the model of speech", self.speech));
        }
        all
    }

    /// The names of what is still to be agreed to.
    pub fn missing(
        &self,
        variant: &str,
        fetches_model: bool,
        fetches_speech: bool,
    ) -> Vec<&'static str> {
        self.needed(variant, fetches_model, fetches_speech)
            .into_iter()
            .filter(|(_, agreed)| !agreed)
            .map(|(name, _)| name)
            .collect()
    }
}

/// Every text, as `--licences` prints them and a payload has them in
/// its file THIRD-PARTY.
pub fn all() -> String {
    let mut all = String::new();
    for licence in own().into_iter().chain([
        cuda(),
        model(),
        card_model(),
        picture_model(),
        speech_model(),
    ]) {
        all.push_str(&format!(
            "{}\n{}\n{}\n\n",
            licence.of, licence.licence, licence.source
        ));
        for (_, text) in &licence.texts {
            all.push_str(text.trim_end());
            all.push_str("\n\n");
        }
        all.push_str(&"=".repeat(72));
        all.push_str("\n\n");
    }
    all.push_str(THIRD_PARTY);
    all
}
