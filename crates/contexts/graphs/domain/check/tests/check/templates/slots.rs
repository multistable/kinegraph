// SPDX-License-Identifier: Apache-2.0
//! What a slot of a template holds and reads (document §4, §7): a path within the bounds of an
//! expression, from a source that its reader may read, and never a secret.

use graphs::Rule;
use graphs::bounds::MOST_EXPRESSION_CHARACTERS;
use kinegraph_check::Graph;
use serde_json::{Value, json};

use super::telling;
use crate::document::{Found, checked_beside, found};
use crate::lock::projects;
use crate::reads::{
    EVENT_ELSEWHERE, SECRET_ELSEWHERE, after_a_start, edge, no_field, no_node, no_path, no_source,
    transform,
};

/// Returns the message of the slot `slot`, which holds no path, for `why`.
fn no_slot(slot: &str, why: &str) -> String {
    let quoted = Value::from(slot);
    format!("A slot holds a path, and the slot {quoted} holds none: {why}")
}

/// A slot holds a path within the bounds of an expression, and a template with one that does not is
/// refused at its text, with a finding that names each such slot by its text; one whose slot is
/// never closed is refused with one finding, whatever its other slots hold.
///
/// Scenario: `note` holds a slot of an expression that is no path, of an index with no path before
/// it, of nothing, of a path that breaks off, of a call that reads the clock, and of a path of one
/// character more than an expression holds; a text of a path and two slots that hold none; and a
/// text whose second slot is never closed and whose first holds an expression.
///
/// Expected behavior:
/// - each is refused at `note`: a slot of an expression as of another form, one that `JSONata` does
///   not read as not parsed, the call as an expression that is not allowed, and the long one as out
///   of bounds, each with the slot's text and why;
/// - the text of two faulty slots has two findings, one for each;
/// - the slot that is never closed is refused as of another form, with the character at which it
///   opens, and nothing is said of the slot before it.
#[test]
fn a_slot_that_holds_no_path_is_refused_by_its_text() {
    let refusing = |text: &str, faults: &[(Rule, String)]| {
        let at = |(rule, message): &(Rule, String)| found("/nodes/1/with/note", *rule, message);
        let faults: Vec<Found> = faults.iter().map(at).collect();
        assert_eq!(telling("note", &json!(text)).unwrap_err(), faults, "{text}");
    };
    let more = "it is an expression that is more than keys and indexes.";
    let form = |slot: &str| (Rule::WrongForm, no_slot(slot, more));
    let unread = |slot: &str, why: &str| (Rule::NotParsed, no_slot(slot, why));
    let empty = "JSONata reads no expression in this text (S0207).";
    let broken = "JSONata reads no expression in this text, and stops at its end (S0207).";
    refusing("{{ input.a + 1 }}", &[form("input.a + 1")]);
    refusing("{{ [0] }}", &[form("[0]")]);
    refusing("Hi {{ }}", &[unread("", empty)]);
    refusing("{{ input. }}", &[unread("input.", broken)]);
    let clock = "An expression names none of JSONata's functions that evaluate a text, read the \
                 clock or draw at random, and this one names \"$now\".";
    refusing(
        "{{ $now() }}",
        &[(Rule::ExpressionNotAllowed, no_slot("$now()", clock))],
    );
    let long = format!("input.{}", "a".repeat(MOST_EXPRESSION_CHARACTERS - 5));
    let past = "An expression holds 8,192 characters at most, and this one holds 8,193.";
    refusing(
        &format!("{{{{ {long} }}}}"),
        &[(Rule::OutOfBounds, no_slot(&long, past))],
    );
    refusing(
        "{{ input.a }}{{ input.a + 1 }} and {{ 5 }}",
        &[form("5"), form("input.a + 1")],
    );
    let open = "A slot opens with \"{{\" and closes with the first \"}}\" after it, and the one \
                that opens at this text's character 21 is never closed.";
    refusing(
        "{{ input.a + 1 }} é {{ input.a",
        &[(Rule::WrongForm, open.to_owned())],
    );
}

/// Returns the graph, or the findings, of a start, a transform `t` after it that says `on_error:
/// continue`, a transform `late` after `tell`, and `tell`, an effect after the port `port` of `t`,
/// whose field `field`, `note` or `letter`, holds `value`. Either takes a template, and `letter` one
/// at each position inside it too.
fn reading(field: &str, value: &Value, port: &str) -> Result<Graph, Vec<Found>> {
    let mut manifest = projects::effect("shop.tell", "1", "Tell a customer.");
    manifest["config"]["properties"] = json!({
        "note": {"type": "string", "x-takes": "template"},
        "letter": {"x-takes": "template"}
    });
    let mut t = transform("t", &json!(1));
    t["on_error"] = json!("continue");
    let tell = json!({"id": "tell", "kind": "shop.tell@1", "with": {field: value}});
    let edges = [
        edge("start", "t"),
        json!({"from": "t", "port": port, "to": "tell"}),
        edge("tell", "late"),
    ];
    let document = after_a_start(&[t, tell, transform("late", &json!(1))], &edges, None);
    checked_beside(&document, &projects::lock_file(&[manifest]))
}

/// A slot reads what an expression of its node may read, and a secret nowhere: each path is judged
/// by the source at which it starts and the node that it names, as a predicate's subject is, at the
/// template's own place.
///
/// Scenario: `tell` follows `t`, and `late` follows `tell`. Its template reads the input, the
/// start's event, what `t` emitted, whether it succeeded, `now`, the run's id and `space`, in one
/// text; then a secret alone in its text; `event`; `late`; a node that the document does not hold;
/// what starts at no source; a field that a node does not have; what `t` emitted, where only `t`'s
/// port `error` leads to `tell`; and two of these in one text. `letter` holds a secret in a
/// template that is an item of a list in an object.
///
/// Expected behavior:
/// - the first is taken;
/// - each other is refused at `note`, with the finding that the same read has in a guard or in an
///   expression: the secret with the one that a secret stands as the whole of an expression alone;
/// - the text with two such slots has a finding for each;
/// - the secret in `letter` is refused at the item that holds it.
#[test]
fn a_slot_reads_what_its_node_may_read_and_no_secret() {
    let sources = "{{ input }}{{ steps.start.output.event }}{{ steps.t.output.value }}\
                   {{ steps.t.successful }}{{ now }}{{ run.id }}{{ space }}";
    assert!(reading("note", &json!(sources), "main").is_ok());
    let error_alone = "Only the port \"error\" of \"t\" leads to this reader, and nothing is \
                       emitted on \"error\": read the node's error, at steps.t.error.";
    let table = [
        (
            "{{ secrets.desk }}",
            "main",
            Rule::ReadNotAllowed,
            SECRET_ELSEWHERE.to_owned(),
        ),
        (
            "{{ event.id }}",
            "main",
            Rule::ReadNotAllowed,
            EVENT_ELSEWHERE.to_owned(),
        ),
        (
            "{{ steps.late.output }}",
            "main",
            Rule::NotAnAncestor,
            no_path("late"),
        ),
        (
            "{{ steps.gone.output }}",
            "main",
            Rule::UnknownReference,
            no_node("gone"),
        ),
        (
            "{{ inputs.a }}",
            "main",
            Rule::NoSource,
            no_source("inputs"),
        ),
        (
            "{{ steps.t.out }}",
            "main",
            Rule::UnknownReference,
            no_field("out"),
        ),
        (
            "{{ steps.t.output }}",
            "error",
            Rule::ReadNotAllowed,
            error_alone.to_owned(),
        ),
    ];
    for (text, port, rule, message) in table {
        assert_eq!(
            reading("note", &json!(text), port).unwrap_err(),
            [found("/nodes/2/with/note", rule, &message)],
            "{text}"
        );
    }
    let both = json!("{{ steps.late.output }} {{ secrets.desk }}");
    let both = reading("note", &both, "main").unwrap_err();
    assert_eq!(both.len(), 2, "{both:?}");
    let inside = json!({"to": ["Ann", "{{ secrets.desk }}"]});
    assert_eq!(
        reading("letter", &inside, "main").unwrap_err(),
        [found(
            "/nodes/2/with/letter/to/1",
            Rule::ReadNotAllowed,
            SECRET_ELSEWHERE
        )]
    );
}
