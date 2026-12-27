// SPDX-License-Identifier: Apache-2.0
//! How the server awaits what it serves on its one thread: its listening with its heartbeat, and the Temporal runner's serving beside its listening, with what stops that serving.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use tokio::time::{Instant, MissedTickBehavior, interval_at};

/// Awaits `serving`, polling `stopping` beside it until `serving` ends, and returns what `serving` gave: `stopping` stops the serving, and is not awaited past that.
pub(super) async fn carried<T>(
    serving: impl Future<Output = T>,
    stopping: impl Future<Output = ()>,
) -> T {
    let (mut serving, mut stopping) = (pin!(serving), pin!(stopping));
    let mut stopped = false;
    poll_fn(|context| {
        if !stopped && stopping.as_mut().poll(context).is_ready() {
            stopped = true;
        }
        serving.as_mut().poll(context)
    })
    .await
}

/// Awaits `first` and `second` together, and returns what each gave, once both have ended.
pub(super) async fn both<A: Future, B: Future>(first: A, second: B) -> (A::Output, B::Output) {
    let (mut first, mut second) = (pin!(first), pin!(second));
    let (mut left, mut right) = (None, None);
    poll_fn(|context| {
        if left.is_none()
            && let Poll::Ready(given) = first.as_mut().poll(context)
        {
            left = Some(given);
        }
        if right.is_none()
            && let Poll::Ready(given) = second.as_mut().poll(context)
        {
            right = Some(given);
        }
        match (left.take(), right.take()) {
            (Some(left), Some(right)) => Poll::Ready((left, right)),
            (first_given, second_given) => {
                left = first_given;
                right = second_given;
                Poll::Pending
            }
        }
    })
    .await
}

/// Awaits `served`, calling `beat` after each `period` in which it did not, and none once `served` has ended, and returns what `served` gave.
pub(super) async fn beating<T>(
    served: impl Future<Output = T>,
    period: Duration,
    mut beat: impl FnMut(),
) -> T {
    let mut served = pin!(served);
    let mut beats = interval_at(Instant::now() + period, period);
    beats.set_missed_tick_behavior(MissedTickBehavior::Delay);
    poll_fn(|context| {
        if let Poll::Ready(given) = served.as_mut().poll(context) {
            return Poll::Ready(given);
        }
        while beats.poll_tick(context).is_ready() {
            beat();
        }
        Poll::Pending
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::{Instant, sleep};

    use super::beating;
    use crate::serve::HEARTBEAT;

    /// A server beats after each 15 seconds in which it did not, and not once what it serves has ended (command line §1).
    ///
    /// Scenario: on a stopped clock, what is served ends after 40 seconds, and the server beats with its period.
    ///
    /// Expected behavior:
    /// - it beats twice, after 15 seconds and after 30, and not before 15;
    /// - it returns after 40 seconds, and beats no more.
    #[test]
    fn a_server_beats_after_each_15_seconds_until_what_it_serves_ends() {
        let stopped = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap();

        let (beats, ended) = stopped.block_on(async {
            let started = Instant::now();
            let mut beats = Vec::new();
            let served = sleep(Duration::from_secs(40));
            beating(served, HEARTBEAT, || beats.push(started.elapsed())).await;
            (beats, started.elapsed())
        });

        let seconds = Duration::from_secs;
        assert_eq!(beats, [seconds(15), seconds(30)]);
        assert_eq!(ended, seconds(40));
    }
}
