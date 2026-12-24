// SPDX-License-Identifier: Apache-2.0
//! The schemas in an effect's manifest, as far as the check reads them (manifest §2, §3, §7;
//! types §2.1): `config` is an exact object's, `x-takes` says one of three and `template` or
//! `secret` stands only where text fits, `x-stated-by` stands alone in its position and names
//! an object field of `config` that takes no expression, and a `$ref`, a `$dynamicRef`, an
//! `anyOf` or a `oneOf` where a position's type is read is refused as not checked.

use graphs::Rule;
use serde_json::{Value, json};

use super::{lock_file, refund, refused, refused_with, taken_with};
use crate::document::{changed, found};

/// The place of the effect's configuration.
const CONFIG: &str = "/kinds/0/config";

/// Returns the lock file whose effect's port `main` emits an object whose `data` is stated by
/// the field `data_schema` of its configuration, which `config_field` declares, and whose
/// configuration itself says `x-takes` where `covered` is some.
fn stated_by(config_field: Option<Value>, covered: Option<Value>) -> Value {
    let mut effect = refund();
    if let Some(field) = config_field {
        effect = changed(effect, "/config/properties/data_schema", Some(field));
    }
    if let Some(takes) = covered {
        effect = changed(effect, "/config/x-takes", Some(takes));
    }
    let schema = json!({"type": "object", "properties": {"data": {"x-stated-by": "data_schema"}}});
    effect = changed(effect, "/ports/main/schema", Some(schema));
    json!({"lock": 1, "kinds": [effect]})
}

/// `config` is the schema of an exact object: its own `type` says `object` alone, and it says
/// `additionalProperties: false` with no `patternProperties`.
///
/// Scenario: the effect's configuration leaves out `additionalProperties`, says it is `true`,
/// holds `patternProperties` beside it, names the types `object` and `null`, or is a list.
///
/// Expected behavior:
/// - one finding, at the configuration, for each.
#[test]
fn config_is_the_schema_of_an_exact_object() {
    let message = "\"config\" is the schema of an exact object, which says \"type\": \"object\" \
                   and \"additionalProperties\": false, with no \"patternProperties\", and this \
                   schema does not.";
    let loose = [
        ("/additionalProperties", None),
        ("/additionalProperties", Some(json!(true))),
        ("/patternProperties", Some(json!({"^x": {}}))),
        ("/type", Some(json!(["object", "null"]))),
    ];
    for (at, value) in loose {
        let refused = refused_with(&format!("{CONFIG}{at}"), value.clone());
        assert_eq!(
            refused,
            [found(CONFIG, Rule::SchemaNotTaken, message)],
            "{at} {value:?}"
        );
    }
    let message = "This field holds a schema, which is an object, and this value is not one.";
    assert_eq!(
        refused_with(CONFIG, Some(json!([]))),
        [found(CONFIG, Rule::WrongForm, message)]
    );
}

/// `x-takes` says `expression`, `template` or `secret`, at any position of `config`, and
/// `template` or `secret` only at a position that text may fit, as its own `type`, `const` and
/// `enum` say.
///
/// Scenario: `cents` says `x-takes: literal`; `cents`, an integer, says `template`, and then
/// `secret`; a position inside a list's items, inside `anyOf`, says `template` where it is an
/// integer, and so does the first of a list of items in a `config` of Draft 7; a position with no type says `template` where its `const` is 5, or its `enum` lists
/// numbers alone; `cents` says `template` where its type is an integer or null; `x-takes:
/// bogus` stands in a schema under `config`'s `$defs`, and in a branch of a `oneOf` at a
/// position that takes an expression, whose type is not read; a position says `template` where
/// an `anyOf` gives it an integer or null, and where an `anyOf` gives it a `$ref`; and, in lock
/// files that are taken, `template` stands where the type is text or null, where no type is
/// named, and where an `enum` lists a text.
///
/// Expected behavior:
/// - one finding at each `x-takes` that is wrong, which says why, wherever it stands;
/// - one finding at each `anyOf`, which this build does not check where it reads the type, and
///   none of a `$ref` in its branch;
/// - the others are taken.
#[test]
fn x_takes_says_one_of_three_and_template_or_secret_only_where_text_fits() {
    let schema_not_taken = |at: &str, message: &str| found(at, Rule::SchemaNotTaken, message);
    let at = format!("{CONFIG}/properties/cents/x-takes");
    let message =
        "\"x-takes\" is one of expression, template, secret, and this value is none of them.";
    let refused = refused_with(&at, Some(json!("literal")));
    assert_eq!(refused, [found(&at, Rule::NotOneOf, message)]);
    let template = "\"x-takes\" says \"template\" at a position that text does not fit, and a \
                    template gives text.";
    let refused = refused_with(&at, Some(json!("template")));
    assert_eq!(refused, [schema_not_taken(&at, template)]);
    let message = "\"x-takes\" says \"secret\" at a position that text does not fit, and a secret \
                   is text.";
    let refused = refused_with(&at, Some(json!("secret")));
    assert_eq!(refused, [schema_not_taken(&at, message)]);
    let deep =
        json!({"type": "array", "items": {"anyOf": [{"type": "integer", "x-takes": "template"}]}});
    let refused = refused_with(&format!("{CONFIG}/properties/tags"), Some(deep));
    let inside = format!("{CONFIG}/properties/tags/items/anyOf/0/x-takes");
    assert_eq!(refused, [schema_not_taken(&inside, template)]);
    let draft_7 = json!("http://json-schema.org/draft-07/schema#");
    let listed = json!({"type": "array", "items": [{"type": "integer", "x-takes": "template"}]});
    let listed = changed(
        lock_file(),
        &format!("{CONFIG}/properties/tags"),
        Some(listed),
    );
    let listed = changed(listed, &format!("{CONFIG}/$schema"), Some(draft_7));
    let inside = format!("{CONFIG}/properties/tags/items/0/x-takes");
    let refused = super::refused(&listed);
    assert_eq!(refused, [schema_not_taken(&inside, template)]);
    let at = format!("{CONFIG}/properties/kind");
    for narrowed in [
        json!({"const": 5, "x-takes": "template"}),
        json!({"enum": [1, 2], "x-takes": "template"}),
    ] {
        let refused = refused_with(&at, Some(narrowed.clone()));
        assert_eq!(
            refused,
            [schema_not_taken(&format!("{at}/x-takes"), template)],
            "{narrowed}"
        );
    }
    let at_cents = format!("{CONFIG}/properties/cents");
    let nullable = json!({"type": ["integer", "null"], "x-takes": "template"});
    assert_eq!(
        refused_with(&at_cents, Some(nullable)),
        [schema_not_taken(&format!("{at_cents}/x-takes"), template)]
    );
    let bogus =
        "\"x-takes\" is one of expression, template, secret, and this value is none of them.";
    let defined = json!({"Thing": {"type": "string", "x-takes": "bogus"}});
    let thing = format!("{CONFIG}/$defs/Thing/x-takes");
    let refused = refused_with(&format!("{CONFIG}/$defs"), Some(defined));
    assert_eq!(refused, [found(&thing, Rule::NotOneOf, bogus)]);
    let branch =
        json!({"oneOf": [{"type": "string", "x-takes": "bogus"}], "x-takes": "expression"});
    let branched = format!("{at}/oneOf/0/x-takes");
    let refused = refused_with(&at, Some(branch));
    assert_eq!(refused, [found(&branched, Rule::NotOneOf, bogus)]);
    let unread = "This build does not check \"anyOf\" where the type of a position is read.";
    for branches in [
        json!({"anyOf": [{"type": "integer"}, {"type": "null"}], "x-takes": "template"}),
        json!({"anyOf": [{"$ref": "#"}], "x-takes": "template"}),
    ] {
        assert_eq!(
            refused_with(&at, Some(branches.clone())),
            [found(&format!("{at}/anyOf"), Rule::NotChecked, unread)],
            "{branches}"
        );
    }
    let fits = [
        json!({"type": ["string", "null"], "x-takes": "template"}),
        json!({"x-takes": "template"}),
        json!({"enum": [1, "one"], "x-takes": "secret"}),
    ];
    for fitting in fits {
        assert!(taken_with(&at, Some(fitting.clone())), "{fitting}");
    }
}

/// `x-stated-by`, in the schema of an effect's port, names a field that `config` declares,
/// that holds an object and that takes no expression.
///
/// Scenario: the port's `data` is stated by `data_schema`, which the configuration declares as
/// an object; then it is left undeclared; declared as text; declared with `x-takes:
/// expression`; or declared as an object in a configuration that says `x-takes` itself; and
/// `x-stated-by` is a number; and the field is declared as a `oneOf` of two tagged objects.
///
/// Expected behavior:
/// - the first is taken;
/// - each other has its one finding at `x-stated-by`, which names the field and says why;
/// - the `oneOf` has one finding, at the keyword, which this build does not check where it
///   reads the type, and none that the field holds no object.
#[test]
fn x_stated_by_names_an_object_field_of_config_that_takes_no_expression() {
    let object = json!({"type": "object"});
    assert!(super::checked(&stated_by(Some(object.clone()), None)).is_ok());
    let at = "/kinds/0/ports/main/schema/properties/data/x-stated-by";
    let message = "\"x-stated-by\" names a field that \"config\" declares, and it declares no \
                   \"data_schema\".";
    assert_eq!(
        refused(&stated_by(None, None)),
        [found(at, Rule::UnknownReference, message)]
    );
    let message = "\"x-stated-by\" names a field that holds an object, and \"data_schema\" does \
                   not.";
    let text = refused(&stated_by(Some(json!({"type": "string"})), None));
    assert_eq!(text, [found(at, Rule::SchemaNotTaken, message)]);
    let message = "\"x-stated-by\" names a field that takes no expression, and \"data_schema\" \
                   takes one.";
    let own = json!({"type": "object", "x-takes": "expression"});
    assert_eq!(
        refused(&stated_by(Some(own), None)),
        [found(at, Rule::SchemaNotTaken, message)]
    );
    let covered = refused(&stated_by(Some(object.clone()), Some(json!("expression"))));
    assert_eq!(covered, [found(at, Rule::SchemaNotTaken, message)]);
    let message = "\"x-stated-by\" names a field of \"config\", and this value is no text.";
    let number = changed(stated_by(Some(object), None), at, Some(json!(7)));
    assert_eq!(refused(&number), [found(at, Rule::WrongForm, message)]);
    let tagged = |tag: &str| json!({"type": "object", "properties": {"k": {"const": tag}}, "required": ["k"]});
    let union = json!({"oneOf": [tagged("a"), tagged("b")]});
    let at = "/kinds/0/config/properties/data_schema/oneOf";
    let message = "This build does not check \"oneOf\" where the type of a position is read.";
    assert_eq!(
        refused(&stated_by(Some(union), None)),
        [found(at, Rule::NotChecked, message)]
    );
}

/// Where the type of a position is read, a `$ref` or a `$dynamicRef` there is refused as not
/// checked, since this build follows neither, and so are an `anyOf` and a `oneOf`, whose
/// branches it does not read; one keyword that two judgments meet has one finding.
///
/// Scenario: the configuration is given by a `$ref`; the field that `x-stated-by` names is; a
/// failure's details are, by a `$dynamicRef`, by an `anyOf` of an object or null, and by a
/// `oneOf` of two objects; `cents`, which
/// says `x-takes: template`, holds a `$ref` beside its type; and two `x-stated-by` name one field
/// that a `$ref` gives its type.
///
/// Expected behavior:
/// - one finding, at the keyword, for each, and none of the type that it would have read.
#[test]
fn a_ref_where_the_type_of_a_position_is_read_is_refused_as_not_checked() {
    let message = |keyword: &str| {
        format!("This build does not check \"{keyword}\" where the type of a position is read.")
    };
    let referred = json!({"$ref": "#/$defs/Config", "$defs": {"Config": {"type": "object"}}});
    let config = refused_with(CONFIG, Some(referred));
    assert_eq!(
        config,
        [found(
            &format!("{CONFIG}/$ref"),
            Rule::NotChecked,
            &message("$ref")
        )]
    );
    let field = json!({"$ref": "#"});
    let at = "/kinds/0/config/properties/data_schema/$ref";
    assert_eq!(
        refused(&stated_by(Some(field), None)),
        [found(at, Rule::NotChecked, &message("$ref"))]
    );
    let details = "/kinds/0/failures/shop.busy/details";
    let refused = refused_with(details, Some(json!({"$dynamicRef": "#details"})));
    assert_eq!(
        refused,
        [found(
            &format!("{details}/$dynamicRef"),
            Rule::NotChecked,
            &message("$dynamicRef")
        )]
    );
    let nullable = json!({"anyOf": [{"type": "object"}, {"type": "null"}]});
    assert_eq!(
        refused_with(details, Some(nullable)),
        [found(
            &format!("{details}/anyOf"),
            Rule::NotChecked,
            &message("anyOf")
        )]
    );
    let union = json!({"oneOf": [{"type": "object"}, {"type": "object", "required": ["a"]}]});
    assert_eq!(
        refused_with(details, Some(union)),
        [found(
            &format!("{details}/oneOf"),
            Rule::NotChecked,
            &message("oneOf")
        )]
    );
    let twice = json!({
        "type": "object",
        "properties": {"data": {"x-stated-by": "data_schema"}, "more": {"x-stated-by": "data_schema"}}
    });
    let twice = changed(
        stated_by(Some(json!({"$ref": "#"})), None),
        "/kinds/0/ports/main/schema",
        Some(twice),
    );
    assert_eq!(
        super::refused(&twice),
        [found(at, Rule::NotChecked, &message("$ref"))]
    );
    let cents = format!("{CONFIG}/properties/cents");
    let refused = refused_with(
        &cents,
        Some(json!({"type": "integer", "$ref": "#", "x-takes": "template"})),
    );
    assert_eq!(
        refused,
        [found(
            &format!("{cents}/$ref"),
            Rule::NotChecked,
            &message("$ref")
        )]
    );
}

/// `x-stated-by` is judged against `config` only where its fields were read.
///
/// Scenario: the port's `data` is stated by `data_schema`, which nothing declares, beside a
/// configuration that is left out, and beside one that a `$ref` gives its type.
///
/// Expected behavior:
/// - the configuration's one finding alone, each time: at the manifest where it is left out,
///   and at the `$ref`.
#[test]
fn x_stated_by_is_not_judged_where_the_fields_of_config_were_not_read() {
    let left_out = changed(stated_by(None, None), CONFIG, None);
    let message = "The manifest of an effect states \"config\", and this one does not.";
    assert_eq!(
        refused(&left_out),
        [found("/kinds/0", Rule::FieldNotStated, message)]
    );
    let referred = changed(
        stated_by(None, None),
        CONFIG,
        Some(json!({"$ref": "#/$defs/Config", "$defs": {"Config": {"type": "object"}}})),
    );
    let message = "This build does not check \"$ref\" where the type of a position is read.";
    assert_eq!(
        refused(&referred),
        [found(&format!("{CONFIG}/$ref"), Rule::NotChecked, message)]
    );
}

/// A position that `x-stated-by` leaves to the node holds that keyword and no other, since the
/// node's schema replaces it whole (manifest §3, §7, 5).
///
/// Scenario: the port's `data`, stated by `data_schema`, an object field of the configuration,
/// also says `type: object` and a `description`.
///
/// Expected behavior:
/// - one finding at each keyword beside `x-stated-by`, which names it, in the order written.
#[test]
fn a_position_that_the_node_states_holds_x_stated_by_alone() {
    let data = "/kinds/0/ports/main/schema/properties/data";
    let beside = changed(
        stated_by(Some(json!({"type": "object"})), None),
        &format!("{data}/type"),
        Some(json!("object")),
    );
    let beside = changed(beside, &format!("{data}/description"), Some(json!("Data.")));
    let message = |keyword: &str| {
        format!(
            "A position that \"x-stated-by\" leaves to the node holds that keyword and no other, \
             and \"{keyword}\" stands beside it."
        )
    };
    assert_eq!(
        refused(&beside),
        [
            found(
                &format!("{data}/type"),
                Rule::FieldNotTaken,
                &message("type")
            ),
            found(
                &format!("{data}/description"),
                Rule::FieldNotTaken,
                &message("description")
            )
        ]
    );
}

/// A port's schema that leaves a position to the node writes each `$schema` in it as the one
/// text `https://json-schema.org/draft/2020-12/schema`, by which the node's schema is read
/// (types §2.1); every other text is refused, whatever draft it names. One that leaves no
/// position may write another.
///
/// Scenario: the port's `data`, stated by `data_schema`, stands in a schema whose root names
/// Draft 7; in one that names Draft 7 and holds a `$ref` beside `properties`; in one that names
/// 2019-09 and says `$recursiveAnchor`; in one that writes 2020-12's text with a closing `#`;
/// and below a property `wrap` that holds `$id` and Draft 7's `$schema`. Then a Draft 7 schema
/// leaves no position to the node, and one of the one text leaves `data`.
///
/// Expected behavior:
/// - each of the first five has one finding, at its `$schema`, the last at `wrap`'s;
/// - the last two are taken.
#[test]
fn a_port_s_schema_that_leaves_a_position_to_the_node_writes_schema_as_the_one_text() {
    let lock_file = |schema: Value| {
        let stated = stated_by(Some(json!({"type": "object"})), None);
        changed(stated, "/kinds/0/ports/main/schema", Some(schema))
    };
    let draft_7 = "http://json-schema.org/draft-07/schema#";
    let current = "https://json-schema.org/draft/2020-12/schema";
    let data = json!({"data": {"x-stated-by": "data_schema"}});
    let root = "/kinds/0/ports/main/schema/$schema";
    let refused_texts = [
        (
            json!({"$schema": draft_7, "type": "object", "properties": data}),
            root,
        ),
        (
            json!({
                "$schema": draft_7,
                "$ref": "#/definitions/base",
                "definitions": {"base": {"type": "object"}},
                "properties": data
            }),
            root,
        ),
        (
            json!({
                "$schema": "https://json-schema.org/draft/2019-09/schema",
                "$recursiveAnchor": true,
                "type": "object",
                "properties": data
            }),
            root,
        ),
        (
            json!({"$schema": format!("{current}#"), "properties": data}),
            root,
        ),
        (
            json!({
                "type": "object",
                "properties": {"wrap": {
                    "$id": "w", "$schema": draft_7, "type": "object", "properties": data
                }}
            }),
            "/kinds/0/ports/main/schema/properties/wrap/$schema",
        ),
    ];
    let message = "This build does not check a port's schema that leaves a position to the node \
                   and whose \"$schema\" is not \"https://json-schema.org/draft/2020-12/schema\", \
                   by which the node's schema is read.";
    for (schema, at) in refused_texts {
        let refused = refused(&lock_file(schema.clone()));
        assert_eq!(refused, [found(at, Rule::NotChecked, message)], "{schema}");
    }
    let alone = json!({"$schema": draft_7, "type": "object"});
    assert!(super::checked(&lock_file(alone)).is_ok());
    let named = json!({"$schema": current, "type": "object", "properties": data});
    assert!(super::checked(&lock_file(named)).is_ok());
}
