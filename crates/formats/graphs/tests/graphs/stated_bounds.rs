// SPDX-License-Identifier: Apache-2.0
//! Each bound that the published language states, against the page that states it, read from the page: the most characters of a node's label and the bounds of a wait's `duration_seconds`, against the row `label` of document §2's table of a node's fields and the row `duration_seconds` of kinds §4's table of `wait`; the bounds of a held firing's window, against the row `hold_seconds` of document §2's table of `retry`; and the bounds of an expression, a predicate and a pattern, against the sentences of bounds §2.

use kinegraph_graphs::bounds::{
    LEAST_HOLD_SECONDS, LEAST_WAIT_SECONDS, MOST_EXPRESSION_CHARACTERS, MOST_EXPRESSION_DEPTH,
    MOST_HOLD_SECONDS, MOST_LABEL_CHARACTERS, MOST_PATTERN_BUILT, MOST_PATTERN_CHARACTERS,
    MOST_PREDICATE_DEPTH, MOST_WAIT_SECONDS,
};

use crate::tables::table;

/// The page of documents.
const DOCUMENT: &str = include_str!("../../../../../docs/spec/document.md");

/// The page of kinegraph's own kinds.
const KINDS: &str = include_str!("../../../../../docs/spec/kinds.md");

/// The page of the language's bounds.
const BOUNDS: &str = include_str!("../../../../../docs/spec/bounds.md");

/// Returns the cell "What it holds" of the row of `field`, in the first table whose header opens with `header` after `section`, or none where the section, the table or the row is not where the page puts it.
fn holds(page: &str, section: &str, header: &str, field: &str) -> Option<String> {
    let after = page.get(page.find(section)?..)?;
    let rows = table(after, header)?;
    let named = format!("`{field}`");
    let row = rows.iter().find(|cells| cells.get(1) == Some(&named))?;
    row.get(2).cloned()
}

/// Returns the text of `cell` between `before` and the first `after` that follows it, or none where the cell does not say the two around it.
fn between<'a>(cell: &'a str, before: &str, after: &str) -> Option<&'a str> {
    let rest = cell.get(cell.find(before)? + before.len()..)?;
    rest.get(..rest.find(after)?)
}

/// Returns `text` with its digits alone, so that "2,592,000" reads as "2592000".
fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// Each bound of a node's label and of a wait's `duration_seconds` is the one that its page writes, so that the published language states each once and as the page does.
///
/// Scenario: the cell "What it holds" of the row `label` of document §2's table of a node's fields, and of the row `duration_seconds` of kinds §4's table of `wait`, are read for the numbers that they write, each with its digits alone.
///
/// Expected behavior:
/// - the cell of `label` writes `120`, after "of" and before "characters at most", for `MOST_LABEL_CHARACTERS`;
/// - the cell of `duration_seconds` writes, between "from" and ", which is 30 days", `1` before "to" for `LEAST_WAIT_SECONDS` and `2,592,000` after it for `MOST_WAIT_SECONDS`.
#[test]
fn each_bound_of_a_label_and_a_wait_is_what_its_page_writes() {
    let label = holds(
        DOCUMENT,
        "## 2. Nodes",
        "| Field | What it holds | |",
        "label",
    );
    let most = (label.as_deref()).and_then(|cell| between(cell, " of ", " characters at most"));
    assert_eq!(most.map(digits), Some(MOST_LABEL_CHARACTERS.to_string()));
    let duration = holds(
        KINDS,
        "### wait",
        "| Field | What it holds |",
        "duration_seconds",
    );
    let range =
        (duration.as_deref()).and_then(|cell| between(cell, " from ", ", which is 30 days"));
    let (least, most) = range.and_then(|range| range.split_once(" to ")).unzip();
    assert_eq!(least.map(digits), Some(LEAST_WAIT_SECONDS.to_string()));
    assert_eq!(most.map(digits), Some(MOST_WAIT_SECONDS.to_string()));
}

/// Returns the text of bounds §2, from its heading to the next, or none where the page does not hold the two headings.
fn bounds_section() -> Option<&'static str> {
    let start = BOUNDS.find("## 2. An expression")?;
    let rest = BOUNDS.get(start..)?;
    rest.get(..rest.find("## 3.")?)
}

/// Each bound of a held firing's window, of an expression, of a predicate and of a pattern is the one that its page writes, so that the published language states each once and as the page does.
///
/// Scenario: the cell "What it holds" of the row `hold_seconds` of document §2's table of `retry` is read for the two numbers after "seconds from", and the sentences of bounds §2 for the number between the words that open and close each bound, each with its digits alone.
///
/// Expected behavior:
/// - the cell of `hold_seconds` writes `60` before "to" for `LEAST_HOLD_SECONDS` and `2,592,000` after it for `MOST_HOLD_SECONDS`;
/// - bounds §2 writes `8,192` between "An expression is at most" and "characters" for `MOST_EXPRESSION_CHARACTERS`, and `64` between "its tree is at most" and "deep" for `MOST_EXPRESSION_DEPTH`;
/// - it writes `64` between "A predicate is at most" and "deep" for `MOST_PREDICATE_DEPTH`;
/// - it writes `8,192` between "pattern is at most" and "characters" for `MOST_PATTERN_CHARACTERS`, and `10,485,760` between "builds to at most" and "bytes" for `MOST_PATTERN_BUILT`.
#[test]
fn each_bound_of_a_held_firing_an_expression_a_predicate_and_a_pattern_is_what_its_page_writes() {
    let hold = holds(
        DOCUMENT,
        "## 2. Nodes",
        "| Field | What it holds | Left out |",
        "hold_seconds",
    );
    let range = (hold.as_deref())
        .and_then(|cell| cell.split_once(" seconds from "))
        .and_then(|(_, range)| range.split_once(" to "));
    let (least, most) = range.unzip();
    assert_eq!(least.map(digits), Some(LEAST_HOLD_SECONDS.to_string()));
    assert_eq!(most.map(digits), Some(MOST_HOLD_SECONDS.to_string()));
    let section = bounds_section();
    let said = |before: &str, after: &str| {
        section
            .and_then(|text| between(text, before, after))
            .map(digits)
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
        said("pattern is at most ", " characters"),
        Some(MOST_PATTERN_CHARACTERS.to_string())
    );
    assert_eq!(
        said("builds to at most ", " bytes"),
        Some(MOST_PATTERN_BUILT.to_string())
    );
}
