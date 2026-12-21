// SPDX-License-Identifier: Apache-2.0
//! `differences.toml`: each case that this engine answers otherwise on purpose, and why. An entry is a table `[[difference]]` that names its cases by id in `cases`, and gives its reason in `why`.
//!
//! An entry explains at least one case that a filled slot answers otherwise, and names no case that is answered as recorded; and each case that is answered otherwise is named by an entry.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use toml::Spanned;

use crate::compare::Verdict;
use crate::finding::Finding;
use crate::folder::Recorded;
use crate::lists::{by_id, line_at};

/// The list's file, in the folder.
const NAME: &str = "differences.toml";

/// The list.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    /// Its entries.
    #[serde(default)]
    difference: Vec<Spanned<Entry>>,
}

/// One difference on purpose.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    /// The cases that it explains, by id.
    cases: Vec<Spanned<String>>,
    /// Why this engine answers them otherwise.
    why: String,
}

/// Returns what is wrong with the list, and each case answered otherwise that it does not explain.
pub(crate) fn check(root: &Path, judged: &[(Recorded, Verdict)]) -> Vec<Finding> {
    let path = root.join(NAME);
    let file = path.to_string_lossy().into_owned();
    // A list that is not there is the folder's finding.
    let text = fs::read_to_string(&path).unwrap_or_default();
    let mut findings = Vec::new();
    let mut found = |line: usize, what: String, fix: &str| {
        findings.push(Finding {
            rule: "differences",
            file: file.clone(),
            line,
            what,
            fix: fix.to_owned(),
        });
    };
    let list = match toml::from_str::<List>(&text) {
        Ok(list) => list,
        Err(error) => {
            let line = error.span().map_or(1, |span| line_at(&text, span.start));
            let what = format!("it is not a list of differences: {}", error.message());
            found(
                line,
                what,
                "Write each entry as a table `[[difference]]`, with the ids of its cases in `cases` and its reason in `why`.",
            );
            return findings;
        }
    };
    let cases = by_id(judged);
    let mut explained = BTreeSet::new();
    for entry in &list.difference {
        let line = line_at(&text, entry.span().start);
        let entry = entry.get_ref();
        if entry.why.trim().is_empty() {
            found(
                line,
                "the entry gives no reason".to_owned(),
                "Say in `why` why this engine answers its cases otherwise.",
            );
        }
        let mut explains = false;
        for named in &entry.cases {
            let id = named.get_ref().as_str();
            let at = line_at(&text, named.span().start);
            match cases.get(id).map(|(_, verdict)| verdict) {
                None => found(
                    at,
                    format!("`{id}` names no case of `vectors/`"),
                    "Take the id out of the entry.",
                ),
                Some(Verdict::Equal) => found(
                    at,
                    format!("the case `{id}` is answered as recorded, so it differs in nothing"),
                    "Take the id out of the entry.",
                ),
                Some(Verdict::Unequal(_)) => {
                    explains = true;
                    explained.insert(id);
                }
                Some(Verdict::Open) => {}
            }
        }
        if !explains {
            found(line, "the entry explains no case: none that it names is answered otherwise by a filled slot".to_owned(), "Take the entry out, and add it again once a filled slot answers one of its cases otherwise.");
        }
    }
    for (recorded, verdict) in judged {
        let id = recorded.case.id.as_str();
        if let Verdict::Unequal(unlike) = verdict
            && !explained.contains(id)
        {
            findings.push(Finding {
                rule: "unequal",
                file: recorded.file.clone(),
                line: recorded.line,
                what: format!("the case `{id}` is answered otherwise: {unlike}"),
                fix: format!("Mend the engine; or, where it answers otherwise on purpose, name the case in `{NAME}` with the reason."),
            });
        }
    }
    findings
}
