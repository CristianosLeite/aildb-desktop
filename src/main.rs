//! The entry point of the executable: it opens the window. It takes
//! no command; the commands are those of `aildb`.

// started from the desktop, the executable is given no console
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io::Write;
use std::process::ExitCode;

const USAGE: &str = "Usage: aildb-desktop [--version]";

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let args: Vec<&str> = args.iter().map(|a| a.to_str().unwrap_or("")).collect();
    match args.as_slice() {
        [] => match aildb_desktop::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                let _ = writeln!(std::io::stderr(), "aildb-desktop: {e}");
                ExitCode::from(e.status() as u8)
            }
        },
        ["--version" | "-V"] => {
            // this program and the engine in it, a line each
            let [this, engine] = aildb_desktop::versions();
            let _ = writeln!(std::io::stdout(), "{this}\n{engine}");
            ExitCode::SUCCESS
        }
        ["--help" | "-h"] => {
            let _ = writeln!(std::io::stdout(), "{USAGE}");
            ExitCode::SUCCESS
        }
        _ => {
            let _ = writeln!(std::io::stderr(), "{USAGE}");
            ExitCode::from(aildb::status::USAGE as u8)
        }
    }
}
