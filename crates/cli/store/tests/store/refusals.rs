// SPDX-License-Identifier: Apache-2.0
//! The refusal of each way in which SQLite fails on a store: the command line's reason and `why`, with their keys (command line §5).

use std::path::Path;

use kinegraph_store::{StoreRefusal, refusal};
use output::{MoveNotMade, ProgramRefusal, StoreRefused, StoreUnreachable};
use sqlite::Fault;

/// The file of the store of these tests.
const PATH: &str = "/srv/kinegraph/store.db";

/// Returns `store_refused` with `why`.
const fn refused(why: StoreRefused) -> StoreRefusal {
    StoreRefusal::Refused(why)
}

/// Returns `store_refused` with `version`, of a build at 2, and the store's version where there is a store.
const fn version(store_version: Option<u32>) -> StoreRefusal {
    refused(StoreRefused::Version {
        server_version: 2,
        store_version,
    })
}

/// Returns `store_refused` with `not_moved`, of a build at 2 and a store at 1, for `cause`.
const fn not_moved(cause: MoveNotMade) -> StoreRefusal {
    refused(StoreRefused::NotMoved {
        server_version: 2,
        store_version: 1,
        cause,
    })
}

/// Returns `store_refused` with `not_admitted`, of the file of these tests, with `setting`.
fn not_admitted(setting: Option<&'static str>) -> StoreRefusal {
    refused(StoreRefused::NotAdmitted {
        path: PATH.to_owned(),
        setting,
    })
}

/// Each fault that SQLite meets on a store is the command line's refusal of it, with the build's version, the file's path, the setting, the versions and what SQLite said where its row gives them.
///
/// Scenario: each case of the fault is given, on the file `/srv/kinegraph/store.db`, of a build at version 2.
///
/// Expected behavior:
/// - a missing file is `version` with no store's version;
/// - a file not made is `not_made`, one that is no database `not_a_store`, and so is one below version 0;
/// - a file refused by the system is `not_admitted`, and one that does not keep a setting is so too, with the setting;
/// - a lock held past the busy time is `in_use`;
/// - a newer store is `version` with the version found;
/// - a move that SQLite refused is `not_moved` with what it said, and one that left a reference to no row is `not_moved` with the table, each at the version at which it was begun;
/// - any other failure is `store_unreachable`, with what SQLite said.
#[test]
fn each_fault_is_the_command_line_s_refusal_of_it() {
    let said = || "table two already exists".to_owned();
    let not_a_store = || {
        refused(StoreRefused::NotAStore {
            path: PATH.to_owned(),
        })
    };
    let cases = [
        (Fault::Missing, version(None)),
        (
            Fault::Unmade,
            refused(StoreRefused::NotMade {
                path: PATH.to_owned(),
            }),
        ),
        (Fault::NotADatabase, not_a_store()),
        (Fault::BelowZero { found: -1 }, not_a_store()),
        (Fault::Refused, not_admitted(None)),
        (
            Fault::Unsettled {
                setting: "journal_mode",
                found: "delete".to_owned(),
            },
            not_admitted(Some("journal_mode")),
        ),
        (Fault::Busy, refused(StoreRefused::InUse)),
        (Fault::Newer { found: 3, moves: 2 }, version(Some(3))),
        (
            Fault::Unmoved {
                at: 1,
                said: said(),
            },
            not_moved(MoveNotMade::Refused { said: said() }),
        ),
        (
            Fault::Dangling {
                at: 1,
                table: "child".to_owned(),
            },
            not_moved(MoveNotMade::Dangling {
                table: "child".to_owned(),
            }),
        ),
        (
            Fault::Failed { said: said() },
            StoreRefusal::Unreachable(StoreUnreachable {
                why: said(),
                sqlstate: None,
            }),
        ),
    ];

    for (fault, expected) in cases {
        let named = format!("{fault:?}");
        assert_eq!(refusal(fault, Path::new(PATH), 2), expected, "{named}");
    }
}

/// The path of a store is cut where its refusal holds it, as a text that the caller gave (command line §10).
///
/// Scenario: SQLite cannot make a store whose path is 200 characters long, nor read one that is no database there.
///
/// Expected behavior:
/// - each refusal holds the path's first 128 characters, followed by `…`.
#[test]
fn a_long_path_is_cut_where_the_refusal_holds_it() {
    let path = format!("/{}", "p".repeat(199));
    let cut = format!("/{}…", "p".repeat(127));

    let refusals =
        [Fault::Unmade, Fault::NotADatabase].map(|fault| refusal(fault, Path::new(&path), 2));

    assert_eq!(
        refusals,
        [
            refused(StoreRefused::NotMade { path: cut.clone() }),
            refused(StoreRefused::NotAStore { path: cut }),
        ]
    );
}

/// A store's refusal is the program's refusal of the same reason, with the same details.
///
/// Scenario: `store_refused` with `in_use`, `store_refused` with `not_moved`, its two versions and the table that a move left dangling, and `store_unreachable` with what the system said, are each made the program's refusal.
///
/// Expected behavior:
/// - the first is the program's `store_refused` with `in_use`;
/// - the second is the program's `store_refused` with `not_moved`, the same two versions and the same table;
/// - the third is the program's `store_unreachable`, with what the system said.
#[test]
fn a_stores_refusal_is_the_programs_refusal_of_its_reason() {
    let unreachable = || StoreUnreachable {
        why: "disk I/O error".to_owned(),
        sqlstate: None,
    };
    let not_moved = || StoreRefused::NotMoved {
        server_version: 1,
        store_version: 0,
        cause: MoveNotMade::Dangling {
            table: "releases_live".to_owned(),
        },
    };

    let made = [
        refused(StoreRefused::InUse),
        refused(not_moved()),
        StoreRefusal::Unreachable(unreachable()),
    ]
    .map(ProgramRefusal::from);

    assert_eq!(
        made,
        [
            ProgramRefusal::StoreRefused(StoreRefused::InUse),
            ProgramRefusal::StoreRefused(not_moved()),
            ProgramRefusal::StoreUnreachable(unreachable()),
        ]
    );
}
