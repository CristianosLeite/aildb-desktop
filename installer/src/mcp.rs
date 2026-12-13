//! The MCP server of aildb added to the clients that are on the
//! machine, Claude Code and Codex, each by its own command, so that
//! no file of a client is written here. The server is `aildb mcp -d
//! DIRECTORY`, of one directory: a client is given the installed
//! executable by its path. What was added is an entry of the
//! manifest, and is removed by the same command.

use std::path::{Path, PathBuf};
use std::process::Command;

use aildb::error::{Error, Result};

use crate::detect;
use crate::manifest::{Entry, Manifest};
use crate::system::{self, Env};

/// The name the server has in a client.
pub const NAME: &str = "aildb";

/// A client that an MCP server is added to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    /// Its name for a person.
    pub name: &'static str,
    /// Its command, as it was found.
    pub command: PathBuf,
}

impl Client {
    /// Whether the client has a server of the name already.
    fn has(&self) -> bool {
        detect::run(Command::new(&self.command).args(["mcp", "get", NAME]))
            .is_ok_and(|ran| ran.status.success())
    }

    /// What adds the server, after the command.
    fn add(&self, aildb: &Path, directory: &Path) -> Vec<std::ffi::OsString> {
        let mut args: Vec<std::ffi::OsString> = vec!["mcp".into(), "add".into()];
        if self.name == CLAUDE {
            // for the user, in every directory, and not for the one
            // the installer was started in
            args.extend(["--scope".into(), "user".into()]);
        }
        args.extend([NAME.into(), "--".into()]);
        args.extend([aildb.into(), "mcp".into(), "-d".into(), directory.into()]);
        args
    }

    /// What removes it again.
    fn remove(&self) -> Vec<String> {
        let mut args = vec!["mcp".to_string(), "remove".to_string()];
        if self.name == CLAUDE {
            args.extend(["--scope".to_string(), "user".to_string()]);
        }
        args.push(NAME.to_string());
        args
    }
}

const CLAUDE: &str = "Claude Code";
const CODEX: &str = "Codex";

/// The clients whose commands are among those of the user.
pub fn clients(env: &Env) -> Vec<Client> {
    [(CLAUDE, "claude"), (CODEX, "codex")]
        .into_iter()
        .filter_map(|(name, command)| {
            Some(Client {
                name,
                command: system::find(env, command)?,
            })
        })
        .collect()
}

/// The server of `directory` added to each client, with the `aildb`
/// of `files`. A client that has a server of the name is left as it
/// is, and one whose command fails is passed over: `notes` gets a
/// line for each, and for a directory that has no index yet.
pub fn add(
    clients: &[Client],
    files: &Path,
    directory: &Path,
    manifest: &mut Manifest,
    notes: &mut Vec<String>,
) -> Result<()> {
    let aildb = files.join(system::executable("aildb"));
    if !directory.is_dir() {
        return Err(Error::Usage(format!(
            "{} is no directory: the MCP server is of a directory that aildb indexed",
            directory.display()
        )));
    }
    if !directory.join(".aildb").is_file() {
        notes.push(format!(
            "{} has no index yet: the MCP server starts once the directory is indexed",
            directory.display()
        ));
    }
    for client in clients {
        if client.has() {
            notes.push(format!(
                "{} has a server named {NAME} already, which was left as it is",
                client.name
            ));
            continue;
        }
        let ran = detect::run(Command::new(&client.command).args(client.add(&aildb, directory)));
        match ran {
            Ok(ran) if ran.status.success() => {
                manifest.entries.push(Entry::Server {
                    command: client.command.clone(),
                    remove: client.remove(),
                });
            }
            Ok(ran) => {
                let said = String::from_utf8_lossy(&ran.stderr);
                notes.push(format!(
                    "{} did not take the MCP server: {}",
                    client.name,
                    said.lines().next().unwrap_or("its command failed").trim()
                ));
            }
            Err(e) => notes.push(format!("{} did not take the MCP server: {e}", client.name)),
        }
    }
    Ok(())
}
