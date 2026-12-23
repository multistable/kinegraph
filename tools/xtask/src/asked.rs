// SPDX-License-Identifier: Apache-2.0
//! What the words after `cargo xtask` ask for.

use crate::finding::Form;
use crate::land::Land;

/// Every command, with what it does.
pub(crate) const COMMANDS: &str = "\
cargo xtask
    lists every command
cargo xtask verify [--fast] [--member <name>] [--format text|json|github]
    runs the checks that `members.toml` lists, every member's or one's, and prints a line for each fault
    --fast     leaves out the checks that run tests
    --member   runs one member's checks
    --format   `text`, the first 50 faults in words; `json` and `github` print every one
    exit 0: no fault; 1: at least one; 2: none, and a tool failed or the words ask for nothing
cargo xtask doctor [--install]
    says whether `target/tools` holds each tool that `tools/xtask/tools.toml` pins, and whether git runs the hooks of `tools/hooks`
    --install  puts them in place first, and changes nothing outside this repository
    exit 0: all is in place; 1: something is not; 2: an install failed
cargo xtask folders <most> <folder>...
    prints each folder among these that holds more than <most> files of code
    exit 0: none; 1: at least one; 2: git cannot list the files of a folder, or the words ask for nothing
cargo xtask lints <folder>...
    prints each crate among these folders whose manifest does not take the lints of the workspace
    exit 0: none; 1: at least one; 2: git cannot list the files of a folder
cargo xtask explain <rule>
    prints what a rule holds and what to do, from its file in `tools/xtask/rules`, or where its tool explains it
    exit 0: it is printed; 2: no file and no tool names the rule
cargo xtask ci-ok <file>
    judges a run of CI by what GitHub says of its jobs, the context `needs` in <file>: only a run whose every job succeeded is green
    exit 0: each succeeded; 1: at least one failed; 2: none failed, and one judged nothing, so the run has no verdict and has to run again
cargo xtask guides
    prints each link of a Markdown file that leads nowhere, each guide over the budget of `[guides]` in `members.toml`, and each name after `held by` that holds nothing
    exit 0: none; 1: at least one; 2: `members.toml` or git cannot be read
cargo xtask words
    prints each phrase of `tools/xtask/words.toml` that a tracked file says, with what is said instead, and each page of `docs/spec/` that keeps a table of what is not said where §3 of `docs/spec/contexts.md` does not let it
    exit 0: none; 1: at least one; 2: the list or git cannot be read, or, where a page keeps such a table, the map cannot be read or is not of its form
cargo xtask map [<pathspec>...]
    prints each crate, Python layer, TypeScript folder and import that `crates/map.toml` refuses, and each line of its `imports-also` that names a crate of a row other than `cli` or no crate of the workspace, that names no context, or that names a word that is no context or a context that its crate does not import, at the line where it stands; git's pathspecs leave out files of the Python and TypeScript folders
    exit 0: none; 1: at least one; 2: the map, cargo or git cannot be read
cargo xtask land <n> [--check]
    merges the pull request <n> by squash at the head it checked, from a checkout of `main`, once its newest record of a read names that head
    --check    runs every check, and merges nothing
    exit 0: it merged, or would; 1: a check refused, and says what to do; 2: `gh` or git failed, and nothing merged";

/// What the words ask for.
pub(crate) enum Asked {
    /// The list of commands.
    List,
    /// The checks, run.
    Verify(Verify),
    /// What the checkout needs beside its files.
    Doctor(Doctor),
    /// The most files of code that a folder may hold, and the folders to read.
    Folders(usize, Vec<String>),
    /// The folders whose crates are held to the workspace's lints.
    Lints(Vec<String>),
    /// The rule to explain, as a finding names it.
    Explain(String),
    /// The file that says how each job of a run of CI ended.
    Verdict(String),
    /// The guides, held to their links, budgets and holders.
    Guides,
    /// The tracked files, held to the phrases never said, and the pages that keep a table of them.
    Words,
    /// The tree, held to the map, with git's pathspecs that leave files out.
    Map(Vec<String>),
    /// The pull request to land, or to check.
    Land(Land),
}

/// What to do about what a checkout needs beside its files.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Doctor {
    /// Say what is not in place.
    Judge,
    /// Put it in place, and then say what is not.
    Install,
}

/// Which checks to run, and how to print what they find.
pub(crate) struct Verify {
    /// Whether the checks that run tests are left out.
    pub(crate) fast: bool,
    /// The one member to check, or none for every one.
    pub(crate) member: Option<String>,
    /// The form of the findings.
    pub(crate) form: Form,
}

/// Returns what `words` ask for, or the word that is not understood.
pub(crate) fn read(words: &[String]) -> Result<Asked, String> {
    let mut words = words.iter().map(String::as_str);
    match words.next() {
        None | Some("--help") => return Ok(Asked::List),
        Some("verify") => {}
        Some("doctor") => return doctor(words).map(Asked::Doctor),
        Some("lints") => return Ok(Asked::Lints(words.map(str::to_owned).collect())),
        Some("explain") => {
            let rule = words.next().ok_or("`explain` takes a rule")?;
            return Ok(Asked::Explain(rule.to_owned()));
        }
        Some("ci-ok") => {
            let needs = words.next().ok_or("`ci-ok` takes a file")?;
            return Ok(Asked::Verdict(needs.to_owned()));
        }
        Some("guides") => {
            return words.next().map_or(Ok(Asked::Guides), |word| {
                Err(format!("`guides` takes no `{word}`"))
            });
        }
        Some("words") => {
            return words.next().map_or(Ok(Asked::Words), |word| {
                Err(format!("`words` takes no `{word}`"))
            });
        }
        Some("map") => return Ok(Asked::Map(words.map(str::to_owned).collect())),
        Some("land") => {
            let number = words.next().and_then(|number| number.parse().ok());
            let number = number.ok_or("`land` takes a pull request's number first")?;
            let check = match words.next() {
                None => false,
                Some("--check") => true,
                Some(other) => return Err(format!("`land` takes no `{other}`")),
            };
            return Ok(Asked::Land(Land { number, check }));
        }
        Some("folders") => {
            let most = words.next().and_then(|most| most.parse().ok());
            let most = most.ok_or("`folders` takes a number first")?;
            return Ok(Asked::Folders(most, words.map(str::to_owned).collect()));
        }
        Some(other) => return Err(format!("`{other}` is no command")),
    }
    let mut asked = Verify {
        fast: false,
        member: None,
        form: Form::Text,
    };
    while let Some(word) = words.next() {
        let mut value = || {
            words
                .next()
                .ok_or_else(|| format!("`{word}` takes a value"))
        };
        match word {
            "--fast" => asked.fast = true,
            "--member" => asked.member = Some(value()?.to_owned()),
            "--format" => {
                asked.form = match value()? {
                    "text" => Form::Text,
                    "json" => Form::Json,
                    "github" => Form::Github,
                    other => return Err(format!("`--format` takes no `{other}`")),
                }
            }
            other => return Err(format!("`verify` takes no `{other}`")),
        }
    }
    Ok(Asked::Verify(asked))
}

/// Returns what the words after `doctor` ask for.
fn doctor<'a>(mut words: impl Iterator<Item = &'a str>) -> Result<Doctor, String> {
    match (words.next(), words.next()) {
        (None, _) => Ok(Doctor::Judge),
        (Some("--install"), None) => Ok(Doctor::Install),
        (Some("--install"), Some(other)) | (Some(other), _) => {
            Err(format!("`doctor` takes no `{other}`"))
        }
    }
}
