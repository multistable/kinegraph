// SPDX-License-Identifier: Apache-2.0
//! An effect's manifest (manifest §1, §3, §4, §7; errors §2, §4; document §2; providers §3):
//! its fields and their forms, none of a process's, `main` alone, its failures, `retry`,
//! `timeout_seconds` and `connection`, and examples of literals.

use graphs::Rule;
use serde_json::json;

use super::{checked, lock_file, refused, refused_with, taken_with};
use crate::document::{changed, found};

/// An effect's manifest takes its fields and no other, states the required ones, and is of the
/// format's version 1.
///
/// Scenario: the effect holds a field `x`; its `manifest` is 2, or `1.0`; its description is a
/// number; and its `manifest`, description, `config` and `ports` are each left out.
///
/// Expected behavior:
/// - each is refused with its one finding, at the field, or at the manifest where a field is
///   left out;
/// - `manifest` written `1.0` is taken, since `1` and `1.0` are the same value (types §2.6).
#[test]
fn an_effect_s_manifest_takes_its_fields_and_states_the_required_ones() {
    let message = "The manifest of an effect takes no field \"x\".";
    assert_eq!(
        refused_with("/kinds/0/x", Some(json!(1))),
        [found("/kinds/0/x", Rule::FieldNotTaken, message)]
    );
    let message = "This format is at version 1, and the manifest states another.";
    let version = refused_with("/kinds/0/manifest", Some(json!(2)));
    assert_eq!(
        version,
        [found(
            "/kinds/0/manifest",
            Rule::WrongFormatVersion,
            message
        )]
    );
    assert!(taken_with("/kinds/0/manifest", Some(json!(1.0))));
    let message = "This field holds text, and this value is not text.";
    let description = refused_with("/kinds/0/description", Some(json!(7)));
    assert_eq!(
        description,
        [found("/kinds/0/description", Rule::WrongForm, message)]
    );
    for field in ["manifest", "description", "config", "ports"] {
        let message =
            format!("The manifest of an effect states \"{field}\", and this one does not.");
        let refused = refused_with(&format!("/kinds/0/{field}"), None);
        assert_eq!(
            refused,
            [found("/kinds/0", Rule::FieldNotStated, &message)],
            "{field}"
        );
    }
}

/// An effect holds none of the five fields that only a process holds, each refused with what
/// holds it.
///
/// Scenario: the effect holds, in turn, `node_ports`, `node_kinds`, `messages`, `state` and
/// `runner`.
///
/// Expected behavior:
/// - one finding, at the field, which says which process holds it.
#[test]
fn an_effect_holds_none_of_the_fields_of_a_process() {
    let fields = [
        ("node_ports", "only a process holds"),
        ("node_kinds", "only a process that takes turns holds"),
        ("messages", "only a process holds"),
        ("state", "only a process that takes turns holds"),
        ("runner", "only a mounted process holds"),
    ];
    for (field, who) in fields {
        let at = format!("/kinds/0/{field}");
        let message = format!("An effect holds no \"{field}\", which {who}.");
        assert_eq!(
            refused_with(&at, Some(json!({}))),
            [found(&at, Rule::FieldNotTaken, &message)],
            "{field}"
        );
    }
}

/// An effect states one port, `main`, with the schema of what it emits, and no `closes` or
/// `cap`; and no manifest states a port named `error` or `failed`.
///
/// Scenario: the effect's ports are a list; hold `reply` in place of `main`; hold `error` and
/// `failed` beside `main`; give `main` `closes` and `cap`, or a field `x`; leave out its
/// schema; or make it a list.
///
/// Expected behavior:
/// - each finding at the value that is wrong, the ports where `main` is left out, and the port
///   where its schema is.
#[test]
fn an_effect_states_main_alone_with_its_schema() {
    let at = "/kinds/0/ports";
    let message = "An effect's \"ports\" is an object of its ports by name, and this value is not \
                   one.";
    assert_eq!(
        refused_with(at, Some(json!([]))),
        [found(at, Rule::WrongForm, message)]
    );
    let schema = json!({"schema": {"type": "object"}});
    let reply = refused_with(at, Some(json!({"reply": schema})));
    let another = "An effect states one port, \"main\", and this is another.";
    let left_out = "An effect states the port \"main\", and these ports do not.";
    assert_eq!(
        reply,
        [
            found(at, Rule::FieldNotStated, left_out),
            found("/kinds/0/ports/reply", Rule::FieldNotTaken, another)
        ]
    );
    let given = json!({"main": schema, "error": schema, "failed": schema});
    let message = |name: &str| {
        format!("A manifest states no port named \"{name}\", which its shape gives it.")
    };
    assert_eq!(
        refused_with(at, Some(given)),
        [
            found(
                "/kinds/0/ports/error",
                Rule::PortReserved,
                &message("error")
            ),
            found(
                "/kinds/0/ports/failed",
                Rule::PortReserved,
                &message("failed")
            ),
        ]
    );
    let main = json!({"main": {"schema": {"type": "object"}, "closes": true, "cap": 2}});
    let message =
        |field: &str| format!("A port of an effect takes no \"{field}\", since it emits once.");
    assert_eq!(
        refused_with(at, Some(main)),
        [
            found(
                "/kinds/0/ports/main/closes",
                Rule::FieldNotTaken,
                &message("closes")
            ),
            found(
                "/kinds/0/ports/main/cap",
                Rule::FieldNotTaken,
                &message("cap")
            ),
        ]
    );
    let message = "A port of an effect takes no field \"x\".";
    let other = refused_with("/kinds/0/ports/main/x", Some(json!(1)));
    assert_eq!(
        other,
        [found("/kinds/0/ports/main/x", Rule::FieldNotTaken, message)]
    );
    let message = "A port of an effect states \"schema\", and this one does not.";
    let no_schema = refused_with("/kinds/0/ports/main/schema", None);
    assert_eq!(
        no_schema,
        [found("/kinds/0/ports/main", Rule::FieldNotStated, message)]
    );
    let message = "A port of an effect is an object, and this value is not one.";
    let listed = refused_with("/kinds/0/ports/main", Some(json!([])));
    assert_eq!(
        listed,
        [found("/kinds/0/ports/main", Rule::WrongForm, message)]
    );
}

/// A kind's failures are its own code's alone: an error type that the engine makes is refused
/// among them, whatever the kind's namespace (manifest §7, 11; errors §3).
///
/// Scenario: the effect states a failure `attempt.crashed`; then the effect's kind is
/// `attempt.refund`, of the namespace `attempt`, its own failure `shop.busy` is left out, and it
/// states `attempt.crashed` and `attempt.stuck`.
///
/// Expected behavior:
/// - the first is refused with the one finding that the engine makes the error type, and none
///   of the namespace;
/// - of the second, `attempt.crashed` alone is refused, so, and `attempt.stuck`, which the
///   engine does not make, is taken.
#[test]
fn an_error_type_that_the_engine_makes_is_refused_among_a_kind_s_failures() {
    let message = "The engine makes this error type, and a kind's failures are its own code's \
                   alone.";
    let failure = json!({"description": "It stopped."});
    let at = "/kinds/0/failures/attempt.crashed";
    assert_eq!(
        refused_with(at, Some(failure.clone())),
        [found(at, Rule::ErrorTypeNotOwn, message)]
    );
    let failures = json!({"attempt.crashed": failure, "attempt.stuck": failure});
    let lock_file = changed(lock_file(), "/kinds/0/kind", Some(json!("attempt.refund")));
    let lock_file = changed(lock_file, "/kinds/0/failures", Some(failures));
    assert_eq!(
        refused(&lock_file),
        [found(at, Rule::ErrorTypeNotOwn, message)]
    );
}

/// Each failure is named by an error type that opens with the kind's namespace, and states its
/// description, and the schema of its details is an object's.
///
/// Scenario: `failures` is a list; a failure is named `busy`, `shop.Busy` or `billing.busy`; of
/// the kind `shop.eu.refund`, whose namespace is `shop`, a failure is named `shop.busy` or
/// `eu.busy`; a failure holds a field `x`, leaves out its description, gives a description of
/// 7, or gives details of a text; and, in a lock file that is taken, details of an object.
///
/// Expected behavior:
/// - each finding where the fault is: the name, the field, the failure where its description is
///   left out, the description that is no text, or the details;
/// - of `shop.eu.refund`, `shop.busy` is taken and `eu.busy` is refused: a namespace is what
///   stands before a kind's first dot.
#[test]
fn a_failure_is_named_by_an_error_type_of_the_kind_s_namespace() {
    let at = "/kinds/0/failures";
    let message = "\"failures\" is an object of failures by their error types, and this value is \
                   not one.";
    assert_eq!(
        refused_with(at, Some(json!([]))),
        [found(at, Rule::WrongForm, message)]
    );
    let failure = json!({"description": "Closed."});
    let not_a_type = "This is not an error type, which is two or more parts joined by dots, each \
                      a lower-case letter and then lower-case letters, digits and `_`.";
    for name in ["busy", "shop.Busy"] {
        let at = format!("/kinds/0/failures/{name}");
        assert_eq!(
            refused_with(&at, Some(failure.clone())),
            [found(&at, Rule::NotAName, not_a_type)]
        );
    }
    let at = "/kinds/0/failures/billing.busy";
    let message =
        "A kind's own error type opens with its namespace, \"shop\", and this one does not.";
    assert_eq!(
        refused_with(at, Some(failure.clone())),
        [found(at, Rule::ErrorTypeNotOwn, message)]
    );
    let regional = changed(lock_file(), "/kinds/0/kind", Some(json!("shop.eu.refund")));
    let named = |name: &str| {
        let at = format!("/kinds/0/failures/{name}");
        let alone = changed(regional.clone(), "/kinds/0/failures", Some(json!({})));
        changed(alone, &at, Some(failure.clone()))
    };
    assert!(checked(&named("shop.busy")).is_ok());
    let at = "/kinds/0/failures/eu.busy";
    assert_eq!(
        refused(&named("eu.busy")),
        [found(at, Rule::ErrorTypeNotOwn, message)]
    );
    let at = "/kinds/0/failures/shop.busy";
    let message = "A failure takes no field \"x\".";
    assert_eq!(
        refused_with(&format!("{at}/x"), Some(json!(1))),
        [found(&format!("{at}/x"), Rule::FieldNotTaken, message)]
    );
    let message = "A failure states \"description\", and this one does not.";
    assert_eq!(
        refused_with(&format!("{at}/description"), None),
        [found(at, Rule::FieldNotStated, message)]
    );
    let description = format!("{at}/description");
    let message = "This field holds text, and this value is not text.";
    assert_eq!(
        refused_with(&description, Some(json!(7))),
        [found(&description, Rule::WrongForm, message)]
    );
    let details = format!("{at}/details");
    let message = "An error's details are an object, and this schema's \"type\" does not say \
                   \"object\".";
    let text = refused_with(&details, Some(json!({"type": "string"})));
    assert_eq!(text, [found(&details, Rule::SchemaNotTaken, message)]);
    assert!(taken_with(&details, Some(json!({"type": "object"}))));
}

/// `retry` holds any of its six fields, each of the form that document §2 gives it, and
/// `timeout_seconds` is a whole number of seconds of 1 or more, each count at most the most that
/// 32 bits hold, as the format's, and `first_seconds` and `factor` at most 9,007,199,254,740,991
/// (types §2.6).
///
/// Scenario: in turn, `retry` holds a field `x`; `attempts` is -1, 0, 1.5, 4,294,967,296,
/// 4,294,967,297, 2^64 or `1e30`, the last two past 64 bits;
/// `first_seconds` is -1, 9,007,199,254,740,992, 2^64 or `1e30`; `factor` is 0.5 or one of the
/// same three; `hold_seconds` is 59, 2,592,001 or 60.5; `exhausted`
/// is `stop`; `non_retryable_error_types` is a text, or a list that holds a number; and
/// `timeout_seconds` is 0, 1.5 or 4,294,967,296. In a lock file that is taken, `retry` holds all
/// six fields at their bounds, and `timeout_seconds` is 1; then `first_seconds` and `factor` are
/// each 9,007,199,254,740,991, written whole and with a zero fraction.
///
/// Expected behavior:
/// - each is refused with one finding, at the field: `attempts` past 64 bits as outside its
///   bounds, since a number of no fraction is an integer however large (types §2.6);
/// - the six fields at their bounds, an error type among `non_retryable_error_types`, and
///   `first_seconds` and `factor` at their most, are taken.
#[test]
fn retry_and_timeout_seconds_hold_their_forms() {
    let (out, form) = (Rule::OutOfBounds, Rule::WrongForm);
    let at = "/kinds/0/retry";
    let message = "The field \"retry\" takes no field \"x\".";
    assert_eq!(
        refused_with(&format!("{at}/x"), Some(json!(1))),
        [found(&format!("{at}/x"), Rule::FieldNotTaken, message)]
    );
    let (count, hold) = (
        "a whole number from 1 to 4,294,967,295",
        "a whole number of seconds from 60 to 2,592,000",
    );
    let (first, factor) = (
        "a number from 0 to 9,007,199,254,740,991",
        "a number from 1 to 9,007,199,254,740,991",
    );
    let wrong = [
        ("attempts", json!(0), out, count),
        ("attempts", json!(1.5), form, count),
        ("attempts", json!(-1), out, count),
        ("attempts", json!(4_294_967_296_u64), out, count),
        ("attempts", json!(4_294_967_297_u64), out, count),
        ("attempts", json!(18_446_744_073_709_551_616.0), out, count),
        ("attempts", json!(1e30), out, count),
        ("first_seconds", json!(-1), out, first),
        (
            "first_seconds",
            json!(9_007_199_254_740_992_u64),
            out,
            first,
        ),
        (
            "first_seconds",
            json!(18_446_744_073_709_551_616.0),
            out,
            first,
        ),
        ("first_seconds", json!(1e30), out, first),
        ("factor", json!(0.5), out, factor),
        ("factor", json!(9_007_199_254_740_992_u64), out, factor),
        ("factor", json!(18_446_744_073_709_551_616.0), out, factor),
        ("factor", json!(1e30), out, factor),
        ("hold_seconds", json!(59), out, hold),
        ("hold_seconds", json!(2_592_001), out, hold),
        ("hold_seconds", json!(60.5), form, hold),
    ];
    for (field, value, rule, form) in wrong {
        let at = format!("{at}/{field}");
        let message = format!("\"{field}\" is {form}, and this value is not one.");
        assert_eq!(
            refused_with(&at, Some(value.clone())),
            [found(&at, rule, &message)],
            "{field} {value}"
        );
    }
    let message = "\"exhausted\" is one of fail, hold, and this value is none of them.";
    let exhausted = refused_with(&format!("{at}/exhausted"), Some(json!("stop")));
    assert_eq!(
        exhausted,
        [found(&format!("{at}/exhausted"), Rule::NotOneOf, message)]
    );
    let types = format!("{at}/non_retryable_error_types");
    let message = "This field holds a list, and this value is not one.";
    assert_eq!(
        refused_with(&types, Some(json!("shop.busy"))),
        [found(&types, form, message)]
    );
    let message = "This field holds text, and this value is not text.";
    let number = refused_with(&types, Some(json!(["shop.busy", 7])));
    assert_eq!(number, [found(&format!("{types}/1"), form, message)]);
    let timeout = "/kinds/0/timeout_seconds";
    let message = "\"timeout_seconds\" is a whole number of seconds from 1 to 4,294,967,295, and \
                   this value is not one.";
    for (value, rule) in [
        (json!(0), out),
        (json!(1.5), form),
        (json!(4_294_967_296_u64), out),
    ] {
        assert_eq!(
            refused_with(timeout, Some(value)),
            [found(timeout, rule, message)]
        );
    }
    let bounds = json!({
        "attempts": 1,
        "first_seconds": 0,
        "factor": 1,
        "non_retryable_error_types": ["shop.busy"],
        "exhausted": "hold",
        "hold_seconds": 2_592_000
    });
    assert!(taken_with(at, Some(bounds)));
    assert!(taken_with("/kinds/0/retry/hold_seconds", Some(json!(60))));
    assert!(taken_with(timeout, Some(json!(1))));
    for most in [
        json!(9_007_199_254_740_991_u64),
        json!(9_007_199_254_740_991.0),
    ] {
        let mosts = json!({"first_seconds": most, "factor": most});
        assert!(taken_with(at, Some(mosts)), "{most}");
    }
}

/// `connection` is `required` or `optional` (providers §3).
///
/// Scenario: the effect's `connection` is `always`; and, in a lock file that is taken,
/// `optional`, and `required`.
///
/// Expected behavior:
/// - one finding at the field, which lists the two;
/// - the two are taken.
#[test]
fn connection_is_required_or_optional() {
    let at = "/kinds/0/connection";
    let message = "\"connection\" is one of required, optional, and this value is none of them.";
    assert_eq!(
        refused_with(at, Some(json!("always"))),
        [found(at, Rule::NotOneOf, message)]
    );
    for value in ["optional", "required"] {
        assert!(taken_with(at, Some(json!(value))), "{value}");
    }
}

/// An example holds a configuration of literals alone, a port by its name, and what the port
/// gave, and no other field.
///
/// Scenario: `examples` is an object; the example holds a field `x`; its `with` is a list, or
/// holds an expression two levels down, in a list, or an object whose `$expr` is a number, or
/// three expressions, one in an object and two in a list; its port is `no port`; its `with`, its
/// port and its `output` are each left out; and its `with` holds an object with no key `$expr`
/// at `note`, which takes text.
///
/// Expected behavior:
/// - each is refused with its one finding, at the value, or at the example where a field is
///   left out; the object whose `$expr` is a number, with what an expression is;
/// - each of the three expressions is found;
/// - the object with no key `$expr` is a literal, so it is held to `config`, which finds only
///   that it is not text.
#[test]
fn an_example_holds_literals_a_port_by_its_name_and_what_the_port_gave() {
    let expression_not_taken =
        |at: &str, message: &str| found(at, Rule::ExpressionNotTaken, message);
    let message = "This field holds a list, and this value is not one.";
    let examples = refused_with("/kinds/0/examples", Some(json!({})));
    assert_eq!(
        examples,
        [found("/kinds/0/examples", Rule::WrongForm, message)]
    );
    let at = "/kinds/0/examples/0";
    let message = "An example takes no field \"x\".";
    assert_eq!(
        refused_with(&format!("{at}/x"), Some(json!(1))),
        [found(&format!("{at}/x"), Rule::FieldNotTaken, message)]
    );
    let with = format!("{at}/with");
    let message = "An example's \"with\" is an object, and this value is not one.";
    assert_eq!(
        refused_with(&with, Some(json!([]))),
        [found(&with, Rule::WrongForm, message)]
    );
    let message = "An example's configuration holds literals alone, and this object is written as \
                   an expression is.";
    let expression = json!({"order_id": [{"$expr": "input.order_id"}], "cents": 500});
    let refused = refused_with(&with, Some(expression));
    assert_eq!(
        refused,
        [expression_not_taken(&format!("{with}/order_id/0"), message)]
    );
    let three = json!({
        "order_id": {"a": {"$expr": "input.a"}},
        "cents": [{"$expr": "input.b"}, {"$expr": "input.c"}]
    });
    let expected = [
        expression_not_taken(&format!("{with}/order_id/a"), message),
        expression_not_taken(&format!("{with}/cents/0"), message),
        expression_not_taken(&format!("{with}/cents/1"), message),
    ];
    assert_eq!(refused_with(&with, Some(three)), expected);
    let message = "An expression is an object with the one key \"$expr\", whose value is text, \
                   and this object, which holds \"$expr\", is not one.";
    let object = json!({"order_id": {"$expr": 5}, "cents": 500});
    let refused = refused_with(&with, Some(object));
    assert_eq!(
        refused,
        [found(&format!("{with}/order_id"), Rule::WrongForm, message)]
    );
    let message = "This is not a name, which is one or more of letters, digits, `_` and `-`.";
    let port = refused_with(&format!("{at}/port"), Some(json!("no port")));
    assert_eq!(
        port,
        [found(&format!("{at}/port"), Rule::NotAName, message)]
    );
    for field in ["with", "port", "output"] {
        let message = format!("An example states \"{field}\", and this one does not.");
        let refused = refused_with(&format!("{at}/{field}"), None);
        assert_eq!(
            refused,
            [found(at, Rule::FieldNotStated, &message)],
            "{field}"
        );
    }
    let object = json!({"order_id": "o1", "cents": 500, "note": {"expr": "input"}});
    let message = "The kind's \"config\" takes text here, and this value is an object.";
    let refused = refused_with(&with, Some(object));
    assert_eq!(
        refused,
        [found(&format!("{with}/note"), Rule::DoesNotPass, message)]
    );
}
