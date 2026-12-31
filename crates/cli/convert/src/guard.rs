// SPDX-License-Identifier: Apache-2.0
//! A guard of the old format (converting §3): a text, written in CEL, is left as it stood, since this format has no CEL; a predicate tree becomes a predicate, key for key, each subject written as a path of this format is.
//!
//! The two formats write the same 22 operators, each with the same keys beside it (document §4). One of these keys that its operator does not take is left where it holds a value, and goes where it is `null`, which says that nothing was stated; a `null` that an operator is to compare with is a value, and stays. A key of any other name is left, whatever it holds.

use output::{ChangeWord, LeftWhat};

use crate::fields::Made;
use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::path::path;
use crate::said::Said;

/// The keys that stand beside each operator, in the order of document §4's table.
const OPERATORS: [(&str, &[&str]); 22] = [
    ("and", &["conditions"]),
    ("or", &["conditions"]),
    ("not", &["condition"]),
    ("equals", &["subject", "value"]),
    ("not_equals", &["subject", "value"]),
    ("greater_than", &["subject", "value"]),
    ("greater_than_or_equal", &["subject", "value"]),
    ("less_than", &["subject", "value"]),
    ("less_than_or_equal", &["subject", "value"]),
    ("in", &["subject", "value"]),
    ("not_in", &["subject", "value"]),
    ("contains", &["subject", "value"]),
    ("not_contains", &["subject", "value"]),
    ("starts_with", &["subject", "value"]),
    ("ends_with", &["subject", "value"]),
    ("matches", &["subject", "value"]),
    ("exists", &["subject"]),
    ("not_exists", &["subject"]),
    ("is_null", &["subject"]),
    ("is_not_null", &["subject"]),
    ("is_truthy", &["subject"]),
    ("is_falsy", &["subject"]),
];

/// Returns the guard that `old` becomes, and says what goes with it.
pub(crate) fn guard(old: &Old, said: &mut Said) -> New {
    let takes = (old.member("op").and_then(Old::text)).and_then(|op| {
        let row = OPERATORS.iter().find(|(name, _)| *name == op);
        row.map(|(_, takes)| *takes)
    });
    if let (Some(takes), Some(members)) = (takes, old.members()) {
        return predicate(old, members, takes, said);
    }
    said.left(
        old,
        match old.json {
            Json::Text(_) => LeftWhat::Guard,
            Json::Null | Json::Bool(_) | Json::Number(_) | Json::List(_) | Json::Object(_) => {
                LeftWhat::Value
            }
        },
    );
    New::stood(old)
}

/// Returns the predicate that `old`, a tree of `members` whose operator takes the keys `takes`, becomes, its keys in the order of the file.
fn predicate(old: &Old, members: &[(String, Old)], takes: &[&str], said: &mut Said) -> New {
    let mut made = Made::default();
    for (key, held) in members {
        let named = takes.contains(&key.as_str());
        match key.as_str() {
            "op" => made.put(key, New::stood(held)),
            "conditions" if named => match held.items() {
                Some(items) => {
                    let items = items.iter().map(|item| guard(item, said)).collect();
                    made.put(key, New::list(items, Origin::of(held)));
                }
                None => made.leave(key, held, LeftWhat::Value, said),
            },
            "condition" if named => made.put(key, guard(held, said)),
            "subject" if named => match held.text().and_then(path) {
                Some(path) => {
                    if path.bracketed {
                        said.changed(held, ChangeWord::IndexReads);
                    }
                    made.put(key, New::text(&path.text, Origin::of(held)));
                }
                None => made.leave(key, held, LeftWhat::Value, said),
            },
            "value" if named => made.put(key, New::stood(held)),
            "conditions" | "condition" | "subject" | "value" if held.json == Json::Null => {}
            _ => made.leave(key, held, LeftWhat::Field, said),
        }
    }
    made.object(Origin::of(old))
}
