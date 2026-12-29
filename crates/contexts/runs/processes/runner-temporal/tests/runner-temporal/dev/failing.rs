// SPDX-License-Identifier: Apache-2.0
//! What a test that waits on a development server says where it fails: the step of the rig in which its limit passed, how its server stands, and the end of what the server wrote.

use std::any::Any;
use std::future::pending;
use std::net::TcpListener;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use crate::dev_process::{DevProcess, READY, TRIED_AGAIN, last_lines};
use crate::limits::{begins, within};

/// The limit that each test here lets pass.
const LIMIT: Duration = Duration::from_millis(10);

/// Returns what a test says that begins the steps `steps`, one after another, and stands in the last until its limit passes.
fn said_of(steps: &[&'static str]) -> String {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let stands = async {
        for step in steps {
            begins(step);
        }
        pending::<()>().await;
    };
    let failed = catch_unwind(AssertUnwindSafe(|| {
        runtime.block_on(async { within(LIMIT, "the test", stands).await });
    }));
    let said: Box<dyn Any + Send> = failed.unwrap_err();
    said.downcast_ref::<String>().unwrap().clone()
}

/// A test whose limit passes names the last step of the rig that it began, and no step of a test before it.
///
/// Scenario: a test begins two steps, one after the other, and stands in the second until its limit of 10 milliseconds passes; then, on the same thread, one that began none does.
///
/// Expected behavior:
/// - the first fails, saying what did not end, its limit and its second step;
/// - the second fails, saying that it began none.
#[test]
fn a_limit_that_passes_names_the_last_step_that_the_test_began() {
    let stood = said_of(&["the first step", "the second step"]);
    let unbegun = said_of(&[]);

    let told = "the test did not end within 10ms; the last step of the rig that it began: ";
    assert_eq!(stood, format!("{told}the second step"));
    assert_eq!(unbegun, format!("{told}none"));
}

/// A server says how it stands: whether its process runs, or how it ended, and the end of what it wrote.
///
/// Scenario: a development server is started, and asked at once; then one is started on a port that the test listens on, and asked once its process has ended.
///
/// Expected behavior:
/// - the first says its port, and that it still runs;
/// - the second says its port and its exit status, and, of what it wrote, that it could not take the port.
///
/// The exit status 1, and the port's number in what the server wrote, are the pinned `temporal`'s own: another version of it may change either, with no fault of the rig's.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test waits on a process of its own, and no clock is handed to it"
)]
fn a_server_says_whether_it_runs_and_the_end_of_what_it_wrote() {
    let running = DevProcess::start();
    let runs = running.stands();
    let held = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = held.local_addr().unwrap().port();
    let refused = DevProcess::at(port);
    let started = std::time::Instant::now();
    while refused.ended().is_none() {
        assert!(started.elapsed() < READY, "{}", refused.stands());
        std::thread::sleep(TRIED_AGAIN);
    }
    let ended = refused.stands();

    let of = |port: u16| format!("the development server on the port {port} ");
    assert!(
        runs.starts_with(&format!("{}still runs;", of(running.port()))),
        "{runs}"
    );
    let (process, wrote) = ended.split_once("; the end of what it wrote:\n").unwrap();
    assert_eq!(process, format!("{}ended with exit status: 1", of(port)));
    assert!(wrote.contains(&port.to_string()), "{ended}");
}

/// The end of what a server wrote is its last 20 lines, or the whole where it wrote fewer.
///
/// Scenario: a text of 21 lines, numbered from 1, and one of 2.
///
/// Expected behavior:
/// - of the first, the lines 2 to 21;
/// - of the second, both.
#[test]
fn the_end_of_what_a_server_wrote_is_its_last_twenty_lines() {
    let numbered = |lines: std::ops::RangeInclusive<u8>| -> String {
        let lines: Vec<String> = lines.map(|line| line.to_string()).collect();
        lines.join("\n")
    };

    assert_eq!(last_lines(&numbered(1..=21)), numbered(2..=21));
    assert_eq!(last_lines(&numbered(1..=2)), numbered(1..=2));
}
