// SPDX-License-Identifier: Apache-2.0
//! The tables that `write` makes of each recorded list and `closed.toml`: `parity.toml` of the capabilities, and `explanations.toml` of the explanations. Each holds a table `[[row]]` for each row of its list, in its order: its kind, its id and its name, where it holds one, and for a closed row what holds it. A row without a holder is open. A list that is not there has no table.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use serde::Serialize;

use crate::finding::Finding;
use crate::folder::Unjudged;
use crate::lists::WRITE;
use crate::lists::closed::{self, Holder};
use crate::rows::{List, Listed};

/// A table, as it is written.
#[derive(Serialize)]
struct Table<'a> {
    /// Its rows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    row: Vec<Line<'a>>,
}

/// One row of a table.
#[derive(Serialize)]
struct Line<'a> {
    /// The row's kind.
    kind: &'a str,
    /// Its id.
    id: &'a str,
    /// Its name, where it holds one.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    /// The file that holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<&'a str>,
    /// The heading of the section of `file` that holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    section: Option<&'a str>,
    /// The test that holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    test: Option<&'a str>,
    /// Why it was dropped.
    #[serde(skip_serializing_if = "Option::is_none")]
    dropped: Option<&'a str>,
}

/// Returns the file of the table of `list`, in the folder.
pub(crate) fn file(list: List) -> &'static str {
    match list {
        List::Capabilities => "parity.toml",
        List::Explanations => "explanations.toml",
    }
}

/// Returns the text of the table of `listed`, whose closed rows `held` holds.
fn text(
    listed: &Listed,
    held: &BTreeMap<(&str, &str), &Holder>,
) -> Result<String, toml::ser::Error> {
    let mut closed = 0;
    let row = listed
        .rows
        .iter()
        .map(|row| {
            let holder = held.get(&(row.kind.as_str(), row.id.as_str()));
            closed += usize::from(holder.is_some());
            let mut line = Line {
                kind: &row.kind,
                id: &row.id,
                name: row.name.as_deref(),
                file: None,
                section: None,
                test: None,
                dropped: None,
            };
            match holder {
                Some(Holder::File { path, section }) => {
                    line.file = Some(path);
                    line.section = section.as_deref();
                }
                Some(Holder::Test(name)) => line.test = Some(name),
                Some(Holder::Dropped(why)) => line.dropped = Some(why),
                None => {}
            }
            line
        })
        .collect();
    let rows = listed.rows.len();
    Ok(format!(
        "# Written by `{WRITE}` from `{}` and `{}`, and never by hand.\n# {rows} rows: {closed} closed, {} open.\n\n{}",
        listed.list.file(),
        closed::NAME,
        rows - closed,
        toml::to_string(&Table { row })?
    ))
}

/// Returns a finding for each table of the folder `root` that is not what `write` makes of `listed` and `held`.
pub(crate) fn check(
    root: &Path,
    listed: &[Listed],
    held: &BTreeMap<(&str, &str), &Holder>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    for listed in listed {
        let path = root.join(file(listed.list));
        let written = fs::read_to_string(&path).ok();
        let (line, what) = match (text(listed, held), written) {
            (_, None) if !listed.present => continue,
            (_, Some(_)) if !listed.present => (
                1,
                format!("it stands without its list, `{}`", listed.list.file()),
            ),
            (Err(error), _) => (1, format!("it could not be made: {error}")),
            (Ok(_), None) => (1, "it is not there".to_owned()),
            (Ok(made), Some(written)) if made == written => continue,
            (Ok(made), Some(written)) => {
                let same = made
                    .lines()
                    .zip(written.lines())
                    .take_while(|(made, written)| made == written)
                    .count();
                // Where the file is what `write` makes, cut short, its last line is named: never one past its end.
                (
                    (same + 1).min(written.lines().count().max(1)),
                    format!(
                        "it is not what `write` makes of `{}` and `{}`",
                        listed.list.file(),
                        closed::NAME
                    ),
                )
            }
        };
        findings.push(Finding {
            rule: "generated",
            file: path.to_string_lossy().into_owned(),
            line,
            what,
            fix: format!("Run `{WRITE}`, which writes it: it is never written by hand."),
        });
    }
    findings
}

/// Writes the table of each of `listed`, whose closed rows `held` holds, into the folder `root`, and takes out the table of a list that is not there. Returns how many tables it wrote.
///
/// # Errors
///
/// Where a table cannot be made, written or taken out.
pub(crate) fn write(
    root: &Path,
    listed: &[Listed],
    held: &BTreeMap<(&str, &str), &Holder>,
) -> Result<usize, Unjudged> {
    let mut written = 0;
    for listed in listed {
        let path = root.join(file(listed.list));
        let unwritable = |error| Unjudged::Unwritable(path.to_string_lossy().into_owned(), error);
        if !listed.present {
            match fs::remove_file(&path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(unwritable(error));
                }
                Ok(()) | Err(_) => continue,
            }
        }
        let made = text(listed, held).map_err(|error| unwritable(io::Error::other(error)))?;
        fs::write(&path, made).map_err(unwritable)?;
        written += 1;
    }
    Ok(written)
}
