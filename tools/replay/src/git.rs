// SPDX-License-Identifier: Apache-2.0
//! The base that a change is judged against: the merge-base of `HEAD` with `origin/main`, read by git in the repository that holds the folder.

use std::path::Path;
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
    )?;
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
    let text = git(root, &["cat-file", "blob", &blob], "it said nothing of why")?;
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
/// Where git cannot be run, or fails: with what it said, or `silent` where it said nothing.
fn git(root: &Path, words: &[&str], silent: &str) -> Result<String, Unjudged> {
    let output = command(root)
        .args(words)
        .output()
        .map_err(|error| Unjudged::Base(format!("git could not be run: {error}")))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let said = Some(said.trim())
        .filter(|said| !said.is_empty())
        .unwrap_or(silent);
    Err(Unjudged::Base(format!(
        "`git {}` failed: {said}",
        words.join(" ")
    )))
}
