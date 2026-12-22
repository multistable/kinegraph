// SPDX-License-Identifier: Apache-2.0
//! What a worker's program does with its arguments and its signals, as `Worker::run` gives them, against the test server: the twins of the Python package's tests of a program in a process of its own, in `test_worker.py` and `test_worker_stopped.py`.
//!
//! The program is the crate's example, `examples/worker.rs`, which `cargo test` builds with this test's binary, and which runs in a process of its own, so that a signal that the worker does not handle ends that process and fails its test, and not the tests' own. How a worker takes jobs, beats and settles, which its pace shortens, is in the library's own tests beside its loop, `src/worker/tests/`.

use std::io::{BufRead as _, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::aids::desk::{Desk, PROBLEM, answered, raw, unavailable};

/// How long a test waits for the program to make its first calls and then to end, both together: less than the time that a test is given.
const ALLOWED: Duration = Duration::from_secs(3);

/// How the worker names the attempt at the job here in what it says: its run, its node and the SHA-256 of its tag.
const NAMED: &str =
    "run `r1`, node `n1`, tag 628b49d96dcde97a430dd4f597705899e09a968f793491e4b704cae33a40dc02";

/// The schema that every lock file passes.
const LOCK: &str = include_str!("../../../../../contracts/schemas/lock.v1.json");

/// Returns the path of the example program, which `cargo test` builds in the folder of the build's profile, among the folders that hold this test's binary.
fn example() -> PathBuf {
    let binary = std::env::current_exe().unwrap();
    let name = format!("worker{}", std::env::consts::EXE_SUFFIX);
    let built = (binary.ancestors().skip(1))
        .map(|folder| folder.join("examples").join(&name))
        .find(|built| built.is_file());
    built.unwrap_or_else(|| {
        panic!(
            "the example program is in no folder above {}: `cargo test -p kinegraph-sdk` builds it, and a run narrowed to `--test sdk` does not",
            binary.display()
        )
    })
}

/// Returns the command that runs the example program with the arguments given, told none of kinegraph's variables of this environment but those given.
fn program(arguments: &[&str], variables: &[(&str, &str)]) -> Command {
    let mut command = Command::new(example());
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
/// - read, it ends with status 0 and the lock file of its one kind alone on standard output, one line ended by a line feed, which passes the lock file's schema, and says nothing on standard error;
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

    let (read, closed) = (ended(read, ALLOWED), ended(closed, ALLOWED));

    assert_eq!(
        (read.status.code(), read.err.len()),
        (Some(0), 0),
        "{:?}",
        read.err
    );
    assert_eq!(read.out.matches('\n').count(), 1);
    assert!(read.out.ends_with("}\n") && !read.out.contains('\r'));
    let lock: Value = serde_json::from_str(&read.out).unwrap();
    let schema: Value = serde_json::from_str(LOCK).unwrap();
    assert!(jsonschema::is_valid(&schema, &lock));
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

/// Runs the example program as a worker of the test server, and sends it the signal named once it has made its `asked`th call and, where a line is given, said that line on standard error, or else a tenth of a second after the call; then waits for it to end.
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
    if !desk.awaited(asked, ALLOWED) {
        killed(
            running,
            &format!(
                "the worker did not make its first {asked} calls in {ALLOWED:?}, so it was sent no signal"
            ),
        );
    }
    if let Some(said) = said {
        while !heard.iter().any(|line| line == said) {
            let Ok(line) = lines.recv_timeout(ALLOWED) else {
                killed(
                    running,
                    &format!(
                        "the worker did not say {said:?} in {ALLOWED:?}, but {heard:?}, so it was sent no signal"
                    ),
                );
            };
            heard.push(line);
        }
    } else {
        // A tenth of a second more, unless the program asks another call first, as the worker that is handed a job asks none.
        let _ = desk.awaited(asked + 1, Duration::from_millis(100));
    }
    let sent = Command::new("kill")
        .args(["-s", stop, &id])
        .status()
        .unwrap();
    assert!(sent.success());
    let mut gave = ended(running, ALLOWED);
    reader.join().unwrap();
    heard.extend(lines.try_iter());
    gave.err = heard;
    gave
}

/// Kills a program that did not do what its test waited for, and fails the test with why.
fn killed(running: Child, why: &str) -> ! {
    let id = running.id().to_string();
    let _ = Command::new("kill").args(["-s", "KILL", &id]).status();
    let _ = ended(running, ALLOWED);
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
        let handed = json!({
            "key": "k1", "attempt": 1, "kind": "shop.remind", "version": "1", "run": "r1",
            "node": "n1", "tag": "t1", "space": "shop", "given": {"config": config},
            "secrets": [], "deadline": "9999-12-31T23:59:59Z",
            "trace": format!("00-{}-{}-01", "1".repeat(32), "2".repeat(16)),
        });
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
/// Scenario: the example program's `take` gets no reply, and the program is sent `SIGTERM` once it has said that it waits a second to ask again.
///
/// Expected behavior:
/// - the program ends with status 0;
/// - the `take` is not asked again, and the worker says that it waits.
#[test]
fn a_signal_stops_a_worker_whose_take_waits_to_be_asked_again() {
    let desk = Desk::serving(None);
    desk.reply_to("take", raw(b""));

    let waits = "`take` is refused as `server_unreachable`: asking again after 1.0 seconds, and again until it is answered";

    let gave = stopped(&desk, "TERM", 1, Some(waits));

    assert_eq!(
        (gave.status.code(), gave.err),
        (Some(0), vec![waits.to_owned()])
    );
    let asked = desk.asked();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].at.elapsed() < Duration::from_secs(1));
}

/// A `take` said to wait past what the clock holds rests, after one asked at once, till a stop.
///
/// Scenario: the example program's first `take` is refused as `unavailable`, with a wait of 2^64 - 1 seconds; the one that it asks at once holding nothing is answered with no job; and the program is sent `SIGTERM` a tenth of a second later.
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
