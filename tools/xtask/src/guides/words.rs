// SPDX-License-Identifier: Apache-2.0
//! The phrases never said: each that `tools/xtask/words.toml` lists is refused in a tracked file, whatever its case, with what is said instead. The rows of a table whose header is `| Not said | Said |` are where a page names them, and the list itself is read by no other check, so both are passed over. It matches a phrase on one line, its words one space apart, in a file that reads as text; any other writing of it is a reader's to find. A page of `docs/spec/`, whatever the kind of its file, that keeps such a table is refused, at its header's line, unless §3 of `docs/spec/contexts.md` lets it keep one: a context's own page, `docs/spec/<context>.md` for a context of `crates/map.toml`; a page that a line of `docs/spec/contexts.md` that holds the words "The program's own words" links; or one that a context's page links from its line that opens "Never says" to the line before its next part, which opens with `**` or `#`. A line's links are read as the guides read a line's, and a link to a heading of its own page names no page. A fault is a line `[ERROR] <path>:<line>: <what>`, the form that `members.toml` calls `cases`.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::process::Command;

use serde::Deserialize;

use crate::UNJUDGED;
use crate::map::{PAGE, Unjudged};

/// The list of phrases.
const LIST: &str = "tools/xtask/words.toml";

/// The header of a table that names what is not said.
const NOT_SAID: &str = "| Not said | Said |";

/// What the line of the contexts' page that names the program's pages holds.
const PROGRAM: &str = "The program's own words";

/// What the line of a context's page that names the pages of what it never says opens with.
const NEVER: &str = "Never says";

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

/// Prints each phrase never said where a tracked file says it, and each page of `docs/spec/` that keeps a table of them where none may, and returns the exit: 1 for any, and 2 where the list or git cannot be read, or, where a page keeps a table, the map cannot be read or is not of its form, which `err` says.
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
            table = line.starts_with('|') && (table || header(line));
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
    let kept = kept(listed.split('\0'));
    let contexts = if kept.is_empty() {
        Ok(Vec::new())
    } else {
        crate::map::contexts()
    };
    let contexts = match contexts {
        Ok(contexts) => contexts,
        Err(Unjudged { what, fix }) => {
            return writeln!(err, "xtask words: {what} — fix: {fix}").map(|()| UNJUDGED);
        }
    };
    let pages = unnamed(kept, &contexts);
    for page in &pages {
        writeln!(out, "[ERROR] {page}")?;
    }
    Ok(u8::from(faults > 0 || !pages.is_empty()))
}

/// Returns whether `line` is the header of a table that names what is not said.
fn header(line: &str) -> bool {
    line.trim() == NOT_SAID
}

/// Returns each page of `docs/spec/` among `files`, whatever the kind of its file, that keeps a table of what is not said, with the line of its first header.
fn kept<'a>(files: impl Iterator<Item = &'a str>) -> Vec<(&'a str, usize)> {
    let pages = files.filter(|file| file.starts_with("docs/spec/"));
    let kept = pages.filter_map(|page| {
        let at = std::fs::read_to_string(page)
            .ok()?
            .lines()
            .position(header)?;
        Some((page, at + 1))
    });
    kept.collect()
}

/// Returns a fault for each page of `kept`, with its header's line, that §3 of the contexts' page does not let keep a table of what is not said, where the map lists `contexts`.
fn unnamed(kept: Vec<(&str, usize)>, contexts: &[String]) -> Vec<String> {
    let read = |file: &str| std::fs::read_to_string(file).unwrap_or_default();
    // A link to a heading of its own page names no page.
    let named = |file: &str, line: &str| -> Vec<String> {
        let links = super::relative(line).into_iter();
        let pages = links.filter(|link| !link.path.is_empty());
        pages.map(|link| link.to(file)).collect()
    };
    let mut may = BTreeSet::new();
    for context in contexts {
        let page = format!("docs/spec/{context}.md");
        let text = read(&page);
        let never = text
            .lines()
            .skip_while(|line| !line.starts_with(NEVER))
            .take_while(|line| !line.starts_with("**") && !line.starts_with('#'));
        may.extend(never.flat_map(|line| named(&page, line)));
        may.insert(page);
    }
    let contexts = read(PAGE);
    let program = contexts.lines().filter(|line| line.contains(PROGRAM));
    may.extend(program.flat_map(|line| named(PAGE, line)));
    let refused = kept.into_iter().filter(|(page, _)| !may.contains(*page));
    refused.map(|(page, line)| format!("{page}:{line}: It keeps a table headed `{NOT_SAID}`, but it is not a context's own page, one of the program's pages that `{PAGE}` names, or a page that a context's page names under \"Never says\"")).collect()
}
