// SPDX-License-Identifier: Apache-2.0
//! A value's bound, against bounds §1 and law B1, at each point of entry that this build carries out (types §2.5): a value of 1,048,576 bytes in its canonical form, or one that nests 128 deep, passes, and one a byte larger or a level deeper does not, whatever its schema says, with the violation of the whole value. The output enters at no point and is a value too: one past the bound fails the run with no output.
//!
//! Each count here is of a value's canonical form, as [`bytes`] takes it. Most values hold texts of `a` alone and keys of plain letters, whose canonical form is as long as `serde_json` writes them; two do not, so that a count of another writing is seen: a list of `1.0`s, which `serde_json` writes longer, and a failure whose wait the engine writes otherwise than it was given.

use graphs::{EngineErrorType, ErrorType};
use kinegraph_machine::{entered, judge_start, past_the_bound};
use runs::{
    Ended, Error, Failure, Reached, RunId, Settlement, StartRefusal, StartStep, Started, State,
    Violation,
};
use serde_json::{Value, json};
use validator::Validator;

use crate::effects::failed_with;
use crate::settlements::{self, Again};
use crate::{attempt_settled, document, ended, graph, graph_beside, reached, started, step};

/// What a violation of a value larger than the bound expected.
const LARGER: &str = "a value of at most 1048576 bytes, written in its canonical form";

/// What a violation of a value that nests deeper than the bound expected.
const DEEPER: &str = "a value that nests no deeper than 128";

/// Returns a text of `characters` letters `a`, whose canonical form is two bytes longer.
fn text(characters: usize) -> Value {
    Value::String("a".repeat(characters))
}

/// Returns an object that nests `depth` deep, at least 1: objects, each the one member `a` of the one around it, the innermost empty. An expression reads it as it stands, where `JSONata` would flatten a list in a list.
fn nested(depth: usize) -> Value {
    (1..depth).fold(json!({}), |inner, _| json!({"a": inner}))
}

/// Returns a list that nests `depth` deep, at least 1: lists, each the one item of the one around it, the innermost empty, which nests 1 deep (bounds §7).
fn list(depth: usize) -> Value {
    (1..depth).fold(json!([]), |inner, _| json!([inner]))
}

/// Returns how many bytes `value` takes in its canonical form (RFC 8785).
fn bytes(value: &Value) -> usize {
    canonical::canonical(value).unwrap().len()
}

/// Returns the violation of a whole value of the kind `found` that expected `expected`.
fn past(expected: &str, found: &str) -> Violation {
    serde_json::from_value(json!({"at": "", "expected": expected, "found": found})).unwrap()
}

/// Returns the manifest of the effect `shop.note`: its configuration takes `a` and `bb` and `b`, each an expression of any type; `main` emits any value; it states `shop.refused`, whose `details` are any object; and it tries its work once.
fn note() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.note",
        "version": "1",
        "shape": "effect",
        "description": "Keep a note.",
        "config": {"type": "object", "additionalProperties": false, "properties": {
            "a": {"x-takes": "expression"}, "b": {"x-takes": "expression"},
            "bb": {"x-takes": "expression"}
        }},
        "ports": {"main": {"schema": {}}},
        "failures": {
            "shop.refused": {"description": "The desk refused the note.", "details": {"type": "object"}}
        },
        "retry": {"attempts": 1, "first_seconds": 1, "factor": 2}
    })
}

/// Returns the graph of a start and the effect `note` of `shop.note@1` after it, whose node writes `with`.
fn noting(with: &Value) -> check::Graph {
    graph_beside(
        &document(
            &json!([
                {"id": "start", "kind": "on_start@1"},
                {"id": "note", "kind": "shop.note@1", "with": with}
            ]),
            &json!([{"from": "start", "to": "note"}]),
            None,
        ),
        &[note()],
    )
}

/// Returns how the firing of `note` in a run of `graph` ends once its one attempt settles with `settlement`, from a start with an empty input.
fn settling(graph: &check::Graph, settlement: Settlement) -> State {
    let begun = step(graph, None, &started("start", json!({})))
        .unwrap()
        .state;
    step(graph, Some(&begun), &attempt_settled("note", 1, settlement))
        .unwrap()
        .state
}

/// A value is within the bound at 1,048,576 bytes in its canonical form and 128 deep, at both at once, and past it a byte larger or a level deeper; one past both is described by its depth, and one past the bound is described by the bound, whether its schema passes it or not (bounds §1, §7, B1).
///
/// Scenario: a text whose canonical form is 1,048,576 bytes, and one of 1,048,577; an object that nests 128 deep, and one 129 deep; lists 128 and 129 deep whose innermost is `[]`; a list that nests 128 deep whose innermost list holds a text, 1,048,576 bytes in all, then the same with a byte more, then the same a level deeper; a list of a text and ten `1.0`s, whose canonical form, which writes each `1.0` as `1`, is 1,048,576 bytes and which `serde_json` writes in 1,048,596, then the same with a letter more; and the larger text against the schema `{}`, which it passes, and against `{"type": "object"}`, which it does not, and the list 129 deep against the second.
///
/// Expected behavior:
/// - the text of 1,048,576 bytes, the object and the list 128 deep, the list at both bounds and the list of `1.0`s at the bound are within the bound;
/// - the larger text is past it, as a string larger than the bound, and the larger lists as arrays larger than it;
/// - the object 129 deep is past it as an object that nests deeper, the list 129 deep as an array that nests deeper, and the list at both bounds made a level deeper, which is larger too, as an array that nests deeper;
/// - under either schema, the larger text is described by the bound, and so is the list 129 deep under the second.
#[test]
fn a_value_at_the_bound_is_within_it_and_one_past_it_is_not() {
    let at_the_bound = text(1_048_574);
    let larger = text(1_048_575);
    assert_eq!(
        (bytes(&at_the_bound), bytes(&larger)),
        (1_048_576, 1_048_577)
    );
    assert_eq!(past_the_bound(&at_the_bound), None);
    assert_eq!(past_the_bound(&larger), Some(past(LARGER, "string")));
    assert_eq!(past_the_bound(&nested(128)), None);
    assert_eq!(past_the_bound(&nested(129)), Some(past(DEEPER, "object")));
    assert_eq!(past_the_bound(&list(128)), None);
    assert_eq!(past_the_bound(&list(129)), Some(past(DEEPER, "array")));
    let both =
        |characters, depth| (1..depth).fold(json!([text(characters)]), |inner, _| json!([inner]));
    assert_eq!(bytes(&both(1_048_318, 128)), 1_048_576);
    assert_eq!(past_the_bound(&both(1_048_318, 128)), None);
    assert_eq!(
        past_the_bound(&both(1_048_319, 128)),
        Some(past(LARGER, "array"))
    );
    assert_eq!(
        past_the_bound(&both(1_048_318, 129)),
        Some(past(DEEPER, "array"))
    );
    let ones = |characters| {
        let mut items = vec![text(characters)];
        items.extend(vec![json!(1.0); 10]);
        Value::Array(items)
    };
    let written = serde_json::to_vec(&ones(1_048_552)).unwrap().len();
    assert_eq!((bytes(&ones(1_048_552)), written), (1_048_576, 1_048_596));
    assert_eq!(past_the_bound(&ones(1_048_552)), None);
    assert_eq!(
        past_the_bound(&ones(1_048_553)),
        Some(past(LARGER, "array"))
    );
    let any = Validator::new(&json!({})).unwrap();
    assert_eq!(entered(Some(&any), &larger), Some(past(LARGER, "string")));
    let object = Validator::new(&json!({"type": "object"})).unwrap();
    assert_eq!(
        entered(Some(&object), &larger),
        Some(past(LARGER, "string"))
    );
    assert_eq!(
        entered(Some(&object), &list(129)),
        Some(past(DEEPER, "array"))
    );
}

/// A start whose event or input is past the bound is refused at its step, with the bound's violation, though its schema would pass it (bounds §1, starts §2).
///
/// Scenario: a trigger whose `event_schema` takes an object of a text `s` and an object `v`, beside an `input_schema` that takes an object, started with `{"s": …}` of 1,048,576 bytes, then of 1,048,577; with `{"v": …}` 128 deep, then 129 deep; and triggers of the same `event_schema` whose `input_mapping` is `{"a": event.s, "bb": event.s}`, started with a text `s` of 524,280 letters, so that the input is 1,048,576 bytes; `{"a": event.s, "b": event.s}`, with 524,281 letters, so that it is 1,048,577; `{"a": event.v}`, started with an object `v` 127 deep, so that the input nests 128 deep; and `{"a": [event.v]}`, with the same, so that it nests 129.
///
/// Expected behavior:
/// - the events at the bound start, and so do the inputs at it;
/// - the larger event is refused at `event`, as an object larger than the bound, and the deeper one as an object that nests deeper;
/// - the larger input, its event within the bound, is refused at `input` as an object larger than the bound, and the deeper one as an object that nests deeper.
#[test]
fn a_start_whose_event_or_input_is_past_the_bound_is_refused() {
    let event_schema = json!({
        "type": "object",
        "properties": {"s": {"type": "string"}, "v": {"type": "object"}}
    });
    let starting = |with: Value| {
        let mut written = document(
            &json!([{"id": "start", "kind": "on_start@1", "with": with}]),
            &json!([]),
            None,
        );
        written["input_schema"] = json!({"type": "object"});
        graph(&written)
    };
    let judged = |graph: &check::Graph, event: Value| {
        judge_start(
            graph,
            RunId("r1".to_owned()),
            "shop".parse().unwrap(),
            None,
            event,
        )
    };
    let refused = |step, expected: &str| -> Result<Started, StartRefusal> {
        Err(StartRefusal {
            step,
            violation: Some(past(expected, "object")),
        })
    };
    let direct = starting(json!({"event_schema": event_schema}));
    let at_the_bound = json!({"s": text(1_048_568)});
    assert_eq!(bytes(&at_the_bound), 1_048_576);
    assert!(judged(&direct, at_the_bound).is_ok());
    assert_eq!(
        judged(&direct, json!({"s": text(1_048_569)})),
        refused(StartStep::Event, LARGER)
    );
    assert!(judged(&direct, json!({"v": nested(127)})).is_ok());
    assert_eq!(
        judged(&direct, json!({"v": nested(128)})),
        refused(StartStep::Event, DEEPER)
    );
    let mapped =
        |mapping: Value| starting(json!({"event_schema": event_schema, "input_mapping": mapping}));
    let s = json!({"$expr": "event.s"});
    let v = json!({"$expr": "event.v"});
    assert_eq!(
        bytes(&json!({"a": text(524_280), "bb": text(524_280)})),
        1_048_576
    );
    let within = mapped(json!({"a": s, "bb": s}));
    assert!(judged(&within, json!({"s": text(524_280)})).is_ok());
    assert_eq!(
        judged(
            &mapped(json!({"a": s, "b": s})),
            json!({"s": text(524_281)})
        ),
        refused(StartStep::Input, LARGER)
    );
    assert!(judged(&mapped(json!({"a": v})), json!({"v": nested(127)})).is_ok());
    assert_eq!(
        judged(&mapped(json!({"a": [v]})), json!({"v": nested(127)})),
        refused(StartStep::Input, DEEPER)
    );
}

/// A configuration past the bound, worked out of an input within it, fails its firing with `config.violated` before any attempt, though its kind's `config` would pass it (bounds §1, types §2.5).
///
/// Scenario: runs of `noting` whose node writes `a` and `bb` as `input.s`, started with a text `s` of 524,280 letters, so that the configuration is 1,048,576 bytes; whose node writes `a` and `b` as `input.s`, with 524,281 letters, so that it is 1,048,577; and whose node writes `a` as `[input.v]`, started with an object `v` 126 deep, then 127 deep, so that the configuration nests 128 deep, then 129.
///
/// Expected behavior:
/// - the configuration of 1,048,576 bytes, and the one 128 deep, are asked for in a `run`;
/// - the larger fails `note` with `config.violated`, whose `details` are the violation of an object larger than the bound, and the deeper with that of an object that nests deeper.
#[test]
fn a_configuration_past_the_bound_fails_the_firing_with_config_violated() {
    let read = json!({"$expr": "input.s"});
    let begun = |with: Value, input: Value| {
        step(&noting(&with), None, &started("start", input))
            .unwrap()
            .state
    };
    assert_eq!(
        bytes(&json!({"a": text(524_280), "bb": text(524_280)})),
        1_048_576
    );
    let within = begun(json!({"a": read, "bb": read}), json!({"s": text(524_280)}));
    assert_eq!(within.jobs.len(), 1);
    let larger = begun(json!({"a": read, "b": read}), json!({"s": text(524_281)}));
    let violation = |expected| past(expected, "object").details();
    assert_eq!(
        failed_with(&larger, "note"),
        (
            EngineErrorType::ConfigViolated.error_type(),
            Some(violation(LARGER))
        )
    );
    let deep = json!({"a": [{"$expr": "input.v"}]});
    let within = begun(deep.clone(), json!({"v": nested(126)}));
    assert_eq!(within.jobs.len(), 1);
    let deeper = begun(deep, json!({"v": nested(127)}));
    assert_eq!(
        failed_with(&deeper, "note"),
        (
            EngineErrorType::ConfigViolated.error_type(),
            Some(violation(DEEPER))
        )
    );
}

/// A result past the bound fails its attempt with `result.violated`, though the schema of `main` would pass it (bounds §1, worker §3).
///
/// Scenario: a run of `noting` whose node writes nothing; its one attempt settles with a text of 1,048,576 bytes, with one of 1,048,577, with an object 128 deep, and with one 129 deep.
///
/// Expected behavior:
/// - the text at the bound, and the object 128 deep, succeed `note`;
/// - the larger text fails it with `result.violated`, whose `details` are the violation of a string larger than the bound, and the deeper object with that of an object that nests deeper.
#[test]
fn a_result_past_the_bound_fails_the_attempt_with_result_violated() {
    let graph = noting(&json!({}));
    let result = |value| settling(&graph, Settlement::Result(value));
    let succeeded =
        |state: &State| matches!(reached(state, "note"), Reached::Succeeded { ports: _ });
    assert!(succeeded(&result(text(1_048_574))));
    assert!(succeeded(&result(nested(128))));
    assert_eq!(
        failed_with(&result(text(1_048_575)), "note"),
        (
            EngineErrorType::ResultViolated.error_type(),
            Some(past(LARGER, "string").details())
        )
    );
    assert_eq!(
        failed_with(&result(nested(129)), "note"),
        (
            EngineErrorType::ResultViolated.error_type(),
            Some(past(DEEPER, "object").details())
        )
    );
}

/// A failure past the bound fails its attempt with `failure.violated`, though what its kind states of its error type would pass it, and the bound is asked before its error type; a failure is counted as the engine writes it (bounds §1, errors §1, §4).
///
/// Scenario: a run of `noting` whose node writes nothing; its one attempt settles with a `shop.refused` that may not be tried again, whose `details` hold a text `t` that makes the failure 1,048,576 bytes, then 1,048,577; and with one whose `details` hold an object `v` 126 deep, then 127 deep, so that the failure nests 128 deep, then 129. Then with failures read from what a worker gives, of the wait `1.0000000004`, which the engine reads to the nearest nanosecond and writes as `1`, 11 bytes shorter: a `shop.refused` whose text makes the failure as the engine writes it 1,048,576 bytes, which as it was given is 1,048,587, then one of a letter more; and a `shop.unknown`, which the kind does not state, of a letter more.
///
/// Expected behavior:
/// - the failure at the bound, and the one 128 deep, fail `note` with `shop.refused`, as they stand;
/// - the larger fails it with `failure.violated`, whose `details` are the violation of an object larger than the bound, and the deeper with that of an object that nests deeper;
/// - of the failures given with a wait, the one at the bound as the engine writes it fails `note` with `shop.refused`, though as it was given it is past it, and the one of a letter more with `failure.violated` and the violation of an object larger than the bound;
/// - the `shop.unknown` of a letter more fails it with that violation too, not with that of its error type.
#[test]
fn a_failure_past_the_bound_fails_the_attempt_with_failure_violated() {
    let graph = noting(&json!({}));
    let failure = |details: Value| settlements::failure("shop.refused", &details, Again::MayNot);
    let written = |details: Value| bytes(&serde_json::to_value(failure(details)).unwrap());
    let characters = 1_048_576 - written(json!({"t": ""}));
    assert_eq!(written(json!({"t": text(characters)})), 1_048_576);
    let failing_with =
        |failure| failed_with(&settling(&graph, Settlement::Failure(failure)), "note");
    let failing = |details| failing_with(failure(details));
    let refused = ErrorType("shop.refused".to_owned());
    assert_eq!(failing(json!({"t": text(characters)})).0, refused);
    assert_eq!(failing(json!({"v": nested(126)})).0, refused);
    let violated = |expected| {
        (
            EngineErrorType::FailureViolated.error_type(),
            Some(past(expected, "object").details()),
        )
    };
    assert_eq!(
        failing(json!({"t": text(characters + 1)})),
        violated(LARGER)
    );
    assert_eq!(failing(json!({"v": nested(127)})), violated(DEEPER));
    let given = |error_type: &str, letters: usize| {
        json!({"type": error_type, "message": "It failed.", "details": {"t": text(letters)},
            "retryable": false, "retry_after_seconds": 1.000_000_000_4})
    };
    let read = |given: &Value| serde_json::from_value::<Failure>(given.clone()).unwrap();
    let written = |given: &Value| bytes(&serde_json::to_value(read(given)).unwrap());
    let letters = 1_048_576 - written(&given("shop.refused", 0));
    let at_the_bound = given("shop.refused", letters);
    assert_eq!(
        (written(&at_the_bound), bytes(&at_the_bound)),
        (1_048_576, 1_048_587)
    );
    assert_eq!(failing_with(read(&at_the_bound)).0, refused);
    let larger = given("shop.refused", letters + 1);
    assert_eq!(failing_with(read(&larger)), violated(LARGER));
    let unstated = given("shop.unknown", letters + 1);
    assert_eq!(failing_with(read(&unstated)), violated(LARGER));
}

/// A transform's value past the bound fails its firing with `emission.violated`, its value worked out of an input within the bound; the object that holds the value on `main` is not counted (bounds §1, types §2.5, errors §3.1).
///
/// Scenario: a start and a transform `t` after it, whose value is `{"a": input.s, "bb": input.s}`, started with a text `s` of 524,280 letters, so that the value is 1,048,576 bytes; whose value is `{"a": input.s, "b": input.s}`, with 524,281 letters, so that it is 1,048,577; and whose value is `[input.v]`, then `[[input.v]]`, started with an object `v` 127 deep, so that the value nests 128 deep, then 129.
///
/// Expected behavior:
/// - `t` succeeds and emits the value at the bound, and the one 128 deep, each under `value`, which is larger and deeper than the bound;
/// - the larger fails `t` with `emission.violated`, whose `details` are the violation of an object larger than the bound, and the deeper with that of an array that nests deeper; it emits nothing.
#[test]
fn a_transform_s_value_past_the_bound_fails_its_firing_with_emission_violated() {
    let read = json!({"$expr": "input.s"});
    let begun = |value: Value, input: Value| {
        let written = document(
            &json!([
                {"id": "start", "kind": "on_start@1"},
                {"id": "t", "kind": "transform@1", "with": {"value": value}}
            ]),
            &json!([{"from": "start", "to": "t"}]),
            None,
        );
        step(&graph(&written), None, &started("start", input))
            .unwrap()
            .state
    };
    let emitted = |state: &State| state.tokens.iter().any(|token| token.node.0 == "t");
    assert_eq!(
        bytes(&json!({"a": text(524_280), "bb": text(524_280)})),
        1_048_576
    );
    assert!(emitted(&begun(
        json!({"a": read, "bb": read}),
        json!({"s": text(524_280)})
    )));
    let violated = |expected, found| {
        (
            EngineErrorType::EmissionViolated.error_type(),
            Some(past(expected, found).details()),
        )
    };
    let larger = begun(json!({"a": read, "b": read}), json!({"s": text(524_281)}));
    assert_eq!(failed_with(&larger, "t"), violated(LARGER, "object"));
    assert!(!emitted(&larger));
    let v = json!({"$expr": "input.v"});
    assert!(emitted(&begun(json!([v]), json!({"v": nested(127)}))));
    let deeper = begun(json!([[v]]), json!({"v": nested(127)}));
    assert_eq!(failed_with(&deeper, "t"), violated(DEEPER, "array"));
    assert!(!emitted(&deeper));
}

/// What a switch emits past the bound fails its firing with `emission.violated`: that object, `{"active_ports": …}`, is whole what the engine works out, so it is held whole (bounds §1, types §2.5, errors §3.1).
///
/// Scenario: a start and a switch `c` after it, whose mode is `all_matches`, with one transform after all its ports; 15,887 of its cases always hold, each port named by 63 characters, the most, and of its last two, whose ports are named by 13 and by 14 characters, the input says which one holds; a run is started with the first, so that what `c` emits is 1,048,576 bytes, and one with the second.
///
/// Expected behavior:
/// - `c` succeeds and emits at the bound;
/// - with the longer last name it fails with `emission.violated`, whose `details` are the violation of an object larger than the bound, and it emits nothing.
#[test]
fn a_switch_s_emission_past_the_bound_fails_its_firing_with_emission_violated() {
    let always: Vec<String> = (0..15_887)
        .map(|index| format!("{index:05}{}", "a".repeat(58)))
        .collect();
    let last = [13, 14].map(|letters| "b".repeat(letters));
    let mut cases = Vec::new();
    let mut edges = vec![json!({"from": "start", "to": "c"})];
    for port in always.iter().chain(&last) {
        let when = if last.contains(port) {
            format!("input.last = '{port}'")
        } else {
            "true".to_owned()
        };
        cases.push(json!({"port": port, "when": {"$expr": when}}));
        edges.push(json!({"from": "c", "port": port, "to": "t"}));
    }
    let written = document(
        &json!([
            {"id": "start", "kind": "on_start@1"},
            {"id": "c", "kind": "switch@1", "with": {"cases": cases, "mode": "all_matches"}},
            {"id": "t", "kind": "transform@1", "join": "any_success", "with": {"value": 1}}
        ]),
        &json!(edges),
        None,
    );
    let graph = graph(&written);
    let [within, larger] = last.each_ref().map(|port| {
        step(&graph, None, &started("start", json!({"last": port})))
            .unwrap()
            .state
    });
    let emitted = |state: &State| state.tokens.iter().any(|token| token.node.0 == "c");
    let first: Vec<&String> = always.iter().chain(&last[..1]).collect();
    assert_eq!(bytes(&json!({"active_ports": first})), 1_048_576);
    assert!(emitted(&within));
    assert_eq!(
        failed_with(&larger, "c"),
        (
            EngineErrorType::EmissionViolated.error_type(),
            Some(past(LARGER, "object").details())
        )
    );
    assert!(!emitted(&larger));
}

/// An output past the bound cannot be worked out, and the run fails with `run.no_output` at the output, its input within the bound (bounds §1, machine §5.10, errors §3.3).
///
/// Scenario: a start alone, whose output is `{"a": input.s, "bb": input.s}`, started with a text `s` of 524,280 letters, so that the output is 1,048,576 bytes; whose output is `{"a": input.s, "b": input.s}`, with 524,281 letters, so that it is 1,048,577; and whose output is `{"a": [input.v]}`, started with an object `v` 126 deep, then 127 deep, so that it nests 128 deep, then 129.
///
/// Expected behavior:
/// - the run completes with the output at the bound, and with the one 128 deep;
/// - the larger and the deeper fail it with `run.no_output`, whose `details` are `{"position": "/output"}`.
#[test]
fn an_output_past_the_bound_fails_the_run_with_no_output_at_the_output() {
    let read = json!({"$expr": "input.s"});
    let ending = |output: Value, input: Value| {
        let written = document(
            &json!([{"id": "start", "kind": "on_start@1"}]),
            &json!([]),
            Some(output),
        );
        let stepped = step(&graph(&written), None, &started("start", input)).unwrap();
        ended(&stepped).cloned()
    };
    let completed = |ended: Option<Ended>| matches!(ended, Some(Ended::Completed { output: _ }));
    let no_output = Some(Ended::Failed {
        error: Error {
            error_type: EngineErrorType::RunNoOutput.error_type(),
            message: "The run would complete, and its output could not be worked out.".to_owned(),
            details: json!({"position": "/output"}).as_object().cloned(),
        },
    });
    assert_eq!(
        bytes(&json!({"a": text(524_280), "bb": text(524_280)})),
        1_048_576
    );
    assert!(completed(ending(
        json!({"a": read, "bb": read}),
        json!({"s": text(524_280)})
    )));
    assert_eq!(
        ending(json!({"a": read, "b": read}), json!({"s": text(524_281)})),
        no_output
    );
    let deep = json!({"a": [{"$expr": "input.v"}]});
    assert!(completed(ending(deep.clone(), json!({"v": nested(126)}))));
    assert_eq!(ending(deep, json!({"v": nested(127)})), no_output);
}
