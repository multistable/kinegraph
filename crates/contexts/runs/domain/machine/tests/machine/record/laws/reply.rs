// SPDX-License-Identifier: Apache-2.0
//! `read`'s reply as a server writes it from the texts that its store keeps of a record's parts, laid beside the typed reply of the same record, for each record that the machine makes of a generated run (API §7.1, record §7).

use std::num::NonZeroU64;

use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use runs::record::{PartText, Record, RecordWrite};
use runs::{NotYetWritten, ReadReply};

use super::writes::writes;
use crate::laws::cases::cases;

/// Returns the bytes of the typed reply of `record`: the whole record where `after` is none, and otherwise the update after it, its run's own fields where they changed after it, and each firing and each token that changed after it.
fn typed(record: &Record, after: Option<NonZeroU64>) -> String {
    let changed = |changed: NonZeroU64| after.is_none_or(|after| changed > after);
    let reply = ReadReply {
        number: record.number,
        run: changed(record.run.changed).then(|| record.run.clone()),
        firings: (record.firings.iter())
            .filter(|firing| changed(firing.changed))
            .cloned()
            .collect(),
        tokens: (record.tokens.iter())
            .filter(|token| changed(token.changed))
            .cloned()
            .collect(),
        messages: NotYetWritten,
        receipts: NotYetWritten,
        asked_jobs: NotYetWritten,
        asked_approvals: NotYetWritten,
        turn_summaries: NotYetWritten,
    };
    serde_json::to_string(&reply).unwrap_or_default()
}

/// Returns the texts of `record`'s parts that a store gives for a read after `after`, or all of them where it is none, in the order in which a store gives them (`KeptRuns::parts`): by their kinds, then their places, then their names, each compared byte by byte.
fn kept(record: &Record, after: Option<NonZeroU64>) -> Vec<PartText> {
    let mut parts = RecordWrite::of(record, after).parts;
    let key = |part: &PartText| -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        (
            part.kind.as_str().as_bytes().to_vec(),
            part.place.as_bytes().to_vec(),
            part.name.as_bytes().to_vec(),
        )
    };
    parts.sort_by_key(key);
    parts
}

/// The reply written from a record's kept texts, given in a store's order, is the typed reply of the same record, byte for byte, whole and as the update after the record before it: no part is wrapped, renamed or put out of its order, and none is read back.
///
/// Scenario: 256 generated cases; for each write of each run's record, after a step or a hand-out, the reply is written from the texts of the record's parts, and from those of them that changed after the number of the record before it, each in the order in which a store gives them; and the typed reply is written of the same record, whole and as that update. The record before each write is laid whole too, so the record that the run's start wrote, with no firing, is among them.
///
/// Expected behavior:
/// - each reply written from texts is the typed reply's text, byte for byte.
#[test]
fn the_reply_written_from_kept_texts_is_the_typed_reply() {
    TestRunner::default()
        .run(&cases(), |case| {
            for write in writes(&case) {
                for (before, after) in write.pairs() {
                    for (record, from) in
                        [(before, None), (after, None), (after, Some(before.number))]
                    {
                        prop_assert_eq!(
                            ReadReply::written_from(record.number, &kept(record, from)),
                            Ok(typed(record, from))
                        );
                    }
                }
            }
            Ok(())
        })
        .unwrap();
}
