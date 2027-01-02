// SPDX-License-Identifier: Apache-2.0
//! An attempt that settles (machine §5.3, errors §4): a result validated against the schema of `main`, a failure judged against what its kind states, and another attempt after its wait, or the firing's end.

use std::num::NonZeroU32;
use std::time::Duration;

use check::Graph;
use graphs::{ErrorType, Name};
use kinegraph_machine::{Step, attempt_key, root_tag};
use runs::state::TokenId;
use runs::{
    Attempt, Error, Failure, Found, Instant, Made, Occurrence, Pointer, Reached, Settled,
    Settlement, State, Status, Taken, Token, Violation,
};
use serde_json::{Map, Value, json};

use crate::effects::{failed_with, refund, refunding, runs};
use crate::{
    attempt_settled, attempt_settled_as, graph_beside, now, reached, started, step, step_at,
};

mod settled;

/// Returns the graph of `refunding`, whose `order_id` is `"o1"`, an expression, and whose node writes `more` beside its `with`, beside the manifest of `shop.refund`.
pub(crate) fn refunds(more: &Value) -> Graph {
    graph_beside(
        &refunding(&json!({"order_id": {"$expr": "\"o1\""}}), more),
        &[refund()],
    )
}

/// Returns the state of the run of `graph` once it has started.
pub(crate) fn begun(graph: &Graph) -> State {
    step(graph, None, &started("start", json!({})))
        .unwrap()
        .state
}

/// What a failure says of another attempt: that it could help, that it could help after the wait that it names, or that it could not.
#[derive(Clone, Copy)]
pub(crate) enum Again {
    May,
    After(Duration),
    MayNot,
}

/// Returns a failure of `error_type`, with the message `It failed.` and `details` where they are an object, that says of another attempt what `again` says.
pub(crate) fn failure(error_type: &str, details: &Value, again: Again) -> Failure {
    let (retryable, retry_after_seconds) = match again {
        Again::May => (true, None),
        Again::After(wait) => (true, Some(wait)),
        Again::MayNot => (false, None),
    };
    Failure {
        error: Error {
            error_type: ErrorType(error_type.to_owned()),
            message: "It failed.".to_owned(),
            details: details.as_object().cloned(),
        },
        retryable,
        retry_after_seconds,
    }
}

/// Returns the settlement of an attempt whose work failed with [`failure`] of `error_type`, `details` and `again`.
pub(crate) fn settlement(error_type: &str, details: &Value, again: Again) -> Settlement {
    Settlement::Failure(failure(error_type, details, again))
}

/// Returns the taken id of the settlement of the attempt numbered `number` at `refund`'s job.
pub(crate) fn taken(number: u32) -> Taken {
    let Occurrence::AttemptSettled { key, settlement: _ } =
        attempt_settled("refund", number, Settlement::Result(json!({})))
    else {
        panic!("`attempt_settled` gives an `attempt_settled`");
    };
    Taken::AttemptSettled { key }
}

/// Returns `details` as an error holds them.
pub(crate) fn object(details: &Value) -> Option<Map<String, Value>> {
    details.as_object().cloned()
}

/// A result that passes the schema of `main` succeeds the firing, which emits it on `main`; its job closes, the attempt's key is taken, and what follows fires (machine §5.3).
///
/// Scenario: a run of `refunding` starts; attempt 1 settles with `{"refund_id": "r1"}`.
///
/// Expected behavior:
/// - `refund` succeeds on `main` and emits the result; `after` emits `{"value": {"refund_id": "r1"}}`;
/// - no job is open, the attempt's key is taken, and the run completes.
#[test]
fn a_result_that_passes_succeeds_the_firing_and_emits_it_on_main() {
    let graph = refunds(&json!({}));
    let state = begun(&graph);
    let result = json!({"refund_id": "r1"});
    let stepped = step(
        &graph,
        Some(&state),
        &attempt_settled("refund", 1, Settlement::Result(result.clone())),
    )
    .unwrap();
    assert!(matches!(
        reached(&stepped.state, "refund"),
        Reached::Succeeded { ports: _ }
    ));
    assert!(stepped.state.tokens.contains(&Token {
        id: TokenId::Firing,
        node: Name("refund".to_owned()),
        port: Name::main(),
        tag: root_tag(),
        payload: result,
    }));
    let after = stepped
        .state
        .tokens
        .iter()
        .find(|token| token.node.0 == "after");
    assert_eq!(
        after.map(|token| &token.payload),
        Some(&json!({"value": {"refund_id": "r1"}}))
    );
    assert!(stepped.state.jobs.is_empty());
    let Occurrence::AttemptSettled { key, settlement: _ } =
        attempt_settled("refund", 1, Settlement::Result(json!({})))
    else {
        panic!("a settlement");
    };
    assert!(stepped.state.taken.contains(&Taken::AttemptSettled { key }));
    assert_eq!(stepped.state.status, Status::Completed);
}

/// After a failed attempt another is asked for under the job's key where the failure allows one and fewer than `attempts` were made, not before its wait: `first_seconds` before the second, `factor` times longer before each after, or the wait that the failure names where it is longer (machine §5.3, errors §3.1).
///
/// Scenario: `refund` tries three times, the second a second and a half after the first and twice that before the third. Attempt 1 fails with a `shop.busy` that may be tried again, an hour after the start; attempt 2, an hour later, with one that names a wait of 1 second and, apart, with one that names 10 seconds; attempt 3 with one more.
///
/// Expected behavior:
/// - after attempt 1, the step asks `run` for attempt 2 of the same job, given the same configuration, not before 1.5 s after its instant; after attempt 2, for attempt 3, not before 3 s after its instant where the failure named 1 s, and 10 s after where it named 10 s, which is longer; after attempt 3 the firing fails with its error, as `attempts` were made;
/// - the job stays open, with its newest attempt, until then, and attempt 1's key is taken once it settles.
#[test]
fn another_attempt_follows_a_failure_that_allows_one_after_its_wait() {
    let graph = refunds(&json!({}));
    let state = begun(&graph);
    let hour = |hours: u64| now().later_by(Duration::from_hours(hours));
    let busy = |again| settlement("shop.busy", &Value::Null, again);
    let first = step_at(
        &graph,
        Some(&state),
        &attempt_settled("refund", 1, busy(Again::May)),
        hour(1),
    )
    .unwrap();
    let asked = runs(&first);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].attempt.get(), 2);
    assert_eq!(
        asked[0].key,
        attempt_key(&asked[0].job, NonZeroU32::new(2).unwrap())
    );
    assert_eq!(asked[0].config, state.jobs.values().next().unwrap().config);
    assert_eq!(
        asked[0].not_before,
        hour(1).later_by(Duration::from_millis(1_500))
    );
    assert_eq!(
        first
            .state
            .jobs
            .values()
            .next()
            .map(|open| open.attempt.get()),
        Some(2)
    );
    assert_eq!(reached(&first.state, "refund"), &Reached::Running);
    assert!(first.state.taken.contains(&taken(1)));
    let after_second = |again| {
        let stepped = step_at(
            &graph,
            Some(&first.state),
            &attempt_settled("refund", 2, busy(again)),
            hour(2),
        )
        .unwrap();
        let asked: Vec<_> = (runs(&stepped).iter())
            .map(|run| (run.attempt.get(), run.not_before))
            .collect();
        (asked, stepped.state)
    };
    let (asked, _) = after_second(Again::After(Duration::from_secs(1)));
    assert_eq!(asked, vec![(3, hour(2).later_by(Duration::from_secs(3)))]);
    let (asked, second) = after_second(Again::After(Duration::from_secs(10)));
    assert_eq!(asked, vec![(3, hour(2).later_by(Duration::from_secs(10)))]);
    let third = step_at(
        &graph,
        Some(&second),
        &attempt_settled("refund", 3, busy(Again::May)),
        hour(3),
    )
    .unwrap();
    assert_eq!(runs(&third), Vec::<&Attempt>::new());
    assert_eq!(
        failed_with(&third.state, "refund").0,
        ErrorType("shop.busy".to_owned())
    );
    assert!(third.state.jobs.is_empty());
}

/// What a failed attempt says decides whether another follows, and the wait that it names is kept where the engine judges the failure (machine §5.3, errors §3.1).
///
/// Scenario: attempt 1 of `refund` fails, apart: with a `shop.busy` that may not be tried again; with a result that does not pass; with a failure of `shop.lost`, which the kind does not state, that says another attempt could help, with one that says it could not, and with one that names a wait of 10 seconds.
///
/// Expected behavior:
/// - the `shop.busy` fails the firing at once, with `shop.busy`, and so does the `shop.lost` that says it could not, with `failure.violated`; neither is tried again;
/// - the result is tried again after 1.5 s, since `result.violated` allows another attempt;
/// - the `shop.lost` that could help is tried again after 1.5 s, and the one that names 10 s after 10 s: `failure.violated` keeps what the failure said.
#[test]
fn what_a_failed_attempt_says_decides_another_attempt() {
    let graph = refunds(&json!({}));
    let state = begun(&graph);
    let settled = |settlement: Settlement| {
        let settled = attempt_settled("refund", 1, settlement);
        step(&graph, Some(&state), &settled).unwrap()
    };
    let tried_again = |settlement: Settlement| {
        (runs(&settled(settlement)).iter())
            .map(|run| (run.attempt.get(), run.not_before))
            .collect::<Vec<_>>()
    };
    let after = |millis: u64| vec![(2, now().later_by(Duration::from_millis(millis)))];
    let lost = |again| settlement("shop.lost", &Value::Null, again);
    let busy = settlement("shop.busy", &Value::Null, Again::MayNot);
    for (last, error_type) in [
        (busy, "shop.busy"),
        (lost(Again::MayNot), "failure.violated"),
    ] {
        let stepped = settled(last);
        assert_eq!(runs(&stepped), Vec::<&Attempt>::new(), "{error_type}");
        let (failed, _) = failed_with(&stepped.state, "refund");
        assert_eq!(failed, ErrorType(error_type.to_owned()));
    }
    assert_eq!(tried_again(Settlement::Result(json!([]))), after(1_500));
    assert_eq!(tried_again(lost(Again::May)), after(1_500));
    assert_eq!(
        tried_again(lost(Again::After(Duration::from_secs(10)))),
        after(10_000)
    );
}

/// A failure that the engine made of an attempt fails it as it stands, and is never judged against what the kind states; the rule for retries then decides as of any failed attempt (machine §2, §5.3).
///
/// Scenario: `refund`, whose kind states neither `attempt.lost` nor `failure.violated`, may make two attempts. Apart: attempt 1 and then attempt 2 settle with an `attempt.lost` that the engine made; attempt 1 settles with a `failure.violated` that the engine made, which holds a violation at `/result` and says that no other attempt could help; and attempt 1 settles with an `attempt.lost` that is given, as a worker would give it, saying that no other attempt could help.
///
/// Expected behavior:
/// - after the first made `attempt.lost`, attempt 2 is asked for, 1.5 s on; after the second, the firing fails with `attempt.lost` and no details;
/// - the made `failure.violated` fails the firing at once, with the violation at `/result` that it holds;
/// - the given `attempt.lost` is judged as a worker's, and fails the firing with `failure.violated` at `/type`.
#[test]
fn a_made_failure_fails_the_attempt_as_it_stands() {
    let graph = refunds(&json!({"retry": {"attempts": 2}}));
    let state = begun(&graph);
    let by_the_engine = |error_type: &str, details: &Value, again| {
        Settled::Made(Made::new(failure(error_type, details, again)).unwrap())
    };
    let lost = |number| {
        attempt_settled_as(
            "refund",
            number,
            by_the_engine("attempt.lost", &Value::Null, Again::May),
        )
    };
    let first = step(&graph, Some(&state), &lost(1)).unwrap();
    assert_eq!(
        (runs(&first).iter())
            .map(|run| (run.attempt.get(), run.not_before))
            .collect::<Vec<_>>(),
        vec![(2, now().later_by(Duration::from_millis(1_500)))]
    );
    let second = step(&graph, Some(&first.state), &lost(2)).unwrap();
    assert_eq!(
        failed_with(&second.state, "refund"),
        (ErrorType("attempt.lost".to_owned()), None)
    );
    let violation = Violation {
        at: Pointer::root().key("result"),
        expected: "an object".to_owned(),
        found: Found::Array,
    }
    .details();
    let violated = step(
        &graph,
        Some(&state),
        &attempt_settled_as(
            "refund",
            1,
            by_the_engine(
                "failure.violated",
                &Value::Object(violation.clone()),
                Again::MayNot,
            ),
        ),
    )
    .unwrap();
    assert_eq!(runs(&violated), Vec::<&Attempt>::new());
    assert_eq!(
        failed_with(&violated.state, "refund"),
        (ErrorType("failure.violated".to_owned()), Some(violation))
    );
    let given = step(
        &graph,
        Some(&state),
        &attempt_settled(
            "refund",
            1,
            settlement("attempt.lost", &Value::Null, Again::MayNot),
        ),
    )
    .unwrap();
    let (error_type, details) = failed_with(&given.state, "refund");
    assert_eq!(error_type, ErrorType("failure.violated".to_owned()));
    assert_eq!(
        details.and_then(|details| details.get("at").cloned()),
        Some(json!("/type"))
    );
}

/// A failure that the engine made of an attempt, whose row leaves to the failure what it says of another attempt, asks for the next one after the wait that it names, and not after the node's own (machine §2, §5.3).
///
/// Scenario: `refund` may make two attempts, the second 1.5 s after the first fails; attempt 1 settles with a `failure.violated` that the engine made, which holds a violation at `/result`, says that another attempt could help, and names a wait of 90 s.
///
/// Expected behavior:
/// - attempt 2 is asked for, not before 90 s after the step's instant.
#[test]
fn a_made_failure_waits_as_long_as_it_names() {
    let graph = refunds(&json!({"retry": {"attempts": 2}}));
    let violation = Violation {
        at: Pointer::root().key("result"),
        expected: "an object".to_owned(),
        found: Found::Array,
    }
    .details();
    let wait = Again::After(Duration::from_secs(90));
    let made = Made::new(failure("failure.violated", &Value::Object(violation), wait)).unwrap();
    let next = step(
        &graph,
        Some(&begun(&graph)),
        &attempt_settled_as("refund", 1, Settled::Made(made)),
    )
    .unwrap();
    assert_eq!(
        (runs(&next).iter())
            .map(|run| (run.attempt.get(), run.not_before))
            .collect::<Vec<_>>(),
        vec![(2, now().later_by(Duration::from_secs(90)))]
    );
}

/// A retry's wait is made a duration in one place: rounded to the nearest nanosecond, and the latest instant where it is longer than any (machine §5.3).
///
/// Scenario: `refund` says `first_seconds` 1.0000000005, and, apart, 1.0000000004999, just under half a nanosecond past a second, and 9007199254740991, 2^53 − 1, the most of a number (types §2.6); attempt 1 fails with a `shop.busy` that may be tried again.
///
/// Expected behavior:
/// - the first asks attempt 2 not before 1.000000001 s after the step's instant, the second 1 s after it, and the third not before the last instant that can be written.
#[test]
fn a_retry_s_wait_is_rounded_to_the_nearest_nanosecond_and_saturates() {
    let cases: [(f64, Instant); 3] = [
        (1.000_000_000_5, now().later_by(Duration::new(1, 1))),
        (1.000_000_000_499_9, now().later_by(Duration::from_secs(1))),
        (
            9_007_199_254_740_991.0,
            "9999-12-31T23:59:59.999999999Z".parse().unwrap(),
        ),
    ];
    for (first_seconds, not_before) in cases {
        let graph = refunds(&json!({"retry": {"first_seconds": first_seconds}}));
        let state = begun(&graph);
        let stepped = step(
            &graph,
            Some(&state),
            &attempt_settled(
                "refund",
                1,
                settlement("shop.busy", &Value::Null, Again::May),
            ),
        )
        .unwrap();
        assert_eq!(
            runs(&stepped)
                .iter()
                .map(|run| run.not_before)
                .collect::<Vec<_>>(),
            vec![not_before]
        );
    }
}

/// A retry's wait that is no number is no wait: a first wait of 0 seconds stays no wait however far the factor has grown (machine §5.3).
///
/// Scenario: `refund` says `attempts` 22, `first_seconds` 0 and `factor` 9007199254740991, 2^53 − 1, the most of a number (types §2.6), so that before attempt 22 the factor has grown past every double, and 0 seconds times it are no number; attempts 1 to 21 each fail with a `shop.busy` that may be tried again.
///
/// Expected behavior:
/// - each of attempts 2 to 22 is asked for not before the step's own instant.
#[test]
fn a_retry_s_wait_that_is_no_number_is_no_wait() {
    let graph = refunds(&json!({
        "retry": {"attempts": 22, "first_seconds": 0, "factor": 9_007_199_254_740_991_u64}
    }));
    let mut state = begun(&graph);
    for attempt in 1..=21 {
        let busy = settlement("shop.busy", &Value::Null, Again::May);
        let stepped = step(
            &graph,
            Some(&state),
            &attempt_settled("refund", attempt, busy),
        )
        .unwrap();
        assert_eq!(
            runs(&stepped)
                .iter()
                .map(|run| run.not_before)
                .collect::<Vec<_>>(),
            vec![now()],
            "after attempt {attempt}"
        );
        state = stepped.state;
    }
}

/// A settlement that names no newest attempt of an open job changes nothing and records no taken id: one of an attempt after which another was asked for, one of an attempt that the run never asked for, and one that arrives after its job closed (machine §5.3, §5.9, law L4).
///
/// Scenario: attempt 1 fails and attempt 2 is asked for; then attempt 1 settles again, attempt 7 settles, and, after attempt 2 settles with a result that passes, attempt 2 settles again.
///
/// Expected behavior:
/// - each of the three gives the state that it was given, and asks for nothing.
#[test]
fn a_settlement_that_names_no_newest_attempt_changes_nothing() {
    let graph = refunds(&json!({}));
    let state = begun(&graph);
    let busy = settlement("shop.busy", &Value::Null, Again::May);
    let retried = step(
        &graph,
        Some(&state),
        &attempt_settled("refund", 1, busy.clone()),
    )
    .unwrap()
    .state;
    let done = step(
        &graph,
        Some(&retried),
        &attempt_settled("refund", 2, Settlement::Result(json!({"refund_id": "r1"}))),
    )
    .unwrap()
    .state;
    let unchanged = |state: &State, occurrence: Occurrence| {
        let stepped: Step = step(&graph, Some(state), &occurrence).unwrap();
        assert_eq!(&stepped.state, state);
        assert_eq!(stepped.commands, Vec::new());
    };
    unchanged(&retried, attempt_settled("refund", 1, busy));
    unchanged(
        &retried,
        attempt_settled("refund", 7, Settlement::Result(json!({"refund_id": "r1"}))),
    );
    unchanged(
        &done,
        attempt_settled("refund", 2, Settlement::Result(json!({"refund_id": "r1"}))),
    );
}

/// A retry's wait is worked out the same bit for bit wherever a step runs: `factor` to its power by squaring, with `*` alone (machine §5.3, law L1).
///
/// Scenario: `refund` says `attempts` 7, `first_seconds` 1e9 and `factor` 1.1; attempts 1 to 6 each fail with a `shop.busy` that may be tried again, at the start's instant.
///
/// Expected behavior:
/// - attempt 7 is asked not before 1,610,510,000 s and 477 ns after that instant: 1e9 times 1.1 to the power 5, 1.1 times the square of 1.1 squared, is 1,610,510,000.0000005 s as a double, and to the nearest nanosecond 1,610,510,000.000000477 s.
#[test]
fn a_retry_s_wait_is_pinned_to_its_nanoseconds() {
    let graph = refunds(&json!({"retry": {"attempts": 7, "first_seconds": 1e9, "factor": 1.1}}));
    let mut state = begun(&graph);
    let mut asked = Vec::new();
    for number in 1..=6 {
        let busy = settlement("shop.busy", &Value::Null, Again::May);
        let stepped = step(
            &graph,
            Some(&state),
            &attempt_settled("refund", number, busy),
        )
        .unwrap();
        asked = (runs(&stepped).iter())
            .map(|run| (run.attempt.get(), run.not_before))
            .collect();
        state = stepped.state;
    }
    assert_eq!(
        asked,
        vec![(7, now().later_by(Duration::new(1_610_510_000, 477)))]
    );
}
