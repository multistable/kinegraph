// SPDX-License-Identifier: Apache-2.0
//! The seven codes against the command line's table of exit classes, and against the API's six classes.

use kinegraph_output::{Class, Code};

use crate::schemas::schema_at;
use crate::tables::{quoted, table};

/// The page that states the exit classes, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// Returns the rows of the table of exit classes that `page` holds, each as its exit class and its code, but the first, whose code is none; or none where a row has another form.
fn tabled(page: &str) -> Option<Vec<(u8, String)>> {
    let rows = table(page, "| Exit | Code | Meaning |")?;
    let (first, rest) = rows.get(1..)?.split_first()?;
    let [_, exit, none, _, _] = first.as_slice() else {
        return None;
    };
    if quoted(exit) != ["0"] || !none.starts_with("none") {
        return None;
    }
    rest.iter()
        .map(|cells| {
            let [_, exit, code, _, _] = cells.as_slice() else {
                return None;
            };
            Some((
                quoted(exit).first()?.parse().ok()?,
                quoted(code).first()?.clone(),
            ))
        })
        .collect()
}

/// Returns the codes as the type states them: each exit class and name, in the type's order.
fn typed() -> Vec<(u8, String)> {
    Code::ALL
        .into_iter()
        .map(|code| (code.exit_class(), code.name().to_owned()))
        .collect()
}

/// Each code exits with the class that the command line's table gives it, in the table's order, and `0` is a result's alone.
///
/// Scenario: the table of exit classes of `docs/spec/cli.md` §4 is read, and compared with every code that the type lists.
///
/// Expected behavior:
/// - the first row is `0`, with no code;
/// - the seven codes follow, each with the exit class of its row, from `1` to `7`.
#[test]
fn each_exit_class_is_the_one_that_section_4_gives_its_code() {
    assert_eq!(tabled(CLI), Some(typed()));
    assert_eq!(typed().len(), 7);
}

/// A table that the type does not state is found: two codes that swap their classes, a code more, and a result that exits otherwise than with `0`.
///
/// Scenario: the page's table is planted with one change at a time, and compared with the type.
///
/// Expected behavior:
/// - each planted table differs from the type.
#[test]
fn a_planted_table_of_exit_classes_differs() {
    let plants: [&[(&str, &str)]; 3] = [
        &[
            ("| `3` | `not_found` |", "| `3` | `refused` |"),
            ("| `4` | `refused` |", "| `4` | `not_found` |"),
        ],
        &[(
            "| `7` | `transient` |",
            "| `8` | `timed_out` | the leaf took too long |\n| `7` | `transient` |",
        )],
        &[("| `0` | none", "| `9` | none")],
    ];

    for plant in plants {
        let planted = plant.iter().fold(CLI.to_owned(), |page, (row, with)| {
            assert!(page.contains(row), "{row} is no longer on the page");
            page.replacen(row, with, 1)
        });
        assert_ne!(tabled(&planted), Some(typed()), "{plant:?}");
    }
}

/// A server's class is the code of its own name, and `usage` is no class's.
///
/// Scenario: each of the API's six classes is made a code.
///
/// Expected behavior:
/// - each code has its class's name;
/// - `usage` is the one code that no class gives.
#[test]
fn a_class_is_the_code_of_its_own_name() {
    let from_classes: Vec<Code> = Class::ALL.into_iter().map(Code::from).collect();

    for (class, code) in Class::ALL.into_iter().zip(&from_classes) {
        assert_eq!(class.name(), code.name());
    }
    let unmade: Vec<Code> = Code::ALL
        .into_iter()
        .filter(|code| !from_classes.contains(code))
        .collect();
    assert_eq!(unmade, [Code::Usage]);
}

/// A leaf's error states its `exit` from the least to the most exit class of the command line's table, so that it takes each code's class and no other.
///
/// Scenario: the definition `LeafError` of `contracts/schemas/leaf.v1.json` is read, and its `exit` compared with the exit classes of the table of `docs/spec/cli.md` §4.
///
/// Expected behavior:
/// - its `minimum` is the least class of the table's codes, `1`;
/// - its `maximum` is the most, `7`.
#[test]
fn a_leaf_errors_exit_is_from_the_least_to_the_most_class_of_section_4() {
    let classes: Vec<u8> = (tabled(CLI).unwrap().into_iter())
        .map(|(class, _)| class)
        .collect();
    let schema = schema_at("contracts/schemas/leaf.v1.json").unwrap();
    let exit = &schema["$defs"]["LeafError"]["properties"]["exit"];
    let stated = (exit["minimum"].as_u64(), exit["maximum"].as_u64());

    let bounds = (classes.iter().min(), classes.iter().max());
    assert_eq!(
        stated,
        (
            bounds.0.copied().map(u64::from),
            bounds.1.copied().map(u64::from)
        )
    );
    assert_eq!(stated, (Some(1), Some(7)));
}
