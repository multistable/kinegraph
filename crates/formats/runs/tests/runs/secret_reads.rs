// SPDX-License-Identifier: Apache-2.0
//! A read of a secret is made and read through one constructor, which refuses a read at the whole configuration.

use kinegraph_runs::SecretRead;
use pointer::Pointer;
use serde_json::json;

use crate::literals::read;
use crate::shown::record_values::written;

/// A read of a secret at the whole configuration is refused, whether it is built or read.
///
/// Scenario: a read of the secret `shop_key` is built at the root pointer, and read from a text whose `at` is empty.
///
/// Expected behavior:
/// - the constructor gives none;
/// - the reader refuses it, and says that a secret fills a position inside the configuration.
#[test]
fn a_read_at_the_whole_configuration_is_refused() {
    let name = "shop_key".parse().ok();
    assert_eq!(
        name.and_then(|name| SecretRead::new(name, Pointer::root())),
        None
    );
    let refused = serde_json::from_value::<SecretRead>(json!({"name": "shop_key", "at": ""}))
        .map_err(|refusal| refusal.to_string());
    assert_eq!(
        refused,
        Err("a secret fills a position inside the configuration, never the whole of it".to_owned()),
    );
}

/// A read of a secret below the whole is built, written and read back, with its name and its position.
///
/// Scenario: a read of `shop_key` at `/a~1b/0` is built, written, and read back; then texts whose `at` is no pointer are read.
///
/// Expected behavior:
/// - it is written with its name and its position as the pointer's text, and read back as the same read;
/// - its name and its position are those that it was built with;
/// - a position with no slash first, and one with an escape of no form, are refused.
#[test]
fn a_read_below_the_whole_is_written_and_read_back() {
    let at = Pointer::root().key("a/b").index(0);
    let built = "shop_key"
        .parse()
        .ok()
        .and_then(|name| SecretRead::new(name, at.clone()));
    let text = json!({"name": "shop_key", "at": "/a~1b/0"});
    assert_eq!(built.as_ref().map(written), Some(text.clone()));
    assert_eq!(read::<SecretRead>(&text), built);
    assert_eq!(
        built.as_ref().map(|read| read.name().as_str()),
        Some("shop_key")
    );
    assert_eq!(built.as_ref().map(SecretRead::at), Some(&at));
    for at in ["key", "/a~2"] {
        assert_eq!(
            read::<SecretRead>(&json!({"name": "shop_key", "at": at})),
            None,
            "{at}"
        );
    }
}

/// A read of a secret that is not in its form is refused in the words of its own type.
///
/// Scenario: null, a text, and a list of one item are each read as a read of a secret.
///
/// Expected behavior:
/// - each is refused, and the refusal names `struct SecretRead`.
#[test]
fn a_read_not_in_its_form_is_refused_by_its_own_name() {
    for written in [json!(null), json!("shop_key"), json!(["shop_key"])] {
        let refused = serde_json::from_value::<SecretRead>(written.clone())
            .map_err(|refusal| refusal.to_string());
        assert!(
            refused
                .as_ref()
                .is_err_and(|refusal| refusal.contains("expected struct SecretRead")),
            "{written}: {refused:?}",
        );
    }
}
