// SPDX-License-Identifier: Apache-2.0
//! The suite's cases of a run that is handed a message (foundations §2.5), over the workflow `paying` of the fixture: one message that comes before the run's first step; one that its receive admits while the run waits; two, of which one comes while the work of the first is under way; one whose payload its receive refuses; one that is sent twice; and one that comes once a step has ended the run.

use runs::{ArrivalId, Message, MessageFor, MessageVerdict, Sender};
use serde_json::{Value, json};

use super::{
    REFUND, completed, finish, firing, name, refunded, started, succeeded, timer, token, waited,
};
use crate::suite::case::{Place, Sending};
use crate::suite::{Case, CommandSeen, FiringSeen, MessageSeen, Observed, TokenSeen};

/// The workflow that is handed messages: a start; the wait `hold` of an hour after it, which keeps the run open; the receive `asked`, named `nudge`, of messages that hold a text `order`; and the effect `paid` of `shop.refund@1` after it, which refunds the message's order. Its output is `{"done": true}`.
const PAYING: &str = include_str!("../../../cases/paying.json");

/// Returns the cases of a run that is handed a message, in the order in which [`message_suite`](crate::message_suite) runs them.
#[must_use]
pub fn message_cases() -> Vec<Case> {
    vec![
        message_before_its_first_step(),
        message_admitted(),
        message_at_work(),
        message_refused(),
        message_sent_twice(),
        message_as_it_ends(),
    ]
}

/// One message that comes before the run's first step: the run takes its start first, as each run does, and then the message, which is admitted, and the order that it holds is refunded.
fn message_before_its_first_step() -> Case {
    one_admitted("message_before_its_first_step", Place::Pending)
}

/// One message, which the receive admits while the run waits: the order that it holds is refunded.
fn message_admitted() -> Case {
    one_admitted("message_admitted", Place::Open)
}

/// Returns the case `name` of one message that is handed at `at`, before the wait is over, and admitted.
fn one_admitted(name: &'static str, at: Place) -> Case {
    case(
        name,
        vec![sent(at, "m1", json!({"order": "o1"}))],
        vec![held(), paid("m1", json!({"order_id": "o1"})), starting()],
        admitted_tokens(&[("m1", "o1")]),
        vec![timer("hold"), attempt("m1"), finish()],
        vec![taken("m1", MessageVerdict::Admitted, None)],
        vec![MessageVerdict::Admitted],
    )
}

/// Two messages, of which the second comes while the refund of the first is at work: each is admitted under a tag of its own, and each order is refunded.
fn message_at_work() -> Case {
    case(
        "message_at_work",
        vec![
            sent(Place::Open, "m1", json!({"order": "o1"})),
            sent(Place::AtWork, "m2", json!({"order": "o2"})),
        ],
        vec![
            held(),
            paid("m1", json!({"order_id": "o1"})),
            paid("m2", json!({"order_id": "o2"})),
            starting(),
        ],
        admitted_tokens(&[("m1", "o1"), ("m2", "o2")]),
        vec![timer("hold"), attempt("m1"), attempt("m2"), finish()],
        vec![
            taken("m1", MessageVerdict::Admitted, None),
            taken("m2", MessageVerdict::Admitted, None),
        ],
        vec![MessageVerdict::Admitted, MessageVerdict::Admitted],
    )
}

/// One message whose payload does not pass the receive's schema: nothing of the run fires for it, and the record holds its payload.
fn message_refused() -> Case {
    case(
        "message_refused",
        vec![sent(Place::Open, "m1", json!({"order": 7}))],
        vec![held(), starting()],
        admitted_tokens(&[]),
        vec![timer("hold"), finish()],
        vec![taken(
            "m1",
            MessageVerdict::Violated,
            Some(json!({"order": 7})),
        )],
        vec![MessageVerdict::Violated],
    )
}

/// One message sent twice under one id, the second time with another order: the first is admitted and refunded, and the second is a duplicate, which changes nothing of the run but what its record says of it (law L4).
fn message_sent_twice() -> Case {
    case(
        "message_sent_twice",
        vec![
            sent(Place::Open, "m1", json!({"order": "o1"})),
            sent(Place::Open, "m1", json!({"order": "o2"})),
        ],
        vec![held(), paid("m1", json!({"order_id": "o1"})), starting()],
        admitted_tokens(&[("m1", "o1")]),
        vec![timer("hold"), attempt("m1"), finish()],
        vec![
            taken("m1", MessageVerdict::Admitted, None),
            taken(
                "m1",
                MessageVerdict::Duplicate,
                Some(json!({"order": "o2"})),
            ),
        ],
        vec![MessageVerdict::Admitted, MessageVerdict::Duplicate],
    )
}

/// One message that comes once a step has ended the run: it is answered `run_ended`, and the record holds nothing of it. The case fixes the order of the two, since a runner that hears of both at once may take either first, and the message's verdict is by which it took: one that it takes before the run's last step is admitted.
fn message_as_it_ends() -> Case {
    case(
        "message_as_it_ends",
        vec![sent(Place::Ended, "m1", json!({"order": "o1"}))],
        vec![held(), starting()],
        admitted_tokens(&[]),
        vec![timer("hold"), finish()],
        Vec::new(),
        vec![MessageVerdict::RunEnded],
    )
}

/// Returns the case `name` of the workflow [`PAYING`], started with an empty event, whose every refund succeeds: it hands `sending`, and its run completes with `firings`, `tokens`, `commands` and `messages`, and answers `replies`.
fn case(
    named: &'static str,
    sending: Vec<Sending>,
    firings: Vec<FiringSeen>,
    tokens: Vec<TokenSeen>,
    commands: Vec<CommandSeen>,
    messages: Vec<MessageSeen>,
    replies: Vec<MessageVerdict>,
) -> Case {
    Case {
        name: named,
        document: PAYING,
        manifests: &[REFUND],
        event: json!({}),
        settlements: [(name("paid"), vec![refunded()])].into(),
        sending,
        expected: Observed {
            run: completed(),
            firings,
            tokens,
            messages,
            replies,
            commands: Some(commands),
        },
    }
}

/// Returns the message `id` for the receive `nudge`, which holds `payload`, from the principal `ana`, handed at `at`.
fn sent(at: Place, id: &str, payload: Value) -> Sending {
    Sending {
        at,
        message: Message {
            id: ArrivalId(id.to_owned()),
            r#for: MessageFor::Receive(name("nudge")),
            payload,
            sender: Sender::Principal("ana".to_owned()),
        },
    }
}

/// Returns the message `id` for `nudge` as the record holds it, with its `verdict`, and its payload where it was not admitted.
fn taken(id: &str, verdict: MessageVerdict, payload: Option<Value>) -> MessageSeen {
    MessageSeen {
        id: id.to_owned(),
        receive: "nudge".to_owned(),
        verdict,
        payload,
    }
}

/// Returns the tag that the message `id` makes at the receive `asked`: its node, its port and its token's id, which is the arrival's (machine §4).
fn tag(id: &str) -> String {
    format!(r#"["asked","main",["arrival","{id}"]]"#)
}

/// Returns the firing of `hold`, whose hour passed.
fn held() -> FiringSeen {
    firing("hold", succeeded(&["main"]))
}

/// Returns the firing of the trigger.
fn starting() -> FiringSeen {
    firing("start", succeeded(&["main"]))
}

/// Returns the firing of `paid` under the tag of the message `id`, whose refund was given `config` and succeeded.
fn paid(id: &str, config: Value) -> FiringSeen {
    FiringSeen {
        tag: tag(id),
        payload: Some(config),
        ..firing("paid", succeeded(&["main"]))
    }
}

/// Returns the tokens of a run that admitted `messages`, each an id and the order that it holds, in the order of their nodes: of each message, its own at the receive and its refund's, and those of `hold` and of the trigger.
fn admitted_tokens(messages: &[(&str, &str)]) -> Vec<TokenSeen> {
    let under = |id: &str, of: TokenSeen| TokenSeen { tag: tag(id), ..of };
    let arrived = (messages.iter())
        .map(|(id, order)| under(id, token("asked", "main", json!({"order": order}))));
    let refunds = (messages.iter())
        .map(|(id, _)| under(id, token("paid", "main", json!({"refund_id": "r1"}))));
    arrived
        .chain([token("hold", "main", waited(3600))])
        .chain(refunds)
        .chain([started(&json!({}))])
        .collect()
}

/// Returns the `run` of the first attempt at the job of `paid`'s firing under the tag of the message `id` (machine §4).
fn attempt(id: &str) -> CommandSeen {
    CommandSeen::Run {
        key: format!(r#"[[1,["paid",{}]],1]"#, tag(id)),
    }
}
