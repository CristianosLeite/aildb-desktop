//! A system the installer does not know yet.

use std::path::Path;

use aildb::error::{Error, Result};

use super::{Env, Places, Wanted};
use crate::manifest::Manifest;

fn unknown<T>() -> Result<T> {
    Err(Error::Usage(format!(
        "the installer does not install on {} yet",
        std::env::consts::OS
    )))
}

pub fn places(_: &Env, _: Option<&Path>) -> Result<Places> {
    unknown()
}

pub fn in_the_way(_: &Env, _: &Places) -> Vec<std::path::PathBuf> {
    Vec::new()
}

pub fn integrate(
    _: &Env,
    _: &Places,
    _: Wanted,
    _: &mut Manifest,
    _: &mut Vec<String>,
) -> Result<()> {
    unknown()
}
