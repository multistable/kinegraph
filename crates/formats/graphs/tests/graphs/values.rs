// SPDX-License-Identifier: Apache-2.0
//! Values of every type of the published language, each with what may be left out left out and each with every field given, and how a value is written as JSON, built once for the two crates whose tests write them: the graphs crate asserts their JSON, and the output crate the schemas' verdict on it.

use std::collections::BTreeMap;

use kinegraph_graphs::{
    Affix, AgainstLiteral, Comparand, ConfigurationValue, ConnectionField, Document, Edge, Effect,
    EffectPort, EffectPorts, ErrorType, Example, Exhausted, Expression, Guard, GuardExpression,
    Join, Joined, KindAndVersion, KindName, KindVersion, Lang, Literal, Manifest, Match,
    Membership, MessageEdge, Name, Negated, Node, NodeKinds, NodePorts, Object, OnError, One,
    Order, Predicate, Process, ProcessPort, Retry, Runner, StatedFailure, Test, Trigger,
    TriggerKindName, Value, WorkflowName,
};
use serde_json::{Map, json};

/// Returns what a value writes as JSON, or null where it cannot be written.
pub(crate) fn written<T: serde::Serialize>(value: &T) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or(serde_json::Value::Null)
}

/// Returns a name.
fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// Returns an object of the given keys, each with its value.
fn object<T, const N: usize>(keys: [(&str, T); N]) -> Object<T> {
    Object(
        keys.into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

/// Returns an expression of the given text.
fn expression(text: &str) -> Expression {
    Expression {
        expr: text.to_owned(),
    }
}

/// Returns a node with its id and kind alone.
pub(crate) fn node(id: &str, kind: &str) -> Node {
    Node {
        id: name(id),
        kind: KindAndVersion(kind.to_owned()),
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

/// Returns a predicate that uses each of the 22 operators: an `or` of an `and`, a `not`, and each operator that tests a subject, with the four comparisons against a number and a text in turn, and a literal of each form, a nested object and list among them.
pub(crate) fn every_operator() -> Predicate {
    let subject = || "input.a".to_owned();
    let literal = |value| AgainstLiteral {
        subject: subject(),
        value,
    };
    let order = |value| Order {
        subject: subject(),
        value,
    };
    let list = |value| Membership {
        subject: subject(),
        value,
    };
    let affix = || Affix {
        subject: subject(),
        value: "a".to_owned(),
    };
    let alone = || Test { subject: subject() };
    let number = || Comparand::Number(1.into());
    let text = || Comparand::Text("b".to_owned());
    Predicate::Or(Joined {
        conditions: vec![
            Predicate::And(Joined {
                conditions: vec![
                    Predicate::Equals(literal(Literal::Boolean(true))),
                    Predicate::NotEquals(literal(Literal::Null)),
                ],
            }),
            Predicate::Not(Negated {
                condition: Box::new(Predicate::Exists(alone())),
            }),
            Predicate::GreaterThan(order(number())),
            Predicate::GreaterThanOrEqual(order(text())),
            Predicate::LessThan(order(text())),
            Predicate::LessThanOrEqual(order(number())),
            Predicate::In(list(vec![Literal::Text("a".to_owned())])),
            Predicate::NotIn(list(vec![Literal::Number(1.into())])),
            Predicate::Contains(literal(Literal::Text("a".to_owned()))),
            Predicate::NotContains(literal(Literal::Object(object([(
                "a",
                Literal::List(vec![
                    Literal::Number(1.into()),
                    Literal::Object(object([("b", Literal::Null)])),
                ]),
            )])))),
            Predicate::StartsWith(affix()),
            Predicate::EndsWith(affix()),
            Predicate::Matches(Match {
                subject: subject(),
                value: "^a".to_owned(),
            }),
            Predicate::NotExists(alone()),
            Predicate::IsNull(alone()),
            Predicate::IsNotNull(alone()),
            Predicate::IsTruthy(alone()),
            Predicate::IsFalsy(alone()),
        ],
    })
}

/// Returns a document of one trigger, with every field that may be left out left out.
pub(crate) fn bare_document() -> Document {
    Document {
        kinegraph: One,
        name: WorkflowName::written("refunds").unwrap(),
        description: None,
        input_schema: None,
        nodes: vec![node("start", "on_start@1")],
        edges: None,
        messages: None,
        output: None,
    }
}

/// Returns a document with a node of each depth, a call node guarded by every operator, an edge and a message edge to the call, each with what may be left out left out.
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
    let ask = Node {
        when: Some(Guard::Predicate(every_operator())),
        ..node("ask", "call@1")
    };
    Document {
        kinegraph: One,
        name: WorkflowName::written("refunds").unwrap(),
        description: None,
        input_schema: None,
        nodes: vec![node("start", "on_start@1"), refund, ask],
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
            to: name("ask"),
            receive: name("note"),
            payload: None,
            when: None,
        }]),
        output: None,
    }
}

/// Returns an effect, with every field that may be left out left out.
pub(crate) fn bare_effect() -> Manifest {
    Manifest::Effect(effect_fields())
}

/// Returns the fields of an effect, with every field that may be left out left out.
fn effect_fields() -> Effect {
    Effect {
        manifest: One,
        kind: KindName("shop.refund".to_owned()),
        version: KindVersion("1".to_owned()),
        description: "Refund an order.".to_owned(),
        config: Map::new(),
        ports: EffectPorts {
            main: EffectPort { schema: Map::new() },
        },
        failures: None,
        retry: None,
        timeout_seconds: None,
        connection: None,
        examples: None,
    }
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
        failures: None,
        retry: None,
        timeout_seconds: None,
        connection: None,
        examples: Some(vec![Example {
            with: object([]),
            port: name("main"),
            output: json!({}),
        }]),
    })
}

/// Returns a process that keeps a state, with every other field that may be left out left out.
fn kept_process() -> Process {
    let port = || ProcessPort {
        schema: Map::new(),
        closes: None,
        cap: None,
    };
    Process {
        manifest: One,
        kind: KindName("shop.pick".to_owned()),
        version: KindVersion("1".to_owned()),
        description: "Pick an order.".to_owned(),
        config: Map::new(),
        ports: BTreeMap::from([(name("picked"), port())]),
        node_ports: None,
        node_kinds: None,
        messages: None,
        state: Some(Map::new()),
        runner: None,
        failures: None,
        retry: None,
        timeout_seconds: None,
        connection: None,
        examples: None,
    }
}

/// Returns a process that keeps a state, and one mounted under a runner, which between them leave out each field that may be left out.
pub(crate) fn processes() -> [Manifest; 2] {
    let kept = kept_process();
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
    Manifest::Trigger(trigger_fields())
}

/// Returns the fields of a trigger, with what may be left out left out.
fn trigger_fields() -> Trigger {
    Trigger {
        manifest: One,
        kind: TriggerKindName("tickets.opened".to_owned()),
        version: KindVersion("1".to_owned()),
        description: "A ticket was opened.".to_owned(),
        config: Map::new(),
        event: Map::new(),
        connection: None,
    }
}

/// Returns a retry with every field given.
fn full_retry(exhausted: Option<Exhausted>, hold_seconds: Option<u32>) -> Retry {
    Retry {
        attempts: Some(3),
        first_seconds: Some(2.0),
        factor: Some(2.0),
        non_retryable_error_types: Some(vec!["attempt.timed_out".to_owned()]),
        exhausted,
        hold_seconds,
    }
}

/// Returns a configuration that holds a configuration value of each form: an expression, a guard in CEL inside an object inside a list, a text, null, a boolean and a number.
fn every_configuration_value() -> Object<ConfigurationValue> {
    let expression = |text: &str, lang| {
        ConfigurationValue::Expression(GuardExpression {
            expr: text.to_owned(),
            lang,
        })
    };
    object([
        ("order_id", expression("input.order_id", None)),
        (
            "cases",
            ConfigurationValue::List(vec![ConfigurationValue::Object(object([
                ("port", ConfigurationValue::Text("large".to_owned())),
                ("when", expression("input.cents > 10000", Some(Lang::Cel))),
            ]))]),
        ),
        ("note", ConfigurationValue::Null),
        ("urgent", ConfigurationValue::Boolean(true)),
        ("cents", ConfigurationValue::Number(500.into())),
    ])
}

/// Returns a value of each form: an object that holds an expression, and a list that holds an expression, an object that holds one, a number, a text, a boolean and null.
fn every_value() -> Value {
    Value::Object(object([
        (
            "refund",
            Value::Expression(expression("steps.refund.output")),
        ),
        (
            "lines",
            Value::List(vec![
                Value::Expression(expression("input.a")),
                Value::Object(object([("id", Value::Expression(expression("input.b")))])),
                Value::Number(1.into()),
                Value::Text("a".to_owned()),
                Value::Boolean(true),
                Value::Null,
            ]),
        ),
    ]))
}

/// Returns a node with every field given, under its error policy, its end of attempts and its guard.
fn full_node(id: &str, on_error: OnError, exhausted: Exhausted, when: Guard) -> Node {
    Node {
        label: Some("A step".to_owned()),
        description: Some("What the step does.".to_owned()),
        join: Some(Join::AllSuccess),
        when: Some(when),
        on_error: Some(on_error),
        retry: Some(full_retry(Some(exhausted), Some(3600))),
        timeout_seconds: Some(30),
        connection: "shop".parse().ok(),
        with: Some(every_configuration_value()),
        ..node(id, "shop.refund@1")
    }
}

/// Returns a document with every field given: two nodes with every field given between them using each error policy, each end of attempts and each language, and a configuration value of each form, a call node, a node of each other join, an edge guarded by every operator, a message edge to the call, and an output with a value of each form.
pub(crate) fn full_document() -> Document {
    let guard = |lang| {
        Guard::Expression(GuardExpression {
            expr: "input.cents > 0".to_owned(),
            lang: Some(lang),
        })
    };
    let mut nodes = vec![
        node("start", "on_start@1"),
        full_node(
            "refund",
            OnError::FailRun,
            Exhausted::Fail,
            guard(Lang::Jsonata),
        ),
        full_node(
            "remind",
            OnError::Continue,
            Exhausted::Hold,
            guard(Lang::Cel),
        ),
        node("ask", "call@1"),
    ];
    let joins = [
        ("j1", Join::NoneFailedMinOneSuccess),
        ("j2", Join::AllDone),
        ("j3", Join::AnySuccess),
        ("j4", Join::AnyFailed),
        ("j5", Join::AllFailed),
    ];
    for (id, join) in joins {
        nodes.push(Node {
            join: Some(join),
            ..node(id, "transform@1")
        });
    }
    Document {
        kinegraph: One,
        name: WorkflowName::written("refunds").unwrap(),
        description: Some("Refund an order.".to_owned()),
        input_schema: Some(Map::from_iter([("type".to_owned(), json!("object"))])),
        nodes,
        edges: Some(vec![Edge {
            from: name("start"),
            port: Some(name("main")),
            to: name("refund"),
            when: Some(Guard::Predicate(every_operator())),
        }]),
        messages: Some(vec![MessageEdge {
            id: name("note"),
            from: name("refund"),
            port: Some(name("main")),
            to: name("ask"),
            receive: name("note"),
            payload: Some(Value::Expression(expression("input.a"))),
            when: Some(Guard::Predicate(Predicate::Exists(Test {
                subject: "input.a".to_owned(),
            }))),
        }]),
        output: Some(every_value()),
    }
}

/// Returns an effect, a process that keeps a state, a mounted process and a trigger, with every field given between them, each value of each closed set used.
pub(crate) fn full_manifests() -> [Manifest; 4] {
    let example = || Example {
        with: object([("order_id", Literal::Text("o1".to_owned()))]),
        port: name("main"),
        output: json!({}),
    };
    let failures = || {
        let stated = StatedFailure {
            description: "The desk is closed.".to_owned(),
            details: Some(Map::new()),
        };
        BTreeMap::from([(ErrorType("shop.busy".to_owned()), stated)])
    };
    let effect = Effect {
        failures: Some(failures()),
        retry: Some(full_retry(None, None)),
        timeout_seconds: Some(60),
        connection: Some(ConnectionField::Required),
        examples: Some(vec![example()]),
        ..effect_fields()
    };
    let port = |closes, cap| ProcessPort {
        schema: Map::new(),
        closes: Some(closes),
        cap,
    };
    let kept = Process {
        ports: BTreeMap::from([
            (name("picked"), port(true, None)),
            (name("noted"), port(false, Some(5))),
        ]),
        node_kinds: Some(NodeKinds {
            stated_by: "remedies".to_owned(),
        }),
        messages: Some(BTreeMap::from([("pick".to_owned(), Map::new())])),
        failures: Some(failures()),
        retry: Some(full_retry(None, None)),
        timeout_seconds: Some(3600),
        connection: Some(ConnectionField::Required),
        examples: Some(vec![example()]),
        ..kept_process()
    };
    let mounted = Process {
        state: None,
        runner: Some(Runner::Temporal),
        retry: None,
        node_kinds: None,
        node_ports: Some(NodePorts {
            stated_by: "ports".to_owned(),
            schema: Map::new(),
        }),
        connection: Some(ConnectionField::Optional),
        ..kept.clone()
    };
    let trigger = Trigger {
        connection: Some(ConnectionField::Required),
        ..trigger_fields()
    };
    [
        Manifest::Effect(effect),
        Manifest::Process(kept),
        Manifest::Process(mounted),
        Manifest::Trigger(trigger),
    ]
}
