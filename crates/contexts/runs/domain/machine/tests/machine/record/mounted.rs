// SPDX-License-Identifier: Apache-2.0
//! The firing of a mounted process as a record holds it (record §2.3, §2.4, §2.6): its configuration and its one attempt, what ended that attempt, and the token that closed it.

use runs::record::{Attempt, OutsideWork, Phase, Status};
use runs::{Error, Failure, Settled};
use serde_json::{Value, json};

use super::{Definitions, attempt, firing, hour, ports, recorded, records, seen};
use crate::mounted::packing;
use crate::settlements::{Again, failure};
use crate::{attempt_settled_as, emitted, started};

/// Returns the work of `pack`, given the order `o1`, whose one attempt is `attempt`.
fn packs(attempt: Attempt) -> OutsideWork {
    let config = json!({"order_id": "o1"}).as_object().cloned().unwrap();
    OutsideWork {
        config,
        secrets: Vec::new(),
        attempts: vec![attempt],
    }
}

/// A mounted process keeps its configuration and its one attempt, which ends where an emission closes its firing, with no failure; the token is written with the word `arrival` and the emission's id; and what arrives after changes nothing (record §2.3, §2.4, machine §4, §5.9).
///
/// Scenario: a run of `packing` starts at 09:30 with the order `o1`; at 10:30 `pack` emits two boxes on `packed`, as `e-1`; at 11:30 its attempt settles as failed, with an `attempt.lost` that the engine made.
///
/// Expected behavior:
/// - after the start, `pack` is running, its attempt 1 is ready at 09:30 and has not ended, and the run waits for its job, which is not handed out;
/// - after the emission, `pack` succeeded on `packed` alone, from 09:30 to 10:30, its attempt ended at 10:30 with no failure, its token's id is `["arrival","e-1"]`, taken at 10:30, and the run has ended and waits for nothing;
/// - after the settlement the record is the one before it, with its number;
/// - each part of each passes its definition in the published schema.
#[test]
fn a_closing_ends_the_attempt_at_the_work_that_made_it() {
    let lost = failure("attempt.lost", &Value::Null, Again::May);
    let made = Settled::Made(runs::Made::new(lost).unwrap());
    let written = records(
        &packing(&[], &[]),
        &[
            started("start", json!({"order": "o1"})),
            emitted("pack", "e-1", "packed", json!({"boxes": 2})),
            attempt_settled_as("pack", 1, made),
        ],
        &seen(),
    );
    let [open, closed, after] = written.as_slice() else {
        panic!("one record after each of the three occurrences");
    };
    let started_at = hour(0);
    let ended_at = hour(1);

    assert_eq!(firing(open, "pack").phase, Phase::Running { started_at });
    assert_eq!(
        firing(open, "pack").work,
        Some(packs(attempt(1, hour(0), None, None)))
    );
    assert_eq!(open.run.open.len(), 1);

    let ports = ports(&["packed"]);
    assert_eq!(
        firing(closed, "pack").phase,
        Phase::Succeeded {
            ports,
            started_at,
            ended_at
        }
    );
    assert_eq!(
        firing(closed, "pack").work,
        Some(packs(attempt(1, hour(0), Some(ended_at), None)))
    );
    let token = &closed.tokens[1];
    assert_eq!(token.id.0, r#"["arrival","e-1"]"#);
    assert_eq!(
        (token.port.0.as_str(), &token.payload, token.at),
        ("packed", &json!({"boxes": 2}), ended_at)
    );
    assert_eq!(closed.run.open, []);
    assert!(matches!(
        closed.run.status,
        Status::Completed {
            output: _,
            ended_at: _
        }
    ));
    assert_eq!(after, closed);
    let definitions = Definitions::published();
    for record in &written {
        assert_eq!(definitions.unmet(record), Vec::new());
    }
}

/// An attempt that fails, or that settles with nothing while its firing is open, keeps the failure that closed the firing on `failed`, by a token whose id is the firing's (record §2.3, §2.4, errors §3.1).
///
/// Scenario: a run of `packing` starts at 09:30; at 10:30 the attempt of `pack` settles with a `shop.busy` that may be tried again, and in a second run with nothing.
///
/// Expected behavior:
/// - in each, attempt 1 is the only one, and ended at 10:30: with the `shop.busy` as it was given, and with `closing.missing`, which allows no other;
/// - `pack` succeeded on `failed` alone, by the token `[["pack",[]],"failed"]`, which holds that failure's error.
#[test]
fn a_failed_attempt_at_the_work_keeps_the_failure_that_closed_its_firing() {
    let busy = failure("shop.busy", &Value::Null, Again::May);
    let missing = Failure {
        error: Error {
            error_type: graphs::EngineErrorType::ClosingMissing.error_type(),
            message: "The work of the node ended, and had closed nothing.".to_owned(),
            details: None,
        },
        retryable: false,
        retry_after_seconds: None,
    };
    for (settled, failure) in [
        (
            Settled::Given(runs::Settlement::Failure(busy.clone())),
            busy,
        ),
        (Settled::Nothing, missing),
    ] {
        let written = recorded(
            &packing(&[], &[]),
            &[
                started("start", json!({"order": "o1"})),
                attempt_settled_as("pack", 1, settled),
            ],
            &seen(),
        );
        let (_, record) = &written[1];
        assert_eq!(
            firing(record, "pack").phase,
            Phase::Succeeded {
                ports: ports(&["failed"]),
                started_at: hour(0),
                ended_at: hour(1),
            }
        );
        let token = &record.tokens[1];
        assert_eq!(token.id.0, r#"[["pack",[]],"failed"]"#);
        assert_eq!(token.payload, json!(failure.error));
        assert_eq!(
            firing(record, "pack").work,
            Some(packs(attempt(1, hour(0), Some(hour(1)), Some(failure))))
        );
    }
}
