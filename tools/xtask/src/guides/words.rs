// SPDX-License-Identifier: Apache-2.0
//! The phrases never said: each that `tools/xtask/words.toml` lists is refused in a tracked file, whatever its case, with what is said instead. The rows of a table whose header is `| Not said | Said |` are where a page names them, and the list itself is read by no other check, so both are passed over. It matches a phrase on one line, its words one space apart, in a file that reads as text; any other writing of it is a reader's to find. A page of `docs/spec/` that keeps such a table is refused, at its header's line, unless §3 of `docs/spec/contexts.md` lets it keep one: a context's own page, `docs/spec/<context>.md` for a context of `crates/map.toml`; a page that the line of `docs/spec/contexts.md` on the program's own words links; or one that a context's page links from its line that opens "Never says" to the line before its next part, which opens with `**` or `#`. A fault is a line `[ERROR] <path>:<line>: <what>`, the form that `members.toml` calls `cases`.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::process::Command;

use serde::Deserialize;

use crate::UNJUDGED;

/// The list of phrases.
const LIST: &str = "tools/xtask/words.toml";

/// The header of a table that names what is not said.
const NOT_SAID: &str = "| Not said | Said |";

/// The map, which lists the contexts.
const MAP: &str = "crates/map.toml";

/// The contexts' page, whose §3 names the program's pages.
const CONTEXTS: &str = "docs/spec/contexts.md";

/// What the line of the contexts' page that names the program's pages says.
const PROGRAM: &str = "The program's own words";

/// What the line of a context's page that names the pages of what it never says opens with.
const NEVER: &str = "Never says";

/// The map, as far as this reads it.
#[derive(Deserialize)]
struct Map {
    /// The contexts.
    contexts: Vec<String>,
}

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

/// Prints each phrase never said where a tracked file says it, and each page of `docs/spec/` that keeps a table of them where none may, and returns the exit: 1 for any, and 2 where the list or git cannot be read, or the map where a page keeps a table, which `err` says.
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
    let pages = match unnamed(listed.split('\0')) {
        Ok(pages) => pages,
        Err(error) => {
            return writeln!(err, "xtask words: `{MAP}` cannot be read for its contexts: {error} — fix: Run it from the repository's root, with the map written as its header says.").map(|()| UNJUDGED);
        }
    };
    for page in &pages {
        writeln!(out, "[ERROR] {page}")?;
    }
    Ok(u8::from(faults > 0 || !pages.is_empty()))
}

/// Returns a fault for each page of `docs/spec/` among `files` that keeps a table of what is not said, and that §3 of the contexts' page does not let keep one; or why the map cannot be read, where a page keeps one.
fn unnamed<'a>(files: impl Iterator<Item = &'a str>) -> Result<Vec<String>, String> {
    let read = |file: &str| std::fs::read_to_string(file).unwrap_or_default();
    let kept: Vec<(&str, usize)> = files
        .filter(|file| file.starts_with("docs/spec/") && super::markdown(file))
        .filter_map(|file| {
            let at = read(file)
                .lines()
                .position(|line| line.trim() == NOT_SAID)?;
            Some((file, at + 1))
        })
        .collect();
    if kept.is_empty() {
        return Ok(Vec::new());
    }
    let map = std::fs::read_to_string(MAP).map_err(|error| error.to_string())?;
    let map: Map = toml::from_str(&map).map_err(|error| error.to_string())?;
    let mut may = BTreeSet::new();
    for context in &map.contexts {
        let page = format!("docs/spec/{context}.md");
        let text = read(&page);
        let never = text
            .lines()
            .skip_while(|line| !line.starts_with(NEVER))
            .take_while(|line| !line.starts_with("**") && !line.starts_with('#'));
        may.extend(never.flat_map(|line| linked(&page, line)));
        may.insert(page);
    }
    let contexts = read(CONTEXTS);
    let program = contexts.lines().filter(|line| line.contains(PROGRAM));
    may.extend(program.flat_map(|line| linked(CONTEXTS, line)));
    let refused = kept.into_iter().filter(|(page, _)| !may.contains(*page));
    Ok(refused.map(|(page, line)| format!("{page}:{line}: It keeps a table headed `{NOT_SAID}`, but it is not a context's own page, one of the program's pages that `{CONTEXTS}` names, or a page that a context's page names under \"Never says\"")).collect())
}

/// Returns the files that the relative links of `line`, in the file `file`, lead to, from the repository's root.
fn linked(file: &str, line: &str) -> Vec<String> {
    let targets = line.split("](").skip(1);
    let paths = targets.filter_map(|target| target.split([')', '#', ' ']).next());
    paths
        .filter(|path| !path.is_empty() && !path.contains(':'))
        .map(|path| super::joined(file, path))
        .collect()
}
