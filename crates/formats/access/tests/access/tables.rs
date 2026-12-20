// SPDX-License-Identifier: Apache-2.0
//! How a test reads a table of a page of `docs/spec`. It stands once, here, and the tests of other crates include it by its path.

/// Returns the words that a text writes in backticks, in its order.
pub(crate) fn quoted(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Returns the cells of each row of the table whose header opens with `header`, the header's own first, or none where the page has no such table.
///
/// A row's cells are those between its bars, trimmed, with an empty one before the first bar and after the last.
pub(crate) fn table(page: &str, header: &str) -> Option<Vec<Vec<String>>> {
    let start = page.find(header)?;
    let rows = page
        .get(start..)?
        .lines()
        .take_while(|line| line.starts_with('|'));
    Some(
        rows.filter(|line| !line.starts_with("|---") && !line.starts_with("|:"))
            .map(|line| line.split('|').map(|cell| cell.trim().to_owned()).collect())
            .collect(),
    )
}
