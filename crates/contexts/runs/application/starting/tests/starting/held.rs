// SPDX-License-Identifier: Apache-2.0
//! A held `read` (API §6): answered at once where the record is past its `after`, and otherwise once a write past it is told to the waiters, or once its time is up, with what changed then; one that asks no wait is answered at once; one write wakes every held `read` of its run; and one that is dropped takes its own waiter out and no other.

use std::future::{Future, ready};
use std::num::NonZeroU64;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use access::Space;
use at_once::at_once;
use graphs::WorkflowName;
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kinegraph_runner::Clock;
use kinegraph_runs::record::{PartKind, RecordWrite};
use kinegraph_runs::{Read, RunId, StartKey};
use kinegraph_starting::{NotReplied, Waiters, read};
use serde_json::{Value, json};

use crate::planted::RunsFault;
use crate::{Server, shop};

/// A waker that says whether it was woken.
#[derive(Default)]
struct Flag(AtomicBool);

impl Wake for Flag {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl Flag {
    /// Returns whether it was woken since it was last asked, and forgets it.
    fn woken(&self) -> bool {
        self.0.swap(false, Ordering::SeqCst)
    }
}

/// Polls `read` once with the waker of `flag`, and returns its reply, read as JSON, where it is answered.
fn polled<F: Future<Output = Result<String, NotReplied>>>(
    read: Pin<&mut F>,
    flag: &Arc<Flag>,
) -> Option<Value> {
    let waker = Waker::from(Arc::clone(flag));
    match read.poll(&mut Context::from_waker(&waker)) {
        Poll::Ready(reply) => Some(serde_json::from_str(&reply.unwrap()).unwrap()),
        Poll::Pending => None,
    }
}

/// Returns the body of a `read` of `run` after `after`, held for as long as 30 seconds.
fn held(run: &RunId, after: u64) -> Read {
    serde_json::from_value(json!({"run": run, "after": after, "wait_seconds": 30})).unwrap()
}

/// Writes the record of `run` in `shop` of `kept` again, numbered `number`: its run's own fields, changed at that number, as they stand.
fn written_again(kept: &impl KeptRuns, run: &RunId, number: u64) {
    let number = NonZeroU64::new(number).unwrap();
    let mut parts = at_once(kept.parts(&shop(), run, None))
        .unwrap()
        .unwrap()
        .unwrap()
        .parts;
    parts.retain(|part| part.kind == PartKind::RUN);
    for part in &mut parts {
        part.changed = number;
    }
    let write = RecordWrite {
        number,
        parts,
        ends: false,
    };
    at_once(kept.write(&shop(), run, &write)).unwrap().unwrap();
}

/// A held read whose record is past its `after` when it is read is answered at once, with what changed after it.
///
/// Scenario: in `shop`, `orders` is started and its record is written again, numbered 2; its run is read after 1, held for as long as 30 seconds.
///
/// Expected behavior:
/// - it is answered at once, numbered 2, with the run's own fields.
#[test]
fn a_held_read_whose_record_is_past_its_after_is_answered_at_once() {
    let (server, _) = Server::shop();
    let run = server.started();
    written_again(&server.runs, &run, 2);
    let reply = at_once(server.read(&shop(), &held(&run, 1)))
        .unwrap()
        .unwrap();

    let reply: Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(reply["number"], json!(2));
    assert_eq!(reply["run"]["run"], json!(run));
}

/// A held read waits until the waiters are told of a write of its run, in its space, past its `after`, and is then answered with what changed after it; a write told of another run, of another space or not past its `after` wakes nothing.
///
/// Scenario: in `shop`, `orders` is started twice, and the first run is read after 1, held for as long as 30 seconds, and polled; the waiters are told of a write numbered 2 of the second run, of the first run in `depot`, and numbered 1 of the first run; its record is then written again numbered 2, and the waiters are told so.
///
/// Expected behavior:
/// - it is not answered when first polled, nor woken by the first three;
/// - it is woken by the fourth, and is then answered, numbered 2, with the run's own fields.
#[test]
fn a_held_read_is_answered_once_a_write_past_its_after_is_told() {
    let (server, _) = Server::shop();
    let [run, other] = [server.started(), server.started()];
    let body = held(&run, 1);
    let space = shop();
    let mut read = pin!(server.read(&space, &body));
    let flag = Arc::new(Flag::default());
    let depot: Space = "depot".parse().unwrap();
    let two = NonZeroU64::new(2).unwrap();

    assert_eq!(polled(read.as_mut(), &flag), None);
    server.waiters.written(&shop(), &other, two);
    server.waiters.written(&depot, &run, two);
    server.waiters.written(&shop(), &run, NonZeroU64::MIN);
    assert!(!flag.woken());
    written_again(&server.runs, &run, 2);
    server.waiters.written(&shop(), &run, two);
    assert!(flag.woken());
    let reply = polled(read.as_mut(), &flag).unwrap();
    assert_eq!(reply["number"], json!(2));
    assert_eq!(reply["run"]["run"], json!(run));
}

/// A held read whose time is up is answered with what changed after its `after`, which may be nothing, at the instant `wait_seconds` after the one at which it was read first, as the clock gives them.
///
/// Scenario: in `shop`, `orders` is started; its run is read after 1, held for as long as 30 seconds, and polled; the clock is moved on by 29 seconds, then by 30.
///
/// Expected behavior:
/// - it is not answered at 29 seconds;
/// - at 30 seconds it is woken, and answered numbered 1 with no `run`.
#[test]
fn a_held_read_whose_time_is_up_is_answered_with_nothing_new() {
    let (server, _) = Server::shop();
    let run = server.started();
    let body = held(&run, 1);
    let began = server.clock.moved.now();
    let space = shop();
    let mut read = pin!(server.read(&space, &body));
    let flag = Arc::new(Flag::default());

    assert_eq!(polled(read.as_mut(), &flag), None);
    server
        .clock
        .moved
        .move_to(began.later_by(Duration::from_secs(29)));
    assert!(!flag.woken());
    assert_eq!(polled(read.as_mut(), &flag), None);
    server
        .clock
        .moved
        .move_to(began.later_by(Duration::from_secs(30)));
    assert!(flag.woken());
    let reply = polled(read.as_mut(), &flag).unwrap();
    assert_eq!(reply["number"], json!(1));
    assert_eq!(reply.get("run"), None);
}

/// A read with `after` that asks no wait, or a wait of 0 seconds, is answered at once, with what changed after it, which may be nothing.
///
/// Scenario: in `shop`, `orders` is started; its run is read after 1 with no `wait_seconds`, and with `wait_seconds` 0.
///
/// Expected behavior:
/// - each is answered at once, numbered 1, with no `run`, from one read of what keeps the runs.
#[test]
fn a_read_that_asks_no_wait_is_answered_at_once() {
    let (server, _) = Server::shop();
    let run = server.started();
    for body in [
        json!({"run": run, "after": 1}),
        json!({"run": run, "after": 1, "wait_seconds": 0}),
    ] {
        let reply = server.read_now(&shop(), body.clone()).unwrap();
        assert_eq!(reply["number"], json!(1), "{body}");
        assert_eq!(reply.get("run"), None, "{body}");
    }
    assert_eq!(server.runs.calls.counted()["parts"], 2);
}

/// What keeps the runs, over the adapter in memory, that, at the first read, answers the record as it stood and then has it written again and the waiters told, as a write made between a held read's waiter and its first read would.
struct Racing<'a> {
    /// What it reads and writes through.
    server: &'a Server,
    /// Whether the write was made.
    written: Mutex<bool>,
}

impl KeptRuns for Racing<'_> {
    fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, NotRead>> + Send {
        ready(at_once(self.server.runs.named(space, workflow, key)).unwrap())
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        ready(at_once(self.server.runs.start(space, start)).unwrap())
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, NotRead>> + Send {
        let parts = at_once(self.server.runs.parts(space, run, after)).unwrap();
        let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        if !*written {
            *written = true;
            written_again(&self.server.runs, run, 2);
            (self.server.waiters).written(space, run, NonZeroU64::new(2).unwrap());
        }
        ready(parts)
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        ready(at_once(self.server.runs.write(space, run, write)).unwrap())
    }
}

/// A write told after a held read's waiter is registered and before its first read is answered is not missed: the read is answered at once, with no wait, since its waiter is registered before the record is read.
///
/// Scenario: in `shop`, `orders` is started; its run is read after 1, held for as long as 30 seconds, over what keeps the runs that answers the first read with the record numbered 1 and then has it written again, numbered 2, and the waiters told so.
///
/// Expected behavior:
/// - it is answered at once, numbered 2, with the run's own fields, and the clock is never moved.
#[test]
fn a_write_told_between_a_held_read_s_waiter_and_its_first_read_is_not_missed() {
    let (server, _) = Server::shop();
    let run = server.started();
    let racing = Racing {
        server: &server,
        written: Mutex::new(false),
    };
    let body = held(&run, 1);
    let reply = at_once(read(
        &racing,
        &server.waiters,
        &server.clock,
        &shop(),
        &body,
    ))
    .unwrap();

    let reply: Value = serde_json::from_str(&reply.unwrap()).unwrap();
    assert_eq!(reply["number"], json!(2));
    assert_eq!(reply["run"]["run"], json!(run));
}

/// A held read that is dropped before it is answered takes its waiter out of the waiters, and a write told after that wakes nothing.
///
/// Scenario: in `shop`, `orders` is started; its run is read after 1, held for as long as 30 seconds, polled, and dropped; the waiters are then told of a write of it numbered 2.
///
/// Expected behavior:
/// - the waiters hold a waiter while the read is held, and none once it is dropped;
/// - the write wakes nothing.
#[test]
fn a_held_read_that_is_dropped_takes_its_waiter_out() {
    let (server, _) = Server::shop();
    let run = server.started();
    let body = held(&run, 1);
    let flag = Arc::new(Flag::default());
    let waiting = |waiters: &Waiters| !format!("{waiters:?}").contains("waiting: {}");
    {
        let space = shop();
        let mut read = pin!(server.read(&space, &body));
        assert_eq!(polled(read.as_mut(), &flag), None);
        assert!(waiting(&server.waiters));
    }

    assert!(!waiting(&server.waiters));
    server
        .waiters
        .written(&shop(), &run, NonZeroU64::new(2).unwrap());
    assert!(!flag.woken());
}

/// A held read that is dropped takes out its own waiter and no other: another held read of the same run is still woken by a write past its `after`.
///
/// Scenario: in `shop`, `orders` is started; its run is read twice after 1, each held for as long as 30 seconds and polled; the first is dropped; its record is then written again numbered 2, and the waiters are told so.
///
/// Expected behavior:
/// - neither is answered when first polled;
/// - the second is woken by the write, and is then answered, numbered 2, with the run's own fields.
#[test]
fn a_dropped_held_read_takes_out_its_own_waiter_and_no_other() {
    let (server, _) = Server::shop();
    let run = server.started();
    let body = held(&run, 1);
    let space = shop();
    let mut first = Box::pin(server.read(&space, &body));
    let mut second = pin!(server.read(&space, &body));
    let [first_flag, second_flag] = [Arc::new(Flag::default()), Arc::new(Flag::default())];

    assert_eq!(polled(first.as_mut(), &first_flag), None);
    assert_eq!(polled(second.as_mut(), &second_flag), None);
    drop(first);
    written_again(&server.runs, &run, 2);
    server
        .waiters
        .written(&shop(), &run, NonZeroU64::new(2).unwrap());
    assert!(second_flag.woken());
    let reply = polled(second.as_mut(), &second_flag).unwrap();
    assert_eq!(reply["number"], json!(2));
    assert_eq!(reply["run"]["run"], json!(run));
}

/// One write told wakes every held read of its run that it passes, not the first alone.
///
/// Scenario: in `shop`, `orders` is started; its run is read twice after 1, each held for as long as 30 seconds and polled; its record is then written again numbered 2, and the waiters are told so once.
///
/// Expected behavior:
/// - neither is answered when first polled;
/// - both are woken by the one write, and each is then answered, numbered 2, with the run's own fields.
#[test]
fn one_write_told_wakes_every_held_read_of_its_run() {
    let (server, _) = Server::shop();
    let run = server.started();
    let body = held(&run, 1);
    let space = shop();
    let mut first = pin!(server.read(&space, &body));
    let mut second = pin!(server.read(&space, &body));
    let [first_flag, second_flag] = [Arc::new(Flag::default()), Arc::new(Flag::default())];

    assert_eq!(polled(first.as_mut(), &first_flag), None);
    assert_eq!(polled(second.as_mut(), &second_flag), None);
    written_again(&server.runs, &run, 2);
    server
        .waiters
        .written(&shop(), &run, NonZeroU64::new(2).unwrap());
    assert!(first_flag.woken());
    assert!(second_flag.woken());
    for (read, flag) in [
        (first.as_mut(), &first_flag),
        (second.as_mut(), &second_flag),
    ] {
        let reply = polled(read, flag).unwrap();
        assert_eq!(reply["number"], json!(2));
        assert_eq!(reply["run"]["run"], json!(run));
    }
}

/// A held read answers what its second read gives, never its first read's record: where its run is gone from its space when it is woken it is `NotFound`, and where what keeps the runs then answers nothing, `Unavailable` or `Unreadable`.
///
/// Scenario: in `shop`, `orders` is started; for each fault in turn, its run is read after 1, held for as long as 30 seconds, and polled; what keeps the runs is then planted to answer each read as of no run, as unavailable and as unreadable, and the waiters are told of a write of the run numbered 2.
///
/// Expected behavior:
/// - each is not answered when first polled;
/// - once woken, each is answered as the list in the test says.
#[test]
fn a_held_read_answers_what_its_second_read_gives() {
    let faults = [
        (RunsFault::Gone, NotReplied::NotFound),
        (
            RunsFault::Reads(NotRead::Unavailable),
            NotReplied::Unavailable,
        ),
        (
            RunsFault::Reads(NotRead::Unreadable),
            NotReplied::Unreadable,
        ),
    ];
    for (fault, answered) in faults {
        let (server, _) = Server::shop();
        let run = server.started();
        let body = held(&run, 1);
        let space = shop();
        let mut read = pin!(server.read(&space, &body));
        let waker = Waker::from(Arc::new(Flag::default()));
        let mut context = Context::from_waker(&waker);

        assert!(read.as_mut().poll(&mut context).is_pending(), "{fault:?}");
        server.runs.plant(fault);
        server
            .waiters
            .written(&shop(), &run, NonZeroU64::new(2).unwrap());
        assert_eq!(
            read.as_mut().poll(&mut context),
            Poll::Ready(Err(answered)),
            "{fault:?}"
        );
    }
}
