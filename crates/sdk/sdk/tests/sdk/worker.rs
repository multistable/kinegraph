// SPDX-License-Identifier: Apache-2.0
//! What a worker's program does with its arguments and its signals, as `Worker::run` gives them, against the test server: the twins of the Python package's tests of a program in a process of its own, in `test_worker.py`, `test_worker_runner.py` and `test_worker_stopped.py`.
//!
//! The program is the crate's example, `examples/worker.rs`, which `cargo test` builds with this test's binary, and which runs in a process of its own, so that a signal that the worker does not handle ends that process and fails its test, and not the tests' own. How a worker takes jobs, beats and settles, which its pace shortens, is in the library's own tests beside its loop, `src/worker/tests/`.

use std::io::{BufRead as _, BufReader};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::aids::built::example;
use crate::aids::desk::{Desk, PROBLEM, answered, problem, unavailable};
use crate::aids::given::{NAMED, job};
use crate::aids::held::locks;

/// How long a test waits for each thing that it waits for of the program, its first calls, a line that it says or its end, before it fails: each wait is given the whole of it, and no time is set for a test as a whole. It bounds a hang and never a speed: what these tests wait for comes at once from a program that is right, and from one that is wrong not within an hour, if ever, as their work waits an hour and their rest 2^64 - 1 seconds.
const PATIENCE: Duration = Duration::from_secs(30);

/// Returns the command that runs the example program with the arguments given, told none of kinegraph's variables of this environment but those given.
fn program(arguments: &[&str], variables: &[(&str, &str)]) -> Command {
    let mut command = Command::new(example("worker", "kinegraph-sdk"));
    command.args(arguments);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("KINEGRAPH_") {
            command.env_remove(name);
        }
    }
    command.envs(variables.iter().copied());
    command
}

/// What a program that ended gave: its status, and what it wrote on its standard output and error.
struct Ended {
    /// Its status.
    status: ExitStatus,
    /// What it wrote on its standard output.
    out: String,
    /// What it wrote on its standard error, line by line.
    err: Vec<String>,
}

/// Waits for a program to end, for the time given at most, and returns what it gave, or kills it and fails the test.
fn ended(running: Child, within: Duration) -> Ended {
    let id = running.id().to_string();
    let (sent, received) = mpsc::channel();
    thread::spawn(move || {
        let _ = sent.send(running.wait_with_output());
    });
    let Ok(output) = received.recv_timeout(within) else {
        let _ = Command::new("kill").args(["-s", "KILL", &id]).status();
        panic!("the program did not end within {within:?}, and was killed");
    };
    let output = output.unwrap();
    Ended {
        status: output.status,
        out: String::from_utf8(output.stdout).unwrap(),
        err: (String::from_utf8(output.stderr).unwrap().lines())
            .map(ToOwned::to_owned)
            .collect(),
    }
}

/// A program asked for its manifests writes the one line, and needs nothing that a worker is told; one whose line cannot be written says so.
///
/// Scenario: the example program is run with `--manifests`, a server's variable that is no address and no space, once with its standard output read and once with it a pipe whose read end is closed before the program starts, so that no write to it can succeed, whichever process runs first.
///
/// Expected behavior:
/// - read, it ends with status 0 and the lock file of its one kind alone on standard output, one line ended by a line feed, which passes the lock file's schema and the check, and says nothing on standard error;
/// - closed, it ends with status 1, and says on standard error that the lock file was not written, with io's words.
#[test]
fn the_program_writes_its_manifests_or_nothing_and_needs_nothing_it_is_told() {
    let told = [("KINEGRAPH_SERVER", "not an address")];
    let read = program(&["--manifests"], &told)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (unread, written) = std::io::pipe().unwrap();
    drop(unread);
    // The command, which holds the write end, is dropped once the program has started, so that only the program holds it.
    let closed = program(&["--manifests"], &told)
        .stdout(written)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let (read, closed) = (ended(read, PATIENCE), ended(closed, PATIENCE));

    assert_eq!(
        (read.status.code(), read.err.len()),
        (Some(0), 0),
        "{:?}",
        read.err
    );
    assert_eq!(read.out.matches('\n').count(), 1);
    assert!(read.out.ends_with("}\n") && !read.out.contains('\r'));
    locks(&read.out);
    let lock: Value = serde_json::from_str(&read.out).unwrap();
    assert_eq!(lock["kinds"][0]["kind"], json!("shop.remind"));
    assert_eq!(closed.status.code(), Some(1));
    assert_eq!(closed.err.len(), 1, "{:?}", closed.err);
    assert!(
        closed.err[0].starts_with(
            "the lock file of the worker's kinds was not written to standard output: "
        ),
        "{:?}",
        closed.err
    );
}

/// A program asked for its manifests does not read which runner it is to serve.
///
/// Scenario: the example program is run with `--manifests` and `KINEGRAPH_RUNNER_KIND` as the name of no runner, and once more as `temporal`, with no address of Temporal's.
///
/// Expected behavior:
/// - each time it ends with status 0, and writes the lock file of its one kind on one line.
#[test]
fn the_manifests_are_written_before_the_runner_is_read() {
    for runner in ["remote", "temporal"] {
        let running = program(&["--manifests"], &[("KINEGRAPH_RUNNER_KIND", runner)])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();

        let gave = ended(running, PATIENCE);

        assert_eq!(gave.status.code(), Some(0), "{runner}: {:?}", gave.err);
        assert_eq!(gave.out.lines().count(), 1, "{runner}");
        let lock: Value = serde_json::from_str(&gave.out).unwrap();
        assert_eq!(lock["kinds"][0]["kind"], json!("shop.remind"), "{runner}");
    }
}

/// Runs the example program as a worker of the test server, and sends it the signal named once it has made its `asked`th call and, where a line is given, said that line on standard error, or else a tenth of a second after the call, or at its next call if that comes first; then waits for it to end.
fn stopped(desk: &Desk, stop: &str, asked: usize, said: Option<&str>) -> Ended {
    let mut running = program(
        &[],
        &[
            ("KINEGRAPH_SERVER", &desk.address),
            ("KINEGRAPH_SPACE", "shop"),
        ],
    )
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
    let id = running.id().to_string();
    let (sent_line, lines) = mpsc::channel();
    let err = running.stderr.take().unwrap();
    let reader = thread::spawn(move || {
        for line in BufReader::new(err).lines().map_while(Result::ok) {
            let _ = sent_line.send(line);
        }
    });
    let mut heard = Vec::new();
    if !desk.awaited(asked, PATIENCE) {
        killed(
            running,
            &format!(
                "the worker did not make its first {asked} calls in {PATIENCE:?}, so it was sent no signal"
            ),
        );
    }
    if let Some(said) = said {
        while !heard.iter().any(|line| line == said) {
            let Ok(line) = lines.recv_timeout(PATIENCE) else {
                killed(
                    running,
                    &format!(
                        "the worker did not say {said:?} in {PATIENCE:?}, but {heard:?}, so it was sent no signal"
                    ),
                );
            };
            heard.push(line);
        }
    } else {
        // A tenth of a second more, or until the program asks another call, so that a call that it asks then, whether it should or not, is asked before the signal.
        let _ = desk.awaited(asked + 1, Duration::from_millis(100));
    }
    let sent = Command::new("kill")
        .args(["-s", stop, &id])
        .status()
        .unwrap();
    assert!(sent.success());
    let mut gave = ended(running, PATIENCE);
    reader.join().unwrap();
    heard.extend(lines.try_iter());
    gave.err = heard;
    gave
}

/// Kills a program that did not do what its test waited for, and fails the test with why.
fn killed(running: Child, why: &str) -> ! {
    let id = running.id().to_string();
    let _ = Command::new("kill").args(["-s", "KILL", &id]).status();
    let _ = ended(running, PATIENCE);
    panic!("{why}");
}

/// `SIGINT` and `SIGTERM` stop a worker: its work is dropped, and `run()` returns.
///
/// Scenario: the example program is handed a job whose work waits an hour, and is sent the signal once it has taken it.
///
/// Expected behavior:
/// - the program ends with status 0;
/// - the work is dropped, the worker says so, and nothing is settled.
#[test]
fn a_signal_stops_the_worker_which_cancels_its_work_and_settles_nothing() {
    for stop in ["INT", "TERM"] {
        let desk = Desk::serving(None);
        let config = json!({"order_id": "o1", "after_seconds": 3600});
        let handed = job(
            "k1",
            "shop.remind@1",
            Some("9999-12-31T23:59:59Z".to_owned()),
            Some(config),
            &[],
        );
        desk.reply_to("take", answered(200, &json!({"jobs": [handed]}), &[]));

        let gave = stopped(&desk, stop, 1, None);

        let said = format!("the work of the attempt at {NAMED} is cancelled: the worker stopped");
        assert_eq!(
            (gave.status.code(), gave.err),
            (Some(0), vec![said]),
            "SIG{stop}"
        );
        let names = desk
            .asked()
            .iter()
            .map(|asked| asked.name().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(names, ["take"], "SIG{stop}");
    }
}

/// A stop that arrives while a refused `take` waits to be asked again ends the wait.
///
/// Scenario: the example program's `take` is refused as `keys_unavailable`, with a `Retry-After` of an hour, far longer than the test waits for the program to end, and the program is sent `SIGTERM` once it has said that it waits that hour to ask again.
///
/// Expected behavior:
/// - the program ends with status 0, within the test's wait, so the stop ended the wait and the program did not sleep it out;
/// - the `take` is not asked again, and the worker says that it waits the hour.
#[test]
fn a_signal_stops_a_worker_whose_take_waits_to_be_asked_again() {
    let desk = Desk::serving(None);
    let keys = problem(503, "transient", "keys_unavailable", &json!({})).unwrap();
    desk.reply_to(
        "take",
        answered(503, &keys, &[PROBLEM, ("Retry-After", "3600")]),
    );

    let waits = "`take` is refused as `keys_unavailable`: asking again after 3600 seconds, and again until it is answered";

    let gave = stopped(&desk, "TERM", 1, Some(waits));

    assert_eq!(
        (gave.status.code(), gave.err),
        (Some(0), vec![waits.to_owned()])
    );
    assert_eq!(desk.asked().len(), 1);
}

/// A `take` said to wait past what the clock holds rests, after one asked at once, till a stop.
///
/// Scenario: the example program's first `take` is refused as `unavailable`, with a wait of 2^64 - 1 seconds; the one that it asks at once holding nothing is answered with no job; and the program is sent `SIGTERM` a tenth of a second later, or at a third `take` if one comes first.
///
/// Expected behavior:
/// - the program ends with status 0;
/// - no third `take` is asked: the worker rests, and the wait does not end it.
#[test]
fn a_take_said_to_wait_past_what_the_clock_holds_rests_until_the_stop() {
    let desk = Desk::serving(None);
    let farthest = u64::MAX.to_string();
    let refused = answered(503, &unavailable(), &[PROBLEM, ("Retry-After", &farthest)]);
    desk.reply_to("take", refused);
    desk.reply_to("take", answered(200, &json!({"jobs": []}), &[]));

    let gave = stopped(&desk, "TERM", 2, None);

    assert_eq!(gave.status.code(), Some(0), "{:?}", gave.err);
    let holds = desk
        .asked()
        .iter()
        .map(|asked| asked.body["wait_seconds"].clone())
        .collect::<Vec<_>>();
    assert_eq!(holds, [json!(60), json!(0)]);
}
