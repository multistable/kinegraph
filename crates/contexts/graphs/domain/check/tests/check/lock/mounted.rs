// SPDX-License-Identifier: Apache-2.0
//! The manifest of a mounted process, a process that names a `runner` (manifest §1, §3, §4, §7):
//! its fields and their forms, none of a process that takes turns; its ports, what each leaves to
//! a node, and which of them close; its messages; and its examples, each held to its own port. What
//! its ports may be named beside one another is in `mounted/port_names.rs`.

mod port_names;

use graphs::{KindName, KindVersion, Rule};
use serde_json::{Value, json};

use super::{checked, pack, refused};
use crate::document::{Found, changed, found};

/// Returns the lock file of the mounted process, with `value` at `at` in its manifest, or with
/// nothing there where `value` is none.
fn with(at: &str, value: Option<Value>) -> Value {
    json!({"lock": 1, "kinds": [changed(pack(), at, value)]})
}

/// Returns a finding at `at` in the manifest, of `rule` with `message`.
fn at(at: &str, rule: Rule, message: &str) -> Found {
    found(&format!("/kinds/0{at}"), rule, message)
}

/// Asserts that the manifest with each of `cases`'s values at its place is refused with the one
/// finding beside it, at that place.
fn each_is_refused_where_it_stands(cases: &[(&str, Value, Rule, &str)]) {
    for (place, value, rule, message) in cases {
        let refused = refused(&with(place, Some(value.clone())));
        assert_eq!(refused, [at(place, *rule, message)], "{place}: {value}");
    }
}

/// The manifest of a mounted process that states every part that it may is taken whole.
///
/// Scenario: a lock file holds the manifest of `shop.pack@1`: a configuration, two ports that
/// close and one that does not, a message, a runner, a failure with details, `timeout_seconds`
/// and two examples. Then `closes` of `boxed` is false, its `cap` is 1, 4,294,967,295 and left
/// out; the messages are none; and `connection` is `optional`.
///
/// Expected behavior:
/// - each is taken;
/// - the first gives its manifest by its kind and version, with its two examples, in the order
///   written.
#[test]
fn a_mounted_process_s_manifest_is_taken_whole() {
    let lock_file = checked(&json!({"lock": 1, "kinds": [pack()]})).unwrap();
    let kind = KindName("shop.pack".to_owned());
    let manifest = lock_file.manifest(&kind, &KindVersion("1".to_owned()));
    let examples = manifest.unwrap().examples();
    let ports: Vec<&str> = (examples.iter())
        .map(|example| example.port.0.as_str())
        .collect();
    assert_eq!(ports, ["packed", "boxed"]);
    for (place, value) in [
        ("/ports/boxed/closes", Some(json!(false))),
        ("/ports/boxed/cap", Some(json!(1))),
        ("/ports/boxed/cap", Some(json!(4_294_967_295_u32))),
        ("/ports/boxed/cap", None),
        ("/messages", Some(json!({}))),
        ("/connection", Some(json!("optional"))),
    ] {
        assert!(checked(&with(place, value)).is_ok(), "{place}");
    }
}

/// The manifest of a mounted process takes its fields and no other, each of its form, and states
/// the required ones, `timeout_seconds` among them; its `runner` is one of the names that manifest
/// §1 gives.
///
/// Scenario: the manifest holds a field `x`; its `manifest` is 2; its description is a number; its
/// `runner` is `local`, a number and null; its `timeout_seconds` is 0; its `connection` is `always`;
/// its `config` is an object's that is not exact; its failure is of another namespace; and its
/// `manifest`, description, `config`, `ports` and `timeout_seconds` are each left out.
///
/// Expected behavior:
/// - each is refused with its one finding, at the field, in the sentence of an effect's where the
///   fault is the same, or at the manifest where a field is left out.
#[test]
fn a_mounted_process_s_manifest_takes_its_fields_and_states_the_required_ones() {
    let runner = "\"runner\" is one of temporal, and this value is none of them.";
    each_is_refused_where_it_stands(&[
        (
            "/x",
            json!(1),
            Rule::FieldNotTaken,
            "The manifest of a mounted process takes no field \"x\".",
        ),
        (
            "/manifest",
            json!(2),
            Rule::WrongFormatVersion,
            "This format is at version 1, and the manifest states another.",
        ),
        (
            "/description",
            json!(7),
            Rule::WrongForm,
            "This field holds text, and this value is not text.",
        ),
        ("/runner", json!("local"), Rule::NotOneOf, runner),
        ("/runner", json!(1), Rule::NotOneOf, runner),
        ("/runner", json!(null), Rule::NotOneOf, runner),
        (
            "/timeout_seconds",
            json!(0),
            Rule::OutOfBounds,
            "\"timeout_seconds\" is a whole number of seconds from 1 to 4,294,967,295, and this \
             value is not one.",
        ),
        (
            "/connection",
            json!("always"),
            Rule::NotOneOf,
            "\"connection\" is one of required, optional, and this value is none of them.",
        ),
        (
            "/failures/billing.busy",
            json!({"description": "Closed."}),
            Rule::ErrorTypeNotOwn,
            "A kind's own error type opens with its namespace, \"shop\", and this one does not.",
        ),
    ]);
    let exact = "\"config\" is the schema of an exact object, which says \"type\": \"object\" and \
                 \"additionalProperties\": false, with no \"patternProperties\", and this schema \
                 does not.";
    let open = with("/config/additionalProperties", None);
    assert_eq!(refused(&open), [at("/config", Rule::SchemaNotTaken, exact)]);
    for field in [
        "manifest",
        "description",
        "config",
        "ports",
        "timeout_seconds",
    ] {
        let message =
            format!("The manifest of a mounted process states \"{field}\", and this one does not.");
        let refused = refused(&with(&format!("/{field}"), None));
        assert_eq!(refused, [at("", Rule::FieldNotStated, &message)], "{field}");
    }
}

/// A mounted process holds no `state`, no `node_kinds` and no `retry`, and its `node_ports` are not
/// checked: nothing inside any of them is read.
///
/// Scenario: the manifest holds each of the four, in turn, a list, which is of the form of none.
///
/// Expected behavior:
/// - one finding each, at the field: which process holds it, that work that is mounted is tried
///   once, or that this build does not check it.
#[test]
fn a_mounted_process_holds_none_of_the_fields_of_one_that_takes_turns() {
    each_is_refused_where_it_stands(&[
        (
            "/state",
            json!([]),
            Rule::FieldNotTaken,
            "A mounted process holds no \"state\", which only a process that takes turns holds.",
        ),
        (
            "/node_kinds",
            json!([]),
            Rule::FieldNotTaken,
            "A mounted process holds no \"node_kinds\", which only a process that takes turns holds.",
        ),
        (
            "/retry",
            json!([]),
            Rule::FieldNotTaken,
            "A mounted process holds no \"retry\", since its work is tried once.",
        ),
        (
            "/node_ports",
            json!([]),
            Rule::NotChecked,
            "This build does not check \"node_ports\".",
        ),
    ]);
}

/// A mounted process states its ports by name, none of them `error` or `failed`, each with its
/// schema; whether a port closes is a boolean, and one that does not may state a `cap`.
///
/// Scenario: a port is named `error`, `failed` or `no port`; a fourth port is a list, or leaves out
/// its schema; `boxed`, which an example names, is a list, holds a field `x`, says `closes: "no"`,
/// or has a `cap` of 0, 1.5 or 4,294,967,296; and `packed`, which closes, has a `cap` of 1.
///
/// Expected behavior:
/// - each is refused with its one finding, at the port or at its field.
#[test]
fn a_mounted_process_states_each_port_by_its_name_and_of_its_form() {
    let schema = json!({"schema": {"type": "object"}});
    let reserved = |name| {
        format!(
            "This port is named \"{name}\", and no port of a manifest is named \"error\" or \
             \"failed\", the case of letters ignored."
        )
    };
    let cap = "\"cap\" is a whole number from 1 to 4,294,967,295, and this value is not one.";
    each_is_refused_where_it_stands(&[
        (
            "/ports/error",
            schema.clone(),
            Rule::PortReserved,
            &reserved("error"),
        ),
        (
            "/ports/failed",
            schema.clone(),
            Rule::PortReserved,
            &reserved("failed"),
        ),
        (
            "/ports/no port",
            schema.clone(),
            Rule::NotAName,
            "This is not a name, which is 1 to 63 of letters, digits, `_` and `-`.",
        ),
        (
            "/ports/spare",
            json!([]),
            Rule::WrongForm,
            "A port of a process is an object, and this value is not one.",
        ),
        (
            "/ports/spare",
            json!({"closes": true}),
            Rule::FieldNotStated,
            "A port of a process states \"schema\", and this one does not.",
        ),
        (
            "/ports/boxed",
            json!([]),
            Rule::WrongForm,
            "A port of a process is an object, and this value is not one.",
        ),
        (
            "/ports/boxed/x",
            json!(1),
            Rule::FieldNotTaken,
            "A port of a process takes no field \"x\".",
        ),
        (
            "/ports/boxed/closes",
            json!("no"),
            Rule::WrongForm,
            "\"closes\" is true or false, and this value is neither.",
        ),
        ("/ports/boxed/cap", json!(0), Rule::OutOfBounds, cap),
        ("/ports/boxed/cap", json!(1.5), Rule::WrongForm, cap),
        (
            "/ports/boxed/cap",
            json!(4_294_967_296_u64),
            Rule::OutOfBounds,
            cap,
        ),
        (
            "/ports/packed/cap",
            json!(1),
            Rule::FieldNotTaken,
            "A port that closes takes no \"cap\", since it emits once.",
        ),
    ]);
}

/// A mounted process states at least one port that closes, which is asked where every port says
/// whether it closes.
///
/// Scenario: the manifest, of no example, has a list for its ports; none; `boxed` alone, which
/// does not close; `boxed` beside a port that says `closes: 1`, and beside one that is a list; and
/// a port that closes and is named `failed`, alone.
///
/// Expected behavior:
/// - one finding, at the ports, that they are no object, and one that none closes, of none and of
///   `boxed` alone;
/// - of each of the last three, one alone: at its `closes`, which is of no form; at the port that
///   is no object; and at the port whose name no port of a manifest has.
#[test]
fn a_mounted_process_states_at_least_one_port_that_closes() {
    let schema = json!({"schema": {"type": "object"}});
    let unnamed = changed(pack(), "/examples", None);
    let of = |ports: Value| {
        let manifest = changed(unnamed.clone(), "/ports", Some(ports));
        refused(&json!({"lock": 1, "kinds": [manifest]}))
    };
    let object =
        "A process's \"ports\" is an object of its ports by name, and this value is not one.";
    assert_eq!(of(json!([])), [at("/ports", Rule::WrongForm, object)]);
    let none = "A process states at least one port that closes, and none of these ports does.";
    for ports in [json!({}), json!({"boxed": schema})] {
        assert_eq!(of(ports), [at("/ports", Rule::FieldNotStated, none)]);
    }
    let closing = |closes: Value| json!({"closes": closes, "schema": {"type": "object"}});
    let neither = "\"closes\" is true or false, and this value is neither.";
    let no_object = "A port of a process is an object, and this value is not one.";
    let reserved = "This port is named \"failed\", and no port of a manifest is named \"error\" or \
                    \"failed\", the case of letters ignored.";
    for (ports, place, rule, message) in [
        (
            json!({"boxed": schema, "spare": closing(json!(1))}),
            "/ports/spare/closes",
            Rule::WrongForm,
            neither,
        ),
        (
            json!({"boxed": schema, "spare": []}),
            "/ports/spare",
            Rule::WrongForm,
            no_object,
        ),
        (
            json!({"failed": closing(json!(true))}),
            "/ports/failed",
            Rule::PortReserved,
            reserved,
        ),
    ] {
        assert_eq!(of(ports), [at(place, rule, message)]);
    }
}

/// A position that any port's schema leaves to the node holds `x-stated-by` alone, which names a
/// field of `config` that is an object and takes no expression; and each port's schema is read by
/// the validator, by its own name, whose `$schema` is the one text of 2020-12 where that port leaves
/// a position to the node.
///
/// Scenario: at `reason`, a position of the second port that closes, `x-stated-by` is a number, names
/// `nothing`, which `config` does not declare, or names `order_id`, a text that takes an expression;
/// or `type` stands beside it. That port's schema names Draft 7; `boxed`'s, which leaves the node no
/// position, names Draft 7; `boxed`'s `type` is 5; and `abandoned` names the field that `packed` names.
///
/// Expected behavior:
/// - each fault has its finding, in the words of an effect's, at the port that holds it;
/// - the schema that is not read is named by its port;
/// - Draft 7 in `boxed`, and the field that two ports name, are taken.
#[test]
fn each_port_s_schema_is_read_and_may_leave_positions_to_the_node() {
    let reason = "/ports/abandoned/schema/properties/reason";
    let stated_by = format!("{reason}/x-stated-by");
    let beside = format!("{reason}/type");
    each_is_refused_where_it_stands(&[
        (
            &stated_by,
            json!(1),
            Rule::WrongForm,
            "\"x-stated-by\" names a field of \"config\", and this value is no text.",
        ),
        (
            &stated_by,
            json!("nothing"),
            Rule::UnknownReference,
            "\"x-stated-by\" names a field that \"config\" declares, and it declares no \"nothing\".",
        ),
        (
            &beside,
            json!("string"),
            Rule::FieldNotTaken,
            "A position that \"x-stated-by\" leaves to the node holds that keyword and no other, and \
             \"type\" stands beside it.",
        ),
        (
            "/ports/abandoned/schema/$schema",
            json!("http://json-schema.org/draft-07/schema#"),
            Rule::NotChecked,
            "This build does not check a port's schema that leaves a position to the node and whose \
             \"$schema\" is not \"https://json-schema.org/draft/2020-12/schema\", by which the node's \
             schema is read.",
        ),
        (
            "/ports/boxed/schema/type",
            json!(5),
            Rule::SchemaUnread,
            "The schema of \"boxed\" is a schema of its draft, and the draft's own schema refuses it \
             here.",
        ),
    ]);
    let text = "\"x-stated-by\" names a field that holds an object, and \"order_id\" does not.";
    let taking =
        "\"x-stated-by\" names a field that takes no expression, and \"order_id\" takes one.";
    assert_eq!(
        refused(&with(&stated_by, Some(json!("order_id")))),
        [
            at(&stated_by, Rule::SchemaNotTaken, text),
            at(&stated_by, Rule::SchemaNotTaken, taking)
        ]
    );
    let seven = json!("http://json-schema.org/draft-07/schema#");
    assert!(checked(&with("/ports/boxed/schema/$schema", Some(seven))).is_ok());
    assert!(checked(&with(&stated_by, Some(json!("parcel_schema")))).is_ok());
}

/// A mounted process gives each of its messages a name, written as a node's id is, and a schema,
/// which the validator reads.
///
/// Scenario: the messages are a list; one is named `pick up`, one the empty text, and one with 64
/// letters, each with a schema; the schema of `hurry` is a text; and its `type` is 5. Then a message
/// is named with 63 letters.
///
/// Expected behavior:
/// - each of the six is refused with its one finding: at the messages, at each message whose name is
///   none, at `hurry`, and at the keyword, in the sentence that names the message;
/// - the one of 63 letters is taken.
#[test]
fn each_message_of_a_mounted_process_has_a_name_and_a_schema_that_is_read() {
    let no_name = "This is not a name, which is 1 to 63 of letters, digits, `_` and `-`.";
    let schema = json!({"type": "object"});
    let long = |letters: usize| format!("/messages/{}", "m".repeat(letters));
    each_is_refused_where_it_stands(&[
        (
            "/messages",
            json!([]),
            Rule::WrongForm,
            "\"messages\" is an object of messages by their names, and this value is not one.",
        ),
        ("/messages/pick up", schema.clone(), Rule::NotAName, no_name),
        ("/messages/", schema.clone(), Rule::NotAName, no_name),
        (&long(64), schema.clone(), Rule::NotAName, no_name),
        (
            "/messages/hurry",
            json!("by"),
            Rule::WrongForm,
            "This field holds a schema, which is an object, and this value is not one.",
        ),
        (
            "/messages/hurry/type",
            json!(5),
            Rule::SchemaUnread,
            "The schema of the message \"hurry\" is a schema of its draft, and the draft's own schema \
             refuses it here.",
        ),
    ]);
    assert!(checked(&with(&long(63), Some(schema))).is_ok());
}

/// Each example of a mounted process names a port that the manifest states, and its output is held
/// to that port's schema, with what the example's own `with` states put in.
///
/// Scenario: the first example names `lost`, which the manifest does not state, and `failed`, which
/// the shape gives; the first gives on `packed` a number, where its `with` states a text; and the second gives
/// on `boxed` an output that `packed` takes and `boxed` does not.
///
/// Expected behavior:
/// - each fault has its one finding: at the example's port, or at the place in the output that does
///   not fit, which names the port.
#[test]
fn each_example_of_a_mounted_process_is_held_to_its_own_port() {
    let unstated = |name: &str| {
        format!("An example names a port of the kind's, and the kind states no \"{name}\".")
    };
    each_is_refused_where_it_stands(&[
        (
            "/examples/0/port",
            json!("lost"),
            Rule::UnknownReference,
            &unstated("lost"),
        ),
        (
            "/examples/0/port",
            json!("failed"),
            Rule::UnknownReference,
            &unstated("failed"),
        ),
        (
            "/examples/0/output/parcel",
            json!(7),
            Rule::DoesNotPass,
            "The schema of \"packed\" takes text here, and this value is a number.",
        ),
        (
            "/examples/1/output",
            json!({"parcel": "p1"}),
            Rule::DoesNotPass,
            "This object does not hold \"box\", and the schema of \"boxed\" takes this key, which is \
             required here.",
        ),
    ]);
}

/// Where `node_ports` leaves ports to a node, an example may name one that its own `with` states,
/// so none is refused for the port that it names; one on a port of the manifest's is held to that
/// port's schema.
///
/// Scenario: `node_ports` names `outcomes`, a list in `config`, and the second example states
/// `restock` there and is on it; and then is on `boxed`, with an output that `boxed` does not take.
///
/// Expected behavior:
/// - `node_ports` is refused as not checked, alone, and then beside the output.
#[test]
fn no_example_is_refused_for_its_port_beside_node_ports() {
    let node_ports = json!({"stated_by": "outcomes", "schema": {"type": "object"}});
    let named =
        json!({"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"]});
    let outcomes = json!({"type": "array", "items": named});
    let manifest = changed(pack(), "/node_ports", Some(node_ports));
    let manifest = changed(manifest, "/config/properties/outcomes", Some(outcomes));
    let of = |port: &str| {
        let with = json!({"order_id": "o3", "outcomes": [{"name": "restock"}]});
        let example = json!({"with": with, "port": port, "output": {}});
        let manifest = changed(manifest.clone(), "/examples/1", Some(example));
        refused(&json!({"lock": 1, "kinds": [manifest]}))
    };
    let says = "This build does not check \"node_ports\".";
    let not_checked = at("/node_ports", Rule::NotChecked, says);
    assert_eq!(of("restock"), std::slice::from_ref(&not_checked));
    let says = "This object does not hold \"box\", and the schema of \"boxed\" takes this key, which is \
                required here.";
    let output = at("/examples/1/output", Rule::DoesNotPass, says);
    assert_eq!(of("boxed"), [output, not_checked]);
}
