// SPDX-License-Identifier: Apache-2.0
//! Generated scenarios of the old format, of a converted document whose nodes are given: each field that a row of converting §6 names, in each form that the row gives, a stub of each node by its work or none, and what becomes of a node with none. Each effect and each process of the document is of a kind whose namespace is `shop`, which an error type of one word takes, and a call's kind has none.

use cli_graphs::NodeWork;
use json_strategies::values;
use proptest::collection::vec;
use proptest::prelude::{BoxedStrategy, Just, Strategy, prop_oneof};
use proptest::sample::select;
use serde_json::{Value, json};

use super::nodes::{NULL, fields, is_stated, odd, text, words};
use super::{Field, Object, Part, left, list, must, optional, required, unnamed};

/// The path of the document that the generated scenarios are converted beside, from their folder.
pub(crate) const DOCUMENT: &str = "refunds.workflow.json";

/// A node of the document: its id, and its work.
pub(crate) type Of = (&'static str, NodeWork);

/// The message of an error that converting writes where the old rehearsal failed a node with one of its own.
const FAILED: &str = "The old rehearsal failed this node with an error of its own.";

/// Returns spans of time: in the form of ISO 8601, as seconds, and one of no one count, which is left.
fn spans() -> impl Strategy<Value = Part> {
    let written = [
        ("PT72H", json!(259_200)),
        ("P1DT1M", json!(86_460)),
        ("PT0.5S", json!(0.5)),
        ("P1W", json!(604_800)),
    ];
    let written =
        select(written.to_vec()).prop_map(|(span, seconds)| Part::becomes(json!(span), seconds));
    prop_oneof![
        3 => written,
        2 => (0..100_u32).prop_map(|seconds| Part::stands(json!(seconds))),
        1 => odd(json!("P1M")),
    ]
}

/// Returns values of any form but `null`, each of which stands.
fn stated() -> impl Strategy<Value = Part> {
    values().prop_map(Part::stands).prop_filter(NULL, is_stated)
}

/// Returns values of any form but `null`, each of which goes, and is said to.
fn gone() -> impl Strategy<Value = Part> {
    stated().prop_map(|part| Part::dropped(part.old))
}

/// Returns the error that converting writes for a node of `work` that failed with one of the old rehearsal's own.
fn error(work: NodeWork) -> Value {
    let named = if work == NodeWork::Process {
        "closing.missing"
    } else {
        "engine.failed"
    };
    json!({"type": named, "message": FAILED})
}

/// The error types that an old scenario states, each with what it becomes of a node of a kind whose namespace is `shop`.
const TYPES: [(&str, &str); 3] = [
    ("shop.busy", "shop.busy"),
    ("sold_out", "shop.sold_out"),
    ("Sold_out", "Sold_out"),
];

/// Returns the port that stands for a failure of a node of `work`, where the node's kind has a namespace.
fn failing(work: NodeWork) -> Option<&'static str> {
    match work {
        NodeWork::Effect => Some("error"),
        NodeWork::Process => Some("failed"),
        NodeWork::Trigger { maps: _ } | NodeWork::Call | NodeWork::Own => None,
    }
}

/// Returns stubs of an effect.
fn answers() -> BoxedStrategy<Part> {
    let error = fields(vec![
        must("type", "type", words(TYPES.to_vec())),
        must("message", "message", text()),
        unnamed("", ""),
    ]);
    let error = error.prop_map(|fields| {
        let mut error = Object::of(fields);
        error.fill("retryable", json!(false));
        error.part()
    });
    let after = prop_oneof![
        select(vec![json!(0), json!("PT0S"), json!(0.0)]).prop_map(Part::goes),
        select(vec![json!(5), json!("PT5S")]).prop_map(Part::dropped),
    ];
    let stub = fields(vec![
        optional(
            "type",
            "",
            select(vec![json!("effect"), json!("foo"), json!(5)]).prop_map(Part::goes),
        ),
        optional("error", "error", error),
        optional("output", "output", stated()),
        optional("after", "", after),
        optional("recorded_from", "", gone()),
        unnamed("", ""),
    ]);
    let stub = stub.prop_map(|fields| {
        let mut answer = Object::default();
        for mut field in fields {
            if field.from == "output" && answer.has("error") && is_stated(&field.part) {
                field.part = Part::dropped(field.part.old);
            }
            answer.add(field);
        }
        if !answer.has("error") {
            answer.fill("output", json!({}));
        }
        answer.part()
    });
    stub.boxed()
}

/// Returns the ends of a stub of a node of `work`, a process's or a call's: each becomes an entry, or, of a stub that hangs, an object of what no row names in it, which is empty where there is nothing of the kind.
fn terminals(work: NodeWork) -> BoxedStrategy<Part> {
    let otherwise = move |part: Part| {
        if work == NodeWork::Process {
            part.said("answered_otherwise", "")
        } else {
            part
        }
    };
    let ended = |status: &'static str, port: &'static str, more: Vec<BoxedStrategy<Vec<Field>>>| {
        let status = Part::becomes(json!(status), json!(port));
        let status = Field {
            from: "status".to_owned(),
            to: "port".to_owned(),
            part: status,
        };
        let after = optional("after", "after_seconds", spans());
        let all = [
            vec![Just(vec![status]).boxed(), after, unnamed("", "")],
            more,
        ]
        .concat();
        fields(all).prop_map(Object::of)
    };
    let payload = || optional("payload", "payload", stated());
    let typed = select(TYPES.to_vec()).prop_map(move |(old, new)| {
        let new = if failing(work).is_some() { new } else { old };
        let of = |named: &str| json!({"type": named, "message": "None is left."});
        Part::becomes(of(old), of(new))
    });
    let failure = optional("payload", "payload", prop_oneof![stated(), typed]);
    let failed = move |mut entry: Object| {
        entry.fill("payload", error(work));
        entry.part()
    };
    let hung = fields(vec![
        Just(vec![Field {
            from: "status".to_owned(),
            to: String::new(),
            part: Part::goes(json!("hang")),
        }])
        .boxed(),
        optional("after", "", spans().prop_map(|part| Part::goes(part.old))),
        optional(
            "payload",
            "payload",
            stated().prop_map(|part| part.said("field", "")),
        ),
        unnamed("", ""),
    ]);
    prop_oneof![
        ended("completed", "completed", vec![payload()]).prop_map(move |entry| {
            if entry.has("payload") {
                entry.part()
            } else {
                otherwise(entry.part())
            }
        }),
        ended("failed", "failed", vec![failure]).prop_map(failed),
        ended("crash", "failed", vec![optional("payload", "", gone())]).prop_map(failed),
        hung.prop_map(|fields| Object::of(fields).part()),
    ]
    .boxed()
}

/// Returns stubs of a node of `work`, a process's or a call's.
fn emissions(work: NodeWork) -> BoxedStrategy<Part> {
    let emission = fields(vec![
        optional("after", "after_seconds", spans()),
        must("port", "port", words(vec![("found", "found")])),
        optional("payload", "payload", stated()),
        required("port_id", "", Just(Part::goes(json!("p1")))),
        unnamed("", ""),
    ]);
    let emission = emission.prop_map(|fields| Object::of(fields).part());
    let more = fields(vec![
        optional(
            "type",
            "",
            select(vec![json!("process"), json!("foo"), json!(5)]).prop_map(Part::goes),
        ),
        unnamed("", ""),
    ]);
    let stated = proptest::option::of(vec(emission, 0..3));
    let stub = (stated, proptest::option::of(terminals(work)), more);
    let stub = stub.prop_map(move |(emissions, terminal, more)| {
        let mut stub = Object::of(more);
        let mut entries = Vec::new();
        if let Some(emissions) = emissions {
            let part = list(emissions);
            entries = part
                .new
                .as_ref()
                .and_then(Value::as_array)
                .cloned()
                .unwrap();
            stub.add(Field {
                from: "emissions".to_owned(),
                to: String::new(),
                part: Part { new: None, ..part },
            });
        }
        if let Some(mut terminal) = terminal {
            if terminal.old["status"] == "hang" {
                terminal.new = terminal.new.filter(|kept| *kept != json!({}));
            } else {
                entries.extend(terminal.new.take());
            }
            stub.add(Field {
                from: "terminal".to_owned(),
                to: "terminal".to_owned(),
                part: terminal,
            });
        } else {
            entries.push(json!({"port": "completed"}));
            if work == NodeWork::Process {
                stub.say("", vec![("answered_otherwise", String::new())]);
            }
        }
        stub.fill("emits", Value::Array(entries));
        stub.part()
    });
    stub.boxed()
}

/// Returns the stubs of `nodes`, of some of them, a stub by its node's work, or `null`, which is none; and one of a node that the document does not have, of any form.
fn stubs(nodes: &[Of]) -> BoxedStrategy<Part> {
    let stubs = nodes.iter().map(|(id, work)| {
        let stub = match work {
            NodeWork::Effect => answers(),
            NodeWork::Process | NodeWork::Call => emissions(*work),
            NodeWork::Trigger { maps: _ } | NodeWork::Own => {
                stated().prop_map(|part| part.said("field", "")).boxed()
            }
        };
        optional(id, id, stub)
    });
    let ghost = required("ghost", "ghost", left());
    fields(stubs.chain([ghost]).collect())
        .prop_map(|fields| Object::of(fields).part())
        .boxed()
}

/// Returns firings, of an old scenario of a document of `nodes`, whose matcher holds an error type at `/type`: of a node of the document or of one that it does not have, on a port that stands for a failure or on `main`. One word takes the namespace where the port is that of the node's failure.
fn failures(nodes: &'static [Of]) -> impl Strategy<Value = Part> {
    let ids = nodes.iter().map(|(id, _)| *id).chain(["ghost"]);
    let ids: Vec<&'static str> = ids.collect();
    let ports = vec!["main", "failed", "error"];
    let firings = (select(ids), select(ports), select(TYPES.to_vec()));
    firings.prop_map(|(id, port, (old, new))| {
        let mut of = nodes.iter().filter(|(node, _)| *node == id);
        let failed = of.any(|(_, work)| failing(*work) == Some(port));
        let holds = |word: &str| json!({"/type": word, "/message": old});
        Part::becomes(
            json!({"node": id, "port": port, "payload_matcher": holds(old)}),
            json!({"node": id, "port": port, "holds": holds(if failed { new } else { old })}),
        )
    })
}

/// Returns what an old scenario of a document of `nodes` expects.
fn expectations(nodes: &'static [Of]) -> impl Strategy<Value = Part> {
    let statuses = ["completed", "failed", "cancelled", "running"];
    let status = select(statuses.to_vec())
        .prop_map(|word| Part::becomes(json!(word.to_uppercase()), json!(word)));
    let other =
        select(vec!["PENDING", "TERMINATED", "TIMED_OUT"]).prop_flat_map(|word| odd(json!(word)));
    let node = || words(vec![("refund", "refund"), ("start", "start")]);
    let firing = fields(vec![
        must("node", "node", node()),
        optional("port", "port", words(vec![("main", "main")])),
        optional(
            "payload_matcher",
            "holds",
            values().prop_map(|value| Part::stands(json!({"/id": value}))),
        ),
        unnamed("", ""),
    ]);
    let firing = firing.prop_map(|fields| Object::of(fields).part());
    let firing = prop_oneof![1 => firing, 3 => failures(nodes)];
    let receipts = [
        (json!({"delivered": true}), "sent"),
        (json!({"delivered": true, "verdict": null}), "sent"),
        (json!({"verdict": "guard_false"}), "guard_false"),
        (
            json!({"delivered": false, "verdict": "render_failed"}),
            "payload_failed",
        ),
        (json!({"verdict": "no_live_child"}), "not_live"),
        (
            json!({"delivered": null, "verdict": "signal_failed"}),
            "send_failed",
        ),
        (json!({"delivered": false}), ""),
        (json!({}), ""),
    ];
    let edge = must("edge", "edge", words(vec![("m", "m")]));
    let verdict = required("verdict", "verdict", left().prop_filter(NULL, is_stated));
    let named = (select(receipts.to_vec()), edge, verdict, unnamed("", ""));
    let send = named.prop_map(|((stated, receipt), edge, verdict, more)| {
        let mut send = Object::of([edge, more].concat());
        for (name, value) in stated.as_object().into_iter().flatten() {
            send.add(Field {
                from: name.clone(),
                to: String::new(),
                part: Part::goes(value.clone()),
            });
        }
        send.fill("receipt", json!(receipt));
        if stated == json!({"delivered": true}) {
            for field in verdict {
                send.add(field);
            }
        }
        let send = send.part();
        if receipt.is_empty() {
            Part::dropped(send.old)
        } else {
            send
        }
    });
    let all = fields(vec![
        optional("run_status", "status", prop_oneof![4 => status, 1 => other]),
        optional("firings", "tokens", vec(firing, 0..4).prop_map(list)),
        optional("sends", "receipts", vec(send, 0..4).prop_map(list)),
        optional("trajectory_hash", "", gone()),
        unnamed("", ""),
    ]);
    all.prop_map(|fields| Object::of(fields).part())
}

/// Returns deliveries of messages.
fn deliveries() -> impl Strategy<Value = Part> {
    let delivery = fields(vec![
        optional("after", "after_seconds", spans()),
        must("receive", "message/receive", words(vec![("note", "note")])),
        optional("payload", "message/payload", stated()),
        unnamed("", ""),
    ]);
    let delivery = delivery.prop_map(|fields| {
        let mut arrival = Object::of(fields);
        arrival.fill("message/payload", json!({}));
        arrival.part()
    });
    vec(delivery, 0..3).prop_map(list)
}

/// Returns the fields of an old scenario of a document of `nodes`, whose triggers are `starts`.
fn top(nodes: &'static [Of], starts: &[&'static str]) -> BoxedStrategy<Vec<Field>> {
    let input = fields(vec![
        optional("scope", "scope", stated()),
        optional("data", "data", stated()),
        optional("artifacts", "artifacts", stated()),
        required("more", "more", values().prop_map(Part::stands)),
    ]);
    // `scope` and `artifacts` that an input states as `null` stay, as what stands in an input does.
    let input = input.prop_map(|fields| {
        let kept = fields.into_iter().map(|mut field| {
            if field.from != "data" && !is_stated(&field.part) {
                field.part = Part::stands(Value::Null);
            }
            field
        });
        Object::of(kept.collect()).part()
    });
    let policy = prop_oneof![
        Just(Part::goes(json!("auto"))),
        Just(Part::dropped(json!("step"))),
        odd(json!("skip")),
    ];
    let unstubbed = prop_oneof![
        6 => select(vec!["park", "fail", "auto_complete"]).prop_map(|word| Part::goes(json!(word))),
        1 => odd(json!("skip")),
    ];
    let starts = starts.iter().map(|id| (*id, *id)).collect();
    fields(vec![
        must("name", "name", text()),
        optional("description", "description", text()),
        optional(
            "virtual_start_at",
            "at",
            words(vec![("2026-01-02T03:04:05Z", "2026-01-02T03:04:05Z")]),
        ),
        optional("source", "trigger", words(starts)),
        optional("input", "event", input),
        optional(
            "node_stubs",
            "stand_ins",
            prop_oneof![1 => odd(json!([])), 9 => stubs(nodes)],
        ),
        optional("on_unstubbed", "on_unstubbed", unstubbed),
        optional("deliveries", "arrivals", deliveries()),
        optional("timer_policy", "timer_policy", policy),
        optional("expectations", "expect", expectations(nodes)),
        optional("scaffold_notes", "", gone()),
        optional("protected", "", gone()),
        unnamed("", ""),
    ])
}

/// Returns what stands for a node of `work` with no stub under `rule`, or none where this format has nothing that keeps its meaning.
fn unstubbed(work: NodeWork, rule: &str) -> Option<Value> {
    match (rule, work) {
        ("fail", NodeWork::Effect) => Some(
            json!({"error": {"type": "attempt.crashed", "message": FAILED, "retryable": false}}),
        ),
        ("fail", _) => Some(json!({"emits": [{"port": "failed", "payload": error(work)}]})),
        ("park", NodeWork::Process | NodeWork::Call) => Some(json!({"emits": []})),
        ("auto_complete", NodeWork::Call) => Some(json!({"emits": [{"port": "completed"}]})),
        (_, _) => None,
    }
}

/// Returns old scenarios of a document at [`DOCUMENT`] whose nodes are `nodes`, each with what the page says of it. What is said of a node with no stub names it after `@`.
pub(crate) fn scenarios(nodes: &'static [Of]) -> impl Strategy<Value = Part> {
    let starts = nodes
        .iter()
        .filter(|(_, work)| matches!(work, NodeWork::Trigger { maps: _ }));
    let starts: Vec<&'static str> = starts.map(|(id, _)| *id).collect();
    top(nodes, &starts).prop_map(move |mut fields| {
        let unread =
            (fields.iter()).any(|field| field.from == "node_stubs" && field.part.old == json!([]));
        let stated = fields
            .iter_mut()
            .find(|field| field.from == "on_unstubbed" && is_stated(&field.part));
        let rule = stated.map(|field| {
            if unread {
                // No rule is applied where the stubs are not known.
                field.part = Part::stands(field.part.old.clone()).said("value", "");
            }
            field.part.old.clone()
        });
        let mut scenario = Object::of(fields);
        scenario.fill("scenario", json!(1));
        scenario.fill("document", json!(DOCUMENT));
        if let [first, _, ..] = starts[..] {
            scenario.fill("trigger", json!(first));
        }
        let place = if rule.is_some() { "/on_unstubbed" } else { "" };
        let rule = rule.unwrap_or(json!("park"));
        let takes = |work| matches!(work, NodeWork::Effect | NodeWork::Process | NodeWork::Call);
        for (id, work) in nodes.iter().filter(|(_, work)| takes(*work)) {
            let at = format!("stand_ins/{id}");
            if unread || rule == "skip" || scenario.has(&at) {
                continue;
            }
            match unstubbed(*work, rule.as_str().unwrap()) {
                Some(stand_in) => scenario.fill(&at, stand_in),
                None => scenario.say(place, vec![("answered_otherwise", format!("@{id}"))]),
            }
        }
        scenario.part()
    })
}
