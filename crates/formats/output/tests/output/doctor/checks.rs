// SPDX-License-Identifier: Apache-2.0
//! `doctor`'s checks against the table and the words of command line §8, and against the schema that the crate writes for them.

use kinegraph_output::{
    Check, CheckId, CheckOutcome, Checks, Found, LineReason, NoneFailed, NotAsChecked, NotReady,
    NotRun, ProgramReason,
};
use serde_json::json;

use crate::line::aids::keys;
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
fn every_check() -> Checks {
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

/// Returns every check of the table, of which none failed: `settings` and `space` not run, as nothing named them, and the others passed, with what each found.
fn none_failed_checks() -> Checks {
    let not_given = || CheckOutcome::NotRun {
        why: NotRun::NotGiven,
    };
    let passed = |found| CheckOutcome::Passed { found };
    let versions = Found::Build {
        program: "0.1.0".to_owned(),
        server: "0.1.0".to_owned(),
    };
    let principal = Found::Credential {
        principal: "listed:watch".to_owned(),
    };
    Checks::new(vec![
        check(CheckId::Settings, not_given()),
        check(CheckId::Server, passed(None)),
        check(CheckId::Store, passed(None)),
        check(CheckId::Build, passed(Some(versions))),
        check(CheckId::Credential, passed(Some(principal))),
        check(CheckId::Space, not_given()),
    ])
    .unwrap()
}

/// Returns `doctor`'s result: every check of the table, of which none failed.
pub(crate) fn none_failed() -> NoneFailed {
    none_failed_checks().split().unwrap()
}

/// Returns the details of `not_ready`: every check of the table, two of which failed.
pub(crate) fn not_ready() -> NotReady {
    every_check().split().unwrap_err()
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
            (id.name().to_owned(), found.map_or_else(Vec::new, keys))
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

/// A list of checks is made only as the table's "Run where" says: a check that was run rests on none or on one that passed, one not run as `not_given` is `settings` or `space`, and one not run as `not_reached` rests on one that did not pass.
///
/// Scenario: the checks of the table are given, each outcome by a letter, one fault at a time: `settings` not reached, and `server` not reached, since neither rests on another check; `server` not run; `store` passed where `server` failed; `store` not reached where `server` passed; `build` not given; `space` not reached where `credential` passed. Then `space` not given where `credential` failed.
///
/// Expected behavior:
/// - each fault is refused, by the check that it is of;
/// - the last list is made, since `space` is not given where no space is named, whatever `credential` came to.
#[test]
fn the_checks_are_run_as_the_table_says() {
    let made = |outcomes: &str| {
        let checks = CheckId::ALL.into_iter().zip(outcomes.chars());
        Checks::new(
            checks
                .map(|(id, letter)| check(id, outcome(letter)))
                .collect(),
        )
    };
    let faults = [
        ("rppppp", CheckId::Settings),
        ("grrrrg", CheckId::Server),
        ("pgrrrg", CheckId::Server),
        ("pfprrg", CheckId::Store),
        ("pprppp", CheckId::Store),
        ("pppgpp", CheckId::Build),
        ("pppppr", CheckId::Space),
    ];

    for (outcomes, id) in faults {
        assert_eq!(
            made(outcomes),
            Err(NotAsChecked::NotAsRun(id)),
            "{}",
            id.name()
        );
    }
    assert!(made("ppppfg").is_ok());
}

/// Returns the outcome that `letter` names, in the order of the table: `p` passed, `f` failed, `g` not run as `not_given` and `r` not run as `not_reached`.
fn outcome(letter: char) -> CheckOutcome {
    match letter {
        'p' => CheckOutcome::Passed { found: None },
        'f' => CheckOutcome::Failed {
            found: None,
            fix: "Mend it.".to_owned(),
            reason: None,
            next: None,
        },
        'g' => CheckOutcome::NotRun {
            why: NotRun::NotGiven,
        },
        'r' => CheckOutcome::NotRun {
            why: NotRun::NotReached,
        },
        other => panic!("no outcome is named {other}"),
    }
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

/// `split` says which the checks are: `doctor`'s result where none failed, and the details of `not_ready` where one did (command line §8).
///
/// Scenario: checks of which two were not run and none failed are split; then checks of which two failed are.
///
/// Expected behavior:
/// - the first are a result, `NoneFailed`, with the same checks;
/// - the second are the details of `not_ready`, `NotReady`, with the same checks.
#[test]
fn the_checks_are_a_result_where_none_failed_and_not_ready_where_one_did() {
    let none = none_failed_checks();
    let some = every_check();

    let result = none.clone().split();
    let refused = some.clone().split();

    assert_eq!(
        result.map(|result| result.checks().to_vec()),
        Ok(none.checks().to_vec())
    );
    assert_eq!(
        refused.map_err(|refused| refused.checks().to_vec()),
        Err(some.checks().to_vec())
    );
}

/// `doctor`'s result passes the schema that the crate writes for it, and so does a result of a later build of version 1, which the schema reads past; the schema refuses a result that holds a failed check, which no build gives, a check with no `id`, and a check of a row that names keys whose `found` lacks them.
///
/// Scenario: the result of the test, of which no check failed, is validated; then the checks of the test of which two failed; then the result with a check not run given `fix`, a check that passed given `why`, `space` not run as `not_reached`, `server`, whose row names no keys, given a `found`, and a check `network` of a later build added, not run as `not_reached`; then the result with a check that passed without its `id`, and with `build` given a `found` without `program` and `server`.
///
/// Expected behavior:
/// - the result passes, and so does each result of a later build;
/// - the checks of which two failed are refused, and so are the check with no `id` and the `found` of `build` without its keys.
#[test]
fn the_checks_pass_their_schema() {
    let written = serde_json::to_value(none_failed()).unwrap();
    let failed = serde_json::to_value(every_check()).unwrap();
    let mut network = written.clone();
    let not_reached = json!({"id": "network", "outcome": "not_run", "why": "not_reached"});
    network["checks"].as_array_mut().unwrap().push(not_reached);

    assert_eq!(complaints_at(SCHEMA, &written), Ok(Vec::new()));
    assert_ne!(complaints_at(SCHEMA, &failed), Ok(Vec::new()));
    for (parent, member, to) in [
        ("/checks/0", "fix", json!("Give `--config`.")),
        ("/checks/3", "why", json!("not_given")),
        ("/checks/5", "why", json!("not_reached")),
        ("/checks/1", "found", json!({"version": "0.2.0"})),
    ] {
        let later = with(&written, parent, member, Some(to));
        let complaints = complaints_at(SCHEMA, &later);
        assert_eq!(complaints, Ok(Vec::new()), "{parent} {member}");
    }
    assert_eq!(complaints_at(SCHEMA, &network), Ok(Vec::new()));
    let no_id = with(&written, "/checks/1", "id", None);
    assert_ne!(complaints_at(SCHEMA, &no_id), Ok(Vec::new()));
    let keyless = Some(json!({"version": "0.2.0"}));
    let keyless_build = with(&written, "/checks/3", "found", keyless);
    assert_ne!(complaints_at(SCHEMA, &keyless_build), Ok(Vec::new()));
    assert_eq!(ProgramReason::NotReady.details(), ["count", "checks"]);
}
