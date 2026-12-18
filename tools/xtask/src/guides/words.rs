// SPDX-License-Identifier: Apache-2.0
//! The phrases never said: each that `tools/xtask/words.toml` lists is refused in a tracked file, whatever its case, with what is said instead. The rows of a table whose header is `| Not said | Said |` are where a page names them, and the list itself is read by no other check, so both are passed over. It matches a phrase on one line, its words one space apart, in a file that reads as text; any other writing of it is a reader's to find. A fault is a line `[ERROR] <path>:<line>: <what>`, the form that `members.toml` calls `cases`.

use std::io::{self, Write};
use std::process::Command;

use serde::Deserialize;

use crate::UNJUDGED;

/// The list of phrases.
const LIST: &str = "tools/xtask/words.toml";

/// The header of a table that names what is not said.
const NOT_SAID: &str = "| Not said | Said |";

/// The list, as its file holds it.
#[derive(Deserialize)]
struct List {
    /// Each phrase.
    phrase: Vec<Phrase>,
}

/// A phrase never said, and what is said instead.
#[derive(Deserialize)]
struct Phrase {
    /// The phrase.
    said: String,
    /// What is said instead.
    instead: String,
}

/// Prints each phrase never said where a tracked file says it, and returns the exit: 1 for any, and 2 where the list or git cannot be read, which `err` says.
pub(crate) fn check(out: &mut impl Write, err: &mut impl Write) -> io::Result<u8> {
    let list = std::fs::read_to_string(LIST).map_err(|error| error.to_string());
    let list =
        list.and_then(|text| toml::from_str::<List>(&text).map_err(|error| error.to_string()));
    let listed = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output();
    let listed = listed.ok().filter(|listed| listed.status.success());
    let (list, Some(listed)) = (list, listed) else {
        return writeln!(
            err,
            "xtask words: git cannot list the files — fix: Run it in the repository."
        )
        .map(|()| UNJUDGED);
    };
    let list = match list {
        Ok(list) => list,
        Err(error) => {
            return writeln!(err, "xtask words: `{LIST}` is not a list of phrases: {error} — fix: Write it as its comment says.").map(|()| UNJUDGED);
        }
    };
    let listed = String::from_utf8_lossy(&listed.stdout).into_owned();
    let mut faults = 0;
    for file in listed
        .split('\0')
        .filter(|file| *file != LIST && !file.starts_with("tools/xtask/planted/words/"))
    {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let mut table = false;
        for (number, line) in text.lines().enumerate() {
            table = line.starts_with('|') && (table || line.trim() == NOT_SAID);
            let lower = line.to_lowercase();
            for phrase in list
                .phrase
                .iter()
                .filter(|phrase| !table && lower.contains(&phrase.said.to_lowercase()))
            {
                faults += 1;
                writeln!(
                    out,
                    "[ERROR] {file}:{}: It says \"{}\", which is never said: say \"{}\"",
                    number + 1,
                    phrase.said,
                    phrase.instead
                )?;
            }
        }
    }
    Ok(u8::from(faults > 0))
}
