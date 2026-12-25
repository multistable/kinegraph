// SPDX-License-Identifier: Apache-2.0
//! The words of the language as the pages of the specification give them: each row that gives a word a meaning, and what settings §2 says of a setting (command line §7).
//!
//! The runtime holds no page: its caller hands it each page as its file name and its text. A row gives a word a meaning where it is a row of a page's Words, under `| Word | Meaning |`, with a column `Whose` or without; a row of a context page's Language under the same header, which defines its word there; or a row of contexts §3 whose part opens with a context's name or with `the program`, links a page of the specification, or is `every page, where it stands alone`, and whose meaning does not open *not said*. A row gives none where it stands in a `Not said` table; in a Language table headed `Defined on`, whose rows point to the page that defines their word; or in contexts §3, where its meaning opens *not said*, or its part names a hub (`AGENTS.md`), `REVIEW.md`, a skill or GitHub Actions and no page. Any other row of those tables is of a form that the reader does not know, and [`unread`] names it, so that a page's change that writes a new form is seen in that change. Every page holds a table of words, so [`unread`] names a page in which the reader finds no row of one at all, as a page whose words are written in a form that it does not know: a heading of another form, or a table without its outer pipes.
//!
//! A row of a page's Words or Language names its word by each term in bold in its first cell, without the code marks around it; a row of contexts §3 names it by its first cell. A sense holds its cells as the row writes them.

use std::path::Path;

use output::{Context, WordSense};

/// The page of contexts, whose §3 says where a word changes its meaning.
const CONTEXTS: &str = "contexts.md";

/// The page of the settings, whose §2 says what each setting says.
const SETTINGS: &str = "settings.md";

/// The section of a page that a table stands in, as far as the words are concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    /// A page's Words.
    Words,
    /// A context page's Language.
    Language,
    /// Contexts §3.
    Contexts,
    /// Any other section, whose tables give no word a meaning.
    Other,
}

/// What a row of a table of words is.
enum Row {
    /// It gives a word a meaning: the names that match it, and its sense.
    Gives(Vec<String>, WordSense),
    /// It gives none, being of a form that command line §7 says gives none.
    Silent,
    /// It is of a form that the reader does not know.
    Unread,
}

/// A table of a page: the section that it stands in, and its header, as the page writes it.
#[derive(Clone, Copy)]
struct Table<'p> {
    /// The section that it stands in.
    section: Section,
    /// Its header.
    header: &'p str,
}

/// Returns each row of `pages` that gives a word a meaning, with the names that match it, the pages read in the order of their file names, byte by byte, and each page in the order of its rows.
pub(crate) fn words(pages: &[(&str, &str)]) -> Vec<(Vec<String>, WordSense)> {
    let mut sorted: Vec<&(&str, &str)> = pages.iter().collect();
    sorted.sort_by_key(|(file, _)| *file);
    let mut given = Vec::new();
    for (file, text) in sorted {
        for (table, row) in rows(file, text) {
            match read(file, &table, row) {
                Row::Gives(names, sense) => given.push((names, sense)),
                Row::Silent | Row::Unread => {}
            }
        }
    }
    given
}

/// Returns each row of a table of words in `pages` that is of a form that the reader does not know, as its page's file name and the row as it is written, and each page in which the reader finds no row of a table of words, as its file name and `no table of words`.
///
/// # Examples
///
/// ```
/// let page = "## 5. Words\n\n| Word | Meaning |\n|---|---|\n| **run** | one running of a workflow |\n| run | no word in bold |\n";
/// let unread = kinegraph_cli_runtime::unread(&[("runs.md", page), ("api.md", "## Words\n")]);
/// assert_eq!(unread, ["runs.md: | run | no word in bold |", "api.md: no table of words"]);
/// ```
#[must_use]
pub fn unread(pages: &[(&str, &str)]) -> Vec<String> {
    let mut found = Vec::new();
    for (file, text) in pages {
        let rows = rows(file, text);
        if rows.is_empty() {
            found.push(format!("{file}: no table of words"));
        }
        for (table, row) in rows {
            match read(file, &table, row) {
                Row::Unread => found.push(format!("{file}: {row}")),
                Row::Gives(_, _) | Row::Silent => {}
            }
        }
    }
    found
}

/// Returns what the row of `name` in settings §2 says of the setting, where `pages` hold the page of the settings and it has the row.
pub(crate) fn setting(pages: &[(&str, &str)], name: &str) -> Option<String> {
    let (_, text) = pages.iter().find(|(file, _)| *file == SETTINGS)?;
    let section = (sections(text).into_iter())
        .find(|(heading, _)| heading.starts_with("## 2. "))
        .map(|(_, lines)| lines)?;
    let (header, rows) = tables(&section).into_iter().next()?;
    let column = cells(header)
        .iter()
        .position(|cell| *cell == "What it says")?;
    let written = format!("`{name}`");
    (rows.into_iter())
        .map(cells)
        .find(|row| row.first() == Some(&written.as_str()))
        .and_then(|row| row.get(column).map(|cell| (*cell).to_owned()))
}

/// Returns each row of the tables of words of the page `file`, whose text is `text`, beside its table.
fn rows<'p>(file: &str, text: &'p str) -> Vec<(Table<'p>, &'p str)> {
    let mut found = Vec::new();
    for (heading, lines) in sections(text) {
        let section = section(file, heading);
        if section == Section::Other {
            continue;
        }
        for (header, rows) in tables(&lines) {
            let table = Table { section, header };
            found.extend(rows.into_iter().map(|row| (table, row)));
        }
    }
    found
}

/// Returns the section of the page `file` that `heading` opens.
fn section(file: &str, heading: &str) -> Section {
    let title = heading.trim_start_matches("## ");
    let numbered = title.split_once(". ").map(|(number, rest)| {
        let number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
        (number, rest)
    });
    match numbered {
        _ if title == "Language" => Section::Language,
        Some((true, "Words")) => Section::Words,
        _ if file == CONTEXTS && heading.starts_with("## 3. ") => Section::Contexts,
        Some(_) | None => Section::Other,
    }
}

/// Returns the sections of `text`, each its heading, a line that opens with `## `, and the lines under it.
fn sections(text: &str) -> Vec<(&str, Vec<&str>)> {
    let mut found: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in text.lines() {
        if line.starts_with("## ") {
            found.push((line, Vec::new()));
        } else if let Some((_, lines)) = found.last_mut() {
            lines.push(line);
        }
    }
    found
}

/// Returns the tables of `lines`, each its header and its rows: a header is a line of cells that a line of dashes follows, and its rows are the lines of cells after that one.
fn tables<'p>(lines: &[&'p str]) -> Vec<(&'p str, Vec<&'p str>)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(line) = lines.get(at) {
        let ruled = lines.get(at + 1).is_some_and(|next| is_rule(next));
        if line.starts_with('|') && ruled {
            let rows: Vec<&str> = (lines.iter().skip(at + 2))
                .take_while(|row| row.starts_with('|'))
                .copied()
                .collect();
            at += 2 + rows.len();
            found.push((*line, rows));
        } else {
            at += 1;
        }
    }
    found
}

/// Returns whether `line` is the line of dashes under a table's header.
fn is_rule(line: &str) -> bool {
    line.starts_with('|')
        && line
            .chars()
            .all(|letter| matches!(letter, '|' | '-' | ':' | ' '))
}

/// Returns the cells of the row `line`, each without the spaces around it: the text between two pipes that no backslash escapes, so that an empty cell is a cell.
fn cells(line: &str) -> Vec<&str> {
    let line = line.trim();
    let inner = line.strip_prefix('|').unwrap_or(line);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut found = Vec::new();
    let mut start = 0;
    let mut escaped = false;
    for (at, letter) in inner.char_indices() {
        match letter {
            '\\' => escaped = !escaped,
            '|' if !escaped => {
                found.push(inner.get(start..at).unwrap_or_default().trim());
                start = at + 1;
            }
            _ => escaped = false,
        }
    }
    found.push(inner.get(start..).unwrap_or_default().trim());
    found
}

/// Returns what `row`, of `table` on the page `file`, is.
fn read(file: &str, table: &Table<'_>, row: &str) -> Row {
    let row = cells(row);
    let header = cells(table.header);
    match (table.section, header.as_slice(), row.as_slice()) {
        (Section::Words | Section::Language, ["Word", "Meaning"], [word, meaning])
        | (Section::Words, ["Word", "Meaning", "Whose"], [word, meaning, _]) => {
            let names = bold(word);
            if names.is_empty() {
                return Row::Unread;
            }
            Row::Gives(names, WordSense::new(word, file, None, meaning))
        }
        (Section::Words | Section::Language, ["Not said", "Said"], [_, _])
        | (Section::Language, ["Word", "Defined on"], [_, _]) => Row::Silent,
        (Section::Contexts, ["Word", "Part", "What it means there"], [word, part, meaning]) => {
            of_contexts(word, part, meaning)
        }
        _ => Row::Unread,
    }
}

/// Returns the terms in bold of `cell`, each without the code marks around it: none where its marks are not in pairs.
fn bold(cell: &str) -> Vec<String> {
    if !cell.matches("**").count().is_multiple_of(2) {
        return Vec::new();
    }
    (cell.split("**").skip(1).step_by(2))
        .map(|term| term.trim_matches('`').to_owned())
        .filter(|term| !term.is_empty())
        .collect()
}

/// Returns what a row of contexts §3 is, of `word` in `part`, which says `meaning`.
fn of_contexts(word: &str, part: &str, meaning: &str) -> Row {
    let gives = || {
        Row::Gives(
            vec![word.to_owned()],
            WordSense::new(word, CONTEXTS, Some(part), meaning),
        )
    };
    if meaning.starts_with("not said") || meaning.starts_with("*not said*") {
        return Row::Silent;
    }
    let opens = |name: &str| part == name || part.starts_with(&format!("{name},"));
    let of_the_program =
        part.starts_with("the program") || Context::ALL.iter().any(|context| opens(context.name()));
    if of_the_program || links_a_page(part) || part == "every page, where it stands alone" {
        return gives();
    }
    let outside = ["AGENTS.md", "REVIEW.md", "SKILL.md", "GitHub Actions"];
    if outside.iter().any(|named| part.contains(named)) {
        return Row::Silent;
    }
    Row::Unread
}

/// Returns whether `text` links a page of the specification: a link to a file of `.md` beside the page, with no folder.
fn links_a_page(text: &str) -> bool {
    (text.split("](").skip(1)).any(|after| {
        let target = after.split(')').next().unwrap_or(after);
        let file = target.split('#').next().unwrap_or(target);
        !file.contains('/')
            && Path::new(file)
                .extension()
                .is_some_and(|extension| extension == "md")
    })
}
