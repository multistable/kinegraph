// SPDX-License-Identifier: Apache-2.0
//! The cases that law N2 is checked over: generated documents of a start and up to six drawn nodes after it, each with one edge in, from the start or a node before it, and up to eighteen with the transforms that a switch's ports lead to: transforms whose values are literals or read the input, switches whose case holds or does not, each port leading to a transform of its own, waits of literal durations, effects of `shop.refund`, whose retry makes up to [`most_attempts`](super::super::aids::most_attempts) attempts, and mounted processes of `shop.pack`; each with a scenario whose event the start takes, or, one time in eight, leaves out, whose stand-ins answer an effect with an output, a failure that another attempt could help or one that the engine makes, once or by a list, and a mounted process with up to four emissions, at once or after it started, some of them after the one that closes it, or give none, beside the manifests with examples or none, and whose expectations of `status` and of `tokens` are drawn from what the document names.

use graphs::bounds::{LEAST_WAIT_SECONDS, MOST_WAIT_SECONDS};
use kinegraph_rehearsal::Fitted;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use serde_json::{Map, Value, json};

use super::super::aids::{Example, busy, fitted_to, made, no_box, refused, scenario};

/// A generated case: a scenario fitted to its document, with the count of the document's waits, of its effects, and of the emissions that its mounted processes make: each that a stand-in gives, and the one of the kind's example where none is given.
#[derive(Clone, Debug)]
pub(super) struct Case {
    pub(super) fitted: Fitted,
    pub(super) waits: u64,
    pub(super) effects: u64,
    pub(super) emissions: u64,
}

/// A node that a generated document holds after its start, by what it is.
#[derive(Clone, Debug)]
enum Drawn {
    /// A transform whose value reads the input's `cents` where it says so, and else is a literal.
    Transform(bool),
    /// A wait of so many seconds.
    Wait(u32),
    /// An effect of `shop.refund`.
    Effect,
    /// A mounted process of `shop.pack`, which closes on `packed`, on `lost` or on `failed`.
    Mounted,
    /// A switch that makes `big` active where the input's `cents` are more than the number, and else its default `small`, each of which leads to a transform of its own, as a switch's every port must lead somewhere.
    Switch(i64),
}

/// Returns a node of any of [`Drawn`]'s kinds.
fn drawn() -> impl Strategy<Value = Drawn> {
    prop_oneof![
        any::<bool>().prop_map(Drawn::Transform),
        (LEAST_WAIT_SECONDS..=MOST_WAIT_SECONDS).prop_map(Drawn::Wait),
        Just(Drawn::Effect),
        Just(Drawn::Mounted),
        (-200_i64..=200).prop_map(Drawn::Switch),
    ]
}

/// Returns a stand-in's answer by `place`: an output, `shop.busy`, `shop.refused`, or an error that the engine makes.
fn answer(place: u8) -> Value {
    match place % 4 {
        0 => json!({"output": {"refund_id": "r1"}}),
        1 => busy(),
        2 => refused(),
        _ => json!({"error": made()}),
    }
}

/// Returns an entry of a mounted process's stand-in by `place`: on `packed`, on `lost` with no payload, or on `failed`, an error that its kind states or one that the engine makes; as the firing starts, or some half minutes after.
fn entry(place: u8) -> Value {
    let after = if place > 127 {
        f64::from(place % 8) * 30.5
    } else {
        0.0
    };
    match place % 4 {
        0 => json!({"port": "packed", "payload": {"boxes": 2}, "after_seconds": after}),
        1 => json!({"port": "lost", "after_seconds": after}),
        2 => json!({"port": "failed", "payload": no_box(), "after_seconds": after}),
        _ => {
            let missing = json!({"type": "closing.missing", "message": "m"});
            json!({"port": "failed", "payload": missing, "after_seconds": after})
        }
    }
}

/// Returns the node `node`'s entry in a document's nodes, under the id `id`.
fn node(id: &str, node: &Drawn) -> Value {
    match node {
        Drawn::Transform(true) => {
            json!({"id": id, "kind": "transform@1", "with": {"value": {"$expr": "input.cents"}}})
        }
        Drawn::Transform(false) => {
            json!({"id": id, "kind": "transform@1", "with": {"value": {"cents": 1}}})
        }
        Drawn::Wait(seconds) => {
            json!({"id": id, "kind": "wait@1", "with": {"duration_seconds": seconds}})
        }
        Drawn::Effect => json!({"id": id, "kind": "shop.refund@1", "with": {"order_id": "o1"}}),
        Drawn::Mounted => json!({"id": id, "kind": "shop.pack@1"}),
        Drawn::Switch(more_than) => json!({"id": id, "kind": "switch@1", "with": {
            "cases": [{"port": "big", "when": {"$expr": format!("input.cents > {more_than}")}}],
            "default_port": "small"
        }}),
    }
}

/// Returns generated cases, each a scenario fitted to its document beside the manifests of `shop.pack` and of `shop.refund` ([`case`]).
pub(super) fn cases() -> impl Strategy<Value = Case> {
    let example = prop_oneof![Just(Example::Given), Just(Example::None)];
    let status = proptest::option::of(prop_oneof![
        Just("completed"),
        Just("failed"),
        Just("running")
    ]);
    (
        vec((drawn(), any::<usize>(), any::<bool>()), 1..=6),
        proptest::option::weighted(0.875, -200_i64..=200),
        vec(proptest::option::of(vec(any::<u8>(), 0..=4)), 1..=6),
        example,
        status,
        proptest::option::of(vec(any::<usize>(), 0..=3)),
    )
        .prop_map(|(drawn, event, stand_ins, example, status, tokens)| {
            case(
                &drawn,
                event,
                &stand_ins,
                example,
                status,
                tokens.as_deref(),
            )
        })
}

/// Returns the case of the nodes `drawn`, each after the start or the node before it that its number picks, on `big` where that is a switch and its flag says so and else on `small`, and on `packed` where it is a mounted process and its flag says so and else on `failed`, whose input schema requires `cents`; with a scenario whose event holds `event`'s cents where there is one, whose stand-ins answer each effect by the list of [`answer`]s that its place picks of `stand_ins`, the one answer where the list holds one, or give none, as where the list is empty, and each mounted process by the list of [`entry`]s that its place picks alike, an empty one among them, or give none; and whose expectations are `status` and the tokens of the nodes that `tokens` pick, the start among them; beside the manifests with examples where `example` says so.
#[cfg(test)]
fn case(
    drawn: &[(Drawn, usize, bool)],
    event: Option<i64>,
    stand_ins: &[Option<Vec<u8>>],
    example: Example,
    status: Option<&str>,
    tokens: Option<&[usize]>,
) -> Case {
    let ids: Vec<String> = (1..=drawn.len()).map(|place| format!("n{place}")).collect();
    let mut nodes = vec![json!({"id": "start", "kind": "on_start@1"})];
    let mut edges = Vec::new();
    let mut answers = Map::new();
    let mut emissions = 0;
    for (place, ((drawn_node, from, big), id)) in drawn.iter().zip(&ids).enumerate() {
        nodes.push(node(id, drawn_node));
        if let Drawn::Switch(_) = drawn_node {
            for port in ["big", "small"] {
                let to = format!("{id}_{port}");
                nodes.push(node(&to, &Drawn::Transform(false)));
                edges.push(json!({"from": id, "port": port, "to": to}));
            }
        }
        let mut edge = json!({"from": "start", "to": id});
        if let Some(before) = (from % (place + 1)).checked_sub(1) {
            edge["from"] = json!(ids[before]);
            match drawn[before].0 {
                Drawn::Switch(_) => edge["port"] = json!(if *big { "big" } else { "small" }),
                Drawn::Mounted => edge["port"] = json!(if *big { "packed" } else { "failed" }),
                Drawn::Transform(_) | Drawn::Wait(_) | Drawn::Effect => {}
            }
        }
        edges.push(edge);
        let list = stand_ins[place % stand_ins.len()].as_deref();
        let stand_in = match (drawn_node, list) {
            (Drawn::Effect, Some([one])) => Some(answer(*one)),
            (Drawn::Effect, Some(list @ [_, _, ..])) => {
                let list: Vec<Value> = list.iter().map(|place| answer(*place)).collect();
                Some(json!({"attempts": list}))
            }
            (Drawn::Mounted, Some(list)) => {
                emissions += list.len();
                let list: Vec<Value> = list.iter().map(|place| entry(*place)).collect();
                Some(json!({"emits": list}))
            }
            (Drawn::Mounted, None) => {
                emissions += 1;
                None
            }
            (Drawn::Effect, Some([]) | None)
            | (Drawn::Transform(_) | Drawn::Wait(_) | Drawn::Switch(_), _) => None,
        };
        answers.extend(stand_in.map(|stand_in| (id.clone(), stand_in)));
    }
    let document = json!({
        "kinegraph": 1,
        "name": "drawn",
        "input_schema": {"type": "object", "required": ["cents"]},
        "nodes": nodes,
        "edges": edges,
        "output": {"done": true}
    })
    .to_string();
    let mut more = json!({"stand_ins": answers, "expect": {}});
    if let Some(cents) = event {
        more["event"] = json!({"cents": cents});
    }
    if let Some(status) = status {
        more["expect"]["status"] = json!(status);
    }
    if let Some(tokens) = tokens {
        let named = |place: &usize| match place % (ids.len() + 1) {
            0 => json!({"node": "start"}),
            place => json!({"node": ids[place - 1]}),
        };
        more["expect"]["tokens"] = tokens.iter().map(named).collect();
    }
    let count = |is: fn(&Drawn) -> bool| {
        u64::try_from(drawn.iter().filter(|(node, _, _)| is(node)).count()).unwrap()
    };
    Case {
        fitted: fitted_to(&document, example, &scenario(&more)),
        waits: count(|node| matches!(node, Drawn::Wait(_))),
        effects: count(|node| matches!(node, Drawn::Effect)),
        emissions: u64::try_from(emissions).unwrap(),
    }
}
