// SPDX-License-Identifier: Apache-2.0
//! A path of the old format, `$.` and what it reads, written as this format writes one (converting §3, the rows on a path): a key that is not a plain name between backticks, an index between brackets however the old path wrote it, and each source that has another name here under that name.
//!
//! An old path is `$.`, the name of a source, and then keys and indexes joined by dots, each of them with indexes between brackets after it or with none. A key holds no space, no control character and none of `[`, `]`, `` ` ``, `"`, `'`, `{`, `}`, `(`, `)`, `,` and `$`; an index is a whole number, counted from the end where it is negative. What stands at once after `$.steps.` is a node's id, and so a key, of digits too. The page gives the old path no other form, so a text of any other is no path.

use std::fmt::Write as _;

/// The words that this format's paths read as values where they stand bare, and so write between backticks (document §4).
const VALUES: [&str; 4] = ["true", "false", "null", "undefined"];

/// An old path as this format writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Path {
    /// The path, with its `$.`.
    pub(crate) text: String,
    /// Whether the old path wrote an index between brackets, which the old engine read as a key.
    pub(crate) bracketed: bool,
}

/// A step of a path.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// A key of an object.
    Key(String),
    /// An index into a list.
    Index(i64),
}

/// Returns the path that `text`, the whole of it, is in the old format, as this format writes it, where it is one.
pub(crate) fn path(text: &str) -> Option<Path> {
    let mut steps = Vec::new();
    let mut bracketed = false;
    let nodes = [Step::Key("steps".to_owned())];
    for part in text.strip_prefix("$.")?.split('.') {
        let (name, mut indexes) = match part.split_once('[') {
            Some((name, _)) => (name, part.strip_prefix(name)?),
            None => (part, ""),
        };
        steps.push(match index(name).filter(|_| steps != nodes) {
            Some(index) => Step::Index(index),
            None if !name.is_empty() && !name.chars().any(barred) => Step::Key(name.to_owned()),
            None => return None,
        });
        while !indexes.is_empty() {
            let (inside, rest) = indexes.strip_prefix('[')?.split_once(']')?;
            steps.push(Step::Index(index(inside)?));
            bracketed = true;
            indexes = rest;
        }
    }
    let (source, rest) = sourced(&steps)?;
    let mut text = format!("$.{source}");
    for step in rest {
        // Writing to a text is never refused.
        let _written = match step {
            Step::Key(key) => write!(text, ".{}", named(key)),
            Step::Index(index) => write!(text, "[{index}]"),
        };
    }
    Some(Path { text, bracketed })
}

/// Returns the source that `steps` start at, as this format names it, and the steps after it; or none where they start at an index.
fn sourced(steps: &[Step]) -> Option<(String, &[Step])> {
    let (first, rest) = steps.split_first()?;
    let Step::Key(first) = first else {
        return None;
    };
    let renamed = match (first.as_str(), rest.first()) {
        ("workflow", Some(Step::Key(key))) => match key.as_str() {
            "id" => Some(("run.id", 1)),
            "spec_id" => Some(("run.revision", 1)),
            "started_at" => Some(("run.started_at", 1)),
            "call_depth" => Some(("run.depth", 1)),
            _ => None,
        },
        ("org_name", _) => Some(("space", 0)),
        ("now" | "now_iso", _) => Some(("run.started_at", 0)),
        _ => None,
    };
    match renamed {
        Some((name, taken)) => Some((name.to_owned(), rest.get(taken..).unwrap_or_default())),
        None => Some((named(first), rest)),
    }
}

/// Returns whether an old path's key cannot hold `character`.
fn barred(character: char) -> bool {
    character.is_whitespace() || character.is_control() || "[]`\"'{}(),$".contains(character)
}

/// Returns the index that `text` writes, where it writes one as JSON writes a whole number, but for `-0`.
fn index(text: &str) -> Option<i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let whole = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    let plain = whole && (text == "0" || !digits.starts_with('0'));
    text.parse().ok().filter(|_| plain)
}

/// Returns `key` as a path writes it: as it is where it is a plain name, and between backticks otherwise.
fn named(key: &str) -> String {
    let mut characters = key.chars();
    let opens =
        (characters.next()).is_some_and(|first| first.is_ascii_alphabetic() || first == '_');
    let plain = opens
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
        && !VALUES.contains(&key);
    if plain {
        key.to_owned()
    } else {
        format!("`{key}`")
    }
}

#[cfg(test)]
mod tests {
    use super::{Path, path};

    /// A path of the old format is written as this format writes one, and a text of another form is none.
    ///
    /// Scenario: a path of plain names; paths with a key that is no plain name, with each of the four words that a path reads as values, and with a key of digits that open with 0; reads of a node whose id is digits, with an index after a point below it, and with one between brackets after it; paths with an index written `.0`, `.-1`, `[0]`, and both; each source that has another name here, one with a key after it, and `$.workflow` with another key; and texts that are no path: without `$.`, with a space, with each of two control characters, with an empty key, with an index for a source, with a text between brackets, with a filter, and with an open bracket.
    ///
    /// Expected behavior:
    /// - each path is written as its row says, with its `$.`, and says whether it wrote an index between brackets;
    /// - each other text gives none.
    #[test]
    fn a_path_is_written_as_this_format_writes_one() {
        let cases = [
            ("$.input.data.id", "$.input.data.id", false),
            (
                "$.steps.fetch-order.output",
                "$.steps.`fetch-order`.output",
                false,
            ),
            ("$.input.true", "$.input.`true`", false),
            ("$.input.false", "$.input.`false`", false),
            ("$.input.null", "$.input.`null`", false),
            ("$.input.undefined", "$.input.`undefined`", false),
            ("$.input.007", "$.input.`007`", false),
            ("$.steps.2.output", "$.steps.`2`.output", false),
            ("$.steps.2.output.0", "$.steps.`2`.output[0]", false),
            ("$.steps.0[1]", "$.steps.`0`[1]", true),
            ("$.input.items.0.id", "$.input.items[0].id", false),
            ("$.input.items.-1", "$.input.items[-1]", false),
            ("$.input.items[0].id", "$.input.items[0].id", true),
            ("$.input.rows.0[1]", "$.input.rows[0][1]", true),
            ("$.workflow.id", "$.run.id", false),
            ("$.workflow.spec_id", "$.run.revision", false),
            ("$.workflow.started_at", "$.run.started_at", false),
            ("$.workflow.call_depth", "$.run.depth", false),
            ("$.workflow.name", "$.workflow.name", false),
            ("$.workflow", "$.workflow", false),
            ("$.org_name", "$.space", false),
            ("$.now", "$.run.started_at", false),
            ("$.now_iso", "$.run.started_at", false),
            ("$.subject.id", "$.subject.id", false),
        ];
        for (old, new, bracketed) in cases {
            let text = new.to_owned();
            assert_eq!(path(old), Some(Path { text, bracketed }), "{old}");
        }
        let others = [
            "input.id",
            "$input",
            "$.",
            "$.a b",
            "$.a\u{1}b",
            "$.a\u{7f}b",
            "$.a..b",
            "$.0.a",
            "$.a[\"b\"]",
            "$.a[b=1]",
            "$.a[0",
            "$.a[0]b",
            "$.a[-0]",
            "$.f(a)",
        ];
        for other in others {
            assert_eq!(path(other), None, "{other}");
        }
    }
}
