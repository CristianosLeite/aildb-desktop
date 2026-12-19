//! The MCP server added to the clients of a machine and removed
//! again, with scripts in the place of the commands of the clients.
#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use aildb_installer::install::{Asked, Done, install, uninstall};
use aildb_installer::licences::Agreed;
use aildb_installer::manifest::{Entry, Manifest};
use aildb_installer::mcp;
use aildb_installer::payload::Payload;
use aildb_installer::system::{Env, Wanted};

use common::{CLIENT, payload};

struct Machine {
    top: tempfile::TempDir,
}

impl Machine {
    /// A machine with these clients, and a directory that has an
    /// index.
    fn with(clients: &[&str]) -> Machine {
        let top = tempfile::tempdir().unwrap();
        let machine = Machine { top };
        fs::create_dir_all(machine.bin()).unwrap();
        for client in clients {
            let at = machine.bin().join(client);
            fs::write(&at, CLIENT).unwrap();
            fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::create_dir_all(machine.indexed()).unwrap();
        fs::write(machine.indexed().join(".aildb"), b"an index").unwrap();
        fs::write(machine.top.path().join("p.tar.gz"), payload()).unwrap();
        machine
    }

    fn home(&self) -> PathBuf {
        self.top.path().join("home")
    }

    fn bin(&self) -> PathBuf {
        self.top.path().join("bin")
    }

    fn indexed(&self) -> PathBuf {
        self.top.path().join("work")
    }

    /// Only the directory of the scripts, so that no client of the
    /// machine of the test is found.
    fn env(&self) -> Env {
        Env::of(&[("HOME", self.home()), ("PATH", self.bin())])
    }

    fn install(&self, directory: Option<&Path>) -> Done {
        let env = self.env();
        let asked = Asked {
            variant: "cpu".to_string(),
            payload: Payload::File(self.top.path().join("p.tar.gz")),
            dir: None,
            wanted: Wanted {
                path: false,
                shortcut: false,
                replace: false,
            },
            uninstaller: None,
            fallback: None,
            model: None,
            processor_model: None,
            settings: None,
            speech: None,
            processor_speech: None,
            drop_old_models: false,
            stop: Default::default(),
            agreed: Agreed::ALL,
            mcp: directory.map(|d| (d.to_path_buf(), mcp::clients(&env))),
        };
        install(&env, &asked, &mut |_| {}).unwrap()
    }

    /// What a client was called with, a line for each call.
    fn calls(&self, client: &str) -> Vec<String> {
        fs::read_to_string(self.bin().join(format!("{client}.log")))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn state(&self, client: &str) -> String {
        fs::read_to_string(self.bin().join(format!("{client}.state")))
            .unwrap_or_default()
            .trim()
            .to_string()
    }
}

fn servers(manifest: &Manifest) -> usize {
    manifest
        .entries
        .iter()
        .filter(|e| matches!(e, Entry::Server { .. }))
        .count()
}

#[test]
fn the_clients_that_are_there_are_found() {
    let m = Machine::with(&["codex"]);
    let found = mcp::clients(&m.env());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "Codex");
    assert_eq!(found[0].command, m.bin().join("codex"));
    assert!(mcp::clients(&Machine::with(&[]).env()).is_empty());
}

#[test]
fn the_server_is_added_to_each_client_and_removed_with_the_installation() {
    let m = Machine::with(&["claude", "codex"]);
    let done = m.install(Some(&m.indexed()));
    assert!(done.notes.is_empty(), "{:?}", done.notes);
    let aildb = done.places.files.join("aildb");
    let work = m.indexed();
    assert_eq!(
        m.calls("claude"),
        [
            "mcp get aildb".to_string(),
            format!(
                "mcp add --scope user aildb -- {} mcp -d {}",
                aildb.display(),
                work.display()
            ),
        ]
    );
    assert_eq!(
        m.calls("codex"),
        [
            "mcp get aildb".to_string(),
            format!(
                "mcp add aildb -- {} mcp -d {}",
                aildb.display(),
                work.display()
            ),
        ]
    );
    // the manifest that is on the disk has both, and is read again
    let kept = Manifest::load(&done.places.files.join(Manifest::NAME)).unwrap();
    assert_eq!(servers(&kept), 2);

    let left = uninstall(&m.env(), None).unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(m.calls("claude")[2], "mcp remove --scope user aildb");
    assert_eq!(m.calls("codex")[2], "mcp remove aildb");
    assert_eq!(m.state("claude"), "removed");
    assert_eq!(m.state("codex"), "removed");
}

#[test]
fn a_server_of_the_name_that_a_client_has_is_left_as_it_is() {
    let m = Machine::with(&["claude"]);
    fs::write(m.bin().join("claude.state"), "added\n").unwrap();
    let done = m.install(Some(&m.indexed()));
    assert_eq!(m.calls("claude"), ["mcp get aildb"]);
    assert_eq!(servers(&done.manifest), 0);
    assert!(
        done.notes
            .iter()
            .any(|n| n.contains("Claude Code has a server named aildb already")),
        "{:?}",
        done.notes
    );
    // and it is not the installer's to remove
    uninstall(&m.env(), None).unwrap();
    assert_eq!(m.calls("claude"), ["mcp get aildb"]);
    assert_eq!(m.state("claude"), "added");
}

#[test]
fn a_client_that_fails_is_a_note_and_the_installation_stands() {
    let m = Machine::with(&[]);
    let at = m.bin().join("codex");
    fs::write(&at, "#!/bin/sh\necho 'no such thing' >&2\nexit 1\n").unwrap();
    fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).unwrap();
    let done = m.install(Some(&m.indexed()));
    assert_eq!(servers(&done.manifest), 0);
    assert_eq!(
        done.notes,
        ["Codex did not take the MCP server: no such thing"]
    );
    assert!(done.places.files.join("aildb").is_file());
}

#[test]
fn a_directory_without_an_index_is_said_and_one_that_is_none_adds_nothing() {
    let m = Machine::with(&["claude"]);
    let bare = m.top.path().join("bare");
    fs::create_dir_all(&bare).unwrap();
    let done = m.install(Some(&bare));
    assert_eq!(servers(&done.manifest), 1);
    assert!(
        done.notes.iter().any(|n| n.contains("has no index yet")),
        "{:?}",
        done.notes
    );
    uninstall(&m.env(), None).unwrap();

    let m = Machine::with(&["claude"]);
    let done = m.install(Some(&m.top.path().join("nothing")));
    assert_eq!(servers(&done.manifest), 0);
    assert!(m.calls("claude").is_empty());
    assert!(
        done.notes
            .iter()
            .any(|n| n.starts_with("the MCP server was not added:")),
        "{:?}",
        done.notes
    );
}

#[test]
fn an_installation_over_another_leaves_the_server_with_its_client() {
    let m = Machine::with(&["claude"]);
    m.install(Some(&m.indexed()));
    let done = m.install(None);
    assert_eq!(m.calls("claude").len(), 2, "{:?}", m.calls("claude"));
    assert_eq!(m.state("claude"), "added");
    assert_eq!(servers(&done.manifest), 1);
    // which the removal still takes away
    uninstall(&m.env(), None).unwrap();
    assert_eq!(m.state("claude"), "removed");
}

#[test]
fn a_client_that_is_gone_stops_no_removal() {
    let m = Machine::with(&["claude"]);
    let done = m.install(Some(&m.indexed()));
    fs::remove_file(m.bin().join("claude")).unwrap();
    let left = uninstall(&m.env(), None).unwrap();
    assert!(left.is_empty(), "{left:?}");
    assert!(!done.places.files.exists());
}
