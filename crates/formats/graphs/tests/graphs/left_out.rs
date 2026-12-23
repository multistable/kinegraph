// SPDX-License-Identifier: Apache-2.0
//! What a retry's fields and `timeout_seconds` take where both the node and its kind's manifest leave them out, and what a node's `join` and `on_error` are where it leaves them out, against document §2's table of `retry`, its line on `timeout_seconds` and its table of a node's fields, read from the page.

use kinegraph_graphs::bounds::{
    ATTEMPTS_LEFT_OUT, FACTOR_LEFT_OUT, FIRST_SECONDS_LEFT_OUT, HOLD_SECONDS_LEFT_OUT,
    TIMEOUT_SECONDS_LEFT_OUT,
};
use kinegraph_graphs::{Exhausted, Join, OnError};

use crate::pages::{between, number, row, section};

/// The page of documents.
const PAGE: &str = include_str!("../../../../../docs/spec/document.md");

/// Returns the cell of the column "Left out" of document §2's table of `retry`, in the row of `field`, read inside document §2 as [`row`] reads it; none where the section, the table or the row is not there.
fn left_out(field: &str) -> Option<String> {
    let cells = row(
        PAGE,
        "## 2. Nodes",
        "| Field | What it holds | Left out |",
        field,
    )?;
    cells.get(3).cloned()
}

/// Returns the word in backticks that ends the cell "What it holds" of document §2's table of a node's fields, in the row of `field`, read inside document §2 as [`row`] reads it, after "Left out" and ", it is"; none where the section, the table, the row or the words are not there, or where anything follows the word.
fn node_left_out(field: &str) -> Option<String> {
    let cells = row(PAGE, "## 2. Nodes", "| Field | What it holds | |", field)?;
    let holds = cells.get(2)?;
    let left_out = holds.get(holds.find("Left out")?..)?;
    let said = left_out.get(left_out.find(", it is ")? + ", it is ".len()..)?;
    let word = said.strip_prefix('`')?.strip_suffix('`')?;
    (!word.contains('`')).then(|| word.to_owned())
}

/// Returns the number that document §2's line on `timeout_seconds` says it is where the node and its manifest both leave it out, read inside document §2 as [`section`] cuts it and as [`number`] reads it; none where the section, the line or the words around the number are not there.
fn timeout_left_out() -> Option<String> {
    let opening = "`timeout_seconds` is an integer of seconds from 1 to 4,294,967,295, and is ";
    let closing = " where the node and its manifest both leave it out";
    section(PAGE, "## 2. Nodes")
        .and_then(|nodes| between(nodes, opening, closing))
        .and_then(number)
}

/// Each value that a retry's field and `timeout_seconds` take where both the node and its kind's manifest leave them out, and a node's `join` and `on_error` where it leaves them out, is the one that document §2 writes, so that the published language states each once and as the page does.
///
/// Scenario: document §2's table of `retry` is read for its column "Left out", in the rows of `attempts`, `first_seconds`, `factor`, `exhausted` and `hold_seconds`; its line on `timeout_seconds` for what it is where both leave it out; and its table of a node's fields for the word that the cells of `join` and `on_error` write after "Left out" and ", it is".
///
/// Expected behavior:
/// - the page writes `3` for `ATTEMPTS_LEFT_OUT`, `1` for `FIRST_SECONDS_LEFT_OUT` and `2` for `FACTOR_LEFT_OUT`;
/// - it writes `` `fail` `` for `Exhausted::LEFT_OUT`, as its word;
/// - it writes `259,200` for `HOLD_SECONDS_LEFT_OUT`, read as one number with its grouping commas taken out;
/// - its line on `timeout_seconds` writes `60` for `TIMEOUT_SECONDS_LEFT_OUT`;
/// - the cell of `join` writes `all_success` for `Join::LEFT_OUT`, and the cell of `on_error` writes `fail_run` for `OnError::LEFT_OUT`, each as its word.
#[test]
fn what_is_taken_where_a_field_is_left_out_is_what_the_page_writes() {
    assert_eq!(left_out("attempts"), Some(ATTEMPTS_LEFT_OUT.to_string()));
    assert_eq!(
        left_out("first_seconds"),
        Some(FIRST_SECONDS_LEFT_OUT.to_string())
    );
    assert_eq!(left_out("factor"), Some(FACTOR_LEFT_OUT.to_string()));
    assert_eq!(
        left_out("exhausted"),
        Some(format!("`{}`", Exhausted::LEFT_OUT.word()))
    );
    let hold = left_out("hold_seconds").and_then(|cell| number(&cell));
    assert_eq!(hold, Some(HOLD_SECONDS_LEFT_OUT.to_string()));
    assert_eq!(
        timeout_left_out(),
        Some(TIMEOUT_SECONDS_LEFT_OUT.to_string())
    );
    assert_eq!(
        node_left_out("join"),
        Some(Join::LEFT_OUT.word().to_owned())
    );
    assert_eq!(
        node_left_out("on_error"),
        Some(OnError::LEFT_OUT.word().to_owned())
    );
}
