// SPDX-License-Identifier: Apache-2.0
//! Scenarios, what a rehearsal gives and a scenario's refusals, of every case that their types hold, built once for the two crates whose tests write them: the rehearsals crate asserts their JSON, and the output crate the schemas' verdict on it.

use std::collections::BTreeMap;

use graphs::{ErrorType, Finding, Name};
use kinegraph_rehearsals::{
    Answer, AnswerWord, Arrival, ArrivedAnswer, Difference, Emission, Expect, ExpectedReceipt,
    ExpectedToken, Happened, Message, Rehearsed, Scenario, ScenarioName, ScenarioRefusal, StandIn,
    Stop, Unfit,
};
use kinegraph_runs::{Error, Failure, Found, StartRefusal, StartStep, Status, Tag, Violation};
use pointer::Pointer;
use serde_json::json;

use crate::record_values;

/// Returns the name `name`.
fn name(name: &str) -> Name {
    Name(name.to_owned())
}

/// Returns the pointer that `text` writes; the values write only pointers that are.
fn pointer(text: &str) -> Pointer {
    text.parse().unwrap()
}

/// Returns the scenario's name that the values give each scenario and each result.
fn scenario_name() -> ScenarioName {
    ScenarioName("an order that nobody picks is refunded".to_owned())
}

/// Returns the scenario with no field but the three that it needs.
pub(crate) fn bare_scenario() -> Scenario {
    Scenario {
        scenario: graphs::One,
        name: scenario_name(),
        description: None,
        document: "../returns.json".to_owned(),
        space: None,
        at: None,
        trigger: None,
        event: None,
        stand_ins: None,
        arrivals: None,
        expect: None,
    }
}

/// Returns the failure `shop.busy`, which may be tried again.
fn busy() -> Failure {
    Failure {
        error: Error {
            error_type: ErrorType("shop.busy".to_owned()),
            message: "The desk is closed.".to_owned(),
            details: None,
        },
        retryable: true,
        retry_after_seconds: None,
    }
}

/// Returns a stand-in of each of the three forms: `notify`'s with one answer, `pick`'s with an emission after three days and one with every field, and `refund`'s with an answer for each attempt.
fn stand_ins() -> BTreeMap<Name, StandIn> {
    BTreeMap::from([
        (
            name("notify"),
            StandIn::Answer(Answer::Output {
                output: json!({"sent": true}),
            }),
        ),
        (
            name("pick"),
            StandIn::Emits {
                emits: vec![
                    Emission {
                        port: name("expired"),
                        payload: None,
                        after_seconds: Some(259_200.0),
                    },
                    Emission {
                        port: name("picked"),
                        payload: Some(json!({"by": "ana"})),
                        after_seconds: Some(0.5),
                    },
                ],
            },
        ),
        (
            name("refund"),
            StandIn::Attempts {
                attempts: vec![
                    Answer::Error { error: busy() },
                    Answer::Output {
                        output: json!({"refund_id": "r1"}),
                    },
                ],
            },
        ),
    ])
}

/// Returns an arrival of each case: a message to a receive and one to a process, an answer and a stop.
fn arrivals() -> Vec<Arrival> {
    vec![
        Arrival::Message {
            after_seconds: None,
            message: Message::ToReceive {
                receive: name("returns"),
                payload: json!({"order_id": "o1"}),
                id: None,
            },
        },
        Arrival::Message {
            after_seconds: Some(60.0),
            message: Message::ToProcess {
                node: name("desk"),
                tag: Some(Tag("[]".to_owned())),
                name: name("note"),
                payload: json!("call back"),
                id: Some("m2".to_owned()),
            },
        },
        Arrival::Answer {
            after_seconds: Some(3_600.0),
            answer: ArrivedAnswer {
                node: name("approve"),
                tag: None,
                answer: AnswerWord::Approve,
                comment: Some("fine".to_owned()),
            },
        },
        Arrival::Stop {
            after_seconds: Some(86_400.0),
            stop: Stop {},
        },
    ]
}

/// Returns the scenario that gives every field: a description, the space `north`, an instant given with a fraction of zeros and `+00:00`, a trigger and an event; a stand-in of each of the three forms, `refund`'s with an answer for each attempt, `notify`'s with one answer, and `pick`'s with an emission after three days and one with every field; an arrival of each case, a message to a receive and one to a process, an answer and a stop; and an expectation of each of the three.
pub(crate) fn whole_scenario() -> Scenario {
    Scenario {
        description: Some("A pick that expires is refunded on the second attempt.".to_owned()),
        space: Some("north".parse().unwrap()),
        at: Some("2026-12-22T09:30:00.000+00:00".parse().unwrap()),
        trigger: Some(name("start")),
        event: Some(json!({"order_id": "o1", "cents": 500})),
        stand_ins: Some(stand_ins()),
        arrivals: Some(arrivals()),
        expect: Some(Expect {
            status: Some(Status::Completed),
            tokens: Some(vec![
                ExpectedToken {
                    node: name("pick"),
                    port: Some(name("expired")),
                    holds: None,
                },
                ExpectedToken {
                    node: name("refund"),
                    port: None,
                    holds: Some(BTreeMap::from([(pointer("/refund_id"), json!("r1"))])),
                },
            ]),
            receipts: Some(vec![ExpectedReceipt {
                edge: name("tell_desk"),
                receipt: "delivered".to_owned(),
            }]),
        }),
        ..bare_scenario()
    }
}

/// Returns the violation of a payload whose `cents` is a text, where the schema states an integer.
fn violation() -> Violation {
    Violation {
        at: pointer("/cents"),
        expected: "an integer".to_owned(),
        found: Found::String,
    }
}

/// Returns what a rehearsal gives in each of the three ways that this build writes: ended, as the record's values' failed run, with a difference of `status`, one of an entry of `tokens` whose token did not fit, and one whose entry found no token; unanswered at `refund`, as the record's values' running run, which waits for `refund`'s job; and refused at `event`.
pub(crate) fn rehearsals() -> [Rehearsed; 3] {
    let [_, failed_run, ..] = record_values::ended_runs();
    let record = record_values::record(failed_run);
    [
        Rehearsed::Ended {
            scenario: scenario_name(),
            record,
            differences: vec![
                Difference {
                    at: pointer("/expect/status"),
                    expected: json!("completed"),
                    found: Some(Happened::Status(Status::Failed)),
                },
                Difference {
                    at: pointer("/expect/tokens/1"),
                    expected: json!({"node": "refund", "holds": {"/refund_id": "r1", "/note": "late"}}),
                    found: Some(Happened::Token {
                        port: name("main"),
                        holds: BTreeMap::from([(pointer("/refund_id"), json!("r2"))]),
                    }),
                },
                Difference {
                    at: pointer("/expect/tokens/2"),
                    expected: json!({"node": "notify"}),
                    found: None,
                },
            ],
        },
        Rehearsed::Unanswered {
            scenario: scenario_name(),
            node: name("refund"),
            record: record_values::record(record_values::running_run()),
            differences: [],
        },
        Rehearsed::Refused {
            scenario: scenario_name(),
            refusal: StartRefusal {
                step: StartStep::Event,
                violation: Some(violation()),
            },
            differences: [],
        },
    ]
}

/// Returns a scenario's refusal with one thing of each reason that this build writes, in the order of the page's items.
pub(crate) fn refusal() -> ScenarioRefusal {
    ScenarioRefusal {
        reasons: vec![
            Unfit::Malformed {
                violation: Violation {
                    at: pointer("/stand_in"),
                    expected: "no key of this name".to_owned(),
                    found: Found::Object,
                },
            },
            Unfit::DocumentUnreadable {
                at: pointer("/document"),
            },
            Unfit::DocumentRefused {
                at: pointer("/document"),
                findings: vec![Finding {
                    at: pointer("/nodes/0/kind"),
                    message: "The kind `shop.refnud@1` is not in the lock file.".to_owned(),
                }],
            },
            Unfit::NoTrigger { at: pointer("") },
            Unfit::UnknownTrigger {
                at: pointer("/trigger"),
            },
            Unfit::UnknownNode {
                at: pointer("/stand_ins/refnud"),
            },
            Unfit::StandInNotTaken {
                at: pointer("/stand_ins/total"),
            },
            Unfit::StandInOfAnotherShape {
                at: pointer("/stand_ins/pick"),
            },
            Unfit::UnknownPort {
                at: pointer("/stand_ins/desk/emits/0/port"),
            },
            Unfit::PayloadRefused {
                at: pointer("/stand_ins/refund/attempts/1/output"),
                violation: violation(),
            },
            Unfit::ErrorRefused {
                at: pointer("/stand_ins/refund/attempts/0/error"),
                violation: None,
            },
            Unfit::ErrorRefused {
                at: pointer("/stand_ins/notify/error"),
                violation: Some(Violation {
                    at: pointer("/details/name"),
                    expected: "this key, which is required".to_owned(),
                    found: Found::Missing,
                }),
            },
            Unfit::UnknownNode {
                at: pointer("/expect/tokens/0/node"),
            },
            Unfit::UnknownPort {
                at: pointer("/expect/tokens/1/port"),
            },
        ],
    }
}
