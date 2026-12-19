//! An installation in a home of its own: what it writes there, what
//! it leaves of the user's, and that taking it away leaves the home
//! as it was.
#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use aildb::error::Error;
use aildb_installer::install::{self, Asked, Said};
use aildb_installer::manifest::{Entry, Manifest};
use aildb_installer::payload::Payload;
use aildb_installer::system::{Env, Wanted};
use common::{archive, file, payload, program, tree};

const ALL: Wanted = Wanted {
    path: true,
    shortcut: true,
    replace: false,
};

struct Home {
    top: tempfile::TempDir,
}

impl Home {
    fn new() -> Home {
        let top = tempfile::tempdir().unwrap();
        fs::create_dir(top.path().join("home")).unwrap();
        Home { top }
    }

    fn home(&self) -> PathBuf {
        self.top.path().join("home")
    }

    /// The environment of a user whose `~/.local/bin` is among the
    /// directories of the commands.
    fn env(&self) -> Env {
        let path = format!("/usr/bin:{}", self.home().join(".local/bin").display());
        Env::of(&[
            ("HOME", self.home().to_str().unwrap()),
            ("PATH", &path),
            ("SHELL", "/bin/bash"),
        ])
    }

    fn asked(&self, bytes: &[u8], wanted: Wanted) -> Asked {
        let at = self.top.path().join("payload.tar.gz");
        fs::write(&at, bytes).unwrap();
        let installer = self.top.path().join("installer");
        fs::write(&installer, b"the installer").unwrap();
        Asked {
            variant: "cpu".to_string(),
            payload: Payload::File(at),
            dir: None,
            wanted,
            uninstaller: Some(installer),
            fallback: None,
            model: None,
            processor_model: None,
            settings: None,
            speech: None,
            processor_speech: None,
            drop_old_models: false,
            stop: Default::default(),
            agreed: aildb_installer::licences::Agreed::ALL,
            mcp: None,
        }
    }
}

fn names(top: &Path) -> Vec<String> {
    tree(top)
        .into_iter()
        .map(|(path, _)| path.to_str().unwrap().to_string())
        .collect()
}

#[test]
fn an_installation_and_its_removal() {
    let h = Home::new();
    let home = h.home();
    fs::create_dir_all(home.join(".local/bin")).unwrap();
    fs::write(home.join(".profile"), "theirs\n").unwrap();
    let before = tree(&home);

    let mut said = Vec::new();
    let done = install::install(&h.env(), &h.asked(&payload(), ALL), &mut |s| {
        common::part(&mut said, s)
    })
    .unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert_eq!(done.places.files, home.join(".local/share/aildb"));
    assert_eq!(
        said,
        [
            "Reading the payload",
            "Writing the files",
            "Making the commands and the shortcut",
        ]
    );
    assert_eq!(
        names(&home),
        [
            ".local",
            ".local/bin",
            ".local/bin/aildb",
            ".local/bin/aildb-desktop",
            ".local/share",
            ".local/share/aildb",
            ".local/share/aildb/BUILD",
            ".local/share/aildb/LICENSE",
            ".local/share/aildb/NOTICE",
            ".local/share/aildb/THIRD-PARTY",
            ".local/share/aildb/aildb",
            ".local/share/aildb/aildb-desktop",
            ".local/share/aildb/aildb-installer",
            ".local/share/aildb/installed.json",
            ".local/share/applications",
            ".local/share/applications/aildb-desktop.desktop",
            ".local/share/icons",
            ".local/share/icons/hicolor",
            ".local/share/icons/hicolor/scalable",
            ".local/share/icons/hicolor/scalable/apps",
            ".local/share/icons/hicolor/scalable/apps/aildb-desktop.svg",
            ".profile",
        ]
    );
    let files = home.join(".local/share/aildb");
    assert_eq!(
        fs::read_link(home.join(".local/bin/aildb")).unwrap(),
        files.join("aildb")
    );
    // the command is run by its link
    // a file that was just written is refused while a process that
    // another test started at that moment has it open
    let ran = loop {
        match std::process::Command::new(home.join(".local/bin/aildb")).output() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {}
            done => break done.unwrap(),
        }
    };
    assert_eq!(
        ran.stdout,
        format!("{}\n{}\n", common::PROCESSOR, common::CARD).as_bytes()
    );
    assert_eq!(
        fs::read(files.join("aildb-installer")).unwrap(),
        b"the installer"
    );
    let entry =
        fs::read_to_string(home.join(".local/share/applications/aildb-desktop.desktop")).unwrap();
    assert!(entry.contains(&format!(
        "\nExec=\"{}\"\n",
        files.join("aildb-desktop").display()
    )));
    assert!(entry.contains(&format!(
        "\nExec=\"{}\" --uninstall\n",
        files.join("aildb-installer").display()
    )));
    // the entry is named as the window names itself, so that a shell
    // shows the window with the icon of the entry
    assert!(entry.contains("\nIcon=aildb-desktop\n"));
    assert!(entry.contains("\nStartupWMClass=aildb-desktop\n"));
    // the profile was not needed
    assert_eq!(
        fs::read_to_string(home.join(".profile")).unwrap(),
        "theirs\n"
    );
    // the manifest on the disk is the one that was returned
    assert_eq!(
        Manifest::load(&files.join(Manifest::NAME)).unwrap(),
        done.manifest
    );
    assert_eq!(
        (
            done.manifest.version.as_str(),
            done.manifest.variant.as_str()
        ),
        (aildb_installer::VERSION, "cpu")
    );

    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&home), before);
    match install::uninstall(&h.env(), None) {
        Err(Error::Invalid(text)) => {
            assert!(text.starts_with("nothing is installed in "), "{text}")
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_home_that_has_nothing() {
    let h = Home::new();
    let home = h.home();
    // the directory of the commands is not looked in by the shell
    let env = Env::of(&[
        ("HOME", home.to_str().unwrap()),
        ("PATH", "/usr/bin"),
        ("SHELL", "/usr/bin/zsh"),
    ]);
    let done = install::install(&env, &h.asked(&payload(), ALL), &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(done.notes[0].contains(".zprofile"), "{:?}", done.notes);
    assert_eq!(
        fs::read_to_string(home.join(".zprofile")).unwrap(),
        "export PATH=\"$HOME/.local/bin:$PATH\" # added by aildb-installer\n"
    );
    assert!(install::uninstall(&env, None).unwrap().is_empty());
    assert_eq!(tree(&home), []);
}

#[test]
fn only_the_files() {
    let h = Home::new();
    let none = Wanted {
        path: false,
        shortcut: false,
        replace: false,
    };
    let mut asked = h.asked(&payload(), none);
    asked.dir = Some(h.top.path().join("elsewhere/aildb"));
    asked.uninstaller = None;
    // no variable is needed for a directory that is named
    let env = Env::default();
    let done = install::install(&env, &asked, &mut |_| {}).unwrap();
    assert_eq!(done.places.files, h.top.path().join("elsewhere/aildb"));
    assert_eq!(tree(&h.home()), []);
    assert_eq!(
        names(&h.top.path().join("elsewhere")),
        [
            "aildb",
            "aildb/BUILD",
            "aildb/LICENSE",
            "aildb/NOTICE",
            "aildb/THIRD-PARTY",
            "aildb/aildb",
            "aildb/aildb-desktop",
            "aildb/installed.json"
        ]
    );
    assert!(
        install::uninstall(&env, asked.dir.as_deref())
            .unwrap()
            .is_empty()
    );
    assert!(!h.top.path().join("elsewhere").exists());
}

#[test]
fn a_command_of_that_name_is_there() {
    let h = Home::new();
    let home = h.home();
    let bin = home.join(".local/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("aildb"), b"another aildb").unwrap();
    let before = tree(&home);

    // it is left, and the installation says so
    let done = install::install(&h.env(), &h.asked(&payload(), ALL), &mut |_| {}).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(done.notes[0].contains("is another program and was left"));
    assert_eq!(fs::read(bin.join("aildb")).unwrap(), b"another aildb");
    assert!(bin.join("aildb-desktop").is_symlink());

    // asked to, a second installation gives it another name
    let replace = Wanted {
        replace: true,
        ..ALL
    };
    let done = install::install(&h.env(), &h.asked(&payload(), replace), &mut |_| {}).unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert!(bin.join("aildb").is_symlink());
    assert_eq!(
        fs::read(bin.join("aildb.before-aildb-installer")).unwrap(),
        b"another aildb"
    );

    // and it has its name again when the installation is gone
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&home), before);
}

#[test]
fn an_installation_over_another() {
    let h = Home::new();
    let home = h.home();
    let old = archive(&[
        program("aildb-desktop", b"old"),
        program("aildb", b"old"),
        file("OLD", b"only the old one has it"),
    ]);
    install::install(&h.env(), &h.asked(&old, ALL), &mut |_| {}).unwrap();
    let files = home.join(".local/share/aildb");
    // a file of the user in that directory
    fs::write(files.join("mine"), b"mine").unwrap();

    let mut said = Vec::new();
    let mut asked = h.asked(&payload(), ALL);
    asked.variant = "vulkan".to_string();
    let done = install::install(&h.env(), &asked, &mut |s| common::part(&mut said, s)).unwrap();
    assert!(said.contains(&"Removing the installation that was there".to_string()));
    assert_eq!(done.manifest.variant, "vulkan");
    assert!(!files.join("OLD").exists());
    assert_eq!(
        fs::read(files.join("aildb")).unwrap(),
        common::aildb(&[common::PROCESSOR, common::CARD])
    );
    assert_eq!(fs::read(files.join("mine")).unwrap(), b"mine");

    // the directory stays for the file of the user, and nothing else
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(
        names(&home),
        [
            ".local",
            ".local/share",
            ".local/share/aildb",
            ".local/share/aildb/mine"
        ]
    );
}

#[test]
fn a_payload_that_cannot_be_installed() {
    let h = Home::new();
    let home = h.home();
    install::install(&h.env(), &h.asked(&payload(), ALL), &mut |_| {}).unwrap();
    let before = tree(&home);

    // one without an executable, and one that is no archive: the
    // installation that is there stays as it is
    let half = archive(&[program("aildb", b"x")]);
    for (bytes, said) in [
        (half, "the payload has no aildb-desktop"),
        (b"no archive".to_vec(), "the payload is not valid"),
    ] {
        match install::install(&h.env(), &h.asked(&bytes, ALL), &mut |_| {}) {
            Err(Error::Invalid(text)) => assert!(text.contains(said), "{text}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(tree(&home), before);
    }
}

#[test]
fn an_installation_that_fails_takes_itself_away() {
    let h = Home::new();
    let home = h.home();
    // where the applications go is a file, so the shortcut cannot be
    // written, after everything else was
    fs::create_dir_all(home.join(".local/share")).unwrap();
    fs::write(home.join(".local/share/applications"), b"in the way").unwrap();
    let before = tree(&home);
    match install::install(&h.env(), &h.asked(&payload(), ALL), &mut |_| {}) {
        Err(Error::Io(text, _)) => assert!(text.starts_with("cannot "), "{text}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(tree(&home), before);
}

/// A file that is in the directory already, under a name the
/// installation writes, is someone else's: nothing is written, and
/// it is as it was.
#[test]
fn a_file_of_someone_else_is_not_written_over() {
    for name in ["BUILD", "aildb", "THIRD-PARTY", "installed.json"] {
        let h = Home::new();
        let dir = h.top.path().join("mine");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(name), b"of a person").unwrap();
        fs::write(dir.join("other"), b"another").unwrap();
        let mut asked = h.asked(&payload(), ALL);
        asked.dir = Some(dir.clone());
        let before = tree(h.top.path());
        match install::install(&h.env(), &asked, &mut |_| {}) {
            // a file of the name of the manifest that is none is
            // said to be none
            Err(Error::Invalid(text)) if name == Manifest::NAME => {
                assert!(text.ends_with("is no manifest"), "{text}")
            }
            Err(Error::Invalid(text)) => {
                assert!(
                    text.contains("is no file of an installation of aildb"),
                    "{text}"
                );
                assert!(text.contains(name), "{text}");
            }
            other => panic!("{other:?} for {name}"),
        }
        assert_eq!(tree(h.top.path()), before, "{name}");
        assert_eq!(fs::read(dir.join(name)).unwrap(), b"of a person");
    }
    // a directory that has other names in it is installed into, and
    // the removal leaves them
    let h = Home::new();
    let dir = h.top.path().join("mine");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("other"), b"another").unwrap();
    let mut asked = h.asked(&payload(), ALL);
    asked.dir = Some(dir.clone());
    install::install(&h.env(), &asked, &mut |_| {}).unwrap();
    assert!(install::uninstall(&h.env(), Some(&dir)).unwrap().is_empty());
    assert_eq!(fs::read(dir.join("other")).unwrap(), b"another");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
}

/// An installation over another that fails, as late as where the
/// commands are made found, leaves the other as it was: its
/// executables, its manifest and its links.
#[test]
fn an_installation_over_another_that_fails_leaves_the_other() {
    let h = Home::new();
    let home = h.home();
    let old = archive(&[
        program("aildb-desktop", b"old"),
        program("aildb", b"old"),
        file("OLD", b"only the old one has it"),
    ]);
    install::install(&h.env(), &h.asked(&old, ALL), &mut |_| {}).unwrap();
    // the directory of the links is no longer among those of the
    // commands, and the profile that would get a line is no text
    fs::write(home.join(".profile"), [0xff, 0xfe, b'\n']).unwrap();
    let env = Env::of(&[
        ("HOME", home.to_str().unwrap()),
        ("PATH", "/usr/bin"),
        ("SHELL", "/bin/bash"),
    ]);
    let before = tree(&home);
    let mut asked = h.asked(&payload(), ALL);
    asked.variant = "vulkan".to_string();
    match install::install(&env, &asked, &mut |_| {}) {
        Err(Error::Io(text, _)) => assert!(text.contains(".profile"), "{text}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(tree(&home), before);
    let files = home.join(".local/share/aildb");
    assert_eq!(fs::read(files.join("aildb")).unwrap(), b"old");
    assert_eq!(
        Manifest::load(&files.join(Manifest::NAME)).unwrap().variant,
        "cpu"
    );
    // and it is still taken away whole
    fs::remove_file(home.join(".profile")).unwrap();
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&home), []);
}

/// A program that an installation moved out of the way of its link
/// has its name again when the installation is gone, also after an
/// installation over that one, which keeps the link.
#[test]
fn a_command_that_was_moved_is_put_back_after_an_installation_over_it() {
    let h = Home::new();
    let home = h.home();
    let bin = home.join(".local/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("aildb"), b"another aildb").unwrap();
    let before = tree(&home);
    let replace = Wanted {
        replace: true,
        ..ALL
    };
    install::install(&h.env(), &h.asked(&payload(), replace), &mut |_| {}).unwrap();
    let files = home.join(".local/share/aildb");
    let moved = Entry::Moved {
        from: bin.join("aildb"),
        to: bin.join("aildb.before-aildb-installer"),
    };
    for wanted in [ALL, replace] {
        install::install(&h.env(), &h.asked(&payload(), wanted), &mut |_| {}).unwrap();
        let kept = Manifest::load(&files.join(Manifest::NAME)).unwrap();
        let at = |entry: &Entry| kept.entries.iter().position(|e| e == entry);
        // before the link, so that it is undone after it
        assert!(at(&moved).is_some());
        assert!(at(&moved) < at(&Entry::Link(bin.join("aildb"))));
    }
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&home), before);

    // and an installation over it that leaves the commands alone
    // puts the program back itself
    install::install(&h.env(), &h.asked(&payload(), replace), &mut |_| {}).unwrap();
    let alone = Wanted { path: false, ..ALL };
    install::install(&h.env(), &h.asked(&payload(), alone), &mut |_| {}).unwrap();
    assert_eq!(fs::read(bin.join("aildb")).unwrap(), b"another aildb");
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&home), before);
}

/// A link to the executable that someone made is theirs: it stays
/// when the installation is gone. So does a file that has the name
/// a program in the way would be given.
#[test]
fn a_link_that_someone_made_is_theirs() {
    let h = Home::new();
    let home = h.home();
    let bin = home.join(".local/bin");
    let files = home.join(".local/share/aildb");
    fs::create_dir_all(&bin).unwrap();
    std::os::unix::fs::symlink(files.join("aildb"), bin.join("aildb")).unwrap();
    fs::write(bin.join("aildb-desktop"), b"another program").unwrap();
    fs::write(
        bin.join("aildb-desktop.before-aildb-installer"),
        b"of a person",
    )
    .unwrap();
    let before = tree(&home);
    let replace = Wanted {
        replace: true,
        ..ALL
    };
    for _ in 0..2 {
        let done = install::install(&h.env(), &h.asked(&payload(), replace), &mut |_| {}).unwrap();
        assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
        assert!(done.notes[0].contains("is there too"), "{:?}", done.notes);
        assert!(
            !done
                .manifest
                .entries
                .contains(&Entry::Link(bin.join("aildb")))
        );
    }
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&home), before);
}

/// What is in the directory under a name of the kind the installer
/// takes for a moment, for its manifest or for the files it writes
/// over, is someone else's: it is there, as it was, after an
/// installation, one over it and the removal.
#[test]
fn the_names_the_installer_takes_for_a_moment() {
    let h = Home::new();
    let home = h.home();
    let files = home.join(".local/share/aildb");
    fs::create_dir_all(&files).unwrap();
    let own = std::process::id();
    fs::write(files.join("installed.json.tmp"), b"of a person").unwrap();
    fs::write(files.join(format!("installed.json.{own}-0.tmp")), b"x").unwrap();
    for name in [format!(".replaced-{own}"), format!(".replaced-{own}-0")] {
        fs::create_dir(files.join(&name)).unwrap();
        fs::write(files.join(&name).join("0"), b"of a person").unwrap();
    }
    let theirs = tree(&files);
    install::install(&h.env(), &h.asked(&payload(), ALL), &mut |_| {}).unwrap();
    let mut asked = h.asked(&payload(), ALL);
    asked.variant = "vulkan".to_string();
    install::install(&h.env(), &asked, &mut |_| {}).unwrap();
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&files), theirs);
}

/// An installation over another that is ended while it writes, as a
/// process that is killed is, leaves the manifest of the other as it
/// was; the next start puts the other back, and then installs or
/// removes.
#[test]
fn an_installation_over_another_that_is_ended() {
    for at_part in [
        "Writing the files",
        "Making the commands and the shortcut",
        "Removing the installation that was there",
    ] {
        let h = Home::new();
        let home = h.home();
        let old = archive(&[
            program("aildb-desktop", b"old"),
            program("aildb", b"old"),
            file("OLD", b"only the old one has it"),
        ]);
        install::install(&h.env(), &h.asked(&old, ALL), &mut |_| {}).unwrap();
        let before = tree(&home);
        let files = home.join(".local/share/aildb");
        let manifest = fs::read(files.join(Manifest::NAME)).unwrap();

        let mut asked = h.asked(&payload(), ALL);
        asked.variant = "vulkan".to_string();
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            install::install(&h.env(), &asked, &mut |said| {
                if said == Said::Part(at_part) {
                    // nothing runs after it but what drops the values
                    std::panic::resume_unwind(Box::new(()));
                }
            })
        }));
        assert!(ended.is_err());
        assert_eq!(fs::read(files.join(Manifest::NAME)).unwrap(), manifest);
        assert_ne!(tree(&home), before, "{at_part}");

        // the removal first puts the old one back, and then takes
        // it away whole
        let (found, left) = Manifest::open(&files.join(Manifest::NAME)).unwrap();
        assert!(left.is_empty(), "{left:?}");
        assert_eq!(found.variant, "cpu");
        assert_eq!(tree(&home), before, "{at_part}");

        // ended again, and installed over: the new one is whole
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            install::install(&h.env(), &asked, &mut |said| {
                if said == Said::Part(at_part) {
                    std::panic::resume_unwind(Box::new(()));
                }
            })
        }));
        assert!(ended.is_err());
        let done = install::install(&h.env(), &asked, &mut |_| {}).unwrap();
        assert_eq!(done.notes, Vec::<String>::new());
        assert_eq!(done.manifest.variant, "vulkan");
        assert!(!files.join("OLD").exists());
        assert_eq!(
            fs::read(files.join("aildb")).unwrap(),
            common::aildb(&[common::PROCESSOR, common::CARD])
        );

        // and ended a third time, and removed
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            install::install(&h.env(), &h.asked(&old, ALL), &mut |said| {
                if said == Said::Part(at_part) {
                    std::panic::resume_unwind(Box::new(()));
                }
            })
        }));
        assert!(ended.is_err());
        assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
        assert_eq!(tree(&home), [], "{at_part}");
    }

    // a first installation that is ended is one that the next is
    // written over, and that is removed
    let h = Home::new();
    let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        install::install(&h.env(), &h.asked(&payload(), ALL), &mut |said| {
            if said == Said::Part("Making the commands and the shortcut") {
                std::panic::resume_unwind(Box::new(()));
            }
        })
    }));
    assert!(ended.is_err());
    install::install(&h.env(), &h.asked(&payload(), ALL), &mut |_| {}).unwrap();
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&h.home()), []);
}

/// One installer at a time in a directory: while one is at work,
/// another neither undoes it nor takes the installation away.
#[test]
fn an_installer_that_is_at_work_is_left_to_it() {
    let h = Home::new();
    let home = h.home();
    let old = archive(&[
        program("aildb-desktop", b"old"),
        program("aildb", b"old"),
        file("OLD", b"only the old one has it"),
    ]);
    install::install(&h.env(), &h.asked(&old, ALL), &mut |_| {}).unwrap();
    let files = home.join(".local/share/aildb");
    let lock = aildb_installer::system::lock_path(&files).unwrap();
    assert_eq!(lock, home.join(".local/share/.aildb.lock"));
    assert!(!lock.exists());

    // an installation over it that waits once its executables are
    // written, while a removal and another installation are tried
    let (at_work, waits) = std::sync::mpsc::channel::<()>();
    let (go_on, goes_on) = std::sync::mpsc::channel::<()>();
    let (env, asked) = (h.env(), h.asked(&payload(), ALL));
    let over = std::thread::spawn(move || {
        install::install(&env, &asked, &mut |said| {
            if said == Said::Part("Making the commands and the shortcut") {
                at_work.send(()).unwrap();
                goes_on.recv().unwrap();
            }
        })
    });
    waits.recv().unwrap();
    assert!(lock.is_file());
    let during = tree(&home);
    for _ in 0..2 {
        match install::uninstall(&h.env(), None) {
            Err(Error::Busy(text)) => assert!(text.contains("another installer"), "{text}"),
            other => panic!("{other:?}"),
        }
        match install::install(&h.env(), &h.asked(&old, ALL), &mut |_| {}) {
            Err(Error::Busy(_)) => {}
            other => panic!("{:?}", other.map(|done| done.notes)),
        }
        assert_eq!(tree(&home), during);
    }
    go_on.send(()).unwrap();
    let done = over.join().unwrap().unwrap();
    assert_eq!(done.notes, Vec::<String>::new());
    assert!(!lock.exists());

    // what the manifest lists is there
    let manifest = Manifest::load(&files.join(Manifest::NAME)).unwrap();
    for entry in &manifest.entries {
        if let Entry::File(path) = entry {
            assert!(path.is_file(), "{}", path.display());
        }
    }
    assert!(!files.join("OLD").exists());
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&home), []);

    // the file of a lock that an installer left when it was ended
    // is no one's lock
    fs::create_dir_all(lock.parent().unwrap()).unwrap();
    let bare = tree(&home);
    fs::write(&lock, aildb_installer::system::LOCK).unwrap();
    install::install(&h.env(), &h.asked(&payload(), ALL), &mut |_| {}).unwrap();
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&home), bare);

    // anything else of that name is someone else's: nothing is
    // written, and it stays as it is. A file, with or without
    // something in it, a directory, and a link, which is not
    // followed, to a file or to nothing
    let refused = |what: &str| {
        let with = tree(&home);
        match install::install(&h.env(), &h.asked(&payload(), ALL), &mut |_| {}) {
            Err(Error::Invalid(text)) => {
                assert!(text.contains("is no file of an installation"), "{text}")
            }
            other => panic!("{what}: {:?}", other.map(|done| done.notes)),
        }
        match install::uninstall(&h.env(), None) {
            Err(Error::Invalid(text)) => {
                assert!(text.contains("is no file of an installation"), "{text}")
            }
            other => panic!("{what}: {other:?}"),
        }
        assert_eq!(tree(&home), with, "{what}");
        assert!(!files.exists(), "{what}");
    };
    fs::write(&lock, b"of a person").unwrap();
    refused("a file");
    fs::write(&lock, b"").unwrap();
    refused("an empty file");
    fs::remove_file(&lock).unwrap();
    fs::create_dir(&lock).unwrap();
    refused("a directory");
    fs::remove_dir(&lock).unwrap();
    std::os::unix::fs::symlink(home.join("nothing"), &lock).unwrap();
    refused("a link to nothing");
    assert!(!home.join("nothing").exists());
    fs::write(home.join("nothing"), aildb_installer::system::LOCK).unwrap();
    refused("a link to the file of a lock");
}

/// A directory has one lock and one manifest, by whatever name it is
/// given: a link to it is the directory.
#[test]
fn a_directory_that_is_named_by_a_link() {
    let h = Home::new();
    let home = h.home();
    let real = home.join("real/aildb");
    fs::create_dir_all(home.join("real")).unwrap();
    std::os::unix::fs::symlink("real", home.join("alias")).unwrap();
    let alias = home.join("alias/aildb");
    let none = Wanted {
        path: false,
        shortcut: false,
        replace: false,
    };
    let old = archive(&[program("aildb-desktop", b"old"), program("aildb", b"old")]);
    let mut first = h.asked(&old, none);
    first.dir = Some(alias.clone());
    let done = install::install(&h.env(), &first, &mut |_| {}).unwrap();
    // what is written and listed is the directory itself
    assert_eq!(done.places.files, real);
    assert!(
        done.manifest
            .entries
            .contains(&Entry::File(real.join("aildb")))
    );

    // an installation over it by one name, held while a removal is
    // tried by each
    let (at_work, waits) = std::sync::mpsc::channel::<()>();
    let (go_on, goes_on) = std::sync::mpsc::channel::<()>();
    let env = h.env();
    let mut over = h.asked(&payload(), none);
    over.dir = Some(real.clone());
    let over = std::thread::spawn(move || {
        install::install(&env, &over, &mut |said| {
            if said == Said::Part("Making the commands and the shortcut") {
                at_work.send(()).unwrap();
                goes_on.recv().unwrap();
            }
        })
    });
    waits.recv().unwrap();
    let during = tree(&home);
    for dir in [&alias, &real] {
        match install::uninstall(&h.env(), Some(dir)) {
            Err(Error::Busy(_)) => {}
            other => panic!("{}: {other:?}", dir.display()),
        }
    }
    assert_eq!(tree(&home), during);
    go_on.send(()).unwrap();
    over.join().unwrap().unwrap();
    let manifest = Manifest::load(&real.join(Manifest::NAME)).unwrap();
    for entry in &manifest.entries {
        if let Entry::File(path) = entry {
            assert!(path.is_file(), "{}", path.display());
        }
    }

    // installed over by the other name, and removed by it
    let mut again = h.asked(&old, none);
    again.dir = Some(alias.clone());
    install::install(&h.env(), &again, &mut |_| {}).unwrap();
    assert_eq!(fs::read(real.join("aildb")).unwrap(), b"old");
    assert!(
        install::uninstall(&h.env(), Some(&alias))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        tree(&home),
        [
            (PathBuf::from("alias"), "-> real".to_string()),
            (PathBuf::from("real"), "/".to_string())
        ]
    );
}

/// An installation that was made through a link before a directory
/// was known by one name listed its files, and made its links, by
/// the name it was given: it is installed over, by either name, as
/// any other.
#[test]
fn an_installation_that_was_listed_by_the_name_of_a_link() {
    for by_the_link in [true, false] {
        let h = Home::new();
        let home = h.home();
        let real = home.join("real/aildb");
        fs::create_dir_all(home.join("real")).unwrap();
        std::os::unix::fs::symlink("real", home.join("alias")).unwrap();
        let alias = home.join("alias/aildb");
        let old = archive(&[
            program("aildb-desktop", b"old"),
            program("aildb", b"old"),
            file("OLD", b"only the old one has it"),
        ]);
        let mut first = h.asked(&old, ALL);
        first.dir = Some(real.clone());
        install::install(&h.env(), &first, &mut |_| {}).unwrap();
        // as it was written then: the manifest, the desktop entry
        // and the links all have the name of the link
        let (was, is) = (real.to_str().unwrap(), alias.to_str().unwrap());
        for (path, _) in tree(&home) {
            let path = home.join(path);
            let kind = fs::symlink_metadata(&path).unwrap();
            if kind.is_symlink() {
                let to = fs::read_link(&path).unwrap();
                if let Some(to) = to.to_str().filter(|to| to.starts_with(was)) {
                    fs::remove_file(&path).unwrap();
                    std::os::unix::fs::symlink(to.replace(was, is), &path).unwrap();
                }
            } else if kind.is_file()
                && let Ok(text) = fs::read_to_string(&path)
                && text.contains(was)
            {
                fs::write(&path, text.replace(was, is)).unwrap();
            }
        }
        let listed = Manifest::load(&real.join(Manifest::NAME)).unwrap();
        assert!(listed.entries.contains(&Entry::File(alias.join("aildb"))));
        assert_eq!(
            fs::read_link(home.join(".local/bin/aildb")).unwrap(),
            alias.join("aildb")
        );

        let mut next = h.asked(&payload(), ALL);
        next.dir = Some(if by_the_link {
            alias.clone()
        } else {
            real.clone()
        });
        let done = install::install(&h.env(), &next, &mut |_| {}).unwrap();
        assert_eq!(done.notes, Vec::<String>::new());
        assert!(!real.join("OLD").exists());
        assert!(
            done.manifest
                .entries
                .contains(&Entry::File(real.join("aildb")))
        );
        assert_eq!(
            fs::read_link(home.join(".local/bin/aildb")).unwrap(),
            real.join("aildb")
        );
        assert!(
            install::uninstall(&h.env(), next.dir.as_deref())
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            tree(&home),
            [
                (PathBuf::from("alias"), "-> real".to_string()),
                (PathBuf::from("real"), "/".to_string())
            ]
        );
    }
}

/// The name by which a manifest lists its directory may lead
/// elsewhere by now: what is removed, and what is written over, is
/// what is in the directory of the manifest.
#[test]
fn a_manifest_whose_link_leads_elsewhere_by_now() {
    for removed in [true, false] {
        let h = Home::new();
        let home = h.home();
        let real = home.join("real/aildb");
        fs::create_dir_all(home.join("real")).unwrap();
        let alias = home.join("alias/aildb");
        let old = archive(&[
            program("aildb-desktop", b"old"),
            program("aildb", b"old"),
            file("OLD", b"only the old one has it"),
        ]);
        let none = Wanted {
            path: false,
            shortcut: false,
            replace: false,
        };
        let mut first = h.asked(&old, none);
        first.dir = Some(real.clone());
        install::install(&h.env(), &first, &mut |_| {}).unwrap();
        // listed by the name of a link, as an installer of before
        // listed it, and the link leads to another directory now
        let at = real.join(Manifest::NAME);
        let text = fs::read_to_string(&at).unwrap();
        let (was, is) = (real.to_str().unwrap(), alias.to_str().unwrap());
        fs::write(&at, text.replace(was, is)).unwrap();
        let other = home.join("other/aildb");
        fs::create_dir_all(&other).unwrap();
        for name in ["aildb", "aildb-desktop", "OLD", Manifest::NAME] {
            fs::write(other.join(name), b"of a person").unwrap();
        }
        std::os::unix::fs::symlink("other", home.join("alias")).unwrap();
        let of_a_person = tree(&home.join("other"));

        if removed {
            assert!(
                install::uninstall(&h.env(), Some(&real))
                    .unwrap()
                    .is_empty()
            );
            assert_eq!(tree(&home.join("real")), []);
        } else {
            let mut next = h.asked(&payload(), none);
            next.dir = Some(real.clone());
            let done = install::install(&h.env(), &next, &mut |_| {}).unwrap();
            assert_eq!(done.notes, Vec::<String>::new());
            assert!(!real.join("OLD").exists());
            assert!(
                install::uninstall(&h.env(), Some(&real))
                    .unwrap()
                    .is_empty()
            );
            assert_eq!(tree(&home.join("real")), []);
        }
        assert_eq!(tree(&home.join("other")), of_a_person);
    }
}

/// What the removal takes away once its lock is gone is the
/// directories the lock was in, and no directory that a link in the
/// installation leads to.
#[test]
fn a_directory_that_a_link_in_the_installation_leads_to_stays() {
    let h = Home::new();
    let home = h.home();
    let files = home.join(".local/share/aildb");
    let with_more = archive(&[
        program("aildb-desktop", b"new"),
        program("aildb", b"new"),
        file("more/inner/text", b"of the payload"),
    ]);
    let done = install::install(&h.env(), &h.asked(&with_more, ALL), &mut |_| {}).unwrap();
    assert!(
        done.manifest
            .entries
            .contains(&Entry::Directory(files.join("more/inner")))
    );
    let other = home.join("other");
    fs::create_dir_all(other.join("inner")).unwrap();
    fs::rename(files.join("more"), home.join("moved")).unwrap();
    std::os::unix::fs::symlink(&other, files.join("more")).unwrap();

    let left = install::uninstall(&h.env(), None).unwrap();
    assert!(
        left.iter().any(|line| line.contains("leads elsewhere")),
        "{left:?}"
    );
    assert!(other.join("inner").is_dir());
    assert_eq!(
        fs::read(home.join("moved/inner/text")).unwrap(),
        b"of the payload"
    );
}

/// A lock that cannot be made leaves nothing, and is made the next
/// time.
#[test]
fn a_lock_that_cannot_be_made_is_made_later() {
    use std::os::unix::fs::PermissionsExt;
    let h = Home::new();
    let home = h.home();
    install::install(&h.env(), &h.asked(&payload(), ALL), &mut |_| {}).unwrap();
    let before = tree(&home);
    let share = home.join(".local/share");
    let mode = |mode: u32| fs::set_permissions(&share, fs::Permissions::from_mode(mode)).unwrap();
    // nothing can be made beside the directory of the installation
    mode(0o555);
    if fs::write(share.join("probe"), b"").is_ok() {
        // whoever runs this is refused nothing by the system
        fs::remove_file(share.join("probe")).unwrap();
        mode(0o755);
        return;
    }
    let again = install::install(&h.env(), &h.asked(&payload(), ALL), &mut |_| {});
    let removal = install::uninstall(&h.env(), None);
    mode(0o755);
    assert!(
        matches!(again, Err(Error::Io(..))),
        "{:?}",
        again.map(|d| d.notes)
    );
    assert!(matches!(removal, Err(Error::Io(..))), "{removal:?}");
    assert_eq!(tree(&home), before);

    install::install(&h.env(), &h.asked(&payload(), ALL), &mut |_| {}).unwrap();
    assert!(install::uninstall(&h.env(), None).unwrap().is_empty());
    assert_eq!(tree(&home), []);
}

/// The directories that are made for the lock of a directory are of
/// the installation, and go with it or with its failure.
#[test]
fn a_directory_whose_parents_are_made_for_its_lock() {
    let h = Home::new();
    let home = h.home();
    let mut asked = h.asked(&payload(), ALL);
    asked.wanted = Wanted {
        path: false,
        shortcut: false,
        replace: false,
    };
    asked.dir = Some(home.join("a/b/aildb"));
    install::install(&h.env(), &asked, &mut |_| {}).unwrap();
    assert!(home.join("a/b/aildb/aildb").is_file());
    assert!(!home.join("a/b/.aildb.lock").exists());
    assert!(
        install::uninstall(&h.env(), asked.dir.as_deref())
            .unwrap()
            .is_empty()
    );
    assert_eq!(tree(&home), []);

    // one that fails, and a removal of what is not there
    let mut fails = h.asked(b"no archive", ALL);
    fails.dir = asked.dir.clone();
    assert!(install::install(&h.env(), &fails, &mut |_| {}).is_err());
    assert_eq!(tree(&home), []);
    assert!(install::uninstall(&h.env(), asked.dir.as_deref()).is_err());
    assert_eq!(tree(&home), []);
}
