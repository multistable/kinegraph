// SPDX-License-Identifier: Apache-2.0
//! What git says of the repository that holds the folder: the base that a change is judged against, the merge-base of `HEAD` with `origin/main`; and the files that the repository holds.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What a file of the folder held at the base.
pub(crate) struct AtBase {
    /// The base's commit.
    pub(crate) commit: String,
    /// The file's text, or none where the base did not hold it.
    pub(crate) text: Option<String>,
}

/// Returns what the file `name` of the folder `root` held at the base, or why git could not say.
pub(crate) fn at_base(root: &Path, name: &str) -> Result<AtBase, String> {
    let commit = git(root, &["merge-base", "HEAD", "origin/main"])?;
    let commit = commit.trim().to_owned();
    let path = format!("{commit}:./{name}");
    let held = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--verify", "--quiet", &path])
        .output()
        .map_err(|error| format!("git could not be run: {error}"))?;
    if !held.status.success() {
        return Ok(AtBase { commit, text: None });
    }
    let blob = String::from_utf8_lossy(&held.stdout).trim().to_owned();
    let text = git(root, &["cat-file", "blob", &blob])?;
    Ok(AtBase {
        commit,
        text: Some(text),
    })
}

/// Returns what git printed of `words`, run in `root`, or what it said where it failed.
fn git(root: &Path, words: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(words)
        .output()
        .map_err(|error| format!("git could not be run: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let said = String::from_utf8_lossy(&output.stderr);
        Err(format!("`git {}` failed: {}", words.join(" "), said.trim()))
    }
}

/// The repository that holds the folder: its root, and the files it holds.
pub(crate) struct Repository {
    /// Its root.
    pub(crate) top: PathBuf,
    /// Each file that it tracks, or that it would track and does not ignore, from its root.
    pub(crate) files: BTreeSet<String>,
}

/// Returns the repository that holds the folder `root`, or why git could not say.
pub(crate) fn repository(root: &Path) -> Result<Repository, String> {
    let top = PathBuf::from(git(root, &["rev-parse", "--show-toplevel"])?.trim_end_matches('\n'));
    let listed = git(
        &top,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?;
    let files = listed.split_terminator('\0').map(str::to_owned).collect();
    Ok(Repository { top, files })
}
