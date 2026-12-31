// SPDX-License-Identifier: Apache-2.0
//! Where a secret is read (document §4, §7 item 11): only as the whole of an expression in the
//! configuration of an effect or a mounted process, by a name written as a space's name is. What
//! a mounted process's node reads is held in `mounted/node.rs`.

use graphs::Rule;
use serde_json::{Value, json};

use super::{SECRET_ELSEWHERE, SECRET_POSITION, expr};
use crate::document::{Found, NO_EXPRESSION, found, pinged};

/// Returns the findings of a node of `shop.ping@1` that writes `node` beside its kind, whose
/// `config` takes `key`, a secret, and `note`, text by an expression; none where it is taken.
fn ping(node: &Value) -> Vec<Found> {
    let config = json!({
        "type": "object",
        "properties": {
            "key": {"type": "string", "x-takes": "secret"},
            "note": {"type": "string", "x-takes": "expression"}
        },
        "additionalProperties": false
    });
    pinged(node, &json!({"config": config}))
        .err()
        .unwrap_or_default()
}

/// Returns the finding of a secret's name `name`, which is not written as a space's name is.
fn named(name: &str) -> String {
    format!(
        "A secret's name is written as a space's name is, in groups of lower-case letters and \
         digits joined by single hyphens or underscores, 63 characters at most, and \"{name}\" \
         is not."
    )
}

/// A secret is read as the whole of an expression in an effect's configuration, at a position
/// that takes a secret or one that takes an expression: not inside a longer expression, and not in
/// a guard.
///
/// Scenario: a node of `shop.ping@1` whose `key` and whose `note` each read `secrets.shop_key`,
/// whole; whose `note` joins that read to text; and whose own guard reads it.
///
/// Expected behavior:
/// - the first two are taken;
/// - the third is refused at `note` and the fourth at the guard, each as a secret read
///   elsewhere than as the whole of an expression in the configuration of an effect or a process.
#[test]
fn a_secret_is_read_only_as_the_whole_of_an_expression_in_an_effect_s_configuration() {
    let read = expr("secrets.shop_key");
    assert_eq!(ping(&json!({"with": {"key": read}})), []);
    assert_eq!(ping(&json!({"with": {"note": read}})), []);
    assert_eq!(
        ping(&json!({"with": {"note": expr("secrets.shop_key & \"x\"")}})),
        [found(
            "/nodes/1/with/note",
            Rule::ReadNotAllowed,
            SECRET_ELSEWHERE
        )]
    );
    assert_eq!(
        ping(&json!({"when": expr("secrets.shop_key = \"x\"")})),
        [found(
            "/nodes/1/when",
            Rule::ReadNotAllowed,
            SECRET_ELSEWHERE
        )]
    );
}

/// A secret's name is written as a space's name is, as the published language's `SecretName`
/// reads one: groups of lower-case letters and digits, joined by single hyphens or underscores,
/// 63 characters at most (document §4, principals §1).
///
/// Scenario: a node of `shop.ping@1` whose `key` reads a secret named with a capital, with
/// two hyphens in a row, with 64 letters, and with 63 letters.
///
/// Expected behavior:
/// - the first three are refused at `key`, naming the name;
/// - the last is taken.
#[test]
fn a_secret_s_name_is_written_as_a_space_s_name_is() {
    let key = |name: &str| ping(&json!({"with": {"key": expr(&format!("secrets.`{name}`"))}}));
    let long = "a".repeat(64);
    for name in ["Shop", "a--b", long.as_str()] {
        let refused = [found("/nodes/1/with/key", Rule::NotAName, &named(name))];
        assert_eq!(key(name), refused, "{name}");
    }
    assert_eq!(key(&"a".repeat(63)), []);
}

/// A position that takes a secret holds the read of one, whole, and nothing else (document §7,
/// 11; manifest §2).
///
/// Scenario: a node of `shop.ping@1` whose `key`, which takes a secret, holds text, an
/// expression that reads a secret and more, an expression that reads no secret, and the read of
/// a secret, whole; and an object with the key `$expr` that is no expression.
///
/// Expected behavior:
/// - the first three are refused at `key`, with what the position holds;
/// - the fourth is taken;
/// - the last is refused at `key` as no expression.
#[test]
fn a_position_that_takes_a_secret_holds_the_read_of_one_alone() {
    let key = |value: Value| ping(&json!({"with": {"key": value}}));
    for value in [json!("x"), expr("secrets.desk & \"x\""), expr("input.key")] {
        let refused = key(value.clone());
        assert_eq!(
            refused,
            [found("/nodes/1/with/key", Rule::WrongForm, SECRET_POSITION)],
            "{value}"
        );
    }
    assert_eq!(key(expr("secrets.desk")), []);
    let no_expression = key(json!({"$expr": 1}));
    assert_eq!(
        no_expression,
        [found("/nodes/1/with/key", Rule::WrongForm, NO_EXPRESSION)]
    );
}
