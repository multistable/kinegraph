// SPDX-License-Identifier: Apache-2.0
//! The schemas in an effect's manifest, as far as the check reads them (manifest §2, §3, §7;
//! types §2.1): `config` is an exact object's, `x-takes` says one of three and `template` or
//! `secret` stands only where text fits, `x-stated-by` names an object field of `config` that
//! takes no expression, and a `$ref` where a position's type is read is refused as not checked.

use serde_json::{Value, json};

use super::{refund, refused, refused_with, taken_with};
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
        assert_eq!(refused, [found(CONFIG, message)], "{at} {value:?}");
    }
    let message = "This field holds a schema, which is an object, and this value is not one.";
    assert_eq!(
        refused_with(CONFIG, Some(json!([]))),
        [found(CONFIG, message)]
    );
}

/// `x-takes` says `expression`, `template` or `secret`, at any position of `config`, and
/// `template` or `secret` only at a position that text may fit, as its own `type`, `const` and
/// `enum` say.
///
/// Scenario: `cents` says `x-takes: literal`; `cents`, an integer, says `template`, and then
/// `secret`; a position inside a list's items, inside `anyOf`, says `template` where it is an
/// integer; a position with no type says `template` where its `const` is 5, or its `enum` lists
/// numbers alone; and, in lock files that are taken, `template` stands where the type is text
/// or null, where no type is named, and where an `enum` lists a text.
///
/// Expected behavior:
/// - one finding at each `x-takes` that is wrong, which says why;
/// - the others are taken.
#[test]
fn x_takes_says_one_of_three_and_template_or_secret_only_where_text_fits() {
    let at = format!("{CONFIG}/properties/cents/x-takes");
    let message =
        "\"x-takes\" is one of expression, template, secret, and this value is none of them.";
    assert_eq!(
        refused_with(&at, Some(json!("literal"))),
        [found(&at, message)]
    );
    let template = "\"x-takes\" says \"template\" at a position that text does not fit, and a \
                    template gives text.";
    assert_eq!(
        refused_with(&at, Some(json!("template"))),
        [found(&at, template)]
    );
    let message = "\"x-takes\" says \"secret\" at a position that text does not fit, and a secret \
                   is text.";
    assert_eq!(
        refused_with(&at, Some(json!("secret"))),
        [found(&at, message)]
    );
    let deep =
        json!({"type": "array", "items": {"anyOf": [{"type": "integer", "x-takes": "template"}]}});
    let refused = refused_with(&format!("{CONFIG}/properties/tags"), Some(deep));
    let inside = format!("{CONFIG}/properties/tags/items/anyOf/0/x-takes");
    assert_eq!(refused, [found(&inside, template)]);
    let at = format!("{CONFIG}/properties/kind");
    for narrowed in [
        json!({"const": 5, "x-takes": "template"}),
        json!({"enum": [1, 2], "x-takes": "template"}),
    ] {
        let refused = refused_with(&at, Some(narrowed.clone()));
        assert_eq!(
            refused,
            [found(&format!("{at}/x-takes"), template)],
            "{narrowed}"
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
/// `x-stated-by` is a number.
///
/// Expected behavior:
/// - the first is taken;
/// - each other has its one finding at `x-stated-by`, which names the field and says why.
#[test]
fn x_stated_by_names_an_object_field_of_config_that_takes_no_expression() {
    let object = json!({"type": "object"});
    assert!(super::checked(&stated_by(Some(object.clone()), None)).is_ok());
    let at = "/kinds/0/ports/main/schema/properties/data/x-stated-by";
    let message = "\"x-stated-by\" names a field that \"config\" declares, and it declares no \
                   \"data_schema\".";
    assert_eq!(refused(&stated_by(None, None)), [found(at, message)]);
    let message = "\"x-stated-by\" names a field that holds an object, and \"data_schema\" does \
                   not.";
    let text = refused(&stated_by(Some(json!({"type": "string"})), None));
    assert_eq!(text, [found(at, message)]);
    let message = "\"x-stated-by\" names a field that takes no expression, and \"data_schema\" \
                   takes one.";
    let own = json!({"type": "object", "x-takes": "expression"});
    assert_eq!(refused(&stated_by(Some(own), None)), [found(at, message)]);
    let covered = refused(&stated_by(Some(object.clone()), Some(json!("expression"))));
    assert_eq!(covered, [found(at, message)]);
    let message = "\"x-stated-by\" names a field of \"config\", and this value is no text.";
    let number = changed(stated_by(Some(object), None), at, Some(json!(7)));
    assert_eq!(refused(&number), [found(at, message)]);
}

/// Where the type of a position is read, a `$ref` or a `$dynamicRef` there is refused as not
/// checked, since this build follows neither.
///
/// Scenario: the configuration is given by a `$ref`; the field that `x-stated-by` names is; a
/// failure's details are, by a `$dynamicRef`; and `cents`, which says `x-takes: template`, holds
/// a `$ref` beside its type.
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
    assert_eq!(config, [found(&format!("{CONFIG}/$ref"), &message("$ref"))]);
    let field = json!({"$ref": "#/$defs/Schema"});
    let at = "/kinds/0/config/properties/data_schema/$ref";
    assert_eq!(
        refused(&stated_by(Some(field), None)),
        [found(at, &message("$ref"))]
    );
    let details = "/kinds/0/failures/shop.busy/details";
    let refused = refused_with(details, Some(json!({"$dynamicRef": "#details"})));
    assert_eq!(
        refused,
        [found(
            &format!("{details}/$dynamicRef"),
            &message("$dynamicRef")
        )]
    );
    let cents = format!("{CONFIG}/properties/cents");
    let refused = refused_with(
        &cents,
        Some(json!({"type": "integer", "$ref": "#/$defs/Cents", "x-takes": "template"})),
    );
    assert_eq!(refused, [found(&format!("{cents}/$ref"), &message("$ref"))]);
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
    assert_eq!(refused(&left_out), [found("/kinds/0", message)]);
    let referred = changed(
        stated_by(None, None),
        CONFIG,
        Some(json!({"$ref": "#/$defs/Config"})),
    );
    let message = "This build does not check \"$ref\" where the type of a position is read.";
    assert_eq!(
        refused(&referred),
        [found(&format!("{CONFIG}/$ref"), message)]
    );
}
