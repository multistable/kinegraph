// SPDX-License-Identifier: Apache-2.0
//! `read`'s reply written from the texts that a store keeps of a record's parts (API §7.1, record §7): each text passed on as it was kept, a part of a kind that names no list left out, and a text that is not one JSON value refused. That the reply is the typed one's, byte for byte, for every record that the machine makes, the machine's tests hold.

use std::num::NonZeroU64;

use kinegraph_runs::record::{PartKind, PartText};
use kinegraph_runs::{NotJson, ReadReply};

/// Returns the number `number`.
fn number(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// Returns a part of `kind` whose text is `text`, changed at 2.
fn part(kind: PartKind, text: &str) -> PartText {
    PartText {
        kind,
        name: "a".to_owned(),
        place: "a".to_owned(),
        changed: number(2),
        text: text.to_owned(),
    }
}

/// Each part's text goes out as it was kept: a member that this build does not know, and the text's own spacing, are passed on; a part of one of the lists that this build does not write is written in its list; a part of a kind that names no list is left out, and refuses nothing.
///
/// Scenario: the reply at 2 is written from a part of the run's own fields and a firing, each of whose texts holds a member `later` and a space after each colon and comma; a part of kind `messages`; and a part of kind `elsewhere`.
///
/// Expected behavior:
/// - the reply holds each text as it was kept, the message in `messages`, and nothing of `elsewhere`.
#[test]
fn a_text_goes_out_as_it_was_kept() {
    let kept = [
        part(PartKind::RUN, r#"{"status": "running", "later": {"x": 1}}"#),
        part(PartKind::FIRINGS, r#"{"node": "pay", "later": [1]}"#),
        part(PartKind::new("messages".to_owned()), r#"{"id":"m1"}"#),
        part(PartKind::new("elsewhere".to_owned()), r#"{"id":"e1"}"#),
    ];

    assert_eq!(
        ReadReply::written_from(number(2), &kept).as_deref(),
        Ok(concat!(
            r#"{"number":2,"run":{"status": "running", "later": {"x": 1}},"#,
            r#""firings":[{"node": "pay", "later": [1]}],"tokens":[],"messages":[{"id":"m1"}],"#,
            r#""receipts":[],"asked_jobs":[],"asked_approvals":[],"turn_summaries":[]}"#
        ))
    );
}

/// A part's text that is not one JSON value, or that nests deeper than anything that is read may, is refused, and one that nests that deep is passed on.
///
/// Scenario: the reply is written from a firing whose text is each of: `{`; `{} {}`; `{}x`; the empty text; lists nested one deeper than `nesting::DEEPEST`; and lists nested `nesting::DEEPEST` deep.
///
/// Expected behavior:
/// - each is refused as no JSON but the lists nested `nesting::DEEPEST` deep, which are written in `firings` as they were kept.
#[test]
fn a_text_that_is_not_one_json_value_is_refused() {
    let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let (deepest, past) = (nested(nesting::DEEPEST), nested(nesting::DEEPEST + 1));
    let answer = |text: &str| ReadReply::written_from(number(2), &[part(PartKind::FIRINGS, text)]);

    assert_eq!(
        ["{", "{} {}", "{}x", "", past.as_str()].map(answer),
        [const { Err(NotJson) }; 5]
    );
    assert!(
        answer(&deepest).is_ok_and(|reply| reply.contains(&format!(r#""firings":[{deepest}]"#)))
    );
}
