// SPDX-License-Identifier: Apache-2.0
//! J1 and J2 of local §8 at the ending that `a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice` leaves out: a server ended by force after the store kept a hand-out and before it is answered. The reply is lost with the server, so no worker has the attempt, and it ends as lost (worker §4): the server that starts hands it to nobody, and settles it 90 seconds after its hand-out. The machine then asks for the next attempt, where the refund's manifest allows one more.

use graphs::ErrorType;
use kinegraph_runner::{Case, Observed, PhaseSeen, cases, observed};
use runs::record::Worker;

use super::{go_on_until_ended, taken_of, up_to, writes_of};
use crate::driver::{asked, go_on, handed, ran_read, take_of};
use crate::kept::Over;
use crate::limits::{after, make_live};
use crate::plants::{Ending, Method};
use crate::{Server, case};

/// How long an attempt at the refund may take, in seconds: longer than the 90 with no beat after which it is lost, so that it does not time out first.
const TIMEOUT: u32 = 300;

/// The most attempts at the refund that its manifest allows, the lost ones among them (machine §5.3).
const ATTEMPTS: u32 = 3;

/// A server that is ended after the store kept a hand-out, before it is answered, loses that attempt, once, and nothing else: the server that starts hands it to nobody, settles it as lost 90 seconds after its hand-out, and takes the run to its end (J1, J2; worker §4).
///
/// Scenario: of each of the runners' suite's five cases, the refund taking 300 seconds, a run is driven to its end once for each of the hand-outs that the store keeps of it, one of the first case and three each of the two whose refund fails: its first server is ended by force after the store kept that hand-out, before it is answered; a second server starts over the same store with the first's clock, a worker takes with no wait, and the clock is moved to the instant at which the task next wakes; then the second server drives the run on, its worker settling each attempt after that one as the case says of its number.
///
/// Expected behavior:
/// - no worker holds the attempt as the first server is ended, the second server hands nothing to the worker that takes, and its task next wakes 90 seconds after the hand-out;
/// - the ended run's record holds the attempt with the worker, by its name and its build, and the instant of its hand-out, as the store kept them, and as failed with `attempt.lost` 90 seconds after that instant;
/// - the run asks for its attempts 1, 2 and on, each once: for two where the case asks for one, since another follows the lost one, and for three where the case asks for three, since the lost one counts among the three that the refund's manifest allows;
/// - the store keeps one hand-out and one settlement for each attempt, and its steps take the run's occurrences 1, 2, 3 and on, each once and in that order: the start, and the settlement of each attempt;
/// - the run ends as the case says, with the firings and the tokens that it says; but where the third attempt is the one lost, no other follows, and the run ends as that of the case whose refund fails three times, its refund failed with `attempt.lost`;
/// - twelve runs are started: one of each case, for the writes that the store keeps of it, and one for each of the seven hand-outs.
#[test]
fn a_server_ended_after_a_kept_hand_out_loses_that_attempt_once_and_nothing_else() {
    assert_eq!(ended_after_each_hand_out(&Over::Sqlite), 12);
}

/// Holds J1 and J2 of each of the runners' suite's cases, whose servers' stores `over` gives, at each hand-out of its run, and returns how many runs it started.
pub(super) fn ended_after_each_hand_out(over: &Over<'_>) -> i64 {
    let mut started = 0;
    for case in cases() {
        let writes = writes_of(over, &case);
        started += 1;
        let hand_outs: Vec<u32> = (1..)
            .zip(&writes)
            .filter(|(_, method)| **method == Method::HandOut)
            .map(|(at, _)| at)
            .collect();
        let attempts = u32::try_from(hand_outs.len()).unwrap();
        for (lost, at) in (1..).zip(hand_outs) {
            let attempts = attempts.max(lost + 1).min(ATTEMPTS);
            ended_after_a_hand_out(over, &case, at, (lost, attempts));
            started += 1;
        }
    }
    started
}

/// Holds that a run of `case`, over the store that `over` gives, whose first server is ended by force after the store kept its write `at`, the hand-out of attempt `lost`, loses that attempt once and nothing else, and asks for `attempts` attempts.
fn ended_after_a_hand_out(over: &Over<'_>, case: &Case, at: u32, (lost, attempts): (u32, u32)) {
    let said = format!("{}, attempt {lost} lost", case.name);
    let first = Server::over(over.store());
    make_live(&first, TIMEOUT);
    first.store.end_at(at, Ending::After);
    over.run(async {
        let (runner, task) = first.going();
        let run = first.start(&runner, case).await;
        let mut in_hand = Vec::new();
        go_on_until_ended(&first, (&runner, &task), case, &run, &mut in_hand).await;
        assert!(first.store.was_ended(), "{said}");
        assert_eq!(in_hand, Vec::new(), "{said}");
        let handed_out = first.now();
        let limit = after(handed_out, 90);
        let second = first.again();
        let (runner, _task) = second.going();
        assert_eq!(handed(&runner).await, Vec::new(), "{said}");
        assert_eq!(runner.idle().await, Ok(Some(limit)), "{said}");
        second.move_to(limit);
        go_on(&second, &runner, case, &run, &mut in_hand)
            .await
            .unwrap();

        let ran = ran_read(&second, &run).await;
        let mut firings = ran.record.firings.iter();
        let refund = firings.find(|firing| firing.node.0 == "refund").unwrap();
        let tried = &refund.work.as_ref().unwrap().attempts;
        let kept = (tried.iter())
            .find(|attempt| attempt.attempt.get() == lost)
            .unwrap();
        let taking = take_of(None, 1);
        let worker = Worker {
            name: taking.name,
            build: taking.build,
        };
        assert_eq!(kept.worker, Some(worker), "{said}");
        assert_eq!(kept.handed_out_at, Some(handed_out), "{said}");
        assert_eq!(kept.ended_at, Some(limit), "{said}");
        let failure = (kept.failure.as_ref()).map(|failure| failure.error.error_type.0.as_str());
        assert_eq!(failure, Some("attempt.lost"), "{said}");

        let numbers: Vec<u32> = (asked(&second, &run).iter())
            .map(|attempt| attempt.attempt.get())
            .collect();
        assert_eq!(numbers, (1..=attempts).collect::<Vec<_>>(), "{said}");
        for method in [Method::HandOut, Method::RecordSettled] {
            let written = second.store.written();
            let kept = written.iter().filter(|written| written.method == method);
            assert_eq!(kept.count(), numbers.len(), "{said}: {method:?}");
        }
        let taken = taken_of(&second, &run);
        assert_eq!(taken, up_to(numbers.len() + 1), "{said}");

        let (seen, expected) = (observed(&ran), expected(case, lost));
        assert_eq!(seen.run, expected.run, "{said}");
        assert_eq!(seen.firings, expected.firings, "{said}");
        assert_eq!(seen.tokens, expected.tokens, "{said}");
    });
}

/// Returns what a run of `lossy`, whose attempt `lost` at the refund is lost, gives of its end, its firings and its tokens: what the case says, since the attempts after the lost one settle as it says; or, where no attempt follows the lost one, what the case whose three attempts fail says, with `attempt.lost` as the refund's error.
fn expected(lossy: &Case, lost: u32) -> Observed {
    if lost < ATTEMPTS {
        return lossy.expected.clone();
    }
    let mut expected = case("thin_failed").expected;
    for firing in &mut expected.firings {
        if firing.node == "refund" {
            firing.phase = PhaseSeen::Failed {
                error: ErrorType("attempt.lost".to_owned()),
            };
        }
    }
    expected
}
