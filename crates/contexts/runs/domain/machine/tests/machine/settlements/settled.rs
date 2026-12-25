// SPDX-License-Identifier: Apache-2.0
//! A worker's settlement as it is to be recorded (worker §3, local §4, errors §4): as it was given where it passes, and else as the failure that the engine makes of it, which the step then takes as `apply` takes the settlement as given.

use std::time::Duration;

use check::Graph;
use kinegraph_machine::settled;
use runs::{Attempt, Error, Failure, Found, Pointer, Settled, Settlement, Violation};
use serde_json::{Value, json};

use super::{Again, begun, failure, refunds};
use crate::effects::runs;
use crate::{attempt_settled_as, started, step};

/// Returns attempt 1 of `refund` in the run of `graph` once it has started.
fn first_attempt(graph: &Graph) -> Attempt {
    let stepped = step(graph, None, &started("start", json!({}))).unwrap();
    runs(&stepped)[0].clone()
}

/// Returns the failure that `settled` gives of `settlement`, with its violation, where it gives one that the engine made.
fn made_of(settled: &Settled) -> Option<(Failure, Violation)> {
    let Settled::Made(made) = settled else {
        return None;
    };
    let failure = made.failure().clone();
    let details = Value::Object(failure.error.details.clone()?);
    Some((failure, serde_json::from_value(details).unwrap()))
}

/// A settlement that passes is recorded as the worker gave it: a result that passes the schema of `main`, a failure of a type that the kind states with the details stated for it, and a failure of a type that a library makes.
///
/// Scenario: attempt 1 of `refund` settles, apart, with `{"refund_id": "r1"}`; with a `shop.busy` that names a wait; with a `shop.refused` whose details hold a `reason`; and with an `attempt.crashed`.
///
/// Expected behavior:
/// - each is given back as it was given.
#[test]
fn a_settlement_that_passes_is_recorded_as_it_was_given() {
    let graph = refunds(&json!({}));
    let attempt = first_attempt(&graph);
    let passing = [
        Settlement::Result(json!({"refund_id": "r1"})),
        failure(
            "shop.busy",
            &Value::Null,
            Again::After(Duration::from_secs(10)),
        ),
        failure("shop.refused", &json!({"reason": "closed"}), Again::MayNot),
        failure("attempt.crashed", &Value::Null, Again::May),
    ];
    for settlement in passing {
        assert_eq!(
            settled(&graph, &attempt, settlement.clone()),
            Settled::Given(settlement)
        );
    }
}

/// A settlement that does not pass is the failure that the engine makes of it, with its violation as its details: `result.violated` of a result, which allows another attempt, and `failure.violated` of a failure, which keeps what the failure said of another attempt (errors §3.1, §4).
///
/// Scenario: attempt 1 of `refund` settles, apart, with `{"refund_id": 5}`; with a `shop.lost`, which the kind does not state, that names a wait of 10 seconds; and with a `shop.refused` whose details are left out, which says another attempt could not help.
///
/// Expected behavior:
/// - the result is `result.violated`, at `/refund_id` where a number was found, which may be tried again with no wait;
/// - the `shop.lost` is `failure.violated` at `/type`, a text found there, which may be tried again after its 10 seconds;
/// - the `shop.refused` is `failure.violated` at `/details`, nothing found there, which may not be tried again.
#[test]
fn a_settlement_that_does_not_pass_is_the_failure_that_the_engine_makes_of_it() {
    let graph = refunds(&json!({}));
    let attempt = first_attempt(&graph);
    let ten = Duration::from_secs(10);
    let judged = |settlement: Settlement| {
        let (failure, violation) = made_of(&settled(&graph, &attempt, settlement)).unwrap();
        (
            failure.error.error_type.0,
            violation.at,
            violation.found,
            failure.retryable,
            failure.retry_after_seconds,
        )
    };
    let at = |key: &str| Pointer::root().key(key);
    assert_eq!(
        judged(Settlement::Result(json!({"refund_id": 5}))),
        (
            "result.violated".to_owned(),
            at("refund_id"),
            Found::Number,
            true,
            None
        )
    );
    assert_eq!(
        judged(failure("shop.lost", &Value::Null, Again::After(ten))),
        (
            "failure.violated".to_owned(),
            at("type"),
            Found::String,
            true,
            Some(ten)
        )
    );
    assert_eq!(
        judged(failure("shop.refused", &Value::Null, Again::MayNot)),
        (
            "failure.violated".to_owned(),
            at("details"),
            Found::Missing,
            false,
            None
        )
    );
}

/// What the step takes of a settlement that does not pass, as the engine's failure that the function gives, is what it takes of the settlement as it was given, which it judges itself.
///
/// Scenario: attempt 1 of `refund` settles, apart, with each settlement that does not pass of the test before, once as it was given and once as the function gives it.
///
/// Expected behavior:
/// - of each, the two steps give the same state and the same commands.
#[test]
fn what_the_step_takes_of_a_violated_settlement_is_the_same_as_of_one_judged_in_the_step() {
    let graph = refunds(&json!({}));
    let state = begun(&graph);
    let attempt = first_attempt(&graph);
    let violating = [
        Settlement::Result(json!({"refund_id": 5})),
        failure(
            "shop.lost",
            &Value::Null,
            Again::After(Duration::from_secs(10)),
        ),
        failure("shop.refused", &Value::Null, Again::MayNot),
    ];
    for settlement in violating {
        let made = settled(&graph, &attempt, settlement.clone());
        assert!(matches!(made, Settled::Made(_)), "{settlement:?}");
        let judged_in_the_step = step(
            &graph,
            Some(&state),
            &attempt_settled_as("refund", 1, Settled::Given(settlement.clone())),
        )
        .unwrap();
        let judged_before =
            step(&graph, Some(&state), &attempt_settled_as("refund", 1, made)).unwrap();
        assert_eq!(
            judged_before.state, judged_in_the_step.state,
            "{settlement:?}"
        );
        assert_eq!(
            judged_before.commands, judged_in_the_step.commands,
            "{settlement:?}"
        );
    }
}

/// The settlement of an attempt whose node is no effect's is given back as it was given, whatever it holds: this build asks for no attempt at the work of another node.
///
/// Scenario: an attempt of `refund`, named as one of the transform `after`, settles with a result that `main` of `refund` would refuse, and with a failure of a type that no kind states.
///
/// Expected behavior:
/// - each is given back as it was given.
#[test]
fn the_settlement_of_an_attempt_at_no_effect_s_work_is_given_as_it_was() {
    let graph = refunds(&json!({}));
    let attempt = Attempt {
        node: graphs::Name("after".to_owned()),
        ..first_attempt(&graph)
    };
    let given = [
        Settlement::Result(json!({"refund_id": 5})),
        Settlement::Failure(Failure {
            error: Error {
                error_type: graphs::ErrorType("shop.lost".to_owned()),
                message: "It failed.".to_owned(),
                details: None,
            },
            retryable: true,
            retry_after_seconds: None,
        }),
    ];
    for settlement in given {
        assert_eq!(
            settled(&graph, &attempt, settlement.clone()),
            Settled::Given(settlement)
        );
    }
}
