// SPDX-License-Identifier: Apache-2.0
//! An arrival: an emission as an occurrence, and what a state holds of one, the id that was taken and the token that it made, each written as a literal and read back from it; and a state that no arrival reached, whose text is read and written back as it stands.

use graphs::Name;
use kinegraph_runs::state::TokenId;
use kinegraph_runs::{ArrivalId, Emitted, Firing, Occurrence, State, Tag, Taken, TimerKey, Token};
use serde_json::{Value, json};

use crate::literals::{read, written};

/// The text of a state that no arrival reached: of a run that waits at `pause`, after its attempt at `refund` was made again.
pub(crate) const NO_ARRIVAL: &str = r#"{"edition":1,"revision":"sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","run":"run-1","space":"shop","started_at":"2026-12-21T09:30:00Z","trigger":"on_order","input":{"order":"A-1"},"firings":[{"node":"on_order","tag":"[]","phase":"succeeded","ports":["main"]},{"node":"pause","tag":"[]","phase":"running"},{"node":"refund","tag":"[]","phase":"running"}],"tokens":[{"id":"firing","node":"on_order","port":"main","tag":"[]","payload":{"order":"A-1"}}],"taken":[{"occurrence":"attempt_settled","key":"[[\"run-1\",[\"refund\",[]]],1]"},{"occurrence":"timer_fired","key":"[\"run-1\",[\"rest\",[]],\"wait\",1]"}],"jobs":[{"key":"[\"run-1\",[\"refund\",[]]]","node":"refund","tag":"[]","attempt":2,"config":{"amount":12.5},"secrets":[]}],"timers":[{"key":"[\"run-1\",[\"pause\",[]],\"wait\",1]","name":"wait","node":"pause","tag":"[]","set_at":"2026-12-21T09:30:00Z","at":"2026-12-21T10:30:00Z"}],"status":"running"}"#;

/// Returns the state of [`NO_ARRIVAL`] with a token that an arrival made on the port `packed` of `pack`, and the arrival's id taken, or none where the text is not read.
fn arrived() -> Option<State> {
    let mut state: State = serde_json::from_str(NO_ARRIVAL).ok()?;
    let id = ArrivalId("packed-1".to_owned());
    state.taken.insert(Taken::Arrival { id: id.clone() });
    state.tokens.push(Token {
        id: TokenId::Arrival(id),
        node: Name("pack".to_owned()),
        port: Name("packed".to_owned()),
        tag: Tag("[]".to_owned()),
        payload: json!({"boxes": 2}),
    });
    Some(state)
}

/// An emission is written with the id that its emitter gave, its firing's node and tag beside it, its port and its payload; it is read back from that, past a member that it does not know, and refused where one of its own is not there, or as a list of its members, since its firing's are among its own.
///
/// Scenario: an emission `packed-1` on the port `packed` of the firing of `pack` is written; its literal is read, and read with a member `note` added; it is read with each of its members but `occurrence` taken out in turn; and it is read as the list of its members, in the order in which they are written.
///
/// Expected behavior:
/// - it is written as its literal, under `occurrence` as `emitted`;
/// - the literal, and the one with a member more, read back as the emission;
/// - each that lacks a member is refused, and so is the list, while a timer that fired is read from its own.
#[test]
fn an_emission_is_written_as_its_literal_and_read_back_from_it() {
    let emission = Occurrence::Emitted(Emitted {
        id: ArrivalId("packed-1".to_owned()),
        firing: Firing {
            node: Name("pack".to_owned()),
            tag: Tag("[]".to_owned()),
        },
        port: Name("packed".to_owned()),
        payload: json!({"boxes": 2}),
    });
    let literal = json!({
        "occurrence": "emitted",
        "id": "packed-1",
        "node": "pack",
        "tag": "[]",
        "port": "packed",
        "payload": {"boxes": 2},
    });
    let mut noted = literal.clone();
    noted["note"] = json!(1);

    assert_eq!(written(&emission), literal);
    assert_eq!(read::<Occurrence>(&literal), Some(emission.clone()));
    assert_eq!(read::<Occurrence>(&noted), Some(emission));
    for member in ["id", "node", "tag", "port", "payload"] {
        let mut without = literal.clone();
        without.as_object_mut().unwrap().remove(member);
        assert_eq!(read::<Occurrence>(&without), None, "{member}");
    }
    let list = json!(["emitted", "packed-1", "pack", "[]", "packed", {"boxes": 2}]);
    assert_eq!(read::<Occurrence>(&list), None);
    let fired = Occurrence::TimerFired {
        key: TimerKey("k".to_owned()),
    };
    assert_eq!(read(&json!(["timer_fired", "k"])), Some(fired));
}

/// What a state holds of an arrival is written by the arrival's id, and read back as it was written: the id that was taken under the one word `arrival`, after every other id, and the id of the token that it made as an object of that word.
///
/// Scenario: a state of a run that took an attempt's settlement and a timer's firing takes an arrival, `packed-1`, which makes a token on `packed` of `pack`; it is written, and what it writes is read.
///
/// Expected behavior:
/// - the last of `taken` is `{"occurrence": "arrival", "id": "packed-1"}`;
/// - the last of `tokens` has the id `{"arrival": "packed-1"}`, beside its node, its port, its tag and its payload;
/// - what was written is read back as the state.
#[test]
fn what_a_state_holds_of_an_arrival_is_written_by_its_id_and_read_back() {
    let state = arrived();
    let literal = state.as_ref().map(written).unwrap();
    let last = |list: &str| {
        literal[list]
            .as_array()
            .and_then(|list| list.last())
            .cloned()
    };

    assert_eq!(
        last("taken"),
        Some(json!({"occurrence": "arrival", "id": "packed-1"}))
    );
    assert_eq!(
        last("tokens"),
        Some(json!({
            "id": {"arrival": "packed-1"},
            "node": "pack",
            "port": "packed",
            "tag": "[]",
            "payload": {"boxes": 2},
        }))
    );
    assert_eq!(read::<State>(&literal), state);
}

/// A state that no arrival reached holds no word of one: its text is read, and written back as the same text.
///
/// Scenario: the text of a state of a run that waits, with a token that a firing emitted, two ids taken, an open job and an open timer, is read and written.
///
/// Expected behavior:
/// - what is written is the text, byte for byte.
#[test]
fn a_state_that_no_arrival_reached_is_read_and_written_as_it_stands() {
    let state: State = serde_json::from_str(NO_ARRIVAL).unwrap();
    assert_eq!(serde_json::to_string(&state).unwrap(), NO_ARRIVAL);
}

/// What a state holds of an arrival is refused where it is not written so.
///
/// Scenario: the literal of the state with an arrival is read with the arrival's token's id written as the word alone, with that id's member holding a number, and with the taken id first among the taken.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn what_a_state_holds_of_an_arrival_and_is_not_written_so_is_refused() {
    let literal = arrived().as_ref().map(written).unwrap();
    let with = |at: &str, value: Value| {
        let mut changed = literal.clone();
        *changed.pointer_mut(at).unwrap() = value;
        changed
    };
    let mut taken = literal["taken"].as_array().cloned().unwrap();
    taken.rotate_right(1);
    for (case, refused) in [
        ("the word alone", with("/tokens/1/id", json!("arrival"))),
        (
            "an id that is a number",
            with("/tokens/1/id", json!({"arrival": 1})),
        ),
        (
            "the arrival's id first",
            with("/taken", Value::Array(taken)),
        ),
    ] {
        assert_eq!(read::<State>(&refused), None, "{case}");
    }
}
