//! The entry point of the installer, which is all that prints and
//! ends the process.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use aildb::error::{Error, Result};
use aildb_desktop::settings::Settings;
use aildb_installer::detect;
use aildb_installer::fetch;
use aildb_installer::install::{self, Asked};
use aildb_installer::manifest::Manifest;
use aildb_installer::model::{self, Model};
use aildb_installer::payload::{self, Payload};
use aildb_installer::system::{Env, Wanted};

const USAGE: &str = "\
Usage: aildb-installer --silent [--variant NAME] [--payload FILE] [--dir DIRECTORY]
                       [--no-path] [--no-shortcut] [--replace] [--no-model | --model FILE]
       aildb-installer --uninstall --silent [--dir DIRECTORY]
       aildb-installer --detect
       aildb-installer --version";

#[derive(Default)]
struct Args {
    silent: bool,
    uninstall: bool,
    detect: bool,
    variant: Option<String>,
    payload: Option<PathBuf>,
    dir: Option<PathBuf>,
    no_path: bool,
    no_shortcut: bool,
    replace: bool,
    no_model: bool,
    model: Option<PathBuf>,
}

fn usage<T>() -> Result<T> {
    Err(Error::Usage(USAGE.to_string()))
}

fn parse(args: Vec<std::ffi::OsString>) -> Result<Args> {
    let mut parsed = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| Error::Usage(USAGE.to_string()));
        match arg.to_str().unwrap_or("") {
            "--silent" => parsed.silent = true,
            "--uninstall" => parsed.uninstall = true,
            "--detect" => parsed.detect = true,
            "--no-path" => parsed.no_path = true,
            "--no-shortcut" => parsed.no_shortcut = true,
            "--replace" => parsed.replace = true,
            "--no-model" => parsed.no_model = true,
            "--model" => parsed.model = Some(PathBuf::from(value()?)),
            "--variant" => match value()?.into_string() {
                Ok(name) => parsed.variant = Some(name),
                Err(_) => return usage(),
            },
            "--payload" => parsed.payload = Some(PathBuf::from(value()?)),
            "--dir" => parsed.dir = Some(PathBuf::from(value()?)),
            _ => return usage(),
        }
    }
    Ok(parsed)
}

/// The directory of an installation that is to be taken away: the one
/// that is named, the one this executable is in if it is the
/// uninstaller of one, and otherwise the one of the system.
fn installed(dir: Option<PathBuf>) -> Option<PathBuf> {
    dir.or_else(|| {
        let beside = std::env::current_exe().ok()?.parent()?.to_path_buf();
        beside.join(Manifest::NAME).is_file().then_some(beside)
    })
}

/// The payload of a variant: the one this executable carries, or
/// for CUDA the one of the release, which is fetched into the
/// directory of temporary files, after what a fetch before left.
fn payload_of(variant: &str) -> Result<Option<Payload>> {
    if let Some(payload) = Payload::of(variant) {
        return Ok(Some(payload));
    }
    let Some(remote) = payload::cuda().filter(|_| variant == "cuda") else {
        return Ok(None);
    };
    let to = std::env::temp_dir().join(format!("aildb-cuda-{}.tar.gz", remote.sha256));
    fetch::fetch(&remote, &to, &Default::default(), &mut |_, _| {})?;
    Ok(Some(Payload::File(to)))
}

fn run(args: Args) -> Result<()> {
    let env = Env::process();
    let mut out = std::io::stdout();
    let offered = payload::offered();
    if args.detect {
        let found = detect::look(&env, &offered, Payload::of("vulkan").as_ref())?;
        for card in &found.nvidia {
            let _ = writeln!(out, "nvidia: {card}");
        }
        for choice in found.choices() {
            let _ = writeln!(
                out,
                "{}: {}{}: {}",
                choice.variant,
                if choice.works {
                    "works"
                } else {
                    "does not work"
                },
                if choice.recommended { ", taken" } else { "" },
                choice.said
            );
        }
        return Ok(());
    }
    if !args.silent {
        return usage();
    }
    if args.uninstall {
        let left = install::uninstall(&env, installed(args.dir).as_deref())?;
        for line in left {
            let _ = writeln!(std::io::stderr(), "aildb-installer: {line}");
        }
        let _ = writeln!(out, "aildb is uninstalled");
        return Ok(());
    }
    let (variant, payload) = match (args.variant, args.payload) {
        (variant, Some(file)) => (
            variant.unwrap_or_else(|| install::PROCESSOR.to_string()),
            Payload::File(file),
        ),
        (Some(variant), None) => match payload_of(&variant)? {
            Some(payload) => (variant, payload),
            None => return Err(detect::unknown(&variant, &offered)),
        },
        (None, None) => {
            let found = detect::look(&env, &offered, Payload::of("vulkan").as_ref())?;
            let taken = match found.recommended() {
                Some(variant) => payload_of(&variant)?.map(|payload| (variant, payload)),
                None => None,
            };
            match taken {
                Some((variant, payload)) => (variant, payload),
                None => {
                    return Err(Error::Usage(
                        "this installer carries no payload: name one with --payload".to_string(),
                    ));
                }
            }
        }
    };
    let asked = Asked {
        variant,
        payload,
        dir: args.dir,
        wanted: Wanted {
            path: !args.no_path,
            shortcut: !args.no_shortcut,
            replace: args.replace,
        },
        uninstaller: std::env::current_exe().ok(),
        fallback: Payload::of(install::PROCESSOR),
        model: match (args.no_model, args.model) {
            (true, _) => None,
            (false, Some(file)) => Some(Model::File(file)),
            (false, None) => Some(Model::Fetch(model::remote())),
        },
        settings: Settings::default_path(),
        stop: Default::default(),
    };
    let done = install::install(&env, &asked, &mut |_| {})?;
    for line in &done.notes {
        let _ = writeln!(std::io::stderr(), "aildb-installer: {line}");
    }
    let _ = writeln!(
        out,
        "aildb {} ({}) is installed in {}",
        done.manifest.version,
        done.manifest.variant,
        done.places.files.display()
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match args.first().and_then(|a| a.to_str()) {
        Some("--version" | "-V") if args.len() == 1 => {
            let _ = writeln!(
                std::io::stdout(),
                "aildb-installer {}",
                aildb_installer::VERSION
            );
            return ExitCode::SUCCESS;
        }
        Some("--help" | "-h") if args.len() == 1 => {
            let _ = writeln!(std::io::stdout(), "{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    match parse(args).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let _ = match &e {
                Error::Usage(text) if text == USAGE => writeln!(std::io::stderr(), "{USAGE}"),
                e => writeln!(std::io::stderr(), "aildb-installer: {e}"),
            };
            ExitCode::from(e.status() as u8)
        }
    }
}
