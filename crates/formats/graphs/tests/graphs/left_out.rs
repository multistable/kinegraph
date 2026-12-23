// SPDX-License-Identifier: Apache-2.0
//! What a retry's fields and `timeout_seconds` take where both the node and its kind's manifest leave them out, against document §2's table of `retry` and its line on `timeout_seconds`, read from the page.

use kinegraph_graphs::Exhausted;
use kinegraph_graphs::bounds::{
    ATTEMPTS_LEFT_OUT, FACTOR_LEFT_OUT, FIRST_SECONDS_LEFT_OUT, HOLD_SECONDS_LEFT_OUT,
    TIMEOUT_SECONDS_LEFT_OUT,
};

use crate::tables::table;

/// The page of documents.
const PAGE: &str = include_str!("../../../../../docs/spec/document.md");

/// Returns the cell of the column "Left out" of document §2's table of `retry`, in the row of `field`, or none where the table or the row is not where the page puts it.
fn left_out(field: &str) -> Option<String> {
    let rows = table(PAGE, "| Field | What it holds | Left out |")?;
    let named = format!("`{field}`");
    let row = rows.iter().find(|cells| cells.get(1) == Some(&named))?;
    row.get(3).cloned()
}

/// Returns what the page's line on `timeout_seconds` says it is where the node and its manifest both leave it out, or none where the line does not say it.
fn timeout_left_out() -> Option<&'static str> {
    let line = PAGE
        .lines()
        .find(|line| line.starts_with("`timeout_seconds` is an integer of seconds"))?;
    let after = line.get(line.find("and is ")? + "and is ".len()..)?;
    after
        .split(" where the node and its manifest both leave it out")
        .next()
}

/// Each value that a retry's field and `timeout_seconds` take where both the node and its kind's manifest leave them out is the one that document §2 writes, so that the published language states each once and as the page does.
///
/// Scenario: document §2's table of `retry` is read for its column "Left out", in the rows of `attempts`, `first_seconds`, `factor`, `exhausted` and `hold_seconds`; and its line on `timeout_seconds` for what it is where both leave it out.
///
/// Expected behavior:
/// - the page writes `3` for `ATTEMPTS_LEFT_OUT`, `1` for `FIRST_SECONDS_LEFT_OUT` and `2` for `FACTOR_LEFT_OUT`;
/// - it writes `` `fail` `` for `Exhausted::LEFT_OUT`, as its word;
/// - it writes `259,200` for `HOLD_SECONDS_LEFT_OUT`, read with its digits alone;
/// - its line on `timeout_seconds` writes `60` for `TIMEOUT_SECONDS_LEFT_OUT`.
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
    let hold = left_out("hold_seconds").map(|cell| cell.replace(',', ""));
    assert_eq!(hold, Some(HOLD_SECONDS_LEFT_OUT.to_string()));
    assert_eq!(
        timeout_left_out(),
        Some(TIMEOUT_SECONDS_LEFT_OUT.to_string().as_str())
    );
}
