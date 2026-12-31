// SPDX-License-Identifier: Apache-2.0
//! J1 and J2 of local §8, however often a server is ended: a run whose servers are ended by force at writes that are drawn, one after another over one store, each server that starts going on from where the store holds the run (local §6). A run that no server's end stops says what each of the draws must give.

use kinegraph_runner::{Case, Ran};
use proptest::prop_assert_eq;
use proptest::sample::subsequence;
use proptest::test_runner::{Config, TestRunner};

use super::{ended_at, up_to, writes_of};
use crate::case;
use crate::kept::Over;
use crate::plants::{Ending, Method};

/// How many runs with drawn endings the property makes of each case.
const DRAWS: u32 = 12;

/// Two waits of 30 seconds after a start, `late` and `early`, each followed by a wait of a second: both timers of each pair fire at one instant, so the runner records two occurrences before it takes the first of them.
const TWO_AT_ONCE: &str = r#"{
  "kinegraph": 1,
  "name": "two-at-once",
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "late", "kind": "wait@1", "with": {"duration_seconds": 30}},
    {"id": "early", "kind": "wait@1", "with": {"duration_seconds": 30}},
    {"id": "after_late", "kind": "wait@1", "with": {"duration_seconds": 1}},
    {"id": "after_early", "kind": "wait@1", "with": {"duration_seconds": 1}}
  ],
  "edges": [
    {"from": "start", "to": "late"},
    {"from": "start", "to": "early"},
    {"from": "late", "to": "after_late"},
    {"from": "early", "to": "after_early"}
  ],
  "output": {"done": true}
}"#;

/// However often a run's server is ended, and at whatever writes, every occurrence recorded is taken once, in the order of its number, and the run's record is what it is with no server ended (J1, J2).
///
/// Scenario: of four cases that record four occurrences or five, the runners' suite's two whose refund fails and is tried again, its two waits, and two waits whose timers fire at one instant, so that two occurrences are recorded before either is taken, twelve runs each are driven to their end. The servers of each run are ended by force two to five times, each at a drawn write of it: before the store keeps the write, where two may be ended at one write, or after the store kept it and before it is answered; a new server starts each time over the same store, with the clock of the one before it, and a last one drives the run to its end, its worker settling first each job whose settlement was not answered. No server is ended after the store kept a hand-out, whose attempt would be lost. Over SQLite, where each draw has a store of its own, a failing draw is made smaller by leaving endings out, and prints the endings that are left.
///
/// Expected behavior:
/// - of a run that no server's end stops, and of each of the drawn ones, the steps that the store keeps take the occurrences 1, 2, 3 and on, each once and in that order, and each drawn run takes as many as that one;
/// - the record of each drawn run is, whole, that of the run that no server's end stops, its number and each of its instants with it, but for the run's own id; and so are its commands, in their order.
#[test]
fn a_server_ended_at_drawn_writes_takes_each_occurrence_once_and_in_its_order() {
    let _ = ended_at_drawn_writes(&Over::Sqlite);
}

/// Holds J1 and J2 of runs whose servers, over the stores that `over` gives, are ended at drawn writes, and returns how many runs it started: of each case one for its writes, one for what the drawn ones must give, and [`DRAWS`].
pub(super) fn ended_at_drawn_writes(over: &Over<'_>) -> i64 {
    // Its `expected` is that of `two_waits`, which is not true of it, and which nothing here reads.
    let two_at_once = Case {
        name: "two_at_once",
        document: TWO_AT_ONCE,
        ..case("two_waits")
    };
    let cases = [
        case("thin_retried"),
        case("thin_failed"),
        case("two_waits"),
        two_at_once,
    ];
    // Over Postgres a drawn run that failed may stay live in the one schema, where a smaller draw would find it.
    let max_shrink_iters = match over {
        Over::Sqlite => u32::MAX,
        Over::Postgres(_) => 0,
    };
    let config = Config {
        max_shrink_iters,
        ..Config::with_cases(DRAWS)
    };
    let mut started = 0;
    for case in &cases {
        let writes = writes_of(over, case);
        let at_once = writes
            .windows(2)
            .any(|two| *two == [Method::RecordFired; 2]);
        assert_eq!(at_once, case.name == "two_at_once", "{}", case.name);
        let (unended, numbers) = ended_at(over, case, &[]);
        assert_eq!(numbers, up_to(numbers.len()), "{}", case.name);
        assert!(numbers.len() >= 4, "{}: {numbers:?}", case.name);
        let drawn = TestRunner::new(config.clone()).run(
            &subsequence(endings_of(&writes), 2..=5),
            |drawn| {
                let (ran, taken) = ended_at(over, case, &drawn);
                prop_assert_eq!(&taken, &numbers);
                prop_assert_eq!(written(&ran), written(&unended));
                Ok(())
            },
        );
        assert_eq!(drawn, Ok(()), "{}", case.name);
        started += 2 + i64::from(DRAWS);
    }
    started
}

/// Returns each ending that may be drawn of a run whose kept writes are `writes`, in the order in which one after another can come: at each write, before the store keeps it, given twice, since a second server may be ended there too, and then after the store kept it, but where it is a hand-out.
fn endings_of(writes: &[Method]) -> Vec<(u32, Ending)> {
    (1..)
        .zip(writes)
        .flat_map(|(at, method)| {
            let after = (*method != Method::HandOut).then_some((at, Ending::After));
            [(at, Ending::Before); 2].into_iter().chain(after)
        })
        .collect()
}

/// Returns the record and the commands of `ran` as text, whole, with the run's own id written `run` wherever they hold it, so that those of two runs are compared.
fn written(ran: &Ran) -> String {
    format!("{:?} {:?}", ran.record, ran.commands).replace(&ran.run.0, "run")
}
