// SPDX-License-Identifier: Apache-2.0
//! What the tests of the line, of `describe` and of `doctor`'s checks share: the keys that a value writes, which all three take; the next action that describes the program, which the line's take; and the rows of command line §5's table of a refused store with the keys that a cell of §5 quotes, which the line's tests of a store take.

use kinegraph_output::NextAction;
use serde::Serialize;
use serde_json::Value;

use crate::tables::{quoted, table};

/// Returns the keys that `value` writes, in its order; none where it writes no object.
pub(crate) fn keys(value: &impl Serialize) -> Vec<String> {
    let Ok(Value::Object(keys)) = serde_json::to_value(value) else {
        return Vec::new();
    };
    keys.keys().cloned().collect()
}

/// Returns the next action that describes the program.
pub(crate) fn describe() -> NextAction {
    NextAction {
        command: "kinegraph describe".to_owned(),
        description: "Describe the program: its version, and every leaf of its tree.".to_owned(),
    }
}

/// The kinds of store, which a cell of keys of command line §5 names beside its keys.
const KINDS: [&str; 3] = ["memory", "sqlite", "postgres"];

/// Returns the keys that a cell of keys of command line §5 quotes, in its order: each quoted word of lower-case letters and underscores that is no kind of store, so never a setting's name as SQLite writes it or a database's code.
pub(crate) fn cell_keys(cell: &str) -> Vec<String> {
    quoted(cell)
        .into_iter()
        .filter(|word| {
            word.chars()
                .all(|letter| letter.is_ascii_lowercase() || letter == '_')
        })
        .filter(|word| !KINDS.contains(&word.as_str()))
        .collect()
}

/// A row of command line §5's table of a refused store.
pub(crate) struct Why {
    /// The stage that gives it: `reaching`, `holding`, `reading`, `any`, or `holding, or any`.
    pub(crate) stage: String,
    /// Its word.
    pub(crate) word: String,
    /// Where it is given, as the page writes it.
    pub(crate) given: String,
    /// The keys beside it, as [`cell_keys`] reads them from its last cell.
    pub(crate) keys: Vec<String>,
    /// Its last cell, the keys beside it.
    pub(crate) beside: String,
}

/// Returns the rows of `page`'s table of a refused store, in its order; none where it has no such table, or a row has another form.
pub(crate) fn whys(page: &str) -> Option<Vec<Why>> {
    let rows = table(page, "| Stage | `why` |")?;
    rows.iter()
        .skip(1)
        .map(|cells| {
            let [_, stage, why, given, beside, _] = cells.as_slice() else {
                return None;
            };
            Some(Why {
                stage: stage.clone(),
                word: quoted(why).first()?.clone(),
                given: given.clone(),
                keys: cell_keys(beside),
                beside: beside.clone(),
            })
        })
        .collect()
}
