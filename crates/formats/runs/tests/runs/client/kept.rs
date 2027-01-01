// SPDX-License-Identifier: Apache-2.0
//! `read`'s reply written from the texts that a store keeps of a record's parts (API §7.1, record §7): each text passed on as it was kept, each kind in its own list, a part of a kind that names no list left out, and a text that is not one JSON object, or a reply that would nest too deep, refused. That the reply is the typed one's, byte for byte, for every record that the machine makes, the machine's tests hold.

use std::num::NonZeroU64;

use kinegraph_runs::record::{PartKind, PartText};
use kinegraph_runs::{ReadReply, Unwritten};

/// Returns the number `number`.
fn number(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// Returns a part of the kind named `kind`, as a store reads a kind back, whose text is `text`, changed at 2.
fn of(kind: &str, text: &str) -> PartText {
    part(PartKind::new(kind.to_owned()), text)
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

/// Each part's text goes out as it was kept, in the list that its kind names: a member that this build does not know, and the spacing within the text, are passed on, and white space before and after it is not written; a message, and a part of each of the four lists that no runner of this build writes, is written in its own list; a part of a kind that names no list is left out, and its text, which is no JSON, refuses nothing.
///
/// Scenario: the reply at 2 is written from parts whose kinds are named as a store reads them back, by the texts that name the reply's members: a part of kind `elsewhere` whose text is no JSON; a part of the run's own fields and a firing, each of whose texts holds a member `later` and a space after each colon and comma, the firing's with white space before and after it; and one part of each of `messages`, `receipts`, `asked_jobs`, `asked_approvals` and `turn_summaries`, each with a text of its own.
///
/// Expected behavior:
/// - the reply holds the run's text and the firing's as they were kept, the firing's with no white space before or after it;
/// - `messages`, `receipts`, `asked_jobs`, `asked_approvals` and `turn_summaries` each hold the one text of its kind;
/// - nothing of `elsewhere` is in it, and it is not refused.
#[test]
fn a_text_goes_out_as_it_was_kept() {
    let kept = [
        of("elsewhere", "\u{feff}not { JSON"),
        of("run", r#"{"status": "running", "later": {"x": 1}}"#),
        of("firings", " \n{\"node\": \"pay\", \"later\": [1]}\t "),
        of("messages", r#"{"id":"m1"}"#),
        of("receipts", r#"{"id":"r1"}"#),
        of("asked_jobs", r#"{"id":"j1"}"#),
        of("asked_approvals", r#"{"id":"a1"}"#),
        of("turn_summaries", r#"{"id":"s1"}"#),
    ];

    assert_eq!(
        ReadReply::written_from(number(2), &kept).as_deref(),
        Ok(concat!(
            r#"{"number":2,"run":{"status": "running", "later": {"x": 1}},"#,
            r#""firings":[{"node": "pay", "later": [1]}],"tokens":[],"#,
            r#""messages":[{"id":"m1"}],"receipts":[{"id":"r1"}],"asked_jobs":[{"id":"j1"}],"#,
            r#""asked_approvals":[{"id":"a1"}],"turn_summaries":[{"id":"s1"}]}"#
        ))
    );
}

/// Returns an object that nests `depth` deep, 1 or more: `{}` within as many objects as it takes, each under `a`.
fn nested(depth: usize) -> String {
    let within = depth.saturating_sub(1);
    format!("{}{{}}{}", r#"{"a":"#.repeat(within), "}".repeat(within))
}

/// A part's text that is not one JSON object is refused, for the run's own fields as for a list's item; and so is a reply that would nest deeper than anything that is read may, while one that nests that deep is written.
///
/// Scenario: the reply is written from a part of the run's own fields, and from a firing, whose text is each of: `{`; `{} {}`; `{}x`; the empty text; `null`; `5`; `[]`; and `"{}"`. Then from a part of the run's own fields whose text is an object that nests 255 deep, and one 256 deep; and from a firing whose text is an object that nests 254 deep, and one 255 deep. The reply's own object holds the run's fields, and its list of firings holds a firing, so the first of each pair makes a reply that nests `nesting::DEEPEST` deep, and the second one deeper.
///
/// Expected behavior:
/// - each text that is no one JSON object is refused, of either kind;
/// - the object whose reply nests `nesting::DEEPEST` deep is written as it was kept, of either kind, and the one a level deeper is refused.
#[test]
fn a_text_that_is_not_one_json_object_is_refused() {
    let answer = |kind: &PartKind, text: &str| {
        ReadReply::written_from(number(2), &[part(kind.clone(), text)])
    };
    let texts = ["{", "{} {}", "{}x", "", "null", "5", "[]", "\"{}\""];

    for kind in [PartKind::RUN, PartKind::FIRINGS] {
        assert_eq!(
            texts.map(|text| answer(&kind, text)),
            [const { Err(Unwritten) }; 8],
            "{kind:?}"
        );
    }
    let (run, firing) = (nested(nesting::DEEPEST - 1), nested(nesting::DEEPEST - 2));
    assert!(
        answer(&PartKind::RUN, &run).is_ok_and(|reply| reply.contains(&format!(r#""run":{run},"#)))
    );
    assert!(
        answer(&PartKind::FIRINGS, &firing)
            .is_ok_and(|reply| reply.contains(&format!(r#""firings":[{firing}]"#)))
    );
    assert_eq!(
        [
            answer(&PartKind::RUN, &nested(nesting::DEEPEST)),
            answer(&PartKind::FIRINGS, &nested(nesting::DEEPEST - 1)),
        ],
        [Err(Unwritten), Err(Unwritten)]
    );
}
