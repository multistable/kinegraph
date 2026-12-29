// SPDX-License-Identifier: Apache-2.0
//! An effect's examples, held to its manifest: `with` to `config`, `port` to the kind's own
//! ports, and `output` to the schema of its port, where each position that `x-stated-by` leaves
//! to a node takes what the example's own `with` states there (manifest §4, §7, 10).

use graphs::{Example, KindName, KindVersion, Literal, Name, Object, Rule};
use serde_json::{Value, json};

use super::{checked, lock_file, refund, refused, refused_with};
use crate::document::{changed, found};

/// The place of the page's example.
const EXAMPLE: &str = "/kinds/0/examples/0";

/// Returns the lock file whose effect's port `main` emits an object whose `data` is stated by
/// the field `data_schema` of its configuration, an object, and whose one example's `with`
/// states `data_schema` where `stated` is some, and whose `output` is `output`.
fn stated_by(stated: Option<Value>, output: &Value) -> Value {
    let mut effect = refund();
    let field = json!({"type": "object"});
    effect = changed(effect, "/config/properties/data_schema", Some(field));
    let schema = json!({"type": "object", "properties": {"data": {"x-stated-by": "data_schema"}}});
    effect = changed(effect, "/ports/main/schema", Some(schema));
    if stated.is_some() {
        effect = changed(effect, "/examples/0/with/data_schema", stated);
    }
    effect = changed(effect, "/examples/0/output", Some(output.clone()));
    json!({"lock": 1, "kinds": [effect]})
}

/// The check gives the examples that it held, through the manifest that holds them, as the
/// formats state an example, in the order that the manifest writes them.
///
/// Scenario: an effect whose `data` is stated by `data_schema` holds the page's example, with a
/// schema of text whose `examples` hold null, a boolean and a number, and a second example
/// after it.
///
/// Expected behavior:
/// - the lock file is taken, and the effect's manifest gives both examples, the first first,
///   each its configuration of literals, its port by name and its output as written.
#[test]
fn a_manifest_gives_the_examples_that_the_check_held_in_their_order() {
    let stated = json!({"type": "string", "examples": [null, true, 1.5]});
    let lock_file = stated_by(Some(stated), &json!({"data": "d1"}));
    let second = json!({"with": {"order_id": "o2", "cents": 7}, "port": "main", "output": {}});
    let lock_file = changed(lock_file, "/kinds/0/examples/1", Some(second));
    let lock_file = checked(&lock_file).unwrap();
    let kind = KindName("shop.refund".to_owned());
    let manifest = lock_file.manifest(&kind, &KindVersion("1".to_owned()));
    let literals = [
        Literal::Null,
        Literal::Boolean(true),
        Literal::Number(serde_json::Number::from_f64(1.5).unwrap()),
    ];
    let object = |pairs: Vec<(&str, Literal)>| {
        let pairs = pairs
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value));
        Object(pairs.collect())
    };
    let schema = object(vec![
        ("type", Literal::Text("string".to_owned())),
        ("examples", Literal::List(literals.to_vec())),
    ]);
    let first = Example {
        with: object(vec![
            ("order_id", Literal::Text("o1".to_owned())),
            ("cents", Literal::Number(500.into())),
            ("data_schema", Literal::Object(schema)),
        ]),
        port: Name("main".to_owned()),
        output: json!({"data": "d1"}),
    };
    let second = Example {
        with: object(vec![
            ("order_id", Literal::Text("o2".to_owned())),
            ("cents", Literal::Number(7.into())),
        ]),
        port: Name("main".to_owned()),
        output: json!({}),
    };
    assert_eq!(manifest.unwrap().examples(), [first, second]);
}

/// An example's `with` is held to the kind's `config`, by the validator that read it, and its
/// `output` to the schema of `main`, each sentence naming the schema that it holds to; where
/// `config` is refused, its own findings stand alone.
///
/// Scenario: the page's example's `cents` is 0, which `minimum` refuses; its `with` leaves out
/// `order_id`, and holds a key `x`; its `output` leaves out `refund_id`, or holds a number
/// there; its `cents` is 0 and its `output` an empty object at once; and its `cents` is text
/// where `config` leaves out `additionalProperties`.
///
/// Expected behavior:
/// - each is refused, at the value that does not fit, or at the object that does not hold a
///   key, with what the kind's `config` or the schema of `main`
///   takes there;
/// - where both are wrong, `with` is found and `output` too;
/// - where `config` is refused, its one finding stands alone.
#[test]
fn an_example_is_held_to_config_and_to_the_schema_of_its_port() {
    let with = format!("{EXAMPLE}/with");
    let output = format!("{EXAMPLE}/output");
    let minimum =
        "The kind's \"config\" takes a number of at least 1 here, and this value is a number.";
    let findings = refused_with(&format!("{with}/cents"), Some(json!(0)));
    assert_eq!(
        findings,
        [found(&format!("{with}/cents"), Rule::DoesNotPass, minimum)]
    );
    let missing = "This object does not hold \"order_id\", and the kind's \"config\" takes this \
                   key, which is required here.";
    let extra = "The kind's \"config\" takes no key of this name here, and this value is a number.";
    let findings = refused_with(&with, Some(json!({"cents": 500, "x": 1})));
    let expected = [
        found(&with, Rule::DoesNotPass, missing),
        found(&format!("{with}/x"), Rule::DoesNotPass, extra),
    ];
    assert_eq!(findings, expected);
    let unheld = "This object does not hold \"refund_id\", and the schema of \"main\" takes this \
                  key, which is required here.";
    let findings = refused_with(&output, Some(json!({})));
    assert_eq!(findings, [found(&output, Rule::DoesNotPass, unheld)]);
    let number = "The schema of \"main\" takes text here, and this value is a number.";
    let findings = refused_with(&format!("{output}/refund_id"), Some(json!(5)));
    assert_eq!(
        findings,
        [found(
            &format!("{output}/refund_id"),
            Rule::DoesNotPass,
            number
        )]
    );
    let both = changed(lock_file(), &format!("{with}/cents"), Some(json!(0)));
    let both = changed(both, &output, Some(json!({})));
    let expected = [
        found(&format!("{with}/cents"), Rule::DoesNotPass, minimum),
        found(&output, Rule::DoesNotPass, unheld),
    ];
    assert_eq!(refused(&both), expected);
    let open = changed(lock_file(), "/kinds/0/config/additionalProperties", None);
    let open = changed(open, &format!("{with}/cents"), Some(json!("five")));
    let message = "\"config\" is the schema of an exact object, which says \"type\": \"object\" \
                   and \"additionalProperties\": false, with no \"patternProperties\", and this \
                   schema does not.";
    assert_eq!(
        refused(&open),
        [found("/kinds/0/config", Rule::SchemaNotTaken, message)]
    );
}

/// An example names one of the kind's own ports, and an effect's one port is `main`; where it
/// names another, its `output` is held to no schema; and its findings come in the order that
/// the file writes them.
///
/// Scenario: the page's example names the port `other`, with an `output` that `main` would
/// refuse; then `other` beside a `with` whose `cents` is 0.
///
/// Expected behavior:
/// - the port is refused, and nothing is found of `output`;
/// - `with` is found, and then the port, as the example writes them.
#[test]
fn an_example_names_a_port_that_the_kind_states() {
    let port = format!("{EXAMPLE}/port");
    let message = "An example names a port of the kind's, and the kind states no \"other\".";
    let other = changed(lock_file(), &port, Some(json!("other")));
    let other = changed(other, &format!("{EXAMPLE}/output"), Some(json!(5)));
    assert_eq!(
        refused(&other),
        [found(&port, Rule::UnknownReference, message)]
    );
    let other = changed(other, &format!("{EXAMPLE}/with/cents"), Some(json!(0)));
    let minimum =
        "The kind's \"config\" takes a number of at least 1 here, and this value is a number.";
    let expected = [
        found(&format!("{EXAMPLE}/with/cents"), Rule::DoesNotPass, minimum),
        found(&port, Rule::UnknownReference, message),
    ];
    assert_eq!(refused(&other), expected);
}

/// A position of `main`'s schema that `x-stated-by` leaves to a node takes, in an example's
/// `output`, the schema that the example's own `with` states there, judged as a node's is; and
/// anything where it states none, or one that is refused.
///
/// Scenario: an effect whose `data` is stated by `data_schema`, and an example whose `output`
/// holds the number 5 at `data`, where its `with` states a schema of text there; states none;
/// states one that holds `$ref`; states the number 5, which is no schema; and states a `type`
/// of 5, which the validator does not read; then an `output` that is the number 5, where `with`
/// states that `type`.
///
/// Expected behavior:
/// - the number is refused where the stated schema takes text, at the number;
/// - taken where none is stated;
/// - the `$ref` is refused as a node's is, and alone;
/// - the number that is no schema is refused by `config`, and alone;
/// - the `type` of 5 is refused as a node's is, and alone;
/// - the `output` that is no object is refused by the schema of `main` too, which is held but
///   for the position that the refused schema would have stated.
#[test]
fn a_position_left_to_a_node_takes_what_the_example_s_with_states() {
    let output = json!({"data": 5});
    let text = stated_by(Some(json!({"type": "string"})), &output);
    let message = "The schema of \"main\" takes text here, and this value is a number.";
    let at = format!("{EXAMPLE}/output/data");
    assert_eq!(refused(&text), [found(&at, Rule::DoesNotPass, message)]);
    assert!(checked(&stated_by(None, &output)).is_ok());
    let referred = stated_by(Some(json!({"$ref": "#"})), &output);
    let message = "This build does not check \"$ref\" in a schema that a node states for a \
                   position of a port, since it would be resolved against the port's whole \
                   schema.";
    let at = format!("{EXAMPLE}/with/data_schema/$ref");
    assert_eq!(refused(&referred), [found(&at, Rule::NotChecked, message)]);
    let number = stated_by(Some(json!(5)), &output);
    let message = "The kind's \"config\" takes an object here, and this value is a number.";
    let at = format!("{EXAMPLE}/with/data_schema");
    assert_eq!(refused(&number), [found(&at, Rule::DoesNotPass, message)]);
    let unread = "The stated schema is a schema of its draft, and the draft's own schema refuses \
                  it here.";
    let type_at = format!("{EXAMPLE}/with/data_schema/type");
    let five = stated_by(Some(json!({"type": 5})), &output);
    assert_eq!(
        refused(&five),
        [found(&type_at, Rule::SchemaUnread, unread)]
    );
    let five = stated_by(Some(json!({"type": 5})), &json!(5));
    let message = "The schema of \"main\" takes an object here, and this value is a number.";
    let at = format!("{EXAMPLE}/output");
    assert_eq!(
        refused(&five),
        [
            found(&type_at, Rule::SchemaUnread, unread),
            found(&at, Rule::DoesNotPass, message)
        ]
    );
}

/// An example's port is a name in a document, which holds 63 characters at most: one past them
/// is no name, where one at them is a name that the kind does not state.
///
/// Scenario: the page's example names a port of 63 letters, and one of 64.
///
/// Expected behavior:
/// - the first is refused at the port, as one that the kind does not state;
/// - the second is refused at the port, as no name.
#[test]
fn an_example_s_port_is_no_name_one_character_past_its_bound() {
    let port = format!("{EXAMPLE}/port");
    let named = |letters: usize| refused_with(&port, Some(json!("p".repeat(letters))));
    let unstated = format!(
        "An example names a port of the kind's, and the kind states no \"{}\".",
        "p".repeat(63)
    );
    assert_eq!(named(63), [found(&port, Rule::UnknownReference, &unstated)]);
    let no_name = "This is not a name, which is 1 to 63 of letters, digits, `_` and `-`.";
    assert_eq!(named(64), [found(&port, Rule::NotAName, no_name)]);
}
