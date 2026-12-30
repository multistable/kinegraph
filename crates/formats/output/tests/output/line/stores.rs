// SPDX-License-Identifier: Apache-2.0
//! The program's own reasons of a store against the command line's tables, and what each writes.

use kinegraph_output::{
    MoveNotMade, ProgramReason, ProgramRefusal, StoreRefused, StoreUnreachable,
};
use serde_json::{Value, json};

use crate::line::aids::{cell_keys, keys, whys};
use crate::tables::{quoted, table};

/// The page that states the reasons, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// Returns a case of each `why`, each with every key that it can write: one for each kind of store where the kinds write different keys, and `not_moved` twice, once with each of its two keys of which one is written.
fn every_why() -> Vec<StoreRefused> {
    std::iter::successors(after_why(None), |refused| after_why(Some(refused))).collect()
}

/// Returns the case of `why` that the test lists after `refused`, or the first where it is none: a match that names every case, so that a case added to the type does not build until it has an arm here. The walk lists a case only where another case's arm leads to it, so whoever adds a case leads the walk to it.
fn after_why(refused: Option<&StoreRefused>) -> Option<StoreRefused> {
    let path = "/srv/kinegraph/store.db".to_owned();
    let schema = "kinegraph".to_owned();
    match refused {
        None => Some(StoreRefused::Memory),
        Some(StoreRefused::Memory) => Some(StoreRefused::NotVerified {
            host: "db.example".to_owned(),
        }),
        Some(StoreRefused::NotVerified { host: _ }) => Some(StoreRefused::NotAStore { path }),
        Some(StoreRefused::NotAStore { path: _ }) => Some(StoreRefused::SchemaNotAStore { schema }),
        Some(StoreRefused::SchemaNotAStore { schema: _ }) => {
            Some(StoreRefused::DatabaseNotAdmitted {
                sqlstate: "28P01".to_owned(),
            })
        }
        Some(StoreRefused::DatabaseNotAdmitted { sqlstate: _ }) => {
            Some(StoreRefused::NotAdmitted {
                path,
                setting: Some("journal_mode"),
            })
        }
        Some(StoreRefused::NotAdmitted {
            path: _,
            setting: _,
        }) => Some(StoreRefused::InUse),
        Some(StoreRefused::InUse) => Some(StoreRefused::DatabaseInUse {
            sqlstate: "55P03".to_owned(),
        }),
        Some(StoreRefused::DatabaseInUse { sqlstate: _ }) => Some(StoreRefused::OtherRunner),
        Some(StoreRefused::OtherRunner) => Some(StoreRefused::NotMade { path }),
        Some(StoreRefused::NotMade { path: _ }) => Some(StoreRefused::SchemaNotMade { schema }),
        Some(StoreRefused::SchemaNotMade { schema: _ }) => Some(StoreRefused::Version {
            server_version: 2,
            store_version: Some(4),
        }),
        Some(StoreRefused::Version {
            server_version: _,
            store_version: _,
        }) => Some(StoreRefused::NotMoved {
            server_version: 1,
            store_version: 0,
            cause: MoveNotMade::Refused {
                said: "table releases_deployments already exists".to_owned(),
            },
        }),
        Some(StoreRefused::NotMoved {
            server_version: _,
            store_version: _,
            cause: MoveNotMade::Refused { said: _ },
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

/// Returns a refusal of each of the two reasons, each with every key that it can write. That every reason has a case of the program's refusal is held by `each_program_refusal_writes_its_reasons_keys_alone`.
fn both() -> [ProgramRefusal; 2] {
    [
        ProgramRefusal::StoreRefused(StoreRefused::InUse),
        ProgramRefusal::StoreUnreachable(StoreUnreachable {
            why: "canceling statement due to user request".to_owned(),
            sqlstate: Some("57014".to_owned()),
        }),
    ]
}

/// Returns the name of the case of `why` that `refused` writes.
fn why(refused: &StoreRefused) -> String {
    let written = serde_json::to_value(refused).unwrap();
    written["why"].as_str().unwrap().to_owned()
}

/// Returns the rows of the program's own reasons that `page` gives for a store, each as its name, its code and the keys of its details, in the order of their names; or none where a row has another form.
fn tabled_reasons(page: &str) -> Option<Vec<(String, String, Vec<String>)>> {
    let rows = table(page, "| Reason | Code | Answers | Given where |")?;
    let mut tabled = rows
        .iter()
        .skip(1)
        .filter(|cells| cells.get(1).is_some_and(|name| name.contains("`store_")))
        .map(|cells| {
            let [_, name, code, _, _, details, _] = cells.as_slice() else {
                return None;
            };
            Some((
                quoted(name).first()?.clone(),
                quoted(code).first()?.clone(),
                cell_keys(details),
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    tabled.sort();
    Some(tabled)
}

/// Returns the rows of the page's table of `why`, each as its name and the keys beside it, in the order of their names; or none where a row has another form.
fn tabled_whys(page: &str) -> Option<Vec<(String, Vec<String>)>> {
    let mut tabled: Vec<(String, Vec<String>)> = whys(page)?
        .into_iter()
        .map(|row| (row.word, row.keys))
        .collect();
    tabled.sort();
    Some(tabled)
}

/// Returns the reasons as the type states them: each name, its code and the keys of its details, in the order of their names.
fn typed_reasons() -> Vec<(String, String, Vec<String>)> {
    let mut typed: Vec<_> = both()
        .iter()
        .map(|refusal| {
            let reason = refusal.reason();
            let keys = if reason == ProgramReason::StoreRefused {
                vec!["why".to_owned()]
            } else {
                keys(refusal)
            };
            (
                reason.name().to_owned(),
                reason.code().name().to_owned(),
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
        let beside = keys(&refused).into_iter().filter(|key| key != "why");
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

/// The two reasons of a store are the command line's rows of them, each with its code and the keys of its details.
///
/// Scenario: the table of the program's own reasons of `docs/spec/cli.md` §5 is read for its rows of a store, and compared with the two cases of the type.
///
/// Expected behavior:
/// - `store_refused` is `refused`, with `why`;
/// - `store_unreachable` is `transient`, with `why` and `sqlstate`.
#[test]
fn the_reasons_of_a_store_are_the_command_lines_rows() {
    assert_eq!(Some(typed_reasons()), tabled_reasons(CLI));
}

/// Each `why` that the type writes is a row of the page's table, with the keys beside it, and each row is one that it writes.
///
/// Scenario: the table of `why` of `docs/spec/cli.md` §5 is read, and compared with a case of each `why` that the type holds, one for each kind of store where the kinds write different keys, every key of it written, each name read from what it writes.
///
/// Expected behavior:
/// - the two hold the same names;
/// - the cases of each name write together the keys that its row gives, in its order.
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

/// The details of each refusal are written as the line's `error` holds them, a store's version left out where there is no store, a setting where none is why, a database's code where none was given, and of a move not made only the key that says why.
///
/// Scenario: the details of each `why`, of a file's `not_admitted` with no setting, of `version` with no store's version, and of `store_unreachable` with no code and with one are written as JSON.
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
    for sqlstate in [None, Some("57P03".to_owned())] {
        let why = "disk I/O error".to_owned();
        written.push(serde_json::to_value(StoreUnreachable { why, sqlstate }).unwrap());
    }

    assert_eq!(
        written,
        [
            json!({"why": "memory"}),
            json!({"why": "not_verified", "host": "db.example"}),
            json!({"why": "not_a_store", "path": "/srv/kinegraph/store.db"}),
            json!({"why": "not_a_store", "schema": "kinegraph"}),
            json!({"why": "not_admitted", "sqlstate": "28P01"}),
            json!({"why": "not_admitted", "path": "/srv/kinegraph/store.db", "setting": "journal_mode"}),
            json!({"why": "in_use"}),
            json!({"why": "in_use", "sqlstate": "55P03"}),
            json!({"why": "other_runner"}),
            json!({"why": "not_made", "path": "/srv/kinegraph/store.db"}),
            json!({"why": "not_made", "schema": "kinegraph"}),
            json!({"why": "version", "server_version": 2, "store_version": 4}),
            json!({"why": "not_moved", "server_version": 1, "store_version": 0, "said": "table releases_deployments already exists"}),
            json!({"why": "not_moved", "server_version": 2, "store_version": 1, "table": "releases_live"}),
            json!({"why": "not_admitted", "path": "/srv/kinegraph/store.db"}),
            json!({"why": "version", "server_version": 2}),
            json!({"why": "disk I/O error"}),
            json!({"why": "disk I/O error", "sqlstate": "57P03"}),
        ]
    );
}

/// Each reason of a store has a message and a fix of its own, each one sentence, and its fix names every `why`, the settings of either kind of store that a `why` asks to be mended, and, where the two kinds are refused for one `why` with keys of their own, the keys by which a reader tells whose acts are whose.
///
/// Scenario: the message and the fix of both reasons are read, and of `store_refused`'s fix the part that opens with each `why`.
///
/// Expected behavior:
/// - each opens with a capital and ends with a full stop, and holds no line feed and no full stop followed by a space;
/// - the two messages differ, and so do the two fixes, and no fix is its message;
/// - `store_refused`'s fix names each `why` in backticks, and `runner.kind`, which a store that the other runner has served asks to be set, with the settings that say where a store of either kind is, how its database is verified and by what password it lets the server in: `store.data`, `store.schema`, `store.url`, `store.ca` and `store.password_file`;
/// - its part for `not_a_store`, and its part for `not_admitted` and `not_made`, name every key that a store of either kind writes beside the `why`.
#[test]
fn each_reason_of_a_store_has_two_sentences_of_its_own() {
    let [refused, unreachable] = both().map(|refusal| refusal.reason());
    for refusal in [refused, unreachable] {
        for sentence in [refusal.message(), refusal.fix()] {
            assert!(
                sentence.starts_with(|first: char| first.is_ascii_uppercase())
                    && sentence.ends_with('.')
                    && !sentence.contains('\n')
                    && !sentence.contains(". "),
                "{}: {sentence}",
                refusal.name()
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
    for setting in [
        "runner.kind",
        "store.data",
        "store.schema",
        "store.url",
        "store.ca",
        "store.password_file",
    ] {
        assert!(named.contains(&setting.to_owned()), "{setting}: {named:?}");
    }
    let parts: Vec<Vec<String>> = refused.fix().split("; ").map(quoted).collect();
    for refused in every_why() {
        let why = why(&refused);
        if ["not_a_store", "not_admitted", "not_made"].contains(&why.as_str()) {
            let part = parts.iter().find(|part| part.contains(&why)).unwrap();
            for key in keys(&refused) {
                assert!(
                    key == "why" || part.contains(&key),
                    "{why}, {key}: {part:?}"
                );
            }
        }
    }
}
