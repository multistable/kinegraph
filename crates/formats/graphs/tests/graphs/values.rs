// SPDX-License-Identifier: Apache-2.0
//! Values of every type of the published language, each with what may be left out left out, built once for the two crates whose tests write them: the graphs crate asserts their JSON, and the output crate the schemas' verdict on it.

use std::collections::BTreeMap;

use kinegraph_graphs::{
    Affix, Comparand, ConnectionField, Containment, Document, Edge, Effect, EffectPort,
    EffectPorts, Equality, Example, Guard, GuardExpression, Joined, KindName, KindRef, KindVersion,
    Manifest, Match, Membership, MessageEdge, Name, Negated, Node, NodePorts, One, Order,
    Predicate, Process, ProcessPort, Retry, Runner, Test, Trigger, TriggerKindName, WorkflowName,
};
use serde_json::{Map, json};

/// Returns a name.
fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// Returns a node with its id and kind alone.
pub(crate) fn node(id: &str, kind: &str) -> Node {
    Node {
        id: name(id),
        kind: KindRef(kind.to_owned()),
        label: None,
        description: None,
        join: None,
        when: None,
        on_error: None,
        retry: None,
        timeout_seconds: None,
        connection: None,
        with: None,
    }
}

/// Returns a predicate of each form, joined by `and`, with a `not` around one of them.
fn predicates() -> Predicate {
    let subject = || "input.a".to_owned();
    Predicate::And(Joined {
        conditions: vec![
            Predicate::Equals(Equality {
                subject: subject(),
                value: json!(true),
            }),
            Predicate::GreaterThan(Order {
                subject: subject(),
                value: Comparand::Number(1.into()),
            }),
            Predicate::In(Membership {
                subject: subject(),
                value: vec![json!("a")],
            }),
            Predicate::Contains(Containment {
                subject: subject(),
                value: json!("a"),
            }),
            Predicate::StartsWith(Affix {
                subject: subject(),
                value: "a".to_owned(),
            }),
            Predicate::Matches(Match {
                subject: subject(),
                value: "^a".to_owned(),
            }),
            Predicate::Not(Negated {
                condition: Box::new(Predicate::Exists(Test { subject: subject() })),
            }),
        ],
    })
}

/// Returns a document of one trigger, with every field that may be left out left out.
pub(crate) fn bare_document() -> Document {
    Document {
        kinegraph: One,
        name: WorkflowName("refunds".to_owned()),
        description: None,
        input_schema: None,
        nodes: vec![node("start", "on_start@1")],
        edges: None,
        messages: None,
        output: None,
    }
}

/// Returns a document with a node of each depth, an edge and a message edge, each with what may be left out left out.
pub(crate) fn document() -> Document {
    let refund = Node {
        retry: Some(Retry {
            attempts: None,
            first_seconds: None,
            factor: None,
            non_retryable_error_types: None,
            exhausted: None,
            hold_seconds: None,
        }),
        when: Some(Guard::Expression(GuardExpression {
            expr: "input.cents > 0".to_owned(),
            lang: None,
        })),
        ..node("refund", "shop.refund@1")
    };
    let check = Node {
        when: Some(Guard::Predicate(predicates())),
        ..node("check", "transform@1")
    };
    Document {
        kinegraph: One,
        name: WorkflowName("refunds".to_owned()),
        description: None,
        input_schema: None,
        nodes: vec![node("start", "on_start@1"), refund, check],
        edges: Some(vec![Edge {
            from: name("start"),
            port: None,
            to: name("refund"),
            when: None,
        }]),
        messages: Some(vec![MessageEdge {
            id: name("note"),
            from: name("refund"),
            port: None,
            to: name("check"),
            receive: name("note"),
            payload: None,
            when: None,
        }]),
        output: None,
    }
}

/// Returns an effect, with every field that may be left out left out.
pub(crate) fn bare_effect() -> Manifest {
    Manifest::Effect(Effect {
        manifest: One,
        kind: KindName("shop.refund".to_owned()),
        version: KindVersion("1".to_owned()),
        description: "Refund an order.".to_owned(),
        config: Map::new(),
        ports: EffectPorts {
            main: EffectPort { schema: Map::new() },
        },
        retry: None,
        timeout_seconds: None,
        connection: None,
        examples: None,
    })
}

/// Returns an effect, with an example and what may be left out left out.
pub(crate) fn effect() -> Manifest {
    Manifest::Effect(Effect {
        manifest: One,
        kind: KindName("shop.refund".to_owned()),
        version: KindVersion("1".to_owned()),
        description: "Refund an order.".to_owned(),
        config: Map::new(),
        ports: EffectPorts {
            main: EffectPort { schema: Map::new() },
        },
        retry: None,
        timeout_seconds: None,
        connection: None,
        examples: Some(vec![Example {
            with: Map::new(),
            port: name("main"),
            output: json!({}),
        }]),
    })
}

/// Returns a process that keeps a state, and one mounted under a runner, which between them leave out each field that may be left out.
pub(crate) fn processes() -> [Manifest; 2] {
    let port = || ProcessPort {
        schema: Map::new(),
        closes: None,
        cap: None,
    };
    let kept = Process {
        manifest: One,
        kind: KindName("shop.pick".to_owned()),
        version: KindVersion("1".to_owned()),
        description: "Pick an order.".to_owned(),
        config: Map::new(),
        ports: BTreeMap::from([(name("picked"), port())]),
        node_ports: None,
        messages: None,
        state: Some(Map::new()),
        runner: None,
        retry: None,
        timeout_seconds: None,
        connection: None,
        examples: None,
    };
    let mounted = Process {
        node_ports: Some(NodePorts {
            stated_by: "ports".to_owned(),
            schema: Map::new(),
        }),
        state: None,
        runner: Some(Runner::Temporal),
        timeout_seconds: Some(86_400),
        connection: Some(ConnectionField::Optional),
        ..kept.clone()
    };
    [Manifest::Process(kept), Manifest::Process(mounted)]
}

/// Returns a trigger, with what may be left out left out.
pub(crate) fn trigger() -> Manifest {
    Manifest::Trigger(Trigger {
        manifest: One,
        kind: TriggerKindName("tickets.opened".to_owned()),
        version: KindVersion("1".to_owned()),
        description: "A ticket was opened.".to_owned(),
        config: Map::new(),
        event: Map::new(),
        connection: None,
    })
}
