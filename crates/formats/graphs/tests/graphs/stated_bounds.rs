// SPDX-License-Identifier: Apache-2.0
//! Each bound that `bounds` names, against the page that states it, read from the page: the most characters of a node's label and the bounds of a wait's `duration_seconds`, against the row `label` of document §2's table of a node's fields and the row `duration_seconds` of kinds §4's table of `wait`; the bounds of a held firing's window, against the row `hold_seconds` of document §2's table of `retry`; and the bounds of an expression, a predicate and a pattern, against the sentences of bounds §2.

use kinegraph_graphs::bounds::{
    LEAST_HOLD_SECONDS, LEAST_WAIT_SECONDS, MOST_EXPRESSION_CHARACTERS, MOST_EXPRESSION_DEPTH,
    MOST_HOLD_SECONDS, MOST_LABEL_CHARACTERS, MOST_PATTERN_BUILT, MOST_PATTERN_CHARACTERS,
    MOST_PREDICATE_DEPTH, MOST_WAIT_SECONDS,
};

use crate::pages::{after, between, number, row, section};

/// The page of documents.
const DOCUMENT: &str = include_str!("../../../../../docs/spec/document.md");

/// The page of kinegraph's own kinds.
const KINDS: &str = include_str!("../../../../../docs/spec/kinds.md");

/// The page of the language's bounds.
const BOUNDS: &str = include_str!("../../../../../docs/spec/bounds.md");

/// Returns the two numbers that `text` writes as one number, " to " and another, each read alone as [`number`] reads it; none where it does not write them so.
fn range(text: &str) -> Option<(String, String)> {
    let (least, most) = text.split_once(" to ")?;
    Some((number(least)?, number(most)?))
}

/// Each bound of a node's label and of a wait's `duration_seconds` is the one that its page writes, so that the published language states each once and as the page does.
///
/// Scenario: the cell "What it holds" of the row `label` of document §2's table of a node's fields, and of the row `duration_seconds` of kinds §4's table of `wait`, read inside document §2 and inside `wait`'s own part of kinds §4, are read for the numbers that they write, each number alone with its grouping commas taken out.
///
/// Expected behavior:
/// - the cell of `label` writes `120`, after "of" and before "characters at most", for `MOST_LABEL_CHARACTERS`;
/// - the cell of `duration_seconds` writes, between "from" and ", which is 30 days", `1` before "to" for `LEAST_WAIT_SECONDS` and `2,592,000` after it for `MOST_WAIT_SECONDS`.
#[test]
fn each_bound_of_a_label_and_a_wait_is_what_its_page_writes() {
    let label = row(
        DOCUMENT,
        "## 2. Nodes",
        "| Field | What it holds | |",
        "label",
    );
    let most = (label.as_ref())
        .and_then(|cells| cells.get(2))
        .and_then(|cell| between(cell, " of ", " characters at most"))
        .and_then(number);
    assert_eq!(most, Some(MOST_LABEL_CHARACTERS.to_string()));
    let duration = section(KINDS, "## 4. A timer").and_then(|timer| {
        row(
            timer,
            "### wait",
            "| Field | What it holds |",
            "duration_seconds",
        )
    });
    let (least, most) = (duration.as_ref())
        .and_then(|cells| cells.get(2))
        .and_then(|cell| between(cell, " from ", ", which is 30 days"))
        .and_then(range)
        .unzip();
    assert_eq!(least, Some(LEAST_WAIT_SECONDS.to_string()));
    assert_eq!(most, Some(MOST_WAIT_SECONDS.to_string()));
}

/// Each bound of a held firing's window, of an expression, of a predicate and of a pattern is the one that its page writes, so that the published language states each once and as the page does.
///
/// Scenario: the cell "What it holds" of the row `hold_seconds` of document §2's table of `retry`, read inside its section, is read for the two numbers after "seconds from", and the sentences of bounds §2 for the number between the words that open and close each bound, each number alone with its grouping commas taken out.
///
/// Expected behavior:
/// - the cell of `hold_seconds` writes `60` before "to" for `LEAST_HOLD_SECONDS` and `2,592,000` after it for `MOST_HOLD_SECONDS`;
/// - bounds §2 writes `8,192` between "An expression is at most" and "characters" for `MOST_EXPRESSION_CHARACTERS`, and `64` between "its tree is at most" and "deep" for `MOST_EXPRESSION_DEPTH`;
/// - it writes `64` between "A predicate is at most" and "deep" for `MOST_PREDICATE_DEPTH`;
/// - it writes `8,192` between "a predicate's pattern is at most" and "characters" for `MOST_PATTERN_CHARACTERS`, and `10,485,760` between "builds to at most" and "bytes" for `MOST_PATTERN_BUILT`.
#[test]
fn each_bound_of_a_held_firing_an_expression_a_predicate_and_a_pattern_is_what_its_page_writes() {
    let hold = row(
        DOCUMENT,
        "## 2. Nodes",
        "| Field | What it holds | Left out |",
        "hold_seconds",
    );
    let (least, most) = (hold.as_ref())
        .and_then(|cells| cells.get(2))
        .and_then(|cell| after(cell, " seconds from "))
        .and_then(range)
        .unzip();
    assert_eq!(least, Some(LEAST_HOLD_SECONDS.to_string()));
    assert_eq!(most, Some(MOST_HOLD_SECONDS.to_string()));
    let expression = section(BOUNDS, "## 2. An expression");
    let said = |before: &str, until: &str| {
        expression
            .and_then(|text| between(text, before, until))
            .and_then(number)
    };
    assert_eq!(
        said("An expression is at most ", " characters"),
        Some(MOST_EXPRESSION_CHARACTERS.to_string())
    );
    assert_eq!(
        said("its tree is at most ", " deep"),
        Some(MOST_EXPRESSION_DEPTH.to_string())
    );
    assert_eq!(
        said("A predicate is at most ", " deep"),
        Some(MOST_PREDICATE_DEPTH.to_string())
    );
    assert_eq!(
        said("a predicate's pattern is at most ", " characters"),
        Some(MOST_PATTERN_CHARACTERS.to_string())
    );
    assert_eq!(
        said("builds to at most ", " bytes"),
        Some(MOST_PATTERN_BUILT.to_string())
    );
}
