// SPDX-License-Identifier: Apache-2.0
//! What a record says of each message, for each message that arrives for a generated run (record §2.5, R1).

use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use runs::record::Message;
use runs::{MessageVerdict, Occurrence};

use super::writes::writes;
use crate::laws::cases::cases;

/// A record holds each message that its run took while it was live, in the order in which the machine took them, as it was written when it was taken: what the occurrence said of it, the verdict that the state holds, the step's instant, its payload but where a receive admitted it, and the number of the write that added it (record §2.5, R1); and none that arrived after the run's end.
///
/// Scenario: 256 generated cases; the messages of each record after a step are compared with those of the record before it, the occurrence and the state after it.
///
/// Expected behavior:
/// - each step but that of a message whose verdict the state took leaves the messages as they were, and so does each hand-out;
/// - the step of such a message adds it after them, written so;
/// - the ids and the verdicts of a record's messages are those of the state, in its order.
#[test]
fn a_record_adds_each_message_that_a_live_run_takes_as_it_was_judged() {
    TestRunner::default()
        .run(&cases(), |case| {
            for write in writes(&case) {
                let state = &write.step.state;
                let taken = write.state.as_ref().map_or(0, |state| state.messages.len());
                let mut expected = write.before.messages.clone();
                if let (Occurrence::Message(message), Some(judged)) =
                    (write.occurrence, state.messages.get(taken))
                {
                    let admitted = judged.verdict == MessageVerdict::Admitted;
                    expected.push(Message {
                        id: message.id.clone(),
                        r#for: message.r#for.clone(),
                        sender: message.sender.clone(),
                        verdict: judged.verdict,
                        at: write.at,
                        payload: (!admitted).then(|| message.payload.clone()),
                        changed: write.after.number,
                    });
                }
                for record in std::iter::once(&write.after).chain(&write.handed) {
                    prop_assert_eq!(&record.messages, &expected);
                }
                let written: Vec<_> = (write.after.messages.iter())
                    .map(|message| (&message.id, message.verdict))
                    .collect();
                let held: Vec<_> = (state.messages.iter())
                    .map(|message| (&message.id, message.verdict))
                    .collect();
                prop_assert_eq!(written, held);
            }
            Ok(())
        })
        .unwrap();
}
