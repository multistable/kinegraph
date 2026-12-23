// SPDX-License-Identifier: Apache-2.0
//! How a rehearsal stops (scenario §1, §4, §6): a run that ends on the held clock, with the space and the event that it starts with, a start that is refused, the difference of `status`, and what this build does not carry out.

use kinegraph_rehearsal::{NotRehearsed, Uncarried, rehearse};
use kinegraph_rehearsals::{Difference, Rehearsed};
use kinegraph_runs::{StartStep, Status};
use machine::NotCarriedOut;
use serde_json::json;

use super::aids::{START, fitted, record_of, rehearsed, tokens};
use crate::pointer;

/// A run that ends is rehearsed to its end, as the run that scenario §1 states: the id `rehearsal`, the revision that its document and its manifests make, `rehearsal` as who started it, the instant at which the scenario starts it, and the clock moved to each instant at which something is due, so a wait of 30 days passes in one move (scenario §1, §4, §6).
///
/// Scenario: `thin` is rehearsed with 5 cents, so its switch makes `small` active and the run waits 30 days, once with no `at` and once with the `at` `2026-12-21T09:30:00+00:00`.
///
/// Expected behavior:
/// - the rehearsal stops as `ended`, with no difference, and the record's run is `rehearsal`, of the revision's digest, started by `rehearsal` at the scenario's `at`, written `2026-12-21T09:30:00Z`, or at `2000-01-01T00:00:00Z` where it names none;
/// - the run completed 30 days after it started, with its output, and its tokens are the start's, the transform's, the switch's on `small` and the wait's, in that order.
#[test]
fn a_run_that_ends_is_rehearsed_to_its_end_on_the_held_clock() {
    for (name, at, started, ended) in [
        ("small", None, START, "2000-01-31T00:00:00Z"),
        (
            "small, at an instant",
            Some("2026-12-21T09:30:00+00:00"),
            "2026-12-21T09:30:00Z",
            "2027-01-20T09:30:00Z",
        ),
    ] {
        let fitted = fitted(name);
        assert_eq!(
            fitted.scenario.at,
            at.map(|at| at.parse().unwrap()),
            "{name}"
        );
        let rehearsed = rehearse(&fitted).unwrap();
        let Rehearsed::Ended {
            scenario: _,
            record: _,
            differences,
        } = &rehearsed
        else {
            panic!("{rehearsed:?}");
        };
        assert_eq!(differences.as_slice(), []);
        let record = record_of(&rehearsed);
        assert_eq!(
            [
                &record["run"]["run"],
                &record["run"]["revision"],
                &record["run"]["started_by"],
                &record["run"]["started_at"]
            ],
            [
                &json!("rehearsal"),
                &json!(fitted.revision.digest().as_str()),
                &json!("rehearsal"),
                &json!(started)
            ]
        );
        assert_eq!(
            [
                &record["run"]["status"],
                &record["run"]["output"],
                &record["run"]["ended_at"]
            ],
            [&json!("completed"), &json!({"done": true}), &json!(ended)]
        );
        let pairs = |pairs: &[(&str, &str)]| {
            (pairs.iter())
                .map(|(node, port)| ((*node).to_owned(), (*port).to_owned()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            tokens(&record),
            pairs(&[
                ("start", "main"),
                ("shape", "main"),
                ("route", "small"),
                ("pause", "main")
            ])
        );
    }
}

/// The run's space and its event are the scenario's, or, where it leaves each out, `rehearsal` and the empty object (scenario §1).
///
/// Scenario: a start and a transform `here` whose `value` is the run's space are rehearsed, with no event: once with the space `shop`, and once with no space.
///
/// Expected behavior:
/// - `here` emits `shop` where the scenario names it, and `rehearsal` where it leaves it out;
/// - the record's run has the empty object as its input, each time.
#[test]
fn the_space_and_the_event_are_the_scenario_s_or_the_rehearsal_s() {
    for (name, space) in [
        ("a space named", "shop"),
        ("no space and no event", "rehearsal"),
    ] {
        let record = record_of(&rehearsed(name).unwrap());
        let here = (record["tokens"].as_array().unwrap().iter())
            .find(|token| token["node"] == "here")
            .map(|token| token["payload"].clone());
        assert_eq!(here, Some(json!({"value": space})), "{name}");
        assert_eq!(record["run"]["input"], json!({}), "{name}");
    }
}

/// A start that is refused makes no run, and the rehearsal says so with the start's refusal, and compares nothing (scenario §1, §6).
///
/// Scenario: `thin`, whose `input_schema` requires `cents`, is rehearsed with an empty event, and an expectation of `completed`.
///
/// Expected behavior:
/// - the rehearsal stops as `refused` at `input`, with no difference.
#[test]
fn a_start_that_is_refused_is_rehearsed_as_refused() {
    let rehearsed = rehearsed("no event, expecting completed").unwrap();
    let Rehearsed::Refused {
        scenario: _,
        refusal,
        differences,
    } = rehearsed
    else {
        panic!("{rehearsed:?}");
    };
    assert_eq!((refusal.step, differences.len()), (StartStep::Input, 0));
}

/// The expectation of `status` is read against the run where it ended: a difference where its status is another, at `/expect/status`, and none where it is the same (scenario §5, §6).
///
/// Scenario: `thin` is rehearsed with 5 cents, so the run completes, expecting `failed`, and then expecting `completed`.
///
/// Expected behavior:
/// - the first finds one difference, at `/expect/status`, expecting `failed` and finding `completed`; the second finds none.
#[test]
fn a_status_that_is_not_the_one_expected_is_a_difference() {
    for (expected, differences) in [
        (
            "failed",
            vec![Difference::Status {
                at: pointer("/expect/status"),
                expected: Status::Failed,
                found: Status::Completed,
            }],
        ),
        ("completed", Vec::new()),
    ] {
        let rehearsed = rehearsed(&format!("small, expecting {expected}")).unwrap();
        let Rehearsed::Ended {
            scenario: _,
            record: _,
            differences: found,
        } = rehearsed
        else {
            panic!("{rehearsed:?}");
        };
        assert_eq!(found, differences);
    }
}

/// What this build does not carry out is answered once the start is judged, once and whole, and nothing after the start is applied: what the machine refuses of the graph at the start, then each arrival, which the machine takes none of yet, then an expectation of `tokens` that holds an entry, since no token is compared yet. An expectation of `tokens` with no entry has nothing to compare, and is rehearsed. A start that is refused is answered as `refused`, whatever else the scenario holds, since no run is made and nothing is compared.
///
/// Scenario: a start and two waits after it are rehearsed, the edge to the second holding a guard, with two arrivals, a request to stop and another after 5 seconds, and an expectation of a token of `a`; then the two waits with no guard, no arrival and an expectation of `tokens` that holds none; then `thin` with no event, so its start is refused, with an arrival and an expectation of a token of `shape`.
///
/// Expected behavior:
/// - the first is not carried out, for the edge's guard, then the arrival at `/arrivals/0` and the one at `/arrivals/1`, then the expectation at `/expect/tokens`;
/// - the second is rehearsed, and stops as `ended`;
/// - the third stops as `refused` at `input`, with no difference.
#[test]
fn what_this_build_does_not_carry_out_is_answered_whole() {
    let Err(NotRehearsed::NotCarriedOut(things)) = rehearsed("a guard, two arrivals and a token")
    else {
        panic!("rehearsed");
    };
    let arrival = |at: &str| Uncarried::Arrival { at: pointer(at) };
    assert!(matches!(
        things.first(),
        Some(Uncarried::Graph(NotCarriedOut::EdgeGuard {
            from: _,
            port: _,
            to: _,
        }))
    ));
    assert_eq!(
        things.get(1..),
        Some(
            &[
                arrival("/arrivals/0"),
                arrival("/arrivals/1"),
                Uncarried::Tokens {
                    at: pointer("/expect/tokens")
                }
            ][..]
        )
    );
    assert!(matches!(
        rehearsed("no token expected"),
        Ok(Rehearsed::Ended {
            scenario: _,
            record: _,
            differences: _,
        })
    ));
    let refused = rehearsed("no event, an arrival and a token");
    let Ok(Rehearsed::Refused {
        scenario: _,
        refusal,
        differences,
    }) = refused
    else {
        panic!("{refused:?}");
    };
    assert_eq!((refusal.step, differences.len()), (StartStep::Input, 0));
}
