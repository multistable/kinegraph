// SPDX-License-Identifier: Apache-2.0
//! `passed.txt`: the id of each case that this engine answers as recorded, a line each, in order. It only grows: a case that passed stays passed, and its id leaves the list only with the case, in the change that takes the case out of `vectors/`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::compare::Verdict;
use crate::finding::Finding;
use crate::folder::{Recorded, Unjudged};
use crate::git::AtBase;
use crate::lists::{ById, by_id};

/// The list's file, in the folder.
pub(crate) const NAME: &str = "passed.txt";

/// The command that writes the list.
const WRITE: &str = "cargo run --package replay -- write conformance";

/// Returns what is wrong with the list, against what it held at `base`, and each id that left it with its case.
pub(crate) fn check(
    root: &Path,
    judged: &[(Recorded, Verdict)],
    base: &AtBase,
) -> (Vec<Finding>, Vec<String>) {
    let path = root.join(NAME);
    let file = path.to_string_lossy().into_owned();
    // A list that is not there is the folder's finding.
    let text = fs::read_to_string(&path).unwrap_or_default();
    let cases = by_id(judged);
    let mut findings = Vec::new();
    let mut found = |line: usize, what: String, fix: &str| {
        findings.push(Finding {
            rule: "passed",
            file: file.clone(),
            line,
            what,
            fix: fix.to_owned(),
        });
    };
    let mut listed = BTreeSet::new();
    let mut previous = "";
    for (index, id) in text.split_terminator('\n').enumerate() {
        let line = index + 1;
        if index > 0 && previous >= id {
            let what = format!("`{id}` stands out of order, or twice");
            found(
                line,
                what,
                &format!("Run `{WRITE}`, which writes each id once, in order."),
            );
        }
        previous = id;
        listed.insert(id);
        match cases.get(id).map(|(_, verdict)| verdict) {
            None => found(
                line,
                format!("`{id}` names no case of `vectors/`"),
                "Take the line out: an id leaves the list with its case, in the change that takes the case out of `vectors/`.",
            ),
            Some(Verdict::Open) => found(
                line,
                format!("the case `{id}` passed, and its slot is not filled now"),
                "Fill its slot again: a case that passed stays passed.",
            ),
            Some(Verdict::Unequal(unlike)) => found(
                line,
                format!("the case `{id}` passed, and now {unlike}"),
                "Mend the engine: a case that passed stays passed.",
            ),
            Some(Verdict::Equal) => {}
        }
    }
    for (recorded, verdict) in judged {
        let id = recorded.case.id.as_str();
        if matches!(verdict, Verdict::Equal) && !listed.contains(id) {
            findings.push(Finding {
                rule: "passed",
                file: recorded.file.clone(),
                line: recorded.line,
                what: format!("the case `{id}` is answered as recorded, and `{NAME}` lacks it"),
                fix: format!("Run `{WRITE}`, which adds it."),
            });
        }
    }
    let left = shrunk(&file, &cases, &listed, base, &mut findings);
    (findings, left)
}

/// Adds a finding to `findings` for each id that the list held at `base` and lacks now, while its case is in the folder; returns each that left the list with its case.
fn shrunk(
    file: &str,
    cases: &ById<'_>,
    listed: &BTreeSet<&str>,
    base: &AtBase,
    findings: &mut Vec<Finding>,
) -> Vec<String> {
    let mut left = Vec::new();
    for id in base
        .text
        .as_deref()
        .unwrap_or_default()
        .split_terminator('\n')
    {
        if listed.contains(id) {
            continue;
        }
        if cases.contains_key(id) {
            findings.push(Finding {
                rule: "passed",
                file: file.to_owned(),
                line: 1,
                what: format!("`{NAME}` held `{id}` at the merge-base with `origin/main`, {}, and lacks it now", base.commit),
                fix: "Put it back: the list only grows, and an id leaves it only with its case.".to_owned(),
            });
        } else {
            left.push(format!("`{id}` left `{NAME}` with its case"));
        }
    }
    left
}

/// Writes the list: each id that it holds of a case in the folder, with each case that is answered as recorded, in order. Returns how many it holds, and how many of them are new. The list is written beside the old one and put in its place, so that one that cannot be written is left as it was.
///
/// # Errors
///
/// Where the list cannot be written.
pub(crate) fn write(
    root: &Path,
    judged: &[(Recorded, Verdict)],
) -> Result<(usize, usize), Unjudged> {
    let path = root.join(NAME);
    let text = fs::read_to_string(&path).unwrap_or_default();
    let cases = by_id(judged);
    let held: BTreeSet<&str> = text
        .split_terminator('\n')
        .filter(|id| cases.contains_key(id))
        .collect();
    let equal = judged
        .iter()
        .filter(|(_, verdict)| matches!(verdict, Verdict::Equal))
        .map(|(recorded, _)| recorded.case.id.as_str());
    let ids: BTreeSet<&str> = held.iter().copied().chain(equal).collect();
    let written = ids.iter().fold(String::new(), |mut text, id| {
        text.push_str(id);
        text.push('\n');
        text
    });
    let beside = root.join(format!("{NAME}.new"));
    let put = fs::write(&beside, written).and_then(|()| fs::rename(&beside, &path));
    if let Err(error) = put {
        // What stands beside it is this run's own: none is left to be taken for a file of the folder.
        let _ = fs::remove_file(&beside);
        return Err(Unjudged::Unwritable(
            path.to_string_lossy().into_owned(),
            error,
        ));
    }
    Ok((ids.len(), ids.len() - held.len()))
}
