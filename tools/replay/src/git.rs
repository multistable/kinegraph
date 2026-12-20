// SPDX-License-Identifier: Apache-2.0
//! What git says of the repository that holds the folder: the base that a change is judged against, the merge-base of `HEAD` with `origin/main`; and the files that the repository holds.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::folder::Unjudged;

/// What a file of the folder held at the base.
pub(crate) struct AtBase {
    /// The base's commit.
    pub(crate) commit: String,
    /// The file's text, or none where the base did not hold it.
    pub(crate) text: Option<String>,
}

/// Returns what the file `name` of the folder `root` held at the base.
///
/// # Errors
///
/// Where git cannot say: it cannot be run, `HEAD` or `origin/main` is not known, or the two share no history.
pub(crate) fn at_base(root: &Path, name: &str) -> Result<AtBase, Unjudged> {
    let commit = git(
        root,
        &["merge-base", "HEAD", "origin/main"],
        "`HEAD` and `origin/main` share no history",
    )
    .map_err(Unjudged::Base)?;
    let commit = commit.trim().to_owned();
    let path = format!("{commit}:./{name}");
    let held = command(root)
        .args(["rev-parse", "--verify", "--quiet", &path])
        .output()
        .map_err(|error| Unjudged::Base(format!("git could not be run: {error}")))?;
    if !held.status.success() {
        return Ok(AtBase { commit, text: None });
    }
    let blob = String::from_utf8_lossy(&held.stdout).trim().to_owned();
    let text = git(root, &["cat-file", "blob", &blob], "it said nothing of why")
        .map_err(Unjudged::Base)?;
    Ok(AtBase {
        commit,
        text: Some(text),
    })
}

/// Returns git, to be run in the repository that holds `root`. It is handed none of `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_PREFIX` and `GIT_COMMON_DIR`, by which whoever runs the referee, such as a hook of git's own, names another repository, its index or its work tree; every other variable is handed on as it is.
fn command(root: &Path) -> Command {
    let mut git = Command::new("git");
    git.arg("-C").arg(root);
    for named in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_PREFIX",
        "GIT_COMMON_DIR",
    ] {
        git.env_remove(named);
    }
    git
}

/// Returns what git printed of `words`, run in `root`.
///
/// # Errors
///
/// Where git cannot be run, or fails: what it said, or `silent` where it said nothing.
fn git(root: &Path, words: &[&str], silent: &str) -> Result<String, String> {
    let output = command(root)
        .args(words)
        .output()
        .map_err(|error| format!("git could not be run: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let said = Some(said.trim())
        .filter(|said| !said.is_empty())
        .unwrap_or(silent);
    Err(format!("`git {}` failed: {said}", words.join(" ")))
}

/// The repository that holds the folder: its root, and the files it holds.
pub(crate) struct Repository {
    /// Its root.
    pub(crate) top: PathBuf,
    /// Each file that it tracks, or that it would track and does not ignore, from its root.
    pub(crate) files: BTreeSet<String>,
}

/// Returns the repository that holds the folder `root`.
///
/// # Errors
///
/// Where git cannot say which files it holds.
pub(crate) fn repository(root: &Path) -> Result<Repository, Unjudged> {
    let top = git(
        root,
        &["rev-parse", "--show-toplevel"],
        "it said nothing of why",
    )
    .map_err(Unjudged::Repository)?;
    let top = PathBuf::from(top.trim_end_matches('\n'));
    let listed = git(
        &top,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        "it said nothing of why",
    )
    .map_err(Unjudged::Repository)?;
    let files = listed.split_terminator('\0').map(str::to_owned).collect();
    Ok(Repository { top, files })
}
