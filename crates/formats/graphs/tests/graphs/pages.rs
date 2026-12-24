// SPDX-License-Identifier: Apache-2.0
//! How the tests of this program read a page of `docs/spec`: a section, the row of a field in a table of it, the text after or between phrases, and the one number that a text writes, with the page of documents that both read. It stands once, here, for the two files of the program that read through it: `left_out.rs` and `stated_bounds.rs`.

use crate::tables::table;

/// The page of documents.
pub(crate) const DOCUMENT: &str = include_str!("../../../../../docs/spec/document.md");

/// Returns the section of `page` that opens at `heading`: from the heading to the next line that opens with `## `, or to the page's end, so that a `### ` heading does not end it; none where the page has no such heading.
pub(crate) fn section<'p>(page: &'p str, heading: &str) -> Option<&'p str> {
    let rest = page.get(page.find(heading)?..)?;
    let body = rest.get(heading.len()..)?;
    let end = body
        .find("\n## ")
        .map_or(rest.len(), |at| heading.len() + at + 1);
    rest.get(..end)
}

/// Returns the cells of the row of `field`, written in backticks in its first cell, in the first table whose header opens with `header` inside the section of `page` that opens at `heading`, as [`section`] cuts it; none where the section, the table or the row is not there.
pub(crate) fn row(page: &str, heading: &str, header: &str, field: &str) -> Option<Vec<String>> {
    let rows = table(section(page, heading)?, header)?;
    let named = format!("`{field}`");
    rows.into_iter().find(|cells| cells.get(1) == Some(&named))
}

/// Returns the text of `text` after `before`, or none where `before` does not stand in it exactly once.
pub(crate) fn after<'t>(text: &'t str, before: &str) -> Option<&'t str> {
    (text.matches(before).count() == 1).then_some(())?;
    text.get(text.find(before)? + before.len()..)
}

/// Returns the text of `text` between `before` and the first `until` that follows it, or none where `before` does not stand in it exactly once, or no `until` follows it.
pub(crate) fn between<'t>(text: &'t str, before: &str, until: &str) -> Option<&'t str> {
    let rest = after(text, before)?;
    rest.get(..rest.find(until)?)
}

/// Returns the one number that `text` writes, with its grouping commas taken out, so that "2,592,000" reads as "2592000"; none where the text holds anything beside one number. A number is digits alone, or a first group of one to three digits and then groups of exactly three, each after a comma, so that "1,20" and "25,9200" are none.
pub(crate) fn number(text: &str) -> Option<String> {
    let digits = |group: &str| !group.is_empty() && group.chars().all(|c| c.is_ascii_digit());
    let mut groups = text.split(',');
    let first = groups.next()?;
    let grouped = !text.contains(',')
        || (first.len() <= 3 && groups.all(|group| group.len() == 3 && digits(group)));
    (digits(first) && grouped).then(|| text.replace(',', ""))
}
