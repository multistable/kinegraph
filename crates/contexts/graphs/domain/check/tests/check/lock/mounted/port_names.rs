// SPDX-License-Identifier: Apache-2.0
//! What the ports of a mounted process may be named beside one another and beside those of its
//! shape (manifest §3, §7, 8): no two share a name, and none is `error` or `failed`, the case of
//! letters ignored in both.

use graphs::Rule;
use serde_json::{Value, json};

use super::{at, each_is_refused_where_it_stands, with};
use crate::document::{Found, changed};
use crate::lock::{checked, pack, refused};

/// Returns a port that closes, with the schema of an object.
fn closing() -> Value {
    json!({"closes": true, "schema": {"type": "object"}})
}

/// Returns the finding at the port `name` that another has the name `first`.
fn shared(name: &str, first: &str) -> Found {
    let message = format!(
        "Another port has the name \"{first}\", and no two ports of a process share a name, the case \
         of letters ignored."
    );
    at(&format!("/ports/{name}"), Rule::StatedTwice, &message)
}

/// No two ports of a mounted process share a name, the case of letters ignored, and each after the
/// first is refused at its name, which is judged for the rest as any other port is.
///
/// Scenario: the manifest, of no example, states `packed` and then `Packed`; `packed` and then
/// `repacked`; `packed`, `boxed` and then `Packed`; and `packed`, `PACKED` and then `Packed`. Then
/// the whole manifest, whose first port is `packed`, states `Packed` last, with a `cap` of 0, and
/// its first example is on that port.
///
/// Expected behavior:
/// - `Packed` is refused at its name, which names `packed`, in each that states it;
/// - `repacked` is taken;
/// - of the three of one name, the second and the third are each refused, and name the first;
/// - of the last, the name and the `cap` are refused, and the example is not.
#[test]
fn no_two_ports_of_a_mounted_process_share_a_name() {
    let unnamed = changed(pack(), "/examples", None);
    let of = |names: &[&str]| {
        let ports = names.iter().map(|name| ((*name).to_owned(), closing()));
        let manifest = changed(unnamed.clone(), "/ports", Some(ports.collect()));
        json!({"lock": 1, "kinds": [manifest]})
    };
    let last = shared("Packed", "packed");
    for names in [&["packed", "Packed"][..], &["packed", "boxed", "Packed"]] {
        assert_eq!(
            refused(&of(names)),
            std::slice::from_ref(&last),
            "{names:?}"
        );
    }
    assert!(checked(&of(&["packed", "repacked"])).is_ok());
    assert_eq!(
        refused(&of(&["packed", "PACKED", "Packed"])),
        [shared("PACKED", "packed"), last.clone()]
    );
    let capped = json!({"cap": 0, "schema": {"type": "object"}});
    let manifest = changed(pack(), "/ports/Packed", Some(capped));
    let manifest = changed(manifest, "/examples/0/port", Some(json!("Packed")));
    let cap = "\"cap\" is a whole number from 1 to 4,294,967,295, and this value is not one.";
    assert_eq!(
        refused(&json!({"lock": 1, "kinds": [manifest]})),
        [last, at("/ports/Packed/cap", Rule::OutOfBounds, cap)]
    );
}

/// No port of a mounted process is named `error` or `failed`, in any case of letters.
///
/// Scenario: a port is named `Failed`, `Error` or `ERROR`; and then `errors`.
///
/// Expected behavior:
/// - each of the three is refused with its one finding, at the port, which names it as it is
///   written;
/// - `errors` is taken.
#[test]
fn no_port_of_a_mounted_process_is_named_error_or_failed_in_any_case() {
    for name in ["Failed", "Error", "ERROR"] {
        let message = format!(
            "This port is named \"{name}\", and no port of a manifest is named \"error\" or \
             \"failed\", the case of letters ignored."
        );
        let place = format!("/ports/{name}");
        each_is_refused_where_it_stands(&[(&place, closing(), Rule::PortReserved, &message)]);
    }
    assert!(checked(&with("/ports/errors", Some(closing()))).is_ok());
}
