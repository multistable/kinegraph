// SPDX-License-Identifier: Apache-2.0
//! The six classes of a reason, against the API's table of them.

use kinegraph_output::Class;

use crate::tables::{quoted, table};

/// The page that states the classes, as the repository holds it.
const API: &str = include_str!("../../../../../docs/spec/api.md");

/// Returns the classes that the table of classes of `page` names, in its order, or none where the page has no such table or a row has another form.
fn tabled(page: &str) -> Option<Vec<String>> {
    let rows = table(page, "| Class | The client |")?;
    rows.iter()
        .skip(1)
        .map(|cells| quoted(cells.get(1)?).first().cloned())
        .collect()
}

/// The classes are those of the API's table, in its order.
///
/// Scenario: the table of classes of `docs/spec/api.md` §4 is read, and compared with the type's names, in order; then the page is planted with one class renamed.
///
/// Expected behavior:
/// - the six classes, in the table's order;
/// - the planted page differs from the type.
#[test]
fn the_classes_are_the_apis_table() {
    let named = Class::ALL.map(Class::name).map(str::to_owned).to_vec();

    assert_eq!(tabled(API), Some(named.clone()));
    let planted = API.replacen("| `transient` |", "| `retry` |", 1);
    assert_ne!(planted, API);
    assert_ne!(tabled(&planted), Some(named));
}
