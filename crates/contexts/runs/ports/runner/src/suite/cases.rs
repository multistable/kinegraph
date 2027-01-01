// SPDX-License-Identifier: Apache-2.0
//! The suite's cases, over the documents and the manifest of the fixture beside the crate (`cases/`): the thin workflow, which takes a refund for an order of more than 100 cents and waits 30 days for a smaller one, its refund succeeding at once, succeeding after two failures, or failing at each attempt; two waits whose timers are set in one order and fire in the other; and, in [`messages`], the cases of a run that is handed a message. The fixture's `shop.pack.json`, the manifest of a mounted process, is of no case: the tests of such work take it by its path.

mod messages;

use std::collections::BTreeMap;

use graphs::{ErrorType, Name};
use runs::{Error, Failure, Settled, Settlement};
use serde_json::{Value, json};

pub use messages::message_cases;

use super::{Case, CommandSeen, FiringSeen, Observed, PhaseSeen, RunSeen, TokenSeen};

/// The thin workflow: a start; a transform `shape` that reads the input's `cents`; a switch `route` that makes `big` active where they are more than 100, and else `small`; the effect `refund` of `shop.refund@1` on `big`; and the wait `pause` of 30 days on `small`. Its output is `{"done": true}`.
const THIN: &str = include_str!("../../cases/thin.json");

/// Two waits after a start: `late` of 60 seconds and `early` of 30, set in that order, each followed by a wait of a second, `after_late` and `after_early`. Its output is `{"done": true}`.
const TWO_WAITS: &str = include_str!("../../cases/two-waits.json");

/// The manifest of the effect `shop.refund`: its configuration requires a text `order_id`; `main` emits an object with a text `refund_id`; it states `shop.busy` and `shop.refused`; and it tries its work three times.
const REFUND: &str = include_str!("../../cases/shop.refund.json");

/// The root tag, under which each firing of the cases' runs is (machine §4).
const ROOT: &str = "[]";

/// Returns the suite's cases of a run that is handed no message, in the order in which [`super::suite`] runs them.
#[must_use]
pub fn cases() -> Vec<Case> {
    vec![
        thin_big(),
        thin_small(),
        thin_retried(),
        thin_failed(),
        two_waits(),
    ]
}

/// Returns the case named `name`, of [`cases`] and [`message_cases`], or none where no case has that name.
#[must_use]
pub fn case(name: &str) -> Option<Case> {
    (cases().into_iter().chain(message_cases())).find(|case| case.name == name)
}

/// An order of 500 cents, whose refund succeeds at its first attempt: the run completes.
fn thin_big() -> Case {
    Case {
        name: "thin_big",
        document: THIN,
        manifests: &[REFUND],
        event: json!({"cents": 500}),
        settlements: refund(vec![refunded()]),
        sending: Vec::new(),
        expected: Observed {
            run: completed(),
            firings: refunding(succeeded(&["main"])),
            tokens: refunded_tokens(),
            messages: Vec::new(),
            replies: Vec::new(),
            commands: Some(vec![attempt(1), finish()]),
        },
    }
}

/// An order of 50 cents, which waits 30 days: the run completes once the timer fires.
fn thin_small() -> Case {
    Case {
        name: "thin_small",
        document: THIN,
        manifests: &[REFUND],
        event: json!({"cents": 50}),
        settlements: BTreeMap::new(),
        sending: Vec::new(),
        expected: Observed {
            run: completed(),
            firings: vec![
                firing("pause", succeeded(&["main"])),
                firing("refund", PhaseSeen::Skipped),
                firing("route", succeeded(&["small"])),
                firing("shape", succeeded(&["main"])),
                firing("start", succeeded(&["main"])),
            ],
            tokens: vec![
                token("pause", "main", waited(2_592_000)),
                token("route", "small", json!({"active_ports": ["small"]})),
                token("shape", "main", json!({"value": {"cents": 50}})),
                started(&json!({"cents": 50})),
            ],
            messages: Vec::new(),
            replies: Vec::new(),
            commands: Some(vec![timer("pause"), finish()]),
        },
    }
}

/// An order of 500 cents, whose refund fails twice as `shop.busy` and then succeeds: the run completes after three attempts.
fn thin_retried() -> Case {
    Case {
        name: "thin_retried",
        document: THIN,
        manifests: &[REFUND],
        event: json!({"cents": 500}),
        settlements: refund(vec![busy(), busy(), refunded()]),
        sending: Vec::new(),
        expected: Observed {
            run: completed(),
            firings: refunding(succeeded(&["main"])),
            tokens: refunded_tokens(),
            messages: Vec::new(),
            replies: Vec::new(),
            commands: Some(vec![attempt(1), attempt(2), attempt(3), finish()]),
        },
    }
}

/// An order of 500 cents, whose refund fails as `shop.busy` at each of its three attempts: the run fails with `run.unanswered_failure`, since no edge takes the failure (foundations §2.3).
fn thin_failed() -> Case {
    Case {
        name: "thin_failed",
        document: THIN,
        manifests: &[REFUND],
        event: json!({"cents": 500}),
        settlements: refund(vec![busy()]),
        sending: Vec::new(),
        expected: Observed {
            run: RunSeen::Failed {
                error: error_type("run.unanswered_failure"),
            },
            firings: refunding(PhaseSeen::Failed {
                error: error_type("shop.busy"),
            }),
            tokens: vec![
                token("route", "big", json!({"active_ports": ["big"]})),
                token("shape", "main", json!({"value": {"cents": 500}})),
                started(&json!({"cents": 500})),
            ],
            messages: Vec::new(),
            replies: Vec::new(),
            commands: Some(vec![attempt(1), attempt(2), attempt(3), finish()]),
        },
    }
}

/// Two waits, set late first: the early one fires first, and so does the wait after it.
fn two_waits() -> Case {
    Case {
        name: "two_waits",
        document: TWO_WAITS,
        manifests: &[],
        event: json!({}),
        settlements: BTreeMap::new(),
        sending: Vec::new(),
        expected: Observed {
            run: completed(),
            firings: vec![
                firing("after_early", succeeded(&["main"])),
                firing("after_late", succeeded(&["main"])),
                firing("early", succeeded(&["main"])),
                firing("late", succeeded(&["main"])),
                firing("start", succeeded(&["main"])),
            ],
            tokens: vec![
                token("after_early", "main", waited(1)),
                token("after_late", "main", waited(1)),
                token("early", "main", waited(30)),
                token("late", "main", waited(60)),
                started(&json!({})),
            ],
            messages: Vec::new(),
            replies: Vec::new(),
            commands: Some(vec![
                timer("late"),
                timer("early"),
                timer("after_early"),
                timer("after_late"),
                finish(),
            ]),
        },
    }
}

/// Returns the settlements of the node `refund`.
fn refund(settlements: Vec<Settled>) -> BTreeMap<Name, Vec<Settled>> {
    BTreeMap::from([(name("refund"), settlements)])
}

/// Returns a refund that succeeded, with the `refund_id` `r1`.
fn refunded() -> Settled {
    Settled::Given(Settlement::Result(json!({"refund_id": "r1"})))
}

/// Returns a failure of `shop.busy`, after which another attempt could help.
fn busy() -> Settled {
    Settled::Given(Settlement::Failure(Failure {
        error: Error {
            error_type: error_type("shop.busy"),
            message: "The desk is closed.".to_owned(),
            details: None,
        },
        retryable: true,
        retry_after_seconds: None,
    }))
}

/// Returns a run that completed with the output `{"done": true}`.
fn completed() -> RunSeen {
    RunSeen::Completed {
        output: json!({"done": true}),
    }
}

/// Returns the name `text`.
fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// Returns the error type `text`.
fn error_type(text: &str) -> ErrorType {
    ErrorType(text.to_owned())
}

/// Returns the firings of the thin workflow's run for an order of more than 100 cents, whose refund ends in `phase`, in the order of their nodes. The refund was given its configuration, `{"order_id": "o1"}`.
fn refunding(phase: PhaseSeen) -> Vec<FiringSeen> {
    vec![
        firing("pause", PhaseSeen::Skipped),
        FiringSeen {
            payload: Some(json!({"order_id": "o1"})),
            ..firing("refund", phase)
        },
        firing("route", succeeded(&["big"])),
        firing("shape", succeeded(&["main"])),
        firing("start", succeeded(&["main"])),
    ]
}

/// Returns the tokens of the thin workflow's run for an order of 500 cents, whose refund succeeded, in the order of their nodes: the refund's first.
fn refunded_tokens() -> Vec<TokenSeen> {
    vec![
        token("refund", "main", json!({"refund_id": "r1"})),
        token("route", "big", json!({"active_ports": ["big"]})),
        token("shape", "main", json!({"value": {"cents": 500}})),
        started(&json!({"cents": 500})),
    ]
}

/// Returns the token that the trigger `start` emits for `event` (document §5).
fn started(event: &Value) -> TokenSeen {
    token(
        "start",
        "main",
        json!({"event": event, "matched_at": "instant"}),
    )
}

/// Returns what a wait of `seconds` emits (kinds §4).
fn waited(seconds: u32) -> Value {
    json!({"resumed_at": "instant", "waited_seconds": seconds})
}

/// Returns a firing of `node` under the root tag, in `phase`, whose work is not done outside the machine, so that it has no payload.
fn firing(node: &str, phase: PhaseSeen) -> FiringSeen {
    FiringSeen {
        node: node.to_owned(),
        tag: ROOT.to_owned(),
        phase,
        payload: None,
    }
}

/// Returns the phase of a firing that succeeded and made `ports` active.
fn succeeded(ports: &[&str]) -> PhaseSeen {
    PhaseSeen::Succeeded {
        ports: ports.iter().map(|&port| port.to_owned()).collect(),
    }
}

/// Returns a token that the firing of `node` under the root tag emitted on `port`, carrying `payload`.
fn token(node: &str, port: &str, payload: Value) -> TokenSeen {
    TokenSeen {
        node: node.to_owned(),
        tag: ROOT.to_owned(),
        port: port.to_owned(),
        payload,
    }
}

/// Returns the `run` of attempt `number` at the job of `refund`'s firing under the root tag (machine §4).
fn attempt(number: u32) -> CommandSeen {
    CommandSeen::Run {
        key: format!(r#"[[1,["refund",[]]],{number}]"#),
    }
}

/// Returns the `set_timer` of the wait of `node`'s firing under the root tag (machine §4).
fn timer(node: &str) -> CommandSeen {
    CommandSeen::SetTimer {
        key: format!(r#"[1,["{node}",[]],"wait",1]"#),
    }
}

/// Returns the run's `finish` (machine §4).
fn finish() -> CommandSeen {
    CommandSeen::Finish {
        key: r#"[1,"finish"]"#.to_owned(),
    }
}
