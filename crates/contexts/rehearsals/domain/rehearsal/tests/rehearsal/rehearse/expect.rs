// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal finds of a scenario's expectations (scenario §5, §6): a list of tokens read against the record in order, what fits an entry, and what is found in its stead. That a token fits under whichever tag it stands is held by `arrivals`, whose documents have a receive.

use kinegraph_rehearsal::rehearse;
use kinegraph_rehearsals::Rehearsed;
use serde_json::{Value, json};

use super::aids::{fitted, rehearsed};

/// Returns the differences that rehearsing the scenario of the suite named `name` found, where its run ended, as a value.
#[cfg(test)]
fn differences(name: &str) -> Value {
    let rehearsed = rehearsed(name).unwrap();
    let Rehearsed::Ended {
        scenario: _,
        arrivals: _,
        record: _,
        differences,
    } = rehearsed
    else {
        panic!("{rehearsed:?}");
    };
    serde_json::to_value(differences).unwrap()
}

/// A list of tokens is read against the record in order: each entry is matched by the first token that fits it after the match of the entry before; an entry that no token fits is a difference, and the entry after it is tried from where that one was; and the differences come in the order of the expectations, `status` first (scenario §5, §6).
///
/// Scenario: `thin` is rehearsed with 5 cents, so its tokens are the start's, `shape`'s, `route`'s on `small` and `pause`'s, expecting: no token; the start's, `route`'s on `small` and `pause`'s; `pause`'s and then `shape`'s; `shape`'s with 6 cents and then `shape`'s; and `failed` with a token of `refund`.
///
/// Expected behavior:
/// - no token, and the three in the record's order, find no difference;
/// - `shape`'s after `pause`'s is a difference at `/expect/tokens/1`, with nothing found, since no token of `shape` comes after `pause`'s;
/// - `shape`'s with 6 cents is a difference at `/expect/tokens/0`, which found `shape`'s token on `main` holding 5 cents, and `shape`'s after it is matched by that same token;
/// - `failed` is a difference at `/expect/status`, which found `completed`, and then the token of `refund` one at `/expect/tokens/0`, with nothing found.
#[test]
fn a_list_of_tokens_is_read_against_the_record_in_order() {
    for (name, found) in [
        ("an empty list of tokens", json!([])),
        ("tokens in order", json!([])),
        (
            "tokens out of order",
            json!([{"at": "/expect/tokens/1", "expected": {"node": "shape"}}]),
        ),
        (
            "a token missed, then one matched",
            json!([{
                "at": "/expect/tokens/0",
                "expected": {"node": "shape", "holds": {"/value/cents": 6}},
                "found": {"port": "main", "holds": {"/value/cents": 5}}
            }]),
        ),
        (
            "a status and a token missed",
            json!([
                {"at": "/expect/status", "expected": "failed", "found": "completed"},
                {"at": "/expect/tokens/0", "expected": {"node": "refund"}}
            ]),
        ),
    ] {
        assert_eq!(differences(name), found, "{name}");
    }
}

/// A token fits an entry where it is of the entry's node, on its port where it names one, and its payload holds, at each of the entry's pointers, a value equal to the entry's, however a number is written and with no value changing its type; a pointer that leads nowhere equals nothing, and what is found in the entry's stead leaves it out (scenario §5, §6, types §2.6).
///
/// Scenario: `thin` is rehearsed with 5 cents, expecting: `route`'s token on `big`; `shape`'s holding 5 cents written `5.0`; `shape`'s holding 5 cents written as the text `"5"`; and `shape`'s holding null at `/value/none`, which its payload does not have.
///
/// Expected behavior:
/// - `route`'s on `big` is a difference, with nothing found, since `route` emitted on `small` alone;
/// - `5.0` fits, and finds no difference;
/// - `"5"` is a difference, which found the number 5;
/// - null at `/value/none` is a difference, which found `shape`'s token on `main` and holds nothing at that pointer.
#[test]
fn a_token_fits_where_its_node_its_port_and_what_its_payload_holds_are_the_entry_s() {
    for (name, found) in [
        (
            "a token on another port",
            json!([{"at": "/expect/tokens/0", "expected": {"node": "route", "port": "big"}}]),
        ),
        ("cents written 5.0", json!([])),
        (
            "cents written as text",
            json!([{
                "at": "/expect/tokens/0",
                "expected": {"node": "shape", "holds": {"/value/cents": "5"}},
                "found": {"port": "main", "holds": {"/value/cents": 5}}
            }]),
        ),
        (
            "a pointer that leads nowhere",
            json!([{
                "at": "/expect/tokens/0",
                "expected": {"node": "shape", "holds": {"/value/none": null}},
                "found": {"port": "main", "holds": {}}
            }]),
        ),
    ] {
        assert_eq!(differences(name), found, "{name}");
    }
}

/// A number that an entry holds equals the payload's of the same value however each is written, past what the reader makes of a scenario's numbers: the comparison is the one equality of values, not a comparison of how each is written (types §2.6).
///
/// Scenario: `thin` is rehearsed with 5 cents, its scenario's expectation set past the reader to `shape`'s token holding at `/value/cents` the number `5.0`, held as a floating-point number, which the payload holds as the integer 5.
///
/// Expected behavior:
/// - the entry's value is held as a floating-point number;
/// - the rehearsal ends and finds no difference.
#[test]
fn a_number_held_as_a_fraction_equals_the_payload_s_written_whole() {
    let mut fitted = fitted("small");
    let expect = json!({"tokens": [{"node": "shape", "holds": {"/value/cents": 5.0}}]});
    fitted.scenario.expect = serde_json::from_value(expect).unwrap();
    let expect = fitted.scenario.expect.as_ref().unwrap();
    let holds = expect.tokens.as_ref().unwrap()[0].holds.as_ref().unwrap();
    assert!(holds.values().all(Value::is_f64), "{holds:?}");

    let rehearsed = rehearse(&fitted).unwrap();

    let Rehearsed::Ended {
        scenario: _,
        arrivals: _,
        record: _,
        differences,
    } = rehearsed
    else {
        panic!("{rehearsed:?}");
    };
    assert!(differences.is_empty(), "{differences:?}");
}
