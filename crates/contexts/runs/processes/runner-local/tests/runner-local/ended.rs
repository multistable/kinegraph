// SPDX-License-Identifier: Apache-2.0
//! J1 and J2 of local §8, over SQLite in memory: a server ended by force at each write of a run, before the write reaches the store and after the store kept it, and a server that starts again over the store, which goes on from the store alone (local §6).

use std::num::NonZeroU64;
use std::pin::pin;

use futures_util::future::select;
use kinegraph_runner::{Case, Observed, Ran, cases, observed};

use crate::driver::{go_on, ran};
use crate::plants::{Ending, Method};
use crate::{Server, on_one_thread};

/// Returns the methods of the writes that the store keeps of a run of `case` that no server's end stops, in their order.
fn writes_of(case: &Case) -> Vec<Method> {
    let server = Server::new();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, case).await;
        go_on(&server, &runner, case, &run, &mut Vec::new())
            .await
            .unwrap();
    });
    (server.store.written().iter())
        .map(|written| written.method)
        .collect()
}

/// Returns what was seen of a run of `case` whose first server is ended by force at write `number`, where `ending` says, and which a second server over the same store drives to its end; with the number of each occurrence that a kept step took, in the order kept.
fn ended_at(case: &Case, number: u32, ending: Ending) -> (Ran, Vec<NonZeroU64>) {
    let first = Server::new();
    first.store.end_at(number, ending);
    on_one_thread(async {
        let (runner, task) = first.going();
        let run = first.start(&runner, case).await;
        let mut in_hand = Vec::new();
        {
            let driven = pin!(go_on(&first, &runner, case, &run, &mut in_hand));
            let _ = select(driven, pin!(first.store.ended())).await;
        }
        assert!(
            first.store.was_ended(),
            "the first server was not ended at write {number}"
        );
        task.abort();
        let second = first.again();
        let (runner, _task) = second.going();
        go_on(&second, &runner, case, &run, &mut in_hand)
            .await
            .unwrap();
        let ran = ran(&second, &run);
        let taken = (second.store.written().into_iter())
            .filter(|written| written.method == Method::Step && written.run == run)
            .filter_map(|written| written.taken)
            .collect();
        (ran, taken)
    })
}

/// A step is whole or not there, and every occurrence recorded is taken once, in its order, however the server is ended (J1, J2).
///
/// Scenario: of each of the runners' suite's five cases, a run is driven to its end once for each write that the store keeps of it and for each of the two endings: its first server ended by force at that write, before the store keeps it or after it kept it and before it is answered; and a second server over the same store, with the first's clock, drives it on, its worker settling first each job whose settlement was not answered. One ending is left out: a server ended after the store kept a hand-out, before it is answered. No worker then holds the attempt, and this runner settles no attempt as failed of itself, so the run would never end.
///
/// Expected behavior:
/// - each run gives the observations and the commands, in their order, that the case says, each command once;
/// - the steps that the store keeps take the run's occurrences 1, 2, 3 and on, each once and in that order.
#[test]
fn a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice() {
    for case in cases() {
        let name = case.name;
        let writes = writes_of(&case);
        for (at, method) in (1..).zip(&writes) {
            for ending in [Ending::Before, Ending::After] {
                if *method == Method::HandOut && ending == Ending::After {
                    continue;
                }
                let (ran, taken) = ended_at(&case, at, ending);
                let seen = observed(&ran);
                let expected: &Observed = &case.expected;
                let at_write = format!("{name}, write {at} ({method:?}), {ending:?}");
                assert_eq!(seen.run, expected.run, "{at_write}");
                assert_eq!(seen.firings, expected.firings, "{at_write}");
                assert_eq!(seen.tokens, expected.tokens, "{at_write}");
                assert_eq!(seen.commands, expected.commands, "{at_write}");
                let count = u64::try_from(taken.len()).unwrap();
                let numbers: Vec<NonZeroU64> = (1..=count).filter_map(NonZeroU64::new).collect();
                assert_eq!(taken, numbers, "{at_write}");
            }
        }
    }
}
