// SPDX-License-Identifier: Apache-2.0
//! What the words after `cargo xtask` ask for.

use crate::finding::Form;

/// Every command, with what it does.
pub(crate) const COMMANDS: &str = "\
cargo xtask
    lists every command
cargo xtask verify [--fast] [--member <name>] [--format text|json|github]
    runs the checks that `members.toml` lists, every member's or one's, and prints a line for each fault
    --fast     leaves out the checks that run tests
    --member   runs one member's checks
    --format   `text`, the first 50 faults in words; `json` and `github` print every one
    exit 0: no fault; 1: at least one; 2: none, and a tool failed or the words ask for nothing";

/// What the words ask for.
pub(crate) enum Asked {
    /// The list of commands.
    List,
    /// The checks, run.
    Verify(Verify),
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
