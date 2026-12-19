//! The window of the installer without a window: the messages that
//! clicks send, given to the state one by one, with the work of each
//! done here as the thread of the window does it.
#![cfg(all(feature = "window", target_os = "linux"))]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use aildb_desktop::settings::Settings;
use aildb_desktop::work::Indexing;
use aildb_installer::cache;
use aildb_installer::fetch::{self, Remote};
use aildb_installer::install::Said;
use aildb_installer::model::{self, Model, Offered};
use aildb_installer::payload::Payload;
use aildb_installer::system::{self, Env};
use aildb_installer::wizard::{Chosen, Kind, Message, Other, Setup, Step, Wizard};
use common::{
    Answer, CARD, CLIENT, PROCESSOR, SMALL, aildb, payload_of, script, serve, sha256, tree,
};

const MODEL: &[u8] = b"a model of GGUF, as far as a test goes";

/// What the buttons of the model send: the two answers to whether
/// pictures will be indexed, the two things that are taken in the
/// place of an answer, and the way back to the question.
const YES: Message = Message::Answer(Kind::Pictures, true);
const NO: Message = Message::Answer(Kind::Pictures, false);
const FILE: Message = Message::Other(Some(Other::File));
const NOTHING: Message = Message::Other(Some(Other::Nothing));
const BACK: Message = Message::Other(None);
const PICTURES: &[u8] = b"a model that embeds pictures too";
const SPEECH: &[u8] = b"a model of speech for the processor";
const SPEECH_CARD: &[u8] = b"a model of speech for a graphics card";
const PROJECTOR: &[u8] = b"and the projector of that model";

/// A file that a server of the test has.
fn served(body: &[u8]) -> Remote {
    let (url, _, _) = serve(body.to_vec(), Answer::File);
    Remote {
        url,
        sha256: sha256(body),
        bytes: body.len() as u64,
    }
}

/// The model that embeds pictures, its two files on servers of the
/// test.
fn pictures() -> Offered {
    Offered {
        remote: served(PICTURES),
        projector: Some((model::PICTURE_PROJECTOR.to_string(), served(PROJECTOR))),
        ..model::pictures()
    }
}

struct Machine {
    top: tempfile::TempDir,
}

impl Machine {
    fn new() -> Machine {
        let top = tempfile::tempdir().unwrap();
        fs::create_dir_all(top.path().join("home/.local/bin")).unwrap();
        fs::create_dir(top.path().join("commands")).unwrap();
        Machine { top }
    }

    fn home(&self) -> PathBuf {
        self.top.path().join("home")
    }

    fn kept(&self, name: &str, bytes: &[u8]) -> Payload {
        let path = self.top.path().join(name);
        fs::write(&path, bytes).unwrap();
        Payload::File(path)
    }

    /// An installer that carries the variants of the processor and
    /// of Vulkan, on a machine whose Vulkan lists a card.
    fn setup(&self, cuda: Option<Remote>) -> Setup {
        let (url, _, _) = serve(MODEL.to_vec(), Answer::File);
        let remote = Remote {
            url,
            sha256: sha256(MODEL),
            bytes: MODEL.len() as u64,
        };
        let path = format!(
            "{}:{}",
            self.home().join(".local/bin").display(),
            self.top.path().join("commands").display()
        );
        let env = Env::of(&[("HOME", self.home().to_str().unwrap()), ("PATH", &path)]);
        Setup {
            settings: system::settings(&env),
            env,
            payloads: vec![
                (
                    "cpu".to_string(),
                    self.kept("cpu.tar.gz", &payload_of(&aildb(&[PROCESSOR]))),
                ),
                (
                    "vulkan".to_string(),
                    self.kept("vulkan.tar.gz", &payload_of(&aildb(&[PROCESSOR, CARD]))),
                ),
            ],
            cuda,
            model: Offered {
                remote: remote.clone(),
                ..model::nomic()
            },
            card_model: Offered {
                remote,
                ..model::qwen3()
            },
            speech_model: Offered {
                remote: served(SPEECH),
                ..model::speech()
            },
            speech_card_model: Offered {
                remote: served(SPEECH_CARD),
                ..model::speech_card()
            },
            picture_model: pictures(),
            uninstaller: None,
            dir: None,
        }
    }
}

fn send(w: &mut Wizard, messages: impl IntoIterator<Item = Message>) {
    for m in messages {
        drop(w.update(m));
    }
}

/// The step that looks at the machine, as its thread does.
fn look(w: &mut Wizard) {
    let found = w.look();
    send(w, [Message::Found(found)]);
}

/// The installation, as its thread does it.
fn install(w: &mut Wizard) -> Vec<Said> {
    let mut said = Vec::new();
    let done = w.perform(&mut |s| said.push(s));
    send(
        w,
        said.iter()
            .map(|s| Message::Said(s.clone()))
            .chain([Message::Installed(done.map(Box::new))])
            .collect::<Vec<_>>(),
    );
    said
}

#[test]
fn the_steps_of_an_installation() {
    let m = Machine::new();
    let home = m.home();
    let mut w = Wizard::new(m.setup(None), false);
    assert_eq!(w.step, Step::Welcome);
    assert_eq!(w.dir, home.join(".local/share/aildb").to_str().unwrap());
    assert!(w.installed().is_none());

    // the licences: the next step waits for the agreement
    send(&mut w, [Message::Next]);
    assert_eq!(w.step, Step::Licences);
    assert!(w.licences.len() > 100);
    assert!(w.licences[0].of.starts_with("aildb"));
    send(
        &mut w,
        [Message::Shown(1), Message::Shown(100_000), Message::Next],
    );
    assert_eq!((w.step, w.shown), (Step::Licences, 1));
    assert!(!w.can_next());
    send(&mut w, [Message::Agree(true), Message::Next]);
    assert_eq!(w.step, Step::Card);

    // the card: nothing is chosen before the machine was looked at
    assert!(!w.can_next() && w.choices().is_empty());
    look(&mut w);
    assert_eq!(w.variant, "vulkan");
    let shown: Vec<(String, bool, bool)> = w
        .choices()
        .into_iter()
        .map(|c| (c.variant, c.works, c.recommended))
        .collect();
    assert_eq!(
        shown,
        [
            ("vulkan".to_string(), true, true),
            ("cpu".to_string(), true, false)
        ]
    );
    // a variant the installer has not is not taken
    send(&mut w, [Message::Variant("cuda".to_string())]);
    assert_eq!(w.variant, "vulkan");
    // the model that is offered follows the variant, and the licence
    // of one is not the agreement to that of the other
    assert_eq!(w.offered_model().file, model::CARD_FILE);
    send(&mut w, [NO, Message::AgreeModel(true)]);
    // the installation is given the model of the processor beside it,
    // for a variant that turns out not to compute on a card
    let asked = w.asked().unwrap();
    assert!(matches!(&asked.model, Some(Model::Fetch(m)) if m.file == model::CARD_FILE));
    assert!(matches!(&asked.processor_model, Some(Model::Fetch(m)) if m.file == model::FILE));
    send(&mut w, [Message::Variant("cpu".to_string())]);
    assert_eq!(w.variant, "cpu");
    assert_eq!(w.offered_model().file, model::FILE);
    assert!(!w.agreed.model);
    send(
        &mut w,
        [Message::Variant("vulkan".to_string()), Message::Next],
    );
    assert_eq!(w.step, Step::Models);

    // the models: the model of texts, since pictures are not to be
    // indexed, and no model of speech; the step says what it waits
    // for
    send(&mut w, [Message::Answer(Kind::Speech, false)]);
    assert_eq!(w.chosen(), Some(Chosen::Fetch));
    assert!(!w.can_next());
    assert_eq!(
        w.waits().as_deref(),
        Some("Agree to the licence of the model.")
    );
    send(&mut w, [NOTHING]);
    assert!(w.can_next() && w.waits().is_none());
    send(&mut w, [FILE]);
    assert!(!w.can_next());
    assert_eq!(w.waits().as_deref(), Some("Name the model file."));
    send(&mut w, [Message::ModelFile("/models/m.gguf".to_string())]);
    assert!(w.can_next());
    // the options, which wait for the directory of the files; the
    // step of the models does not
    send(&mut w, [Message::Dir("  ".to_string())]);
    assert!(w.can_next() && w.waits_models().is_none());
    send(&mut w, [Message::Next]);
    assert_eq!(w.step, Step::Options);
    assert!(!w.can_next());
    assert_eq!(
        w.waits().as_deref(),
        Some("Name the directory of the files.")
    );
    let dir = home.join(".local/share/aildb");
    // back at the question, with the answer it had: the model that
    // is fetched has a licence of its own
    send(
        &mut w,
        [Message::Dir(dir.display().to_string()), BACK, Message::Next],
    );
    assert_eq!((w.step, w.chosen()), (Step::Options, Some(Chosen::Fetch)));
    assert_eq!(
        w.waits().as_deref(),
        Some("Agree to the licence of the model.")
    );
    send(&mut w, [Message::AgreeModel(true)]);
    assert!(w.can_next());

    // a program that has the name of the command
    assert!(w.in_the_way().is_empty());
    fs::write(home.join(".local/bin/aildb"), b"another aildb").unwrap();
    assert_eq!(w.in_the_way(), [home.join(".local/bin/aildb")]);
    send(&mut w, [Message::Path(false)]);
    assert!(w.in_the_way().is_empty());
    send(&mut w, [Message::Path(true), Message::Replace(true)]);

    // the installation
    let said = install(&mut w);
    assert_eq!(w.step, Step::Done, "{:?}", w.error);
    assert!(said.contains(&Said::Part("Fetching the model")));
    let done = w.done.clone().unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(done.manifest.variant, "vulkan");
    assert_eq!(done.manifest.agreed.len(), 2);
    assert!(home.join(".local/bin/aildb").is_symlink());
    assert_eq!(
        fs::read(home.join(".local/bin/aildb.before-aildb-installer")).unwrap(),
        b"another aildb"
    );
    // the variant is for a card, and the model is the one for it
    assert_eq!(
        fs::read(model::place(
            &dir.join("models"),
            model::CARD_FILE,
            &sha256(MODEL)
        ))
        .unwrap(),
        MODEL
    );
    assert_eq!(fs::read_dir(dir.join("models")).unwrap().count(), 1);

    // the window of aildb reads what was written for it: the model
    // is what a new index begins with, and the window says which it
    // is and why
    let at = w.setup.settings.clone().unwrap();
    assert_eq!(at, home.join(".config/aildb/gui.json"));
    let settings = Settings::load(&at);
    let named = settings.model.clone().unwrap();
    assert_eq!(
        named.file,
        model::place(&dir.join("models"), model::CARD_FILE, &sha256(MODEL))
    );
    assert_eq!(
        (named.name.as_str(), named.card),
        ("Qwen3-Embedding-0.6B", Some(true))
    );
    let (inputs, origin) = Indexing::of(m.top.path(), settings.model.as_ref(), None);
    assert_eq!(inputs.model, named.file.to_str().unwrap());
    // an input has a prefix on one line, its line feed written
    assert_eq!(
        (
            inputs.document_prefix.as_str(),
            inputs.query_prefix.as_str()
        ),
        ("", model::CARD_QUERY_PREFIX.replace('\n', "\\n").as_str())
    );
    let asked = inputs.model();
    assert_eq!(
        (asked.document_prefix.as_str(), asked.query_prefix.as_str()),
        ("", model::CARD_QUERY_PREFIX)
    );
    let line = origin.line().unwrap();
    assert!(
        line.contains("Qwen3-Embedding-0.6B") && line.contains("graphics card"),
        "{line}"
    );

    // a second run finds it, and takes it away
    let mut again = Wizard::new(w.setup.clone(), false);
    let there = again.installed().unwrap();
    assert_eq!(
        (there.version.as_str(), there.variant.as_str()),
        (aildb_installer::VERSION, "vulkan")
    );
    send(&mut again, [Message::Remove]);
    assert_eq!(again.step, Step::Remove);
    send(&mut again, [Message::Back]);
    assert_eq!(again.step, Step::Welcome);
    let mut remove = Wizard::new(w.setup.clone(), true);
    assert_eq!(remove.step, Step::Remove);
    let left = remove.remove();
    send(&mut remove, [Message::Removed(left)]);
    assert_eq!(remove.step, Step::Removed);
    assert!(remove.left.is_empty() && remove.error.is_none());
    assert!(remove.installed().is_none());
    // the settings of the window and the program of the user stay
    let left: Vec<PathBuf> = tree(&home).into_iter().map(|(path, _)| path).collect();
    assert_eq!(
        left,
        [
            ".config",
            ".config/aildb",
            ".config/aildb/gui.json",
            ".local",
            ".local/bin",
            ".local/bin/aildb"
        ]
        .map(PathBuf::from)
    );
    assert_eq!(
        fs::read(home.join(".local/bin/aildb")).unwrap(),
        b"another aildb"
    );
}

#[test]
fn an_installation_that_fails_is_said() {
    let m = Machine::new();
    let mut setup = m.setup(None);
    // a payload that is no archive
    setup.payloads[0].1 = m.kept("cpu.tar.gz", b"no archive");
    let mut w = Wizard::new(setup, false);
    send(&mut w, [Message::Next, Message::Agree(true), Message::Next]);
    look(&mut w);
    send(
        &mut w,
        [Message::Variant("cpu".to_string()), Message::Next, NOTHING],
    );
    install(&mut w);
    assert_eq!(w.step, Step::Failed);
    assert!(
        w.error
            .as_ref()
            .unwrap()
            .contains("the payload is not valid")
    );
    assert!(!m.home().join(".local/share").exists());
    // from there the options are changed and it is tried again
    send(&mut w, [Message::Back]);
    assert_eq!(w.step, Step::Options);

    // nothing is installed where the removal is asked for
    let mut remove = Wizard::new(m.setup(None), true);
    let left = remove.remove();
    send(&mut remove, [Message::Removed(left)]);
    assert!(
        remove
            .error
            .as_ref()
            .unwrap()
            .starts_with("nothing is installed in ")
    );
}

#[test]
fn a_card_of_little_memory_is_chosen_and_not_taken() {
    // a machine whose card has 2 GiB, by Vulkan and by its driver
    let m = Machine::new();
    let mut setup = m.setup(None);
    setup.payloads[1].1 = m.kept("small.tar.gz", &payload_of(&aildb(&[PROCESSOR, SMALL])));
    script(
        &m.top.path().join("commands/nvidia-smi"),
        b"#!/bin/sh\necho 'A small card, 2048'\n",
    );
    let mut w = Wizard::new(setup, false);
    send(&mut w, [Message::Next, Message::Agree(true), Message::Next]);
    look(&mut w);
    // the processor is taken, with its model, and the variant of the
    // card is said to work
    assert_eq!(w.variant, "cpu");
    assert_eq!(w.offered_model().file, model::nomic().file);
    let shown: Vec<(String, bool, bool, String)> = w
        .choices()
        .into_iter()
        .map(|c| (c.variant, c.works, c.recommended, c.said))
        .collect();
    assert_eq!(
        shown,
        [
            (
                "vulkan".to_string(),
                true,
                false,
                "A small card (less than 4 GiB of memory)".to_string()
            ),
            (
                "cpu".to_string(),
                true,
                true,
                "It works on every machine".to_string()
            )
        ]
    );
    // it is installed for a person who chooses it
    send(
        &mut w,
        [
            Message::Variant("vulkan".to_string()),
            Message::Next,
            NOTHING,
            Message::Path(false),
            Message::Shortcut(false),
        ],
    );
    assert_eq!(w.variant, "vulkan");
    install(&mut w);
    assert_eq!(w.step, Step::Done, "{:?}", w.error);
    let done = w.done.clone().unwrap();
    assert_eq!(done.manifest.variant, "vulkan");
    assert_eq!(done.notes, Vec::<String>::new());
}

#[test]
fn the_variant_of_cuda_is_fetched_once_its_licence_is_agreed_to() {
    let m = Machine::new();
    let cuda = payload_of(&aildb(&[PROCESSOR, CARD]));
    let (url, asked, _) = serve(cuda.clone(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&cuda),
        bytes: cuda.len() as u64,
    };
    // the driver of NVIDIA answers on this machine
    script(
        &m.top.path().join("commands/nvidia-smi"),
        b"#!/bin/sh\necho 'NVIDIA Test Card, 4096'\n",
    );
    // it is fetched into a directory of the installer, among the
    // caches of the user
    let env = Env::of(&[("HOME", m.home())]);
    let fetched_to = cache::place(&env, &remote).unwrap();
    assert_eq!(
        fetched_to.parent().unwrap(),
        m.home().join(".cache/aildb-installer")
    );

    let mut w = Wizard::new(m.setup(Some(remote)), false);
    assert_eq!(w.offered(), ["cpu", "vulkan", "cuda"]);
    send(&mut w, [Message::Next, Message::Agree(true), Message::Next]);
    look(&mut w);
    assert_eq!(w.variant, "cuda");
    assert_eq!(w.choices()[0].said, "NVIDIA Test Card");
    // its licence is one more to agree to
    assert!(!w.can_next());
    send(&mut w, [Message::Next]);
    assert_eq!(w.step, Step::Card);
    // and nothing is fetched without it, whatever asks
    let refused = w.perform(&mut |_| panic!("it began")).unwrap_err();
    assert!(
        refused.contains("the licence of the libraries of CUDA"),
        "{refused}"
    );
    assert!(asked.lock().unwrap().is_empty());

    send(&mut w, [Message::AgreeCuda(true), Message::Next]);
    assert_eq!(w.step, Step::Models);
    send(&mut w, [NOTHING]);
    let said = install(&mut w);
    assert_eq!(w.step, Step::Done, "{:?}", w.error);
    assert_eq!(said[0], Said::Part("Fetching the variant of CUDA"));
    assert_eq!(asked.lock().unwrap().len(), 1);
    let done = w.done.clone().unwrap();
    assert_eq!(done.manifest.variant, "cuda");
    assert!(
        done.manifest
            .agreed
            .contains(&"the licence of the libraries of CUDA".to_string())
    );
    // installed, and nothing of the fetch is left
    assert!(!fetched_to.parent().unwrap().exists());
}

/// A wizard on a machine with a card of NVIDIA, with the variant of
/// CUDA taken, its licence agreed to and no model: what is left is
/// to install.
fn with_cuda(m: &Machine, remote: &Remote) -> Wizard {
    script(
        &m.top.path().join("commands/nvidia-smi"),
        b"#!/bin/sh\necho 'NVIDIA Test Card, 4096'\n",
    );
    let mut w = Wizard::new(m.setup(Some(remote.clone())), false);
    send(&mut w, [Message::Next, Message::Agree(true), Message::Next]);
    look(&mut w);
    assert_eq!(w.variant, "cuda");
    send(&mut w, [Message::AgreeCuda(true), Message::Next, NOTHING]);
    w
}

/// The variant of CUDA is fetched into a directory of the installer,
/// and what is there under one of its names is used only where it
/// is the installer's: the part of a fetch that was cut is gone on
/// with, and the archive that is expected is installed without a
/// fetch, once it was read. A file of someone under the name of the
/// part, or of the archive, stays as it is, the server is not
/// asked, and the installation says which file is in the way.
#[test]
fn the_variant_of_cuda_is_fetched_where_no_file_of_someone_is_touched() {
    const THEIRS: &[u8] = b"a file of a person, and no payload";
    let cuda = payload_of(&aildb(&[PROCESSOR, CARD]));
    // a machine, a server of the payload, and the names of the fetch
    let begun = |answer: Answer| {
        let m = Machine::new();
        let (url, asked, answer) = serve(cuda.clone(), answer);
        let remote = Remote {
            url,
            sha256: sha256(&cuda),
            bytes: cuda.len() as u64,
        };
        let env = Env::of(&[("HOME", m.home())]);
        let archive = cache::place(&env, &remote).unwrap();
        let part = fetch::part(&archive);
        (m, remote, asked, answer, archive, part)
    };
    let installed = |w: &Wizard, archive: &Path| {
        let done = w.perform(&mut |_| {}).unwrap();
        assert_eq!(done.manifest.variant, "cuda");
        assert_eq!(done.notes, Vec::<String>::new());
        assert!(!archive.parent().unwrap().exists());
    };

    // a connection that is cut after 19 bytes: the part stays, and
    // the next time goes on from it
    let (m, remote, asked, answer, archive, part) = begun(Answer::Cut(19));
    let w = with_cuda(&m, &remote);
    let cut = w.perform(&mut |_| {}).unwrap_err();
    assert!(cut.starts_with("cannot fetch"), "{cut}");
    // and says where what came is kept, and how much it is
    assert!(
        cut.ends_with(&format!(
            "; what came of the fetch is kept in {}, 19 bytes, and the next installation goes on from it; aildb-installer --clean-cache takes it away",
            part.display()
        )),
        "{cut}"
    );
    assert_eq!(fs::read(&part).unwrap(), cuda[..19]);
    assert!(!archive.exists());
    assert!(!m.home().join(".local/share/aildb").exists());
    *answer.lock().unwrap() = Answer::File;
    installed(&w, &archive);
    assert_eq!(*asked.lock().unwrap(), ["", "19-"]);

    // a file of someone under the name of the part, where no fetch
    // of the installer left one: it stays, and no server is asked
    let (m, remote, asked, _, archive, part) = begun(Answer::File);
    let w = with_cuda(&m, &remote);
    fs::create_dir_all(part.parent().unwrap()).unwrap();
    fs::write(&part, &THEIRS[..17]).unwrap();
    let refused = w.perform(&mut |_| {}).unwrap_err();
    assert!(
        refused.starts_with(&format!(
            "{} is there already and is not the part of a fetch that this installer left",
            part.display()
        )) && refused.contains("Move it away"),
        "{refused}"
    );
    assert!(asked.lock().unwrap().is_empty());
    assert_eq!(fs::read(&part).unwrap(), THEIRS[..17]);
    assert!(!archive.exists());
    assert!(!m.home().join(".local/share/aildb").exists());
    // moved away, the variant is fetched and installed
    fs::remove_file(&part).unwrap();
    installed(&w, &archive);
    assert_eq!(*asked.lock().unwrap(), [""]);

    // and where a fetch left a part that someone wrote another file
    // over, of the same length: it is not gone on with either
    let (m, remote, asked, answer, archive, part) = begun(Answer::Cut(19));
    let w = with_cuda(&m, &remote);
    w.perform(&mut |_| {}).unwrap_err();
    assert_eq!(fs::read(&part).unwrap(), cuda[..19]);
    fs::write(&part, &THEIRS[..19]).unwrap();
    *answer.lock().unwrap() = Answer::File;
    let refused = w.perform(&mut |_| {}).unwrap_err();
    assert!(
        refused.contains("is not the part of a fetch that this installer left"),
        "{refused}"
    );
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert_eq!(fs::read(&part).unwrap(), THEIRS[..19]);
    assert!(!archive.exists());

    // a file of someone under the name of the archive: it stays, no
    // server is asked, and nothing is installed from it
    let (m, remote, asked, _, archive, part) = begun(Answer::File);
    let w = with_cuda(&m, &remote);
    fs::create_dir_all(archive.parent().unwrap()).unwrap();
    fs::write(&archive, THEIRS).unwrap();
    let refused = w.perform(&mut |_| {}).unwrap_err();
    assert!(
        refused.starts_with(&format!(
            "{} is there already and is not the payload that is fetched",
            archive.display()
        )) && refused.contains("Move it away"),
        "{refused}"
    );
    assert!(asked.lock().unwrap().is_empty());
    assert_eq!(fs::read(&archive).unwrap(), THEIRS);
    assert!(!part.exists());
    assert!(!m.home().join(".local/share/aildb").exists());

    // a file that is put there while the payload is fetched stays
    // too, and what was fetched is in the part
    fs::remove_file(&archive).unwrap();
    let mut put = false;
    let refused = w
        .perform(&mut |s| {
            if matches!(s, Said::Fetched { done, .. } if done > 0) && !put {
                put = true;
                fs::write(&archive, THEIRS).unwrap();
            }
        })
        .unwrap_err();
    assert!(put && refused.contains("is there already"), "{refused}");
    assert_eq!(fs::read(&archive).unwrap(), THEIRS);
    assert_eq!(fs::read(&part).unwrap(), cuda);
    assert_eq!(asked.lock().unwrap().len(), 1);
    // the name is free again: the part is the archive, with no fetch
    fs::remove_file(&archive).unwrap();
    installed(&w, &archive);
    assert_eq!(asked.lock().unwrap().len(), 1);

    // the archive that is expected, there already: it is read and
    // installed, and no server is asked
    let (m, remote, asked, _, archive, _) = begun(Answer::File);
    let w = with_cuda(&m, &remote);
    fs::create_dir_all(archive.parent().unwrap()).unwrap();
    fs::write(&archive, &cuda).unwrap();
    installed(&w, &archive);
    assert!(asked.lock().unwrap().is_empty());
}

/// What the installation takes away of the fetch of CUDA once the
/// variant is installed is the archive that it read: one that was
/// moved away after it was unpacked, with a file of someone under
/// its name, leaves that file, and a note names it.
#[test]
fn an_archive_of_cuda_that_is_another_once_it_is_installed_stays() {
    const THEIRS: &[u8] = b"a file of a person, and no payload";
    let cuda = payload_of(&aildb(&[PROCESSOR, CARD]));
    let m = Machine::new();
    let (url, _, _) = serve(cuda.clone(), Answer::File);
    let remote = Remote {
        url,
        sha256: sha256(&cuda),
        bytes: cuda.len() as u64,
    };
    let env = Env::of(&[("HOME", m.home())]);
    let archive = cache::place(&env, &remote).unwrap();
    let record = archive.with_file_name(format!("cuda-{}.json", &remote.sha256[..12]));
    let aside = m.top.path().join("aside");
    let w = with_cuda(&m, &remote);
    let mut put = false;
    let done = w
        .perform(&mut |s| {
            if s == Said::Part("Asking the installed aildb for its devices") {
                put = true;
                assert!(record.is_file());
                fs::rename(&archive, &aside).unwrap();
                fs::write(&archive, THEIRS).unwrap();
            }
        })
        .unwrap();
    assert!(put);
    assert_eq!(done.manifest.variant, "cuda");
    assert_eq!(
        done.notes,
        [format!(
            "{} is not the file that this installer fetched or wrote any more: it was left as it is",
            archive.display()
        )]
    );
    assert_eq!(fs::read(&archive).unwrap(), THEIRS);
    assert_eq!(fs::read(&aside).unwrap(), cuda);
    // the record is the one that was written, and goes
    assert!(!record.exists());
}

/// A file under the name of the record of the fetch, in the
/// directory of the installer, that is no record of this payload is
/// someone's: the variant is not fetched, nothing is installed, the
/// file stays and the installation names it. Moved away, the variant
/// is fetched and installed.
#[test]
fn the_variant_of_cuda_is_not_fetched_over_a_record_of_someone() {
    let cuda = payload_of(&aildb(&[PROCESSOR, CARD]));
    let digest = sha256(&cuda);
    let mut other = digest.clone();
    let last = if other.ends_with('0') { "1" } else { "0" };
    other.replace_range(63.., last);
    let of_another = format!("{:#}\n", serde_json::json!({"sha256": other, "part": null}));
    for theirs in [
        b"{\"of\": \"a person\"}\n".to_vec(),
        of_another.into_bytes(),
    ] {
        let m = Machine::new();
        let (url, asked, _) = serve(cuda.clone(), Answer::File);
        let remote = Remote {
            url,
            sha256: digest.clone(),
            bytes: cuda.len() as u64,
        };
        let env = Env::of(&[("HOME", m.home())]);
        let archive = cache::place(&env, &remote).unwrap();
        let record = archive.with_file_name(format!("cuda-{}.json", &digest[..12]));
        let w = with_cuda(&m, &remote);
        fs::create_dir_all(record.parent().unwrap()).unwrap();
        fs::write(&record, &theirs).unwrap();
        let refused = w.perform(&mut |_| {}).unwrap_err();
        assert!(
            refused.starts_with(&format!(
                "{} is there already and is not the record of the payload that is fetched",
                record.display()
            )) && refused.contains("Move it away"),
            "{refused}"
        );
        assert!(asked.lock().unwrap().is_empty());
        assert_eq!(fs::read(&record).unwrap(), theirs);
        assert!(!archive.exists() && !fetch::part(&archive).exists());
        assert!(!m.home().join(".local/share/aildb").exists());
        // moved away, the variant is fetched and installed
        fs::remove_file(&record).unwrap();
        let done = w.perform(&mut |_| {}).unwrap();
        assert_eq!(done.manifest.variant, "cuda");
        assert_eq!(*asked.lock().unwrap(), [""]);
        assert!(!archive.parent().unwrap().exists());
    }
}

/// The file of the settings is where the window of aildb looks for
/// it.
#[test]
fn the_settings_are_those_of_the_window() {
    assert_eq!(system::settings(&Env::process()), Settings::default_path());
    let env = Env::of(&[("HOME", "/h"), ("XDG_CONFIG_HOME", "/c")]);
    assert_eq!(
        system::settings(&env),
        Some(Path::new("/c/aildb/gui.json").to_path_buf())
    );
}

#[test]
fn the_server_goes_to_the_clients_that_are_chosen_for_a_directory_that_is_named() {
    let m = Machine::new();
    for client in ["claude", "codex"] {
        fs::write(m.top.path().join("commands").join(client), CLIENT).unwrap();
    }
    let mut w = Wizard::new(m.setup(None), false);
    look(&mut w);
    let names = |clients: &[aildb_installer::mcp::Client]| -> Vec<&'static str> {
        clients.iter().map(|c| c.name).collect()
    };
    assert_eq!(names(&w.clients), ["Claude Code", "Codex"]);
    // each client is chosen, and nothing is added while no
    // directory is named
    assert_eq!(names(&w.mcp_clients), ["Claude Code", "Codex"]);
    assert!(w.asked().unwrap().mcp.is_none());

    send(&mut w, [Message::McpDir(" /work/of mine ".to_string())]);
    let (directory, clients) = w.asked().unwrap().mcp.unwrap();
    assert_eq!(directory, PathBuf::from("/work/of mine"));
    assert_eq!(names(&clients), ["Claude Code", "Codex"]);

    send(&mut w, [Message::McpClient(0, false)]);
    let (_, clients) = w.asked().unwrap().mcp.unwrap();
    assert_eq!(names(&clients), ["Codex"]);
    send(&mut w, [Message::McpClient(1, false)]);
    assert!(w.asked().unwrap().mcp.is_none());
    send(&mut w, [Message::McpClient(0, true)]);
    let (_, clients) = w.asked().unwrap().mcp.unwrap();
    assert_eq!(names(&clients), ["Claude Code"]);
}

#[test]
fn a_variant_of_cuda_that_is_not_fetched_leads_back_to_the_card() {
    let m = Machine::new();
    // a release that does not have the file
    let (url, _, _) = serve(Vec::new(), Answer::Missing);
    let remote = Remote {
        url,
        sha256: sha256(b"the payload"),
        bytes: 11,
    };
    script(
        &m.top.path().join("commands/nvidia-smi"),
        b"#!/bin/sh\necho 'NVIDIA Test Card, 4096'\n",
    );
    let mut w = Wizard::new(m.setup(Some(remote)), false);
    send(&mut w, [Message::Next, Message::Agree(true), Message::Next]);
    look(&mut w);
    assert_eq!(w.variant, "cuda");
    send(&mut w, [Message::AgreeCuda(true), Message::Next, NOTHING]);
    assert!(!w.cuda_not_fetched());
    install(&mut w);
    assert_eq!(w.step, Step::Failed);
    assert!(w.cuda_not_fetched(), "{:?}", w.error);
    // nothing was written
    assert!(!m.home().join(".local/share/aildb").exists());

    send(&mut w, [Message::ToCard]);
    assert_eq!(w.step, Step::Card);
    assert_eq!(w.error, None);
    // another variant is in the installer, and installs
    send(
        &mut w,
        [Message::Variant("vulkan".to_string()), Message::Next],
    );
    install(&mut w);
    assert_eq!(w.step, Step::Done, "{:?}", w.error);
    assert!(!w.cuda_not_fetched());
}

/// The window of the removal is of the installation it was started
/// for, and not of the one in the place of the system when both are
/// there.
#[test]
fn the_removal_is_of_the_installation_it_was_started_for() {
    let m = Machine::new();
    let elsewhere = m.top.path().join("elsewhere");
    for dir in [None, Some(elsewhere.clone())] {
        let mut w = Wizard::new(m.setup(None), false);
        send(&mut w, [Message::Next, Message::Agree(true), Message::Next]);
        look(&mut w);
        send(&mut w, [Message::Next, NOTHING]);
        if let Some(dir) = dir {
            // the links and the shortcut are those of the first, and
            // a second installation does not write over them
            send(
                &mut w,
                [
                    Message::Dir(dir.display().to_string()),
                    Message::Path(false),
                    Message::Shortcut(false),
                ],
            );
        }
        install(&mut w);
        assert_eq!(w.step, Step::Done, "{:?}", w.error);
    }
    let usual = m.home().join(".local/share/aildb");
    assert!(usual.join("installed.json").is_file());
    assert!(elsewhere.join("installed.json").is_file());

    let mut remove = Wizard::new(
        Setup {
            dir: Some(elsewhere.clone()),
            ..m.setup(None)
        },
        true,
    );
    assert_eq!(remove.dir, elsewhere.display().to_string());
    assert!(remove.installed().is_some());
    let left = remove.remove();
    send(&mut remove, [Message::Removed(left)]);
    assert_eq!(remove.step, Step::Removed);
    assert!(remove.error.is_none(), "{:?}", remove.error);
    assert!(!elsewhere.exists());
    // the other is as it was
    assert!(usual.join("installed.json").is_file());
    assert!(usual.join("aildb").is_file());
}

#[test]
fn an_installer_of_a_card_alone_names_the_model_it_may_fetch() {
    // as the package for Apple Silicon is: the variant for a card and
    // none of the processor. Its aildb starts and lists no card here
    let top = tempfile::tempdir().unwrap();
    let home = top.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let env = Env::of(&[("HOME", &home)]);
    let served = |of: Offered, body: &[u8]| {
        let (url, requests, _) = serve(body.to_vec(), Answer::File);
        let remote = Remote {
            url,
            sha256: sha256(body),
            bytes: body.len() as u64,
        };
        (Offered { remote, ..of }, requests)
    };
    let (of_card, card_requests) = served(model::qwen3(), b"the model for a card");
    let (of_processor, processor_requests) = served(model::nomic(), MODEL);
    let kept = |dir: &Path, name: &str, bytes: &[u8]| {
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        Payload::File(path)
    };
    let settings = |at: &Path| -> serde_json::Value {
        serde_json::from_slice(&fs::read(at).unwrap()).unwrap()
    };
    let at = home.join(".config/aildb/gui.json");
    let setup = Setup {
        settings: Some(at.clone()),
        env: env.clone(),
        payloads: vec![(
            "vulkan".to_string(),
            kept(top.path(), "card.tar.gz", &payload_of(&aildb(&[PROCESSOR]))),
        )],
        cuda: None,
        model: of_processor,
        card_model: of_card,
        speech_model: aildb_installer::model::speech(),
        speech_card_model: aildb_installer::model::speech_card(),
        picture_model: pictures(),
        uninstaller: None,
        dir: Some(home.join("aildb")),
    };
    let mut w = Wizard::new(setup, false);
    // the one variant it has, which is the one it installs whatever
    // the look at the machine said of it
    w.variant = "vulkan".to_string();
    send(&mut w, [NO]);
    assert_eq!(w.offered_model().name, "Qwen3-Embedding-0.6B");
    // the step of the options says the other model, and nothing of an
    // executable of the processor, which this installer has not
    let note = w.model_note();
    assert!(
        note.contains(
            "If that variant does not compute on a card here, nomic-embed-text v1.5 is fetched in the place of this model"
        ),
        "{note}"
    );
    assert!(
        !note.contains("the one of the processor is installed"),
        "{note}"
    );

    // and that is what the installation does
    let mut a = w.asked().unwrap();
    a.agreed = aildb_installer::licences::Agreed::ALL;
    a.wanted = system::Wanted {
        path: false,
        shortcut: false,
        replace: false,
    };
    let mut models = Vec::new();
    let done = aildb_installer::install::install(&env, &a, &mut |s| {
        if matches!(s, Said::Model { .. }) {
            models.push(s);
        }
    })
    .unwrap();
    assert_eq!(done.manifest.variant, "vulkan");
    // the installation says the model it fetches once it knows, and
    // the step of the installation shows that one
    assert_eq!(
        models,
        [Said::Model {
            name: "nomic-embed-text v1.5".to_string(),
            size: w.setup.model.size(),
        }]
    );
    send(&mut w, [Message::Said(models.remove(0))]);
    assert_eq!(
        w.fetches,
        Some(format!(
            "Download: nomic-embed-text v1.5, {}.",
            w.setup.model.size()
        ))
    );
    assert_eq!(done.notes.len(), 2, "{:?}", done.notes);
    assert!(done.notes[0].starts_with("the variant vulkan does not compute on a card here: "));
    assert_eq!(
        done.notes[1],
        "the model Qwen3-Embedding-0.6B is the one for a card, and nomic-embed-text v1.5 was chosen in its place"
    );
    assert_eq!(card_requests.lock().unwrap().len(), 0);
    assert_eq!(processor_requests.lock().unwrap().len(), 1);
    let named = settings(&at);
    assert_eq!(named["model"]["name"], "nomic-embed-text v1.5");
    assert_eq!(named["model"]["card"], false);
    assert_eq!(named["model"]["query_prefix"], model::QUERY_PREFIX);

    // with the one of the processor in the installer, the note says
    // that the executable is another too
    let both = Setup {
        payloads: vec![
            (
                "cpu".to_string(),
                kept(top.path(), "cpu.tar.gz", &payload_of(&aildb(&[PROCESSOR]))),
            ),
            (
                "vulkan".to_string(),
                kept(top.path(), "card.tar.gz", &payload_of(&aildb(&[PROCESSOR]))),
            ),
        ],
        ..w.setup.clone()
    };
    let mut w = Wizard::new(both, false);
    w.variant = "vulkan".to_string();
    assert!(
        w.model_note().contains(
            "the one of the processor is installed, and nomic-embed-text v1.5 is fetched in the place of this model"
        ),
        "{}",
        w.model_note()
    );
    w.variant = "cpu".to_string();
    assert!(
        !w.model_note().contains("in the place of"),
        "{}",
        w.model_note()
    );
}

/// The model that embeds pictures is chosen in the place of the one
/// of texts, under a licence of its own, and is what the
/// installation fetches: its two files and no other, named to the
/// window with the projector.
#[test]
fn the_model_of_pictures_is_chosen_in_the_place_of_the_one_of_texts() {
    let m = Machine::new();
    let home = m.home();
    let mut w = Wizard::new(m.setup(None), false);
    send(&mut w, [Message::Next, Message::Agree(true), Message::Next]);
    look(&mut w);
    assert_eq!(w.variant, "vulkan");
    send(&mut w, [Message::Next]);
    assert_eq!(w.step, Step::Models);

    // nothing is chosen at first: the model is the one of what a
    // person says will be indexed, and the step waits for it
    assert_eq!(w.answers, [(Kind::Pictures, None), (Kind::Speech, None)]);
    assert_eq!(w.chosen(), None);
    assert!(w.fetched_model().is_none() && !w.can_next());
    assert_eq!(
        w.waits().as_deref(),
        Some("Say whether you will index pictures and videos, or take another model.")
    );
    // an agreement before the answer is to no model, and installs
    // nothing
    send(&mut w, [Message::AgreeModel(true), Message::Next]);
    assert_eq!(w.step, Step::Models);
    // what either answer fetches is said before it is given, and
    // about how much: the sizes are those of the files of the test
    assert_eq!(
        w.download_line().as_deref(),
        Some(
            "Without pictures and videos: Qwen3-Embedding-0.6B, less than 1 MB. With them: \
             Qwen3-VL-Embedding-2B, less than 1 MB, in two files."
        )
    );

    // no: the model of texts of the variant, and nothing of speech
    send(&mut w, [NO, Message::Answer(Kind::Speech, false)]);
    assert_eq!(w.chosen(), Some(Chosen::Fetch));
    assert_eq!(w.fetched_model().unwrap().file, model::CARD_FILE);
    assert_eq!(
        w.download_line().as_deref(),
        Some("Download: Qwen3-Embedding-0.6B, less than 1 MB.")
    );
    // the agreement of before the answer was to no model
    assert!(!w.agreed.model && !w.can_next());
    assert_eq!(
        w.waits().as_deref(),
        Some("Agree to the licence of the model.")
    );
    send(&mut w, [Message::AgreeModel(true)]);
    assert!(w.can_next() && w.waits().is_none());
    // the same answer again changes nothing
    send(&mut w, [NO]);
    assert!(w.agreed.model);

    // yes: the model that embeds pictures, whose licence is another
    send(&mut w, [YES]);
    assert_eq!(w.chosen(), Some(Chosen::Pictures));
    assert_eq!(w.fetched_model().unwrap().file, model::PICTURE_FILE);
    assert_eq!(
        w.download_line().as_deref(),
        Some(
            "Download: Qwen3-VL-Embedding-2B, less than 1 MB, in two files. It embeds texts \
             too, and is larger and slower than the model of texts."
        )
    );
    assert!(!w.agreed.model && !w.can_next());
    send(&mut w, [Message::AgreeModel(true)]);
    assert!(w.can_next());
    // and back to no asks again
    send(&mut w, [NO]);
    assert!(!w.agreed.model);
    send(&mut w, [YES, Message::AgreeModel(true)]);

    // a file, or no model, in the place of the answer: the question
    // is put aside, nothing is said to be fetched, and the answer
    // and its agreement are there again on the way back
    send(&mut w, [FILE]);
    assert_eq!(w.chosen(), Some(Chosen::File));
    assert!(w.download_line().is_none() && w.fetched_model().is_none());
    assert_eq!(w.waits().as_deref(), Some("Name the model file."));
    send(&mut w, [NOTHING]);
    assert_eq!(w.chosen(), Some(Chosen::Nothing));
    assert!(w.can_next());
    assert!(w.asked().unwrap().model.is_none());
    send(&mut w, [BACK]);
    assert_eq!(w.chosen(), Some(Chosen::Pictures));
    assert!(w.agreed.model && w.can_next());
    // from a question that was not answered they are taken too, and
    // the way back leads to it as it was
    let mut other = Wizard::new(w.setup.clone(), false);
    send(&mut other, [NOTHING]);
    assert_eq!(other.chosen(), Some(Chosen::Nothing));
    send(&mut other, [BACK]);
    assert_eq!(other.chosen(), None);

    // the note of the model that is chosen says its two files, where
    // they are from and who made them, and what of a video it does
    // not embed
    let note = w.model_note();
    for part in [
        "pictures and the scenes of videos as well as texts",
        "the model, 0.0 MB, and its projector, 0.0 MB",
        "https://huggingface.co/gorse-io/Qwen3-VL-Embedding-2B-GGUF",
        "a conversion that gorse-io publishes",
        "Apache License 2.0",
    ] {
        assert!(note.contains(part), "{part}: {note}");
    }
    assert!(
        note.ends_with(
            "What is said in a recording or a video is not indexed with it: that takes the \
             model of the line of speech."
        ),
        "{note}"
    );
    // it is the model of any variant, and none is fetched in its
    // place where the variant does not compute on a card
    let asked = w.asked().unwrap();
    assert!(matches!(&asked.model, Some(Model::Fetch(m)) if m.file == model::PICTURE_FILE));
    assert!(asked.processor_model.is_none());
    assert!(w.can_next());

    let said = install(&mut w);
    assert_eq!(w.step, Step::Done, "{:?}", w.error);
    let parts: Vec<&str> = said
        .iter()
        .filter_map(|s| match s {
            Said::Part(part) if part.starts_with("Fetching") => Some(*part),
            _ => None,
        })
        .collect();
    assert_eq!(
        parts,
        ["Fetching the model", "Fetching the projector of the model"]
    );
    let done = w.done.clone().unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert!(w.model_is_there());
    let models = home.join(".local/share/aildb/models");
    assert_eq!(
        fs::read(model::place(
            &models,
            model::PICTURE_FILE,
            &sha256(PICTURES)
        ))
        .unwrap(),
        PICTURES
    );
    assert_eq!(
        fs::read(model::place(
            &models,
            model::PICTURE_PROJECTOR,
            &sha256(PROJECTOR)
        ))
        .unwrap(),
        PROJECTOR
    );
    // only that pair
    assert_eq!(fs::read_dir(&models).unwrap().count(), 2);

    // the window of aildb reads both: a directory that has no index
    // begins with the model and its projector
    let settings = Settings::load(&w.setup.settings.clone().unwrap());
    let named = settings.model.clone().unwrap();
    assert_eq!(
        (named.name.as_str(), named.card),
        ("Qwen3-VL-Embedding-2B", None)
    );
    let (inputs, origin) = Indexing::of(m.top.path(), settings.model.as_ref(), None);
    assert_eq!(
        (inputs.model.as_str(), inputs.projector.as_str()),
        (
            model::place(&models, model::PICTURE_FILE, &sha256(PICTURES))
                .to_str()
                .unwrap(),
            model::place(&models, model::PICTURE_PROJECTOR, &sha256(PROJECTOR))
                .to_str()
                .unwrap()
        )
    );
    assert_eq!(
        (
            inputs.document_prefix.as_str(),
            inputs.query_prefix.as_str()
        ),
        ("", "")
    );
    let line = origin.line().unwrap();
    assert!(line.contains("fetched with its projector"), "{line}");

    // and both go with the installation
    let mut remove = Wizard::new(w.setup.clone(), true);
    let left = remove.remove();
    send(&mut remove, [Message::Removed(left)]);
    assert!(remove.left.is_empty() && remove.error.is_none());
    let left: Vec<PathBuf> = tree(&home).into_iter().map(|(path, _)| path).collect();
    assert_eq!(
        left,
        [
            ".config",
            ".config/aildb",
            ".config/aildb/gui.json",
            ".local",
            ".local/bin"
        ]
        .map(PathBuf::from)
    );
}

/// The model of speech: asked about on a line of its own, fetched
/// beside whatever model the step has, the one of the variant, and
/// agreed to by itself.
#[test]
fn the_model_of_speech_is_asked_about_and_fetched_beside_the_model() {
    let speech = |said| Message::Answer(Kind::Speech, said);
    let m = Machine::new();
    let home = m.home();
    let mut w = Wizard::new(m.setup(None), false);
    send(&mut w, [Message::Next, Message::Agree(true), Message::Next]);
    look(&mut w);
    assert_eq!(w.variant, "vulkan");
    send(&mut w, [Message::Next]);

    // its answer chooses no model of the index, and is asked for
    // once that one has what it needs
    assert_eq!((w.speech(), w.chosen()), (None, None));
    assert_eq!(
        w.speech_line().as_deref(),
        Some("With speech: Whisper large-v3-turbo, less than 1 MB.")
    );
    send(&mut w, [speech(true)]);
    assert_eq!(w.chosen(), None);
    assert_eq!(
        w.waits().as_deref(),
        Some("Say whether you will index pictures and videos, or take another model.")
    );
    send(&mut w, [speech(false), NO, Message::AgreeModel(true)]);
    assert!(w.can_next() && w.fetched_speech().is_none());
    assert_eq!(w.speech_line(), None);
    assert!(w.asked().unwrap().speech.is_none());

    // yes: the model of the variant, which is agreed to by itself
    send(&mut w, [speech(true)]);
    assert_eq!(w.fetched_speech().unwrap().file, model::SPEECH_CARD_FILE);
    assert_eq!(
        w.speech_line().as_deref(),
        Some("Download: Whisper large-v3-turbo, less than 1 MB.")
    );
    assert!(!w.can_next() && w.agreed.model);
    assert_eq!(
        w.waits().as_deref(),
        Some("Agree to the licence of the model of speech.")
    );
    let note = w.speech_note();
    for part in [
        "the variant that computes on a graphics card",
        "on a processor it is slow",
        "It hears every language of Whisper",
        "https://huggingface.co/ggerganov/whisper.cpp",
        "MIT License",
        "Whisper small is fetched in its place",
        "named in the Index view of the window",
    ] {
        assert!(note.contains(part), "{part}: {note}");
    }
    send(&mut w, [Message::AgreeSpeech(true)]);
    assert!(w.can_next());
    let asked = w.asked().unwrap();
    assert_eq!(asked.speech.as_ref().unwrap().file, model::SPEECH_CARD_FILE);
    assert_eq!(
        asked.processor_speech.as_ref().unwrap().file,
        model::SPEECH_FILE
    );
    assert!(asked.agreed.speech);
    // an answer that is another takes the agreement back, and the
    // one of the model stays
    send(&mut w, [speech(false), speech(true)]);
    assert!(!w.agreed.speech && w.agreed.model);

    // with the variant of the processor it is the other model
    send(
        &mut w,
        [
            Message::Back,
            Message::Variant("cpu".to_string()),
            Message::Next,
        ],
    );
    assert_eq!(w.fetched_speech().unwrap().file, model::SPEECH_FILE);
    let note = w.speech_note();
    assert!(note.contains("the variant that computes on the processor"));
    assert!(!note.contains("in its place"), "{note}");
    send(
        &mut w,
        [
            Message::Back,
            Message::Variant("vulkan".to_string()),
            Message::Next,
        ],
    );

    // beside a file that is on the disk it is asked still, and with
    // no model fetched it is not: nothing would keep it
    send(
        &mut w,
        [FILE, Message::ModelFile("/models/m.gguf".to_string())],
    );
    assert_eq!(w.speech(), Some(true));
    assert_eq!(
        w.waits().as_deref(),
        Some("Agree to the licence of the model of speech.")
    );
    send(&mut w, [NOTHING]);
    assert_eq!(w.speech(), Some(false));
    assert!(w.can_next() && w.asked().unwrap().speech.is_none());

    // installed with the model of pictures: both are fetched, and
    // the settings name the three files
    send(&mut w, [BACK, YES, Message::AgreeModel(true)]);
    send(&mut w, [Message::AgreeSpeech(true), Message::Next]);
    assert_eq!(w.step, Step::Options);
    // and back from the options is to the models
    send(&mut w, [Message::Back]);
    assert_eq!(w.step, Step::Models);
    send(&mut w, [Message::Next]);
    let said = install(&mut w);
    assert_eq!(w.step, Step::Done, "{:?}", w.error);
    assert!(said.contains(&Said::Part("Fetching the model of speech")));
    let models = home.join(".local/share/aildb/models");
    let file = model::place(&models, model::SPEECH_CARD_FILE, &sha256(SPEECH_CARD));
    assert_eq!(fs::read(&file).unwrap(), SPEECH_CARD);
    let named: serde_json::Value =
        serde_json::from_slice(&fs::read(home.join(".config/aildb/gui.json")).unwrap()).unwrap();
    assert_eq!(named["model"]["speech_model"], file.to_str().unwrap());
    assert!(named["model"]["projector"].is_string());
    assert!(w.model_is_there());
}
