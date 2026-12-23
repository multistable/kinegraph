// SPDX-License-Identifier: Apache-2.0
//! `doctor`'s checks against the table and the words of command line §8, and against the schema that the crate writes for them.

use kinegraph_output::{
    Check, CheckId, CheckOutcome, Checks, Found, LineReason, NotAsChecked, NotRun, ProgramReason,
};
use serde_json::{Value, json};

use crate::schemas::{complaints_at, with};
use crate::tables::{quoted, table};

/// The page that states `doctor`, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// Where the crate writes the schema of `doctor`'s checks.
const SCHEMA: &str = "contracts/schemas/doctor.v1.json";

/// Returns a check, which the test makes as it is meant to be made.
fn check(id: CheckId, outcome: CheckOutcome) -> Check {
    Check::new(id, outcome).unwrap()
}

/// Returns every check of the table, in its order, one of each outcome among them and each `found` that a row gives.
pub(crate) fn every_check() -> Checks {
    let passed = |found| CheckOutcome::Passed { found };
    Checks::new(vec![
        check(
            CheckId::Settings,
            CheckOutcome::NotRun {
                why: NotRun::NotGiven,
            },
        ),
        check(CheckId::Server, passed(None)),
        check(CheckId::Store, passed(None)),
        check(
            CheckId::Build,
            CheckOutcome::Failed {
                found: Some(Found::Build {
                    program: "0.2.0".to_owned(),
                    server: "0.1.0".to_owned(),
                }),
                fix: "Run a build of the program that is no newer than the server.".to_owned(),
                reason: None,
                next: None,
            },
        ),
        check(
            CheckId::Credential,
            CheckOutcome::Failed {
                found: None,
                fix: "Give a credential that the server takes.".to_owned(),
                reason: Some(LineReason::named("credential_refused")),
                next: None,
            },
        ),
        check(
            CheckId::Space,
            CheckOutcome::NotRun {
                why: NotRun::NotReached,
            },
        ),
    ])
    .unwrap()
}

/// Returns, for each row of §8's table, its `id` and the keys of its `found` column: the words in backticks before the cell's first comma, which says what they are.
fn rows() -> Vec<(String, Vec<String>)> {
    let rows = table(CLI, "| `id` | Run where |").unwrap();
    rows.iter()
        .skip(1)
        .map(|cells| {
            let found = cells[5].split(", ").next().unwrap_or_default();
            (quoted(&cells[1]).remove(0), quoted(found))
        })
        .collect()
}

/// The checks are §8's table: its ids in its order, and for each the keys of `found` that its row gives.
///
/// Scenario: the ids of the type, and the keys that each kind of `found` writes, are compared with the `id` and `found` columns of §8's table.
///
/// Expected behavior:
/// - the ids are the table's, in its order;
/// - `build` finds `program` and `server`, `credential` finds `principal`, `space` finds `role`, and no other check finds anything;
/// - a check finds only what its own row gives.
#[test]
fn the_checks_are_section_8s_table() {
    let founds = [
        Found::Build {
            program: "0.2.0".to_owned(),
            server: "0.1.0".to_owned(),
        },
        Found::Credential {
            principal: "listed:watch".to_owned(),
        },
        Found::Space {
            role: access::RoleOrDev::Dev,
        },
    ];

    let written: Vec<(String, Vec<String>)> = CheckId::ALL
        .into_iter()
        .map(|id| {
            let found = founds.iter().find(|found| {
                Check::new(
                    id,
                    CheckOutcome::Passed {
                        found: Some((*found).clone()),
                    },
                )
                .is_ok()
            });
            let keys = found.map_or_else(Vec::new, |found| {
                let Value::Object(keys) = serde_json::to_value(found).unwrap() else {
                    return Vec::new();
                };
                keys.keys().cloned().collect()
            });
            (id.name().to_owned(), keys)
        })
        .collect();

    assert_eq!(written, rows());
}

/// A check is made only with what its own row finds.
///
/// Scenario: `space` is given what `credential` finds, `settings` what `build` finds, and `credential` its own.
///
/// Expected behavior:
/// - the first two are refused as holding what another check finds, each by its own id;
/// - the third is made.
#[test]
fn found_of_another_check_is_not_made() {
    let principal = Found::Credential {
        principal: "listed:watch".to_owned(),
    };
    let versions = Found::Build {
        program: "0.2.0".to_owned(),
        server: "0.1.0".to_owned(),
    };

    let space = Check::new(
        CheckId::Space,
        CheckOutcome::Passed {
            found: Some(principal.clone()),
        },
    );
    let settings = Check::new(
        CheckId::Settings,
        CheckOutcome::Failed {
            found: Some(versions),
            fix: "Mend the settings.".to_owned(),
            reason: None,
            next: None,
        },
    );
    let credential = Check::new(
        CheckId::Credential,
        CheckOutcome::Passed {
            found: Some(principal),
        },
    );

    assert_eq!(space, Err(NotAsChecked::FoundOfAnother(CheckId::Space)));
    assert_eq!(
        settings,
        Err(NotAsChecked::FoundOfAnother(CheckId::Settings))
    );
    assert!(credential.is_ok());
}

/// `doctor`'s checks are every check of the table, each once, in its order.
///
/// Scenario: the checks of the table are given with one left out, with two swapped, and with one twice.
///
/// Expected behavior:
/// - each is refused as not the table;
/// - the six in order are made, with `count` six.
#[test]
fn the_checks_are_every_check_in_order() {
    let every: Vec<Check> = every_check().checks().to_vec();
    let mut left_out = every.clone();
    left_out.pop();
    let mut swapped = every.clone();
    swapped.swap(1, 2);
    let mut twice = every.clone();
    twice.push(every[5].clone());

    for checks in [left_out, swapped, twice] {
        assert_eq!(Checks::new(checks), Err(NotAsChecked::NotTheTable));
    }
    let made = serde_json::to_value(Checks::new(every).unwrap()).unwrap();
    assert_eq!(made["count"], 6);
}

/// A check writes the members that §8 gives each outcome: `found`, `fix`, `reason` and `next` of one that was run, `why` alone of one that was not.
///
/// Scenario: the checks of the test are written, and the words of §8's paragraph on a check are read.
///
/// Expected behavior:
/// - the paragraph names the outcomes `passed`, `failed` and `not_run`, and the two of `why`, `not_given` and `not_reached`, as the type writes them;
/// - each check is exactly the object below.
#[test]
fn a_check_writes_section_8s_members() {
    let paragraph = CLI
        .split("A check is an object with its `id` and its `outcome`")
        .nth(1)
        .and_then(|rest| rest.split("\n\n").next())
        .unwrap();
    let words = quoted(paragraph);

    let written = serde_json::to_value(every_check()).unwrap();

    for word in ["passed", "failed", "not_run", "not_given", "not_reached"] {
        assert!(words.iter().any(|quoted| quoted == word), "{word}");
    }
    assert_eq!(
        written["checks"],
        json!([
            {"id": "settings", "outcome": "not_run", "why": "not_given"},
            {"id": "server", "outcome": "passed"},
            {"id": "store", "outcome": "passed"},
            {"id": "build", "outcome": "failed", "found": {"program": "0.2.0", "server": "0.1.0"}, "fix": "Run a build of the program that is no newer than the server."},
            {"id": "credential", "outcome": "failed", "fix": "Give a credential that the server takes.", "reason": "credential_refused"},
            {"id": "space", "outcome": "not_run", "why": "not_reached"},
        ])
    );
}

/// The checks pass the schema that the crate writes for them, and the schema refuses a check that holds another outcome's member.
///
/// Scenario: the checks of the test are validated; then a check not run is given `fix`, a check that failed is given `why`, and one that passed loses its `id`.
///
/// Expected behavior:
/// - the checks pass;
/// - each fault is refused.
#[test]
fn the_checks_pass_their_schema() {
    let written = serde_json::to_value(every_check()).unwrap();

    assert_eq!(complaints_at(SCHEMA, &written), Ok(Vec::new()));
    for (parent, member, to) in [
        ("/checks/0", "fix", Some(json!("Give `--config`."))),
        ("/checks/3", "why", Some(json!("not_given"))),
        ("/checks/1", "id", None),
    ] {
        let planted = with(&written, parent, member, to);
        assert_ne!(
            complaints_at(SCHEMA, &planted),
            Ok(Vec::new()),
            "{parent} {member}"
        );
    }
    assert_eq!(ProgramReason::NotReady.details(), ["count", "checks"]);
}
