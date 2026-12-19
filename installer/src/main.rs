//! The entry point of the installer, which is all that prints and
//! ends the process. Without an argument it opens the window.

// started from the desktop, the executable is given no console
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use aildb::error::{Error, Result};
use aildb_installer::cache;
use aildb_installer::detect;
use aildb_installer::install::{self, Asked, Said};
use aildb_installer::licences::{self, Agreed};
use aildb_installer::manifest::Manifest;
use aildb_installer::mcp;
use aildb_installer::model::{self, Model};
use aildb_installer::payload::{self, Payload};
use aildb_installer::system::{self, Env, Wanted};

const USAGE: &str = "\
Usage: aildb-installer [--uninstall] [--dir DIRECTORY]
       aildb-installer --silent --accept-licences [--variant NAME] [--payload FILE]
                       [--dir DIRECTORY] [--no-path] [--no-shortcut] [--replace]
                       [--no-model | --model FILE | --picture-model] [--speech-model]
                       [--mcp DIRECTORY] [--drop-old-models]
       aildb-installer --licences
       aildb-installer --uninstall --silent [--dir DIRECTORY]
       aildb-installer --detect
       aildb-installer --clean-cache [--dir DIRECTORY]
       aildb-installer --version";

#[derive(Default, PartialEq)]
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
    mcp: Option<PathBuf>,
    licences: bool,
    accept: bool,
    model: Option<PathBuf>,
    pictures: bool,
    speech: bool,
    drop_old_models: bool,
    clean_cache: bool,
}

fn usage<T>() -> Result<T> {
    Err(Error::Usage(USAGE.to_string()))
}

/// A path of the command line as it is from every directory: what
/// is kept of it, in the manifest, a link, the settings or a client,
/// is read when the working directory is another.
fn absolute(path: std::ffi::OsString) -> Result<PathBuf> {
    system::absolute(Path::new(&path))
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
            "--picture-model" => parsed.pictures = true,
            "--speech-model" => parsed.speech = true,
            "--drop-old-models" => parsed.drop_old_models = true,
            "--clean-cache" => parsed.clean_cache = true,
            "--licences" => parsed.licences = true,
            "--accept-licences" => parsed.accept = true,
            "--model" => parsed.model = Some(absolute(value()?)?),
            "--variant" => match value()?.into_string() {
                Ok(name) => parsed.variant = Some(name),
                Err(_) => return usage(),
            },
            "--payload" => parsed.payload = Some(absolute(value()?)?),
            "--dir" => parsed.dir = Some(absolute(value()?)?),
            "--mcp" => parsed.mcp = Some(absolute(value()?)?),
            _ => return usage(),
        }
    }
    // one model at the most: none, a file, or the one of pictures
    let models = [parsed.no_model, parsed.model.is_some(), parsed.pictures];
    if models.iter().filter(|named| **named).count() > 1 {
        return usage();
    }
    // a model of speech is kept with a model, and not without one
    if parsed.speech && parsed.no_model {
        return usage();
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
/// directory of the installer, after what a fetch before left
/// there, and is named with it so that it goes once it is installed.
fn payload_of(env: &Env, variant: &str) -> Result<Option<(Payload, Option<cache::Whole>)>> {
    if let Some(payload) = Payload::of(variant) {
        return Ok(Some((payload, None)));
    }
    let Some(remote) = payload::cuda().filter(|_| variant == "cuda") else {
        return Ok(None);
    };
    let fetched = cache::fetched(env, &remote, &Default::default(), &mut |_, _| {});
    if !matches!(fetched, Ok(Some(_)))
        && let Some((part, bytes)) = cache::kept(env, &remote)
    {
        // what the fetch left for the next time, and where
        let _ = writeln!(
            std::io::stderr(),
            "aildb-installer: {}",
            aildb_installer::fetch::kept_line(&part, bytes, None)
        );
    }
    match fetched? {
        Some(whole) => Ok(Some((Payload::File(whole.archive.clone()), Some(whole)))),
        // nothing stops it
        None => Err(Error::invalid(
            "the fetch of the variant of CUDA was stopped",
        )),
    }
}

/// The window, in an executable that has one.
#[cfg(feature = "window")]
fn window(env: Env, remove: bool, dir: Option<PathBuf>) -> Result<()> {
    use aildb_installer::wizard::{self, Setup};
    // the icon of the window, for as long as it is open
    let _shown = system::shown(&env);
    let setup = Setup {
        settings: system::settings(&env),
        env,
        payloads: payload::carried()
            .into_iter()
            .filter_map(|v| Some((v.to_string(), Payload::of(v)?)))
            .collect(),
        cuda: payload::cuda(),
        model: model::nomic(),
        card_model: model::qwen3(),
        picture_model: model::pictures(),
        speech_model: model::speech(),
        speech_card_model: model::speech_card(),
        uninstaller: std::env::current_exe().ok(),
        dir,
    };
    wizard::run(setup, remove)
}

#[cfg(not(feature = "window"))]
fn window(_: Env, _: bool, _: Option<PathBuf>) -> Result<()> {
    Err(Error::Usage(
        "this executable was built without its window: it installs with --silent".to_string(),
    ))
}

fn run(args: Args) -> Result<()> {
    let env = Env::process();
    let mut out = std::io::stdout();
    let offered = payload::offered();
    if args.detect {
        let found = detect::look(&env, &offered, Payload::of("vulkan").as_ref())?;
        for card in &found.nvidia {
            // the memory in MiB, as the driver says it
            let _ = writeln!(out, "nvidia: {}, {} MiB", card.name, card.memory >> 20);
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
    if args.clean_cache {
        // alone, or with the directory of an installation
        if args
            != (Args {
                clean_cache: true,
                dir: args.dir.clone(),
                ..Args::default()
            })
        {
            return usage();
        }
        let lines = install::clean(&env, installed(args.dir).as_deref())?;
        if lines.is_empty() {
            let _ = writeln!(out, "nothing of a fetch was there");
        }
        for line in lines {
            let _ = writeln!(out, "{line}");
        }
        return Ok(());
    }
    if !args.silent && !args.licences {
        // with no argument, or the removal alone, the window
        if args
            != (Args {
                uninstall: args.uninstall,
                dir: args.dir.clone(),
                ..Args::default()
            })
        {
            return usage();
        }
        // for the installation that started it, as the removal
        // without a window is
        return window(env, args.uninstall, installed(args.dir));
    }
    if args.licences {
        let _ = out.write_all(licences::all().as_bytes());
        return Ok(());
    }
    if args.uninstall {
        let left = install::uninstall(&env, installed(args.dir).as_deref())?;
        for line in left {
            let _ = writeln!(std::io::stderr(), "aildb-installer: {line}");
        }
        let _ = writeln!(out, "aildb is uninstalled");
        return Ok(());
    }
    if !args.accept {
        return Err(Error::Usage(
            "nothing is installed before the licences are agreed to: \
             --licences prints them and --accept-licences agrees to them"
                .to_string(),
        ));
    }
    let (variant, payload, fetched) = match (args.variant, args.payload) {
        (variant, Some(file)) => (
            variant.unwrap_or_else(|| install::PROCESSOR.to_string()),
            Payload::File(file),
            None,
        ),
        (Some(variant), None) => match payload_of(&env, &variant)? {
            Some((payload, fetched)) => (variant, payload, fetched),
            None => return Err(detect::unknown(&variant, &offered)),
        },
        (None, None) => {
            let found = detect::look(&env, &offered, Payload::of("vulkan").as_ref())?;
            let taken = match found.recommended() {
                Some(variant) => payload_of(&env, &variant)?.map(|payload| (variant, payload)),
                None => None,
            };
            match taken {
                Some((variant, (payload, fetched))) => (variant, payload, fetched),
                None => {
                    return Err(Error::Usage(
                        "this installer carries no payload: name one with --payload".to_string(),
                    ));
                }
            }
        }
    };
    let offered = match args.pictures {
        true => model::pictures(),
        false => model::offered(&variant),
    };
    let model = match (args.no_model, args.model) {
        (true, _) => None,
        (false, Some(file)) => Some(Model::File(file)),
        (false, None) => Some(Model::Fetch(offered)),
    };
    let speech = args.speech.then(|| model::speech_offered(&variant));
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
        model,
        processor_model: Some(Model::Fetch(model::nomic())),
        speech,
        processor_speech: args.speech.then(model::speech),
        settings: system::settings(&env),
        drop_old_models: args.drop_old_models,
        stop: Default::default(),
        agreed: Agreed::ALL,
        mcp: args.mcp.map(|directory| (directory, mcp::clients(&env))),
    };
    // what is fetched, and about how much, before any of it is: the
    // installation says it once it knows which model that is, after
    // the variant that was installed was asked for its devices
    let done = install::install(&env, &asked, &mut |said| match said {
        Said::Model { name, size } => {
            let _ = writeln!(out, "{}", model::fetched_line(&name, &size));
        }
        Said::There { name } => {
            let _ = writeln!(out, "{}", model::there_line(&name));
        }
        _ => {}
    })?;
    // installed: the payload that was fetched for it goes, while it
    // is the file that was fetched
    let left = fetched.map_or_else(Vec::new, |whole| cache::installed(&env, whole));
    for line in done.notes.iter().chain(&left) {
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
            let _ = writeln!(std::io::stdout(), "{USAGE}\n\n{}", model::help());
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
