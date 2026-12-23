// SPDX-License-Identifier: Apache-2.0
//! Item 2 of scenario §6: the scenario's document, checked beside its project's lock file (scenario §1, manifest §5).

use graphs::Name;
use kinegraph_rehearsal::{Beside, NotRead, fit, read};
use kinegraph_rehearsals::{ScenarioRefusal, Unfit};
use serde_json::json;

use crate::{lock_file, pointer, returns, scenario};

/// Returns what fitting a scenario that names a trigger that `returns` lacks to what `beside` hands comes to: its refusal's reasons, or none where it fits.
#[cfg(test)]
fn refused(beside: Beside<'_>) -> Option<Vec<Unfit>> {
    let scenario = read(&scenario(&json!({"trigger": "nobody"})).to_string()).unwrap();
    match fit(scenario, beside) {
        Ok(_) => None,
        Err(NotRead::Refused(ScenarioRefusal { reasons })) => Some(reasons),
        Err(NotRead::Fault(fault)) => panic!("{fault:?}"),
    }
}

/// A document that cannot be read is refused at `/document`, before anything that the scenario names is held to it.
///
/// Scenario: a scenario that names a trigger that `returns` lacks is fitted with no document's text handed, beside the lock file.
///
/// Expected behavior:
/// - it is refused with `document_unreadable` at `/document` alone, and not for its trigger.
#[test]
fn a_document_that_cannot_be_read_is_refused_at_document() {
    let lock_file = lock_file();
    let beside = Beside {
        document: None,
        lock_file: Some(&lock_file),
    };
    assert_eq!(
        refused(beside),
        Some(vec![Unfit::DocumentUnreadable {
            at: pointer("/document")
        }])
    );
}

/// A document that the check refuses, beside its project's lock file, is refused at `/document` with the check's findings, before anything that the scenario names is held to it.
///
/// Scenario: a scenario that names a trigger that `returns` lacks is fitted to: a document that is not JSON, beside the lock file; `returns` beside no lock file, which so holds no manifest of `shop.refund`; `returns` beside a lock file of the version 2; and the text that is not JSON beside that lock file.
///
/// Expected behavior:
/// - each is refused with `document_refused` at `/document` alone, and not for its trigger;
/// - its findings are the check's: of parsing the document; of checking `returns` beside the empty lock file; of the lock file; and of both texts, the document's first.
#[test]
fn a_document_or_a_lock_file_that_the_check_refuses_is_refused_with_its_findings() {
    let lock_file = lock_file();
    let returns = returns();
    let second = json!({"lock": 2, "kinds": []}).to_string();
    let not_json = "{\"kinegraph\": 1,";
    let parsed = |text: &str| check::parse(text, None);
    let of_lock_file = |text: &str| check::check_lock_file(&parsed(text).unwrap()).unwrap_err();
    let mut both = parsed(not_json).unwrap_err();
    both.extend(of_lock_file(&second));
    let cases = [
        (
            not_json,
            Some(lock_file.as_str()),
            parsed(not_json).unwrap_err(),
        ),
        (
            returns.as_str(),
            None,
            check::check(&parsed(&returns).unwrap(), &check::LockFile::empty()).unwrap_err(),
        ),
        (
            returns.as_str(),
            Some(second.as_str()),
            of_lock_file(&second),
        ),
        (not_json, Some(second.as_str()), both),
    ];
    for (document, lock_file, findings) in cases {
        assert!(!findings.is_empty(), "{document} beside {lock_file:?}");
        let beside = Beside {
            document: Some(document),
            lock_file,
        };
        assert_eq!(
            refused(beside),
            Some(vec![Unfit::DocumentRefused {
                at: pointer("/document"),
                findings: findings.into_iter().map(Into::into).collect(),
            }]),
            "{document} beside {lock_file:?}"
        );
    }
}

/// A scenario that fits gives its document's checked graph, beside the lock file, and the trigger that its run starts from.
///
/// Scenario: the scenario that names `start` is fitted to `returns` beside its lock file.
///
/// Expected behavior:
/// - it fits, as it was read, with the graph that the check makes of the two texts, and the trigger `start`.
#[test]
fn a_scenario_that_fits_gives_its_checked_graph_and_its_trigger() {
    let lock_file = lock_file();
    let returns = returns();
    let scenario = read(&scenario(&json!({})).to_string()).unwrap();
    let fitted = fit(
        scenario.clone(),
        Beside {
            document: Some(&returns),
            lock_file: Some(&lock_file),
        },
    )
    .unwrap();
    let checked = check::check(
        &check::parse(&returns, None).unwrap(),
        &check::check_lock_file(&check::parse(&lock_file, None).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(fitted.scenario, scenario);
    assert_eq!(*fitted.revision.graph(), checked);
    assert_eq!(fitted.trigger, Name("start".to_owned()));
}
