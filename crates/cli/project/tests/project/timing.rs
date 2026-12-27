// SPDX-License-Identifier: Apache-2.0
//! The time that the programs a leaf starts share: a program that has not ended when it is up is ended, whether or not its streams are open, and a program is not started once it is up.

use std::time::Duration;

use kinegraph_cli_project::{Heard, OUT_BYTES, Patience, Said, heard};

use crate::shared::folder;

/// The time that the programs of these tests share; each program that outlives it would run 60 times as long.
const TIME: Duration = Duration::from_secs(1);

/// Returns `script`, run by `/bin/sh`, as a worker's command.
fn shell(script: &str) -> [String; 4] {
    ["/bin/sh", "-c", script, "sh"].map(str::to_owned)
}

/// A program that has not ended when the time is up is ended, with what it said before; and one that has closed both of its streams and runs on is ended too.
///
/// Scenario: `/bin/sh` writes `waiting` on standard error and then waits a minute, with a time of one second; then, with a time of its own, closes both of its streams and waits a minute.
///
/// Expected behavior:
/// - each is `TimeUp`, the first having said `waiting`, and the second nothing;
/// - neither waits the minute: the time of the leaf is the test's own limit, so a program that is waited for to its end fails it.
#[test]
fn a_program_that_runs_past_the_time_is_ended_whether_or_not_its_streams_are_open() {
    let folder = folder("past");

    let open = heard(
        &folder,
        &shell("echo waiting >&2; exec sleep 60"),
        &[],
        &Patience::new(TIME),
        OUT_BYTES,
    );
    let closed = heard(
        &folder,
        &shell("exec >&- 2>&-; exec sleep 60"),
        &[],
        &Patience::new(TIME),
        OUT_BYTES,
    );

    assert_eq!(
        open,
        Heard::TimeUp {
            said: Said {
                lines: vec!["waiting".to_owned()],
                count: 1,
            },
        }
    );
    assert_eq!(
        closed,
        Heard::TimeUp {
            said: Said::default(),
        }
    );
}

/// The programs that one patience times share its time, counted from the first one's start, and none is started once it is up.
///
/// Scenario: one patience of a second times a program that ends at once, then one that waits a minute, then a third, which would end at once.
///
/// Expected behavior:
/// - the first ended;
/// - the second is `TimeUp`;
/// - the third is `TimeUp` with nothing said: it was not started.
#[test]
fn programs_share_one_time_and_none_starts_once_it_is_up() {
    let folder = folder("shared");
    let patience = Patience::new(TIME);

    let first = heard(&folder, &shell("exit 0"), &[], &patience, OUT_BYTES);
    let second = heard(&folder, &shell("exec sleep 60"), &[], &patience, OUT_BYTES);
    let third = heard(
        &folder,
        &shell("echo started >&2"),
        &[],
        &patience,
        OUT_BYTES,
    );

    assert!(matches!(first, Heard::Ended(_)), "{first:?}");
    assert!(matches!(second, Heard::TimeUp { said: _ }), "{second:?}");
    assert_eq!(
        third,
        Heard::TimeUp {
            said: Said::default(),
        }
    );
}
