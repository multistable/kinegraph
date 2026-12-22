// SPDX-License-Identifier: Apache-2.0
//! How a start is judged, against starts §2 and document §5: the step that refuses a start, with its violation where there is one, in the page's order; and the `started` occurrence that a start that passes becomes.

use graphs::Name;
use kinegraph_machine::judge_start;
use runs::{Occurrence, RunId, StartRefusal, StartStep, Violation};
use serde_json::{Value, json};

use crate::{document, graph, now, reached, step, succeeded};

/// Returns the graph of a document of the trigger `start`, whose node writes `with`, and a transform after it that reads the input, with `input_schema` where it is given.
fn starting(with: &Value, input_schema: Option<Value>) -> check::Graph {
    let mut document = document(
        &json!([
            {"id": "start", "kind": "on_start@1", "with": with},
            {"id": "t", "kind": "transform@1", "with": {"value": {"$expr": "input"}}}
        ]),
        &json!([{"from": "start", "to": "t"}]),
        None,
    );
    if let Some(schema) = input_schema {
        document["input_schema"] = schema;
    }
    graph(&document)
}

/// Returns how the start of the run `r1` in the space `shop` of `graph`, naming `trigger` where it names one, with `event`, is judged.
fn judged(
    graph: &check::Graph,
    trigger: Option<&str>,
    event: Value,
) -> Result<Occurrence, StartRefusal> {
    let trigger = trigger.map(|trigger| Name(trigger.to_owned()));
    judge_start(
        graph,
        RunId("r1".to_owned()),
        "shop".parse().unwrap(),
        trigger.as_ref(),
        event,
    )
}

/// Returns the refusal at `step`, with `violation` where it is given.
fn refused(step: StartStep, violation: Option<Value>) -> Result<Occurrence, StartRefusal> {
    Err(StartRefusal {
        step,
        violation: violation
            .map(|violation| serde_json::from_value::<Violation>(violation).unwrap()),
    })
}

/// Returns the `started` of the run `r1` in the space `shop` from `start`, with `event` and `input`.
fn started(event: Value, input: Value) -> Occurrence {
    Occurrence::Started {
        run: RunId("r1".to_owned()),
        trigger: Name("start".to_owned()),
        event,
        input,
        space: "shop".parse().unwrap(),
    }
}

/// A start is refused at `workflow` where it names a node that is not one of the graph's triggers, or names none where the graph has more than one (starts §1, §2).
///
/// Scenario: a document of one trigger, `start`, and a transform `t`, started naming `t`, then naming `nowhere`; and a document of two triggers, `a` and `b`, started naming none.
///
/// Expected behavior:
/// - each is refused at `workflow`, with no violation.
#[test]
fn a_start_is_refused_at_workflow_where_it_names_no_trigger_of_the_graph_or_none_of_several() {
    let one = starting(&json!({}), None);
    let two = graph(&document(
        &json!([
            {"id": "a", "kind": "on_start@1"},
            {"id": "b", "kind": "on_start@1"}
        ]),
        &json!([]),
        None,
    ));
    for (graph, trigger) in [(&one, Some("t")), (&one, Some("nowhere")), (&two, None)] {
        assert_eq!(
            judged(graph, trigger, json!({})),
            refused(StartStep::Workflow, None),
            "{trigger:?}"
        );
    }
}

/// A start whose event does not pass its trigger's `event_schema` is refused at `event`, with the violation of the first keyword that the event does not meet (starts §2, types §2.5).
///
/// Scenario: a trigger whose `event_schema` takes an object whose `cents` is an integer, started with `{"cents": "ten"}`.
///
/// Expected behavior:
/// - it is refused at `event`, at `/cents`, expecting an integer, with `string` found.
#[test]
fn a_start_whose_event_does_not_pass_its_trigger_s_event_schema_is_refused_at_event() {
    let schema = json!({"type": "object", "properties": {"cents": {"type": "integer"}}});
    let graph = starting(&json!({"event_schema": schema}), None);
    assert_eq!(
        judged(&graph, None, json!({"cents": "ten"})),
        refused(
            StartStep::Event,
            Some(json!({"at": "/cents", "expected": "an integer", "found": "string"}))
        )
    );
}

/// A start is refused at `input` where its trigger's `input_mapping` fails as it runs or gives no value, with no violation, or where the input does not pass the document's `input_schema`, with its violation (starts §2, types §2.4, T6).
///
/// Scenario: a trigger whose `input_mapping` is `$number("x")`, which fails as it runs; one whose mapping is `event.none`, which gives no value; and a trigger with no mapping, beside an `input_schema` that takes an object whose `cents` is an integer; each started with `{"cents": "ten"}`.
///
/// Expected behavior:
/// - the first two are refused at `input`, with no violation;
/// - the third is refused at `input`, at `/cents`, expecting an integer, with `string` found.
#[test]
fn a_start_whose_input_cannot_be_worked_out_or_does_not_pass_is_refused_at_input() {
    let event = json!({"cents": "ten"});
    for mapping in ["$number(\"x\")", "event.none"] {
        let graph = starting(&json!({"input_mapping": {"$expr": mapping}}), None);
        assert_eq!(
            judged(&graph, None, event.clone()),
            refused(StartStep::Input, None),
            "{mapping}"
        );
    }
    let schema = json!({"type": "object", "properties": {"cents": {"type": "integer"}}});
    let graph = starting(&json!({}), Some(schema));
    assert_eq!(
        judged(&graph, None, event),
        refused(
            StartStep::Input,
            Some(json!({"at": "/cents", "expected": "an integer", "found": "string"}))
        )
    );
}

/// A start is judged in the page's order, and the first step that refuses it answers (starts §2).
///
/// Scenario: a trigger whose `event_schema` takes an object whose `cents` is an integer, with no mapping, beside an `input_schema` that takes the same; started with `{"cents": "ten"}`, which passes neither; the same document started naming `t`; and a trigger with that `event_schema` and the `input_mapping` `$number("x")`, which fails as it runs, started with `{"cents": "ten"}`.
///
/// Expected behavior:
/// - the first is refused at `event`, not at `input`;
/// - the second at `workflow`, not at `event`;
/// - the third at `event`, with its violation, before its mapping runs.
#[test]
fn a_start_is_refused_by_the_first_step_that_refuses_it() {
    let schema = json!({"type": "object", "properties": {"cents": {"type": "integer"}}});
    let graph = starting(&json!({"event_schema": schema}), Some(schema.clone()));
    let event = json!({"cents": "ten"});
    let violation = json!({"at": "/cents", "expected": "an integer", "found": "string"});
    assert_eq!(
        judged(&graph, None, event.clone()),
        refused(StartStep::Event, Some(violation.clone()))
    );
    assert_eq!(
        judged(&graph, Some("t"), event.clone()),
        refused(StartStep::Workflow, None)
    );
    let failing = json!({"event_schema": schema, "input_mapping": {"$expr": "$number(\"x\")"}});
    assert_eq!(
        judged(&starting(&failing, None), None, event),
        refused(StartStep::Event, Some(violation))
    );
}

/// A schema that the validator cannot read refuses its step with no violation, since the event or the input cannot be judged against it.
///
/// Scenario: a trigger whose `event_schema` is a reference that resolves nowhere; and a trigger with no `event_schema`, beside an `input_schema` that is such a reference; each started with `{}`.
///
/// Expected behavior:
/// - the first is refused at `event`, the second at `input`, each with no violation.
#[test]
fn a_schema_that_the_validator_cannot_read_refuses_its_step_with_no_violation() {
    let nowhere = json!({"$ref": "#/$defs/nowhere"});
    let event = starting(&json!({"event_schema": nowhere}), None);
    assert_eq!(
        judged(&event, None, json!({})),
        refused(StartStep::Event, None)
    );
    let input = starting(&json!({}), Some(nowhere));
    assert_eq!(
        judged(&input, None, json!({})),
        refused(StartStep::Input, None)
    );
}

/// A start is judged by the trigger that it names, of several: the `started` names that trigger, and the event is held to its `event_schema` alone (starts §2).
///
/// Scenario: a document of two triggers, `a`, which states no `event_schema`, and `b`, whose `event_schema` takes an object whose `cents` is an integer; started naming `b` with `{"cents": 10}`, naming `b` with `{"cents": "ten"}`, and naming `a` with `{"cents": "ten"}`.
///
/// Expected behavior:
/// - the first becomes a `started` that names `b`, whose event and input are `{"cents": 10}`;
/// - the second is refused at `event`, at `/cents`, expecting an integer, with `string` found;
/// - the third becomes a `started` that names `a`, since `b`'s schema is not `a`'s.
#[test]
fn a_start_is_judged_by_the_trigger_that_it_names() {
    let schema = json!({"type": "object", "properties": {"cents": {"type": "integer"}}});
    let graph = graph(&document(
        &json!([
            {"id": "a", "kind": "on_start@1"},
            {"id": "b", "kind": "on_start@1", "with": {"event_schema": schema}}
        ]),
        &json!([]),
        None,
    ));
    let from = |trigger: &str, event: Value| {
        Ok(Occurrence::Started {
            run: RunId("r1".to_owned()),
            trigger: Name(trigger.to_owned()),
            event: event.clone(),
            input: event,
            space: "shop".parse().unwrap(),
        })
    };
    assert_eq!(
        judged(&graph, Some("b"), json!({"cents": 10})),
        from("b", json!({"cents": 10}))
    );
    assert_eq!(
        judged(&graph, Some("b"), json!({"cents": "ten"})),
        refused(
            StartStep::Event,
            Some(json!({"at": "/cents", "expected": "an integer", "found": "string"}))
        )
    );
    assert_eq!(
        judged(&graph, Some("a"), json!({"cents": "ten"})),
        from("a", json!({"cents": "ten"}))
    );
}

/// A mapping that gives `null` gives a value, and the input is `null`: only a mapping that gives nothing is refused (types §2.4, T6).
///
/// Scenario: a trigger whose `input_mapping` is `event.n`, started with `{"n": null}`.
///
/// Expected behavior:
/// - it becomes a `started` whose event is `{"n": null}` and whose input is `null`.
#[test]
fn a_mapping_that_gives_null_gives_the_input_null() {
    let graph = starting(&json!({"input_mapping": {"$expr": "event.n"}}), None);
    let event = json!({"n": null});
    assert_eq!(
        judged(&graph, None, event.clone()),
        Ok(started(event, Value::Null))
    );
}

/// A start that passes becomes the `started` of its run: the trigger that it names, or the graph's one trigger where it names none; the event as it was delivered; and the input, which the trigger's `input_mapping` works out over `{event}`, or the event where it has none (starts §2, document §5). The same start gives the same answer, and the run that it starts emits the event on the trigger's `main`.
///
/// Scenario: a trigger with no `event_schema` and no mapping, started with `5`, naming `start` and naming none; a trigger whose `input_mapping` is `{"order": event.id, "source": "door"}`, started with `{"id": "o1"}`; and that occurrence applied.
///
/// Expected behavior:
/// - the first two give the same `started`, whose event and input are `5`;
/// - the third gives a `started` whose event is `{"id": "o1"}` and whose input is `{"order": "o1", "source": "door"}`, and gives it again when it is judged again;
/// - applied, it starts the run, whose `start` succeeds with `main` active and emits `{"event": {"id": "o1"}, "matched_at": now}`.
#[test]
fn a_start_that_passes_becomes_the_started_of_its_run() {
    let bare = starting(&json!({}), None);
    for trigger in [Some("start"), None] {
        assert_eq!(
            judged(&bare, trigger, json!(5)),
            Ok(started(json!(5), json!(5))),
            "{trigger:?}"
        );
    }
    let mapping = json!({"input_mapping": {"order": {"$expr": "event.id"}, "source": "door"}});
    let mapped = starting(&mapping, None);
    let event = json!({"id": "o1"});
    let occurrence = judged(&mapped, None, event.clone());
    assert_eq!(
        occurrence,
        Ok(started(
            event.clone(),
            json!({"order": "o1", "source": "door"})
        ))
    );
    assert_eq!(judged(&mapped, None, event.clone()), occurrence);
    let made = step(&mapped, None, &occurrence.unwrap()).unwrap();
    assert_eq!(reached(&made.state, "start"), &succeeded(&["main"]));
    assert_eq!(
        made.state.tokens.first().map(|token| &token.payload),
        Some(&json!({"event": event, "matched_at": now()}))
    );
}
