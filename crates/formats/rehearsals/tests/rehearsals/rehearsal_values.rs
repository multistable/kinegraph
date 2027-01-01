// SPDX-License-Identifier: Apache-2.0
//! Scenarios, what a rehearsal gives and a scenario's refusals, of every case that their types hold, built once for the three test programs that mount them: the rehearsals crate's asserts their JSON and reads them back, the output crate's holds the schemas' verdict on it, as this build and a later one write it, and reads a scenario's version by serde, and the rehearsal reader's reads the two scenarios as a file's text.

use std::collections::BTreeMap;

use graphs::{ErrorType, Finding, Name, Rule};
use kinegraph_rehearsals::{
    Answer, ApprovalAnswer, Arrival, ArrivalReply, ArrivedAnswer, Difference, Emission, Expect,
    ExpectedReceipt, ExpectedToken, FoundToken, HoldAnswer, Message, Rehearsed, Scenario,
    ScenarioName, ScenarioRefusal, StandIn, Stop, Unfit,
};
use kinegraph_runs::{
    Error, Failure, Found, MessageReply, StartRefusal, StartStep, Status, Tag, Violation,
};
use pointer::Pointer;
use serde_json::json;

use crate::record_values::{self, name};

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
            answer: ArrivedAnswer::ToApproval {
                node: name("approve"),
                tag: None,
                answer: ApprovalAnswer::Approve,
                comment: Some("fine".to_owned()),
            },
        },
        Arrival::Answer {
            after_seconds: Some(7_200.0),
            answer: ArrivedAnswer::ToApproval {
                node: name("approve"),
                tag: Some(Tag("[]".to_owned())),
                answer: ApprovalAnswer::Reject,
                comment: None,
            },
        },
        Arrival::Answer {
            after_seconds: Some(10_800.0),
            answer: ArrivedAnswer::ToHeldFiring {
                node: name("refund"),
                tag: None,
                answer: HoldAnswer::Again,
            },
        },
        Arrival::Answer {
            after_seconds: Some(14_400.0),
            answer: ArrivedAnswer::ToHeldFiring {
                node: name("refund"),
                tag: Some(Tag("[]".to_owned())),
                answer: HoldAnswer::Fail,
            },
        },
        Arrival::Stop {
            after_seconds: Some(86_400.0),
            stop: Stop {},
        },
    ]
}

/// Returns the scenario that gives every field: a description, the space `north`, an instant given with a fraction of zeros and `+00:00`, a trigger and an event; a stand-in of each of the three forms, `refund`'s with an answer for each attempt, `notify`'s with one answer, and `pick`'s with an emission after three days and one with every field; an arrival of each case, a message to a receive and one to a process, an answer with each of the four words, an approval's two and a held firing's two, and a stop; and an expectation of each of the three.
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

/// Returns what a rehearsal gives in each of the four ways in which it stops: ended, as the record's values' failed run, with three arrivals answered, the second as `violated`, and a difference of `status`, one of an entry of `tokens` whose token did not fit, and one whose entry found no token; waiting, as the record's values' running run, with an arrival answered and a difference of `status`; unanswered at `refund`, as the same running run, which waits for `refund`'s job; and refused at `event`.
pub(crate) fn rehearsals() -> [Rehearsed; 4] {
    let [_, failed_run, ..] = record_values::ended_runs();
    let record = record_values::record(failed_run);
    [
        Rehearsed::Ended {
            scenario: scenario_name(),
            arrivals: vec![
                ArrivalReply::Message(MessageReply::RunEnded),
                ArrivalReply::Message(MessageReply::Violated {
                    violation: violation(),
                }),
                ArrivalReply::Message(MessageReply::Admitted),
            ],
            record,
            differences: vec![
                Difference::Status {
                    at: pointer("/expect/status"),
                    expected: Status::Completed,
                    found: Status::Failed,
                },
                Difference::Token {
                    at: pointer("/expect/tokens/1"),
                    expected: ExpectedToken {
                        node: name("refund"),
                        port: None,
                        holds: Some(BTreeMap::from([
                            (pointer("/refund_id"), json!("r1")),
                            (pointer("/note"), json!("late")),
                        ])),
                    },
                    found: Some(FoundToken {
                        port: name("main"),
                        holds: BTreeMap::from([(pointer("/refund_id"), json!("r2"))]),
                    }),
                },
                Difference::Token {
                    at: pointer("/expect/tokens/2"),
                    expected: ExpectedToken {
                        node: name("notify"),
                        port: None,
                        holds: None,
                    },
                    found: None,
                },
            ],
        },
        Rehearsed::Waiting {
            scenario: scenario_name(),
            arrivals: vec![ArrivalReply::Message(MessageReply::NoReceive)],
            record: record_values::record(record_values::running_run()),
            differences: vec![Difference::Status {
                at: pointer("/expect/status"),
                expected: Status::Completed,
                found: Status::Running,
            }],
        },
        Rehearsed::Unanswered {
            scenario: scenario_name(),
            node: name("refund"),
            arrivals: Vec::new(),
            record: record_values::record(record_values::running_run()),
            differences: [],
        },
        Rehearsed::Refused {
            scenario: scenario_name(),
            refusal: StartRefusal {
                step: StartStep::Event,
                violation: Some(violation()),
            },
            arrivals: [],
            differences: [],
        },
    ]
}

/// Returns a scenario's refusals, each of what the first item of scenario §6 that it does not meet finds: of item 1, the file's two findings, two keys named a second time, and the one violation of a scenario as a value; of item 2, a document that cannot be read, and one that the check refuses; and of items 3 to 5, read together, one refusal with a trigger that the document does not have and one thing of each other reason, and one with no trigger, which stands where `trigger` would. Each holds its things in the order of the scenario's fields (§1), a list's entries in their order, and stand-ins by their nodes' ids as bytes compare: `desk`, `notify`, `pick`, `refnud`, `refund`, `total`.
pub(crate) fn refusals() -> [ScenarioRefusal; 6] {
    let one = |reason: Unfit| ScenarioRefusal {
        reasons: vec![reason],
    };
    [
        one(Unfit::FileRefused {
            findings: vec![
                Finding {
                    at: pointer("/stand_ins/refund"),
                    location: None,
                    rule: Rule::StatedTwice,
                    message: "The key \"refund\" is named a second time in this object.".to_owned(),
                },
                Finding {
                    at: pointer("/expect/status"),
                    location: None,
                    rule: Rule::StatedTwice,
                    message: "The key \"status\" is named a second time in this object.".to_owned(),
                },
            ],
        }),
        one(Unfit::Malformed {
            violation: Violation {
                at: pointer("/stand_in"),
                expected: "no key of this name".to_owned(),
                found: Found::Object,
            },
        }),
        one(Unfit::DocumentUnreadable {
            at: pointer("/document"),
        }),
        one(Unfit::DocumentRefused {
            at: pointer("/document"),
            findings: vec![Finding {
                at: pointer("/nodes/0/kind"),
                location: None,
                rule: Rule::NoManifest,
                message: "The kind `shop.refnud@1` is not in the lock file.".to_owned(),
            }],
        }),
        of_items_three_to_five(),
        ScenarioRefusal {
            reasons: vec![
                Unfit::TriggerNotNamed { at: pointer("") },
                Unfit::StandInNotTaken {
                    at: pointer("/stand_ins/total"),
                },
            ],
        },
    ]
}

/// Returns the refusal of items 3 to 5 of scenario §6 that holds a trigger that the document does not have and one thing of each other reason of those items, in the order of the scenario's fields, `refund`'s error twice: once of a type that its node cannot fail with, and once with details that do not pass.
fn of_items_three_to_five() -> ScenarioRefusal {
    ScenarioRefusal {
        reasons: vec![
            Unfit::UnknownTrigger {
                at: pointer("/trigger"),
            },
            Unfit::UnknownPort {
                at: pointer("/stand_ins/desk/emits/0/port"),
            },
            Unfit::ErrorRefused {
                at: pointer("/stand_ins/notify/error"),
                violation: Some(Violation {
                    at: pointer("/details/name"),
                    expected: "this key, which is required".to_owned(),
                    found: Found::Missing,
                }),
            },
            Unfit::StandInOfAnotherShape {
                at: pointer("/stand_ins/pick"),
            },
            Unfit::UnknownNode {
                at: pointer("/stand_ins/refnud"),
            },
            Unfit::ErrorRefused {
                at: pointer("/stand_ins/refund/attempts/0/error"),
                violation: None,
            },
            Unfit::PayloadRefused {
                at: pointer("/stand_ins/refund/attempts/1/output"),
                violation: violation(),
            },
            Unfit::StandInNotTaken {
                at: pointer("/stand_ins/total"),
            },
            Unfit::UnknownNode {
                at: pointer("/expect/tokens/0/node"),
            },
            Unfit::UnknownPort {
                at: pointer("/expect/tokens/1/port"),
            },
            Unfit::UnknownEdge {
                at: pointer("/expect/receipts/0/edge"),
            },
        ],
    }
}
