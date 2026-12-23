// SPDX-License-Identifier: Apache-2.0
//! The program's own reasons of a store against the command line's tables, and what each writes.

use kinegraph_output::{MoveNotMade, StoreRefusal, StoreRefused, StoreUnreachable};
use serde_json::{Value, json};

use crate::tables::{quoted, table};

/// The page that states the reasons, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// The cases of `why` that the page states and that this build does not write: each is added by what first writes it.
const NOT_WRITTEN: [&str; 2] = ["not_verified", "other_runner"];

/// The keys that only a `postgres` store writes, which this build does not, and the kinds of store that a cell of keys quotes beside its keys.
const NOT_KEYS: [&str; 4] = ["sqlstate", "schema", "sqlite", "postgres"];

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

/// Returns a case of each `why` that this build writes, each with every key that it can write: `not_moved` twice, once with each of its two keys of which one is written.
fn every_why() -> Vec<StoreRefused> {
    std::iter::successors(after_why(None), |refused| after_why(Some(refused))).collect()
}

/// Returns the case of `why` that the test lists after `refused`, or the first where it is none: a match that names every case, so that a case added to the type does not build until it has an arm here. The walk lists a case only where another case's arm leads to it, so whoever adds a case leads the walk to it.
fn after_why(refused: Option<&StoreRefused>) -> Option<StoreRefused> {
    let path = "/srv/kinegraph/store.db".to_owned();
    match refused {
        None => Some(StoreRefused::Memory),
        Some(StoreRefused::Memory) => Some(StoreRefused::NotAStore { path }),
        Some(StoreRefused::NotAStore { path: _ }) => Some(StoreRefused::NotAdmitted {
            path,
            setting: Some("journal_mode"),
        }),
        Some(StoreRefused::NotAdmitted {
            path: _,
            setting: _,
        }) => Some(StoreRefused::InUse),
        Some(StoreRefused::InUse) => Some(StoreRefused::NotMade { path }),
        Some(StoreRefused::NotMade { path: _ }) => Some(StoreRefused::Version {
            server_version: 2,
            store_version: Some(4),
        }),
        Some(StoreRefused::Version {
            server_version: _,
            store_version: _,
        }) => Some(StoreRefused::NotMoved {
            server_version: 1,
            store_version: 0,
            cause: MoveNotMade::Failed {
                said: "table releases_deployments already exists".to_owned(),
            },
        }),
        Some(StoreRefused::NotMoved {
            server_version: _,
            store_version: _,
            cause: MoveNotMade::Failed { said: _ },
        }) => Some(StoreRefused::NotMoved {
            server_version: 2,
            store_version: 1,
            cause: MoveNotMade::Dangling {
                table: "releases_live".to_owned(),
            },
        }),
        Some(StoreRefused::NotMoved {
            server_version: _,
            store_version: _,
            cause: MoveNotMade::Dangling { table: _ },
        }) => None,
    }
}

/// Returns a refusal of each of the two reasons.
fn both() -> Vec<StoreRefusal> {
    std::iter::successors(after_reason(None), |refusal| after_reason(Some(refusal))).collect()
}

/// Returns the reason that the test lists after `refusal`, or the first where it is none: a match that names every case, so that a reason added to the type does not build until it has an arm here. The walk lists a reason only where another reason's arm leads to it, so whoever adds a reason leads the walk to it.
fn after_reason(refusal: Option<&StoreRefusal>) -> Option<StoreRefusal> {
    match refusal {
        None => Some(StoreRefusal::Refused(StoreRefused::InUse)),
        Some(StoreRefusal::Refused(_)) => Some(StoreRefusal::Unreachable(StoreUnreachable {
            why: "disk I/O error".to_owned(),
        })),
        Some(StoreRefusal::Unreachable(_)) => None,
    }
}

/// Returns the name of the case of `why` that `refused` writes.
fn why(refused: &StoreRefused) -> String {
    let written = serde_json::to_value(refused).unwrap();
    written["why"].as_str().unwrap().to_owned()
}

/// Returns the rows of the program's own reasons that `page` gives for a store, each as its name, its code and the keys of its details that this build writes, in the order of their names; or none where a row has another form.
fn tabled_reasons(page: &str) -> Option<Vec<(String, String, Vec<String>)>> {
    let rows = table(page, "| Reason | Code | Given where |")?;
    let mut tabled = rows
        .iter()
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
        .collect::<Option<Vec<_>>>()?;
    tabled.sort();
    Some(tabled)
}

/// Returns the rows of the page's table of `why` that this build writes, each as its name and the keys beside it that this build writes, in the order of their names; or none where a row has another form.
fn tabled_whys(page: &str) -> Option<Vec<(String, Vec<String>)>> {
    let rows = table(page, "| Stage | `why` |")?;
    let mut tabled = rows
        .iter()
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
        .collect::<Option<Vec<_>>>()?;
    tabled.sort();
    Some(tabled)
}

/// Returns the reasons as the type states them: each name, its code and the keys of its details, in the order of their names.
fn typed_reasons() -> Vec<(String, String, Vec<String>)> {
    let mut typed: Vec<_> = both()
        .iter()
        .map(|refusal| {
            let keys = match refusal {
                StoreRefusal::Refused(_) => vec!["why".to_owned()],
                StoreRefusal::Unreachable(unreachable) => written(unreachable),
            };
            (
                refusal.reason().to_owned(),
                refusal.code().name().to_owned(),
                keys,
            )
        })
        .collect();
    typed.sort();
    typed
}

/// Returns each `why` as the type writes it, its name and the keys beside it, in the order of their names: the keys of two cases of one `why` are one list, each key once, in the order in which the cases write them.
fn typed_whys() -> Vec<(String, Vec<String>)> {
    let mut typed: Vec<(String, Vec<String>)> = Vec::new();
    for refused in every_why() {
        let name = why(&refused);
        let beside = written(&refused).into_iter().filter(|key| key != "why");
        match typed.iter_mut().find(|(named, _)| *named == name) {
            Some((_, keys)) => {
                for key in beside {
                    if !keys.contains(&key) {
                        keys.push(key);
                    }
                }
            }
            None => typed.push((name, beside.collect())),
        }
    }
    typed.sort();
    typed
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

/// Each `why` that this build writes is a row of the page's table, with the keys beside it that this build writes, and each row is one that it writes, but for the page's two that are named as not written.
///
/// Scenario: the table of `why` of `docs/spec/cli.md` §5 is read, the rows of `not_verified` and `other_runner` left out, and compared with a case of each `why` that the type holds, every key of it written, each name read from what it writes.
///
/// Expected behavior:
/// - the two hold the same names;
/// - each writes the keys that its row gives, but for those that only a `postgres` store gives.
#[test]
fn each_why_is_a_row_of_the_command_lines_table() {
    assert_eq!(Some(typed_whys()), tabled_whys(CLI));
}

/// A row that the type does not state is found: another code, a key more, and a `why` more.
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
    ];
    for (row, with) in whys {
        let planted = CLI.replacen(row, with, 1);
        assert_ne!(planted, CLI, "{row} is no longer on the page");
        assert_ne!(tabled_whys(&planted), Some(typed_whys()), "{with}");
    }
}

/// The details of each refusal are written as the line's `error` holds them, a store's version left out where there is no store, a setting where none is why, and of a move not made only the key that says why.
///
/// Scenario: the details of each `why`, of `not_admitted` with no setting, of `version` with no store's version, and of `store_unreachable` are written as JSON.
///
/// Expected behavior:
/// - each writes exactly the object below.
#[test]
fn each_refusal_writes_its_details() {
    let mut written: Vec<Value> = (every_why().iter())
        .chain([
            &StoreRefused::NotAdmitted {
                path: "/srv/kinegraph/store.db".to_owned(),
                setting: None,
            },
            &StoreRefused::Version {
                server_version: 2,
                store_version: None,
            },
        ])
        .map(|refused| serde_json::to_value(refused).unwrap())
        .collect();
    written.push(
        serde_json::to_value(StoreUnreachable {
            why: "disk I/O error".to_owned(),
        })
        .unwrap(),
    );

    assert_eq!(
        written,
        [
            json!({"why": "memory"}),
            json!({"why": "not_a_store", "path": "/srv/kinegraph/store.db"}),
            json!({"why": "not_admitted", "path": "/srv/kinegraph/store.db", "setting": "journal_mode"}),
            json!({"why": "in_use"}),
            json!({"why": "not_made", "path": "/srv/kinegraph/store.db"}),
            json!({"why": "version", "server_version": 2, "store_version": 4}),
            json!({"why": "not_moved", "server_version": 1, "store_version": 0, "said": "table releases_deployments already exists"}),
            json!({"why": "not_moved", "server_version": 2, "store_version": 1, "table": "releases_live"}),
            json!({"why": "not_admitted", "path": "/srv/kinegraph/store.db"}),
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
/// - each opens with a capital and ends with a full stop, and holds no line feed and no full stop followed by a space;
/// - the two messages differ, and so do the two fixes, and no fix is its message;
/// - `store_refused`'s fix names each `why` in backticks.
#[test]
fn each_reason_of_a_store_has_two_sentences_of_its_own() {
    let [refused, unreachable] = both().try_into().unwrap();
    for refusal in [&refused, &unreachable] {
        for sentence in [refusal.message(), refusal.fix()] {
            assert!(
                sentence.starts_with(|first: char| first.is_ascii_uppercase())
                    && sentence.ends_with('.')
                    && !sentence.contains('\n')
                    && !sentence.contains(". "),
                "{}: {sentence}",
                refusal.reason()
            );
        }
        assert_ne!(refusal.message(), refusal.fix());
    }
    assert_ne!(refused.message(), unreachable.message());
    assert_ne!(refused.fix(), unreachable.fix());
    let named = quoted(refused.fix());
    for refused in every_why() {
        let why = why(&refused);
        assert!(named.contains(&why), "{why}");
    }
}
