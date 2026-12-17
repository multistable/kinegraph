// SPDX-License-Identifier: Apache-2.0
//! The tools that the checks run and that no lock file holds: what `tools.toml` says of each, and where the checkout's own copy is.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::finding::Failure;

/// The file, from the repository's root.
pub(crate) const FILE: &str = "tools/xtask/tools.toml";

/// The folder that holds the tools, from the repository's root: each archive's files in a folder named by its SHA-256, and in `bin` a link to each program. So what stands under that name was checked, whatever another branch pins.
pub(crate) const FOLDER: &str = "target/tools";

/// The command that puts every tool in its place.
pub(crate) const INSTALL: &str = "run `cargo xtask doctor --install`";

/// The whole file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tools {
    /// Its rows.
    #[serde(default)]
    tool: Vec<Tool>,
}

/// A tool for one kind of machine.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tool {
    /// Its name, which is its program's too.
    pub(crate) name: String,
    /// The release.
    pub(crate) version: String,
    /// The kind of machine, such as `linux-x86_64`.
    machine: String,
    /// Where its archive is.
    pub(crate) url: String,
    /// The SHA-256 of the archive's bytes.
    pub(crate) sha256: String,
    /// The program in the archive.
    pub(crate) program: String,
}

impl Tool {
    /// Returns what the link in `bin` points at.
    pub(crate) fn target(&self) -> PathBuf {
        Path::new("..").join(&self.sha256).join(&self.program)
    }

    /// Returns what is wrong where the checkout does not hold the tool as it is pinned.
    pub(crate) fn absence(&self, root: &Path) -> Option<String> {
        let link = bin(root).join(&self.name);
        let held = link.read_link().is_ok_and(|at| at == self.target()) && link.is_file();
        let Self { name, version, .. } = self;
        (!held).then(|| format!("`{FOLDER}` does not hold `{name}` {version}, which `{FILE}` pins"))
    }
}

/// Returns the folder that holds a link to each program.
pub(crate) fn bin(root: &Path) -> PathBuf {
    root.join(FOLDER).join("bin")
}

/// Returns the tools for this machine.
pub(crate) fn tools(root: &Path) -> Result<Vec<Tool>, Failure> {
    let fails =
        |what: &str| Failure::new("xtask", &format!("`{FILE}`: {what}"), "correct the file");
    let text =
        std::fs::read_to_string(root.join(FILE)).map_err(|error| fails(&error.to_string()))?;
    let Tools { tool: all } = toml::from_str(&text).map_err(|error| fails(&error.to_string()))?;
    if let Some(Tool { url, version, .. }) =
        all.iter().find(|tool| !tool.url.contains(&tool.version))
    {
        return Err(fails(&format!("`{url}` is not of the version {version}")));
    }
    let machine = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    let (here, others): (Vec<Tool>, Vec<Tool>) =
        all.into_iter().partition(|tool| tool.machine == machine);
    let lacks = |other: &&Tool| !here.iter().any(|tool| tool.name == other.name);
    match others.iter().find(lacks) {
        Some(Tool { name, .. }) => Err(fails(&format!("`{name}` has no row for {machine}"))),
        None => Ok(here),
    }
}

/// Returns the `PATH` that the checks run with, where the pinned tools stand before any other, or the failure of the first that is not there.
pub(crate) fn path(root: &Path) -> Result<OsString, Failure> {
    for tool in tools(root)? {
        if let Some(absence) = tool.absence(root) {
            return Err(Failure::new(&tool.name, &absence, INSTALL));
        }
    }
    let others = std::env::var_os("PATH").unwrap_or_default();
    let all = std::iter::once(bin(root)).chain(std::env::split_paths(&others));
    std::env::join_paths(all).map_err(|error| {
        let fix = "move the checkout to a folder that `PATH` can name";
        Failure::new("xtask", &error.to_string(), fix)
    })
}
