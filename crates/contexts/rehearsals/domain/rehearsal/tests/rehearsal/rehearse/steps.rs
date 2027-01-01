// SPDX-License-Identifier: Apache-2.0
//! The steps that a rehearsal made: each occurrence that it gave the machine, in the order given, at its instant, with the commands that its step asked for.

use kinegraph_rehearsal::{Steps, rehearse_steps};
use kinegraph_rehearsals::Rehearsed;
use kinegraph_runs::{Command, Instant, Occurrence};

use super::aids::{START, fitted};

/// A step as a test reads it: the occurrence's kind, its instant, and each command that it asked for.
pub(super) type Shown = (&'static str, Instant, Vec<String>);

/// Returns what rehearsing the scenario of the suite named `name` gives, and the steps that it made, each as the occurrence's kind, its instant, and each command that it asked for, by its kind, with the node and the number of an attempt.
#[cfg(test)]
pub(super) fn made(name: &str) -> (Rehearsed, Vec<Shown>) {
    let Steps { rehearsed, made } = rehearse_steps(&fitted(name)).unwrap();
    let shown = (made.into_iter())
        .map(|step| {
            let occurrence = match step.occurrence {
                Occurrence::Started(_) => "started",
                Occurrence::AttemptSettled {
                    key: _,
                    settlement: _,
                } => "attempt_settled",
                Occurrence::TimerFired { key: _ } => "timer_fired",
                Occurrence::Emitted(_) => "emitted",
                Occurrence::Message(_) => "message",
            };
            let commands = (step.commands.iter())
                .map(|command| match command {
                    Command::Run(attempt) => format!("run {} {}", attempt.node.0, attempt.attempt),
                    Command::Cancel { key: _ } => "cancel".to_owned(),
                    Command::SetTimer { key: _, at: _ } => "set_timer".to_owned(),
                    Command::Finish { key: _, ended: _ } => "finish".to_owned(),
                })
                .collect();
            (occurrence, step.at, commands)
        })
        .collect();
    (rehearsed, shown)
}

/// Returns the instant that `text` writes; the tests write only instants that are.
#[cfg(test)]
pub(super) fn instant(text: &str) -> Instant {
    text.parse().unwrap()
}

/// A rehearsal gives each occurrence that it gave the machine, in the order given, at the instant at which it was due, with the commands that its step asked for (scenario §4, machine §6).
///
/// Scenario: `thin` is rehearsed with 5 cents, so the run waits 30 days; and with 500 cents, its `refund` answered `shop.busy` and then an output, by a retry whose first wait is 1.5 seconds.
///
/// Expected behavior:
/// - with 5 cents, two steps: `started` at the start, asking `set_timer`; then `timer_fired` 30 days later, asking `finish`;
/// - with 500 cents, three steps: `started` at the start, asking `run` of `refund`'s attempt 1; its settlement at the same instant, asking attempt 2; and that one's settlement 1.5 seconds later, asking `finish`.
#[test]
fn a_rehearsal_gives_each_occurrence_in_order_with_its_step_s_commands() {
    let (_, small) = made("small");
    assert_eq!(
        small,
        [
            ("started", instant(START), vec!["set_timer".to_owned()]),
            (
                "timer_fired",
                instant("2000-01-31T00:00:00Z"),
                vec!["finish".to_owned()]
            ),
        ]
    );
    let (_, big) = made("busy, then an output");
    assert_eq!(
        big,
        [
            ("started", instant(START), vec!["run refund 1".to_owned()]),
            (
                "attempt_settled",
                instant(START),
                vec!["run refund 2".to_owned()]
            ),
            (
                "attempt_settled",
                instant("2000-01-01T00:00:01.5Z"),
                vec!["finish".to_owned()]
            ),
        ]
    );
}

/// A start that is refused makes no step, and a rehearsal that stops as `unanswered` gives each step through the one that asked for the attempt that nothing answers (scenario §6).
///
/// Scenario: `thin`, whose `input_schema` requires `cents`, is rehearsed with an empty event; and with 500 cents, with neither a stand-in nor an example for `refund`.
///
/// Expected behavior:
/// - the first stops as `refused`, with no step;
/// - the second stops as `unanswered`, with one step: `started` at the start, asking `run` of `refund`'s attempt 1.
#[test]
fn a_refused_start_makes_no_step_and_an_unanswered_one_ends_at_its_asking() {
    let (refused, none) = made("no event, expecting completed");
    assert!(
        matches!(
            refused,
            Rehearsed::Refused {
                scenario: _,
                refusal: _,
                arrivals: _,
                differences: _
            }
        ),
        "{refused:?}"
    );
    assert_eq!(none, []);
    let (unanswered, asked) = made("big, with no example, expecting failed");
    assert!(
        matches!(
            unanswered,
            Rehearsed::Unanswered {
                scenario: _,
                node: _,
                arrivals: _,
                record: _,
                differences: _
            }
        ),
        "{unanswered:?}"
    );
    assert_eq!(
        asked,
        [("started", instant(START), vec!["run refund 1".to_owned()])]
    );
}

/// A step that asks for nothing is given too: the rehearsal keeps each occurrence that it gave the machine, one whose step asks for no command among them, so law N2 counts it (scenario §4, §7).
///
/// Scenario: `a sooner` is rehearsed: a start and two waits after it, `b` of 60 seconds and then `a` of 30.
///
/// Expected behavior:
/// - three steps: `started` at the start, asking `set_timer` twice; `a`'s `timer_fired` 30 seconds on, asking nothing; and `b`'s `timer_fired` 60 seconds on, asking `finish`.
#[test]
fn a_step_that_asks_for_nothing_is_given_too() {
    let (_, sooner) = made("a sooner");
    assert_eq!(
        sooner,
        [
            (
                "started",
                instant(START),
                vec!["set_timer".to_owned(), "set_timer".to_owned()]
            ),
            ("timer_fired", instant("2000-01-01T00:00:30Z"), Vec::new()),
            (
                "timer_fired",
                instant("2000-01-01T00:01:00Z"),
                vec!["finish".to_owned()]
            ),
        ]
    );
}
