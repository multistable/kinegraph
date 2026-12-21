// SPDX-License-Identifier: Apache-2.0
//! The recorded lists of the engine that kinegraph replaces, under `lists/`: `capabilities.jsonl`, what it can do, and `explanations.jsonl`, what explains it. The export writes them, and nothing else does.
//!
//! A line is one row: one object of ASCII JSON that holds these members and no other:
//!
//! - `row`: its kind, one of its list's. The kinds of `capabilities.jsonl` are `code`, `constant`, `field`, `kind`, `nothing`, `operator`, `option`, `port`, `provider`, `route` and `trigger`; those of `explanations.jsonl` are `document`, `guide`, `module`, `record` and `skill`;
//! - `id`: ten lowercase hexadecimal digits that the export takes from the row's kind, its name and the file it was read from, none of which this program can see, so it holds their form alone;
//! - `name`: its name, where that is the capability's own: a text that is neither empty nor of spaces alone. A row of a kind whose name is an address or a title in the repository it was recorded in holds none: `nothing`, a module that gives no other row, and each kind of `explanations.jsonl`, six kinds in all;
//! - `value` and `unit`: its value, and what the value counts, where it has them.
//!
//! A list holds its rows in the order of their kinds and then of their ids, and an id once. A list that is not there holds no row yet.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use crate::finding::Finding;
use crate::folder::Unjudged;
use crate::json::{self, Json};
use crate::line;

pub(crate) mod tables;

/// The two recorded lists.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum List {
    /// What the engine can do.
    Capabilities,
    /// What explains the engine: its modules, guides, documents, skills and records.
    Explanations,
}

impl List {
    /// Each list.
    pub(crate) const ALL: [Self; 2] = [Self::Capabilities, Self::Explanations];

    /// Returns its file, under the folder.
    pub(crate) fn file(self) -> &'static str {
        match self {
            Self::Capabilities => "lists/capabilities.jsonl",
            Self::Explanations => "lists/explanations.jsonl",
        }
    }
}

/// Each kind of row: its word, its list, and whether a row of it holds its name.
const KINDS: [(&str, List, bool); 16] = [
    ("code", List::Capabilities, true),
    ("constant", List::Capabilities, true),
    ("field", List::Capabilities, true),
    ("kind", List::Capabilities, true),
    // A module that gives no other row, named by its path.
    ("nothing", List::Capabilities, false),
    ("operator", List::Capabilities, true),
    ("option", List::Capabilities, true),
    ("port", List::Capabilities, true),
    ("provider", List::Capabilities, true),
    ("route", List::Capabilities, true),
    ("trigger", List::Capabilities, true),
    ("document", List::Explanations, false),
    ("guide", List::Explanations, false),
    ("module", List::Explanations, false),
    // A decision record, named by its title.
    ("record", List::Explanations, false),
    ("skill", List::Explanations, false),
];

/// Returns the kinds of `list`, in its order, as a refusal names them: `a`, `b` and `c`.
fn kinds_of(list: List) -> String {
    let words: Vec<_> = KINDS
        .iter()
        .filter(|(_, of, _)| *of == list)
        .map(|(kind, _, _)| format!("`{kind}`"))
        .collect();
    match words.split_last() {
        Some((end, [])) => end.clone(),
        Some((end, before)) => format!("{} and {end}", before.join(", ")),
        None => String::new(),
    }
}

/// Returns the kinds of each list, as a refusal of a word that is no kind of row names them.
pub(crate) fn kinds() -> String {
    format!(
        "the kinds of `{}` are {}, and those of `{}` are {}",
        List::Capabilities.file(),
        kinds_of(List::Capabilities),
        List::Explanations.file(),
        kinds_of(List::Explanations)
    )
}

/// Returns the list of the kind `word`, where it is a kind of row.
pub(crate) fn list_of(word: &str) -> Option<List> {
    KINDS
        .iter()
        .find(|(kind, _, _)| *kind == word)
        .map(|(_, list, _)| *list)
}

/// One row of a list.
pub(crate) struct Row {
    /// Its kind.
    pub(crate) kind: String,
    /// Its id.
    pub(crate) id: String,
    /// Its name, where it holds one.
    pub(crate) name: Option<String>,
}

/// The rows of one list.
pub(crate) struct Listed {
    /// The list.
    pub(crate) list: List,
    /// Whether its file is there.
    pub(crate) present: bool,
    /// Its rows, in its order.
    pub(crate) rows: Vec<Row>,
}

/// Returns the rows of both lists of the folder `root`, and what is wrong with them.
pub(crate) fn read(root: &Path) -> Result<(Vec<Listed>, Vec<Finding>), Unjudged> {
    let mut findings = Vec::new();
    let mut listed = Vec::new();
    for list in List::ALL {
        let path = root.join(list.file());
        let file = path.to_string_lossy().into_owned();
        let (present, text) = match fs::read(&path) {
            Ok(bytes) => (true, String::from_utf8_lossy(&bytes).into_owned()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (false, String::new()),
            Err(error) => return Err(Unjudged::Unreadable(file, error)),
        };
        let mut found = |line: usize, what: String| {
            findings.push(Finding {
                rule: "row",
                file: file.clone(),
                line,
                what,
                fix: "Export the lists again: a list is written by the export alone, and never by hand.".to_owned(),
            });
        };
        if !text.is_empty() && !text.ends_with('\n') {
            found(
                text.split_terminator('\n').count(),
                "the file's last line has no end".to_owned(),
            );
        }
        let mut rows: Vec<Row> = Vec::new();
        let mut first_at = BTreeMap::new();
        for (index, text) in text.split_terminator('\n').enumerate() {
            let at = index + 1;
            match row(list, text) {
                Err(NotARow(what)) => found(at, format!("the line is no row: {what}")),
                Ok(row) => {
                    if let Some(first) = first_at.get(&row.id) {
                        found(
                            at,
                            format!("the id `{}` stands on line {first} too", row.id),
                        );
                        continue;
                    }
                    if rows
                        .last()
                        .is_some_and(|last| (&last.kind, &last.id) > (&row.kind, &row.id))
                    {
                        found(
                            at,
                            format!(
                                "the row `{} {}` stands out of order: a list holds its rows in the order of their kinds, then of their ids",
                                row.kind, row.id
                            ),
                        );
                    }
                    first_at.insert(row.id.clone(), at);
                    rows.push(row);
                }
            }
        }
        listed.push(Listed {
            list,
            present,
            rows,
        });
    }
    Ok((listed, findings))
}

/// What makes a line of a list no row: what is wrong with it, in words.
struct NotARow(String);

impl From<&str> for NotARow {
    fn from(what: &str) -> Self {
        Self(what.to_owned())
    }
}

/// Returns the row that a line of `list` holds, or what makes it no row.
fn row(list: List, text: &str) -> Result<Row, NotARow> {
    let value = json::read(text).map_err(|unread| NotARow(unread.to_string()))?;
    let members = value.members().ok_or("it is not an object")?;
    let known = ["row", "id", "name", "value", "unit"];
    if let Some((name, _)) = members
        .iter()
        .find(|(name, _)| !known.contains(&name.as_str()))
    {
        return Err(NotARow(format!(
            "it holds the member `{name}`, which a row has not"
        )));
    }
    let word = value
        .get("row")
        .and_then(Json::text)
        .ok_or("its `row` is no text")?;
    let Some((kind, _, named)) = KINDS
        .iter()
        .find(|(kind, of, _)| *kind == word && *of == list)
    else {
        return Err(NotARow(format!(
            "its `row` is `{word}`, which is no kind of `{}`: its kinds are {}",
            list.file(),
            kinds_of(list)
        )));
    };
    let id = value
        .get("id")
        .and_then(Json::text)
        .filter(|id| line::is_digest(id))
        .ok_or("its `id` is not ten lowercase hexadecimal digits")?;
    let name = match (named, value.get("name")) {
        (true, None) => {
            return Err(NotARow(format!(
                "it lacks the member `name`, which a row of the kind `{kind}` holds"
            )));
        }
        (false, Some(_)) => {
            return Err(NotARow(format!(
                "it holds a `name`, which a row of the kind `{kind}` has not: that name is an address or a title in the repository it was recorded in"
            )));
        }
        (false, None) => None,
        (true, Some(name)) => Some(
            name.text()
                .filter(|name| !name.trim().is_empty())
                .ok_or("its `name` is no text, or one that is empty or of spaces alone")?,
        ),
    };
    if value.get("unit").is_some_and(|unit| unit.text().is_none()) {
        return Err("its `unit` is no text".into());
    }
    Ok(Row {
        kind: (*kind).to_owned(),
        id: id.to_owned(),
        name: name.map(str::to_owned),
    })
}
