// SPDX-License-Identifier: Apache-2.0
//! The runner's look at its runs (Temporal runner §8), of which the first row of the page's table alone is built: a start whose run is pending, which may have no program, has its program started.

use std::time::Duration;

use kept_starts::{KeptStarts, NotRead};
use runner::{Clock, Runner};

use super::runner::TemporalRunner;

/// How long after a look the next one is (Temporal runner §8).
pub(crate) const LOOKED_AGAIN: Duration = Duration::from_mins(5);

/// Looks at once, and then [`LOOKED_AGAIN`] after each look ends, on `clock`, for as long as it is polled.
pub(super) async fn looking(store: &impl KeptStarts, runner: &TemporalRunner, clock: &impl Clock) {
    let mut said = Said::Not;
    loop {
        said = looked(store, runner, said).await;
        clock.until(clock.now().later_by(LOOKED_AGAIN)).await;
    }
}

/// Whether a list that the store cannot read back was said across the looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said {
    /// It was not said.
    Not,
    /// It was said once, and is not said again.
    Once,
}

/// Starts the program of each start of `store` whose run is pending, through `runner`, one after another in the order of the port's list: a program that was started already counts as carried out, and a start whose program is not started is said by the runner, and taken again by the next look. A list that the store did not serve is said at `warn` at each look; one that it cannot read back, at `error`, once across the looks, `said` saying whether it was, and the look then carries out no start of any space, since the port answers the list whole. Returns whether such a list was said.
async fn looked(store: &impl KeptStarts, runner: &TemporalRunner, said: Said) -> Said {
    match store.pending().await {
        Ok(pending) => {
            for start in pending {
                let _ = runner.carry_out(&start.space, &start.run).await;
            }
            said
        }
        Err(NotRead::Unavailable) => {
            log::warn!(
                "the starts of pending runs are not listed: the store did not serve the call; the next look lists them again"
            );
            said
        }
        Err(NotRead::Unreadable) => match said {
            Said::Not => {
                log::error!(
                    "the starts of pending runs are not listed: the store cannot read back what it holds of them; each look lists them again, and this is said once"
                );
                Said::Once
            }
            Said::Once => Said::Once,
        },
    }
}
