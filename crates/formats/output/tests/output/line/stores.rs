// SPDX-License-Identifier: Apache-2.0
//! The program's own reasons of a store against the command line's tables, and what each writes.

use kinegraph_output::{StoreRefusal, StoreRefused, StoreUnreachable};
use serde_json::{Value, json};

use crate::tables::{quoted, table};

/// The page that states the reasons, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// The cases of `why` that the page states and that this build does not write: each is added by what first writes it.
const NOT_WRITTEN: [&str; 2] = ["not_verified", "other_runner"];

/// The keys that only a `postgres` store writes, which this build does not, and the kinds of store that a cell of keys quotes beside its keys.
const NOT_KEYS: [&str; 5] = ["sqlstate", "schema", "host", "sqlite", "postgres"];

/// Returns the words that a cell of keys quotes and that this build writes as keys.
fn keys(cell: &str) -> Vec<String> {
    quoted(cell)
        .into_iter()
        .filter(|quoted| !NOT_KEYS.contains(&quoted.as_str()))
        .collect()
}

/// Returns the keys that `details` write, in their order.
fn written(details: &impl serde::Serialize) -> Vec<String> {
    let Value::Object(written) = serde_json::to_value(details).unwrap() else {
        return Vec::new();
    };
    written.keys().cloned().collect()
}

/// Returns a case of each `why` that this build writes, in the type's order, each with every key that it can write.
fn every_why() -> Vec<StoreRefused> {
    let path = "/srv/kinegraph/store.db".to_owned();
    vec![
        StoreRefused::Memory,
        StoreRefused::NotAStore { path: path.clone() },
        StoreRefused::NotAdmitted { path: path.clone() },
        StoreRefused::InUse,
        StoreRefused::NotMade { path },
        StoreRefused::Version {
            server_version: 2,
            store_version: Some(4),
        },
    ]
}

/// Returns a refusal for each of the two reasons.
fn both() -> [StoreRefusal; 2] {
    [
        StoreRefusal::Refused(StoreRefused::InUse),
        StoreRefusal::Unreachable(StoreUnreachable {
            why: "disk I/O error".to_owned(),
        }),
    ]
}

/// Returns the rows of the program's own reasons that `page` gives for a store, each as its name, its code and the keys of its details that this build writes; or none where a row has another form.
fn tabled_reasons(page: &str) -> Option<Vec<(String, String, Vec<String>)>> {
    let rows = table(page, "| Reason | Code | Given where |")?;
    rows.iter()
        .skip(1)
        .filter(|cells| cells.get(1).is_some_and(|name| name.contains("`store_")))
        .map(|cells| {
            let [_, name, code, _, details, _] = cells.as_slice() else {
                return None;
            };
            Some((
                quoted(name).first()?.clone(),
                quoted(code).first()?.clone(),
                keys(details),
            ))
        })
        .collect()
}

/// Returns the rows of the page's table of `why` that this build writes, each as its name and the keys beside it that this build writes; or none where a row has another form.
fn tabled_whys(page: &str) -> Option<Vec<(String, Vec<String>)>> {
    let rows = table(page, "| Stage | `why` |")?;
    rows.iter()
        .skip(1)
        .map(|cells| {
            let [_, _, why, _, beside, _] = cells.as_slice() else {
                return None;
            };
            Some((quoted(why).first()?.clone(), keys(beside)))
        })
        .filter(|row| {
            row.as_ref()
                .is_none_or(|(why, _)| !NOT_WRITTEN.contains(&why.as_str()))
        })
        .collect()
}

/// Returns the reasons as the type states them: each name, its code and the keys of its details.
fn typed_reasons() -> Vec<(String, String, Vec<String>)> {
    both()
        .iter()
        .map(|refusal| {
            let keys = match refusal {
                StoreRefusal::Refused(_) => vec!["why".to_owned()],
                StoreRefusal::Unreachable(unreachable) => written(unreachable),
            };
            (
                refusal.reason().to_owned(),
                refusal.class().name().to_owned(),
                keys,
            )
        })
        .collect()
}

/// Returns each `why` as the type writes it: its name, and the keys beside it.
fn typed_whys() -> Vec<(String, Vec<String>)> {
    every_why()
        .iter()
        .map(|refused| {
            let beside = written(refused)
                .into_iter()
                .filter(|key| key != "why")
                .collect();
            (refused.why().to_owned(), beside)
        })
        .collect()
}

/// The two reasons of a store are the command line's rows of them, each with its code and the keys of its details that this build writes.
///
/// Scenario: the table of the program's own reasons of `docs/spec/cli.md` §5 is read for its rows of a store, and compared with the two cases of the type.
///
/// Expected behavior:
/// - `store_refused` is `refused`, with `why`;
/// - `store_unreachable` is `transient`, with `why`, `sqlstate` being a `postgres` database's alone.
#[test]
fn the_reasons_of_a_store_are_the_command_lines_rows() {
    assert_eq!(Some(typed_reasons()), tabled_reasons(CLI));
}

/// Each `why` that this build writes is a row of the page's table, in its order, with the keys beside it that this build writes; the page's other two are named as not written.
///
/// Scenario: the table of `why` of `docs/spec/cli.md` §5 is read, the rows of `not_verified` and `other_runner` left out, and compared with a case of each `why` that the type holds, every key of it written.
///
/// Expected behavior:
/// - the six are `memory`, `not_a_store`, `not_admitted`, `in_use`, `not_made` and `version`, in that order;
/// - each writes the keys that its row gives, but for those that only a `postgres` store gives.
#[test]
fn each_why_is_a_row_of_the_command_lines_table() {
    let typed = typed_whys();

    assert_eq!(
        typed
            .iter()
            .map(|(why, _)| why.as_str())
            .collect::<Vec<_>>(),
        [
            "memory",
            "not_a_store",
            "not_admitted",
            "in_use",
            "not_made",
            "version"
        ]
    );
    assert_eq!(Some(typed), tabled_whys(CLI));
}

/// A row that the type does not state is found: another code, a key more, a `why` more, and a `why` in another place.
///
/// Scenario: the page's two tables are planted with one change at a time, and compared with the type.
///
/// Expected behavior:
/// - each planted table differs from the type.
#[test]
fn a_planted_table_of_a_store_differs() {
    let reasons = [
        (
            "| `store_unreachable` | `transient` |",
            "| `store_unreachable` | `refused` |",
        ),
        (
            "| `why`, and `sqlstate` where the database gave one |",
            "| `why`, `path`, and `sqlstate` where the database gave one |",
        ),
    ];
    for (row, with) in reasons {
        let planted = CLI.replacen(row, with, 1);
        assert_ne!(planted, CLI, "{row} is no longer on the page");
        assert_ne!(tabled_reasons(&planted), Some(typed_reasons()), "{with}");
    }
    let whys = [
        (
            "| reading | `version` |",
            "| reading | `gone` | the store is gone | |\n| reading | `version` |",
        ),
        (
            "| `server_version`, and",
            "| `server_version`, `build`, and",
        ),
        (
            "| any | `not_a_store` |",
            "| any | `in_use` | it is held | |\n| any | `not_a_store` |",
        ),
    ];
    for (row, with) in whys {
        let planted = CLI.replacen(row, with, 1);
        assert_ne!(planted, CLI, "{row} is no longer on the page");
        assert_ne!(tabled_whys(&planted), Some(typed_whys()), "{with}");
    }
}

/// Each refusal writes its details as the line's `error` holds them: `why` first, then the keys beside it, a store's version left out where there is no store.
///
/// Scenario: a refusal of each `why`, one of `version` with no store's version, and one of `store_unreachable` are written as JSON.
///
/// Expected behavior:
/// - each writes exactly the object below.
#[test]
fn each_refusal_writes_its_details() {
    let written: Vec<Value> = (every_why().into_iter().map(StoreRefusal::Refused))
        .chain([
            StoreRefusal::Refused(StoreRefused::Version {
                server_version: 2,
                store_version: None,
            }),
            StoreRefusal::Unreachable(StoreUnreachable {
                why: "disk I/O error".to_owned(),
            }),
        ])
        .map(|refusal| serde_json::to_value(refusal).unwrap())
        .collect();

    assert_eq!(
        written,
        [
            json!({"why": "memory"}),
            json!({"why": "not_a_store", "path": "/srv/kinegraph/store.db"}),
            json!({"why": "not_admitted", "path": "/srv/kinegraph/store.db"}),
            json!({"why": "in_use"}),
            json!({"why": "not_made", "path": "/srv/kinegraph/store.db"}),
            json!({"why": "version", "server_version": 2, "store_version": 4}),
            json!({"why": "version", "server_version": 2}),
            json!({"why": "disk I/O error"}),
        ]
    );
}

/// Each reason of a store has a message and a fix of its own, each one sentence, and its fix names every `why` that this build writes.
///
/// Scenario: the message and the fix of both reasons are read.
///
/// Expected behavior:
/// - each opens with a capital and ends with a full stop, and holds no line feed;
/// - the two messages differ, and so do the two fixes, and no fix is its message;
/// - `store_refused`'s fix names each `why` in backticks.
#[test]
fn each_reason_of_a_store_has_two_sentences_of_its_own() {
    let [refused, unreachable] = both();
    for refusal in [&refused, &unreachable] {
        for sentence in [refusal.message(), refusal.fix()] {
            assert!(
                sentence.starts_with(|first: char| first.is_ascii_uppercase())
                    && sentence.ends_with('.')
                    && !sentence.contains('\n'),
                "{}: {sentence}",
                refusal.reason()
            );
        }
        assert_ne!(refusal.message(), refusal.fix());
    }
    assert_ne!(refused.message(), unreachable.message());
    assert_ne!(refused.fix(), unreachable.fix());
    let named = quoted(refused.fix());
    for why in every_why() {
        assert!(
            named.iter().any(|quoted| quoted == why.why()),
            "{}",
            why.why()
        );
    }
}
