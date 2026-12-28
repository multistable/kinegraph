// SPDX-License-Identifier: Apache-2.0
//! The tests of the worker's loop, the twins of the Python package's `tests/sdk/worker/`, which stand beside the loop since they shorten its pace, which is the library's own; and what they share: the shop's kinds, the jobs that the test server hands out, the calls that it was asked, and the lines that the worker said.
//!
//! The test server and what is given beside it are the files of the crate's other tests, `tests/sdk/aids/`, read here too, so that there is one of each. A worker here runs on a runtime of one thread, the test's own, so that the lines that it says are the test's. How a program runs its worker, with its arguments and its signals, is in `tests/sdk/worker.rs`, against the example program.

mod alone;
mod answered;
mod kept;
mod refused;
mod served;
mod settled;
mod started;

#[expect(
    dead_code,
    reason = "the test server serves the crate's other tests too, which read what these do not"
)]
#[path = "../../tests/sdk/aids/desk.rs"]
mod desk;
#[expect(
    dead_code,
    reason = "what is given beside the test server serves the crate's other tests too, which read what these do not"
)]
#[path = "../../tests/sdk/aids/given.rs"]
mod given;
#[expect(
    dead_code,
    reason = "the replies of the test server serve the crate's other tests too, which hold a reply until the server stops where these do not"
)]
#[path = "../../tests/sdk/aids/replies.rs"]
mod replies;

use std::cell::{Cell, RefCell};
use std::future::pending;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread::{self, ThreadId};
use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{NotRun, Pace, Worker};
use crate::{Effect, Failed, Job, Refused, effect};
use desk::{Desk, PROBLEM, Reply, answered, problem};
use given::{NAMED, beat_body, instant, job, ran, told};

/// The pace of a worker here: a beat every twentieth of a second, and waits from a hundredth of a second to two.
pub(super) const QUICK: Pace = Pace {
    beat: Duration::from_millis(50),
    first_wait: Duration::from_millis(10),
    last_wait: Duration::from_millis(20),
};

/// The pace of the tests of a beat that waits to be asked again: a beat every twentieth of a second, and every wait after a refusal half a second.
pub(super) const PACED: Pace = Pace {
    beat: Duration::from_millis(50),
    first_wait: Duration::from_millis(500),
    last_wait: Duration::from_millis(500),
};

/// What an order takes.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Order {
    /// The order.
    #[schemars(transform = crate::takes::expression)]
    pub(super) order_id: String,
}

/// What an order gives.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub(super) struct Slip {
    /// The slip's id.
    pub(super) slip_id: String,
}

/// Returns the shop's example order and its slip.
fn example() -> (Order, Slip) {
    (
        Order {
            order_id: "o1".to_owned(),
        },
        Slip {
            slip_id: "k1o1".to_owned(),
        },
    )
}

/// Returns a kind of the name given whose handler is the one given, with the shop's example.
pub(super) fn kind<F, W>(name: &str, handler: F) -> Effect<Order, Slip>
where
    F: Fn(Job, Order) -> W + Send + Sync + 'static,
    W: Future<Output = Result<Slip, Failed>> + Send + 'static,
{
    let (order, slip) = example();
    effect(name, "Serve an order at the shop.", handler).example(order, slip)
}

/// Gives a slip of the job's key and the order.
async fn orders(job: Job, config: Order) -> Result<Slip, Failed> {
    Ok(Slip {
        slip_id: format!("{}{}", job.key(), config.order_id),
    })
}

/// Returns the kind `shop.order@1`, which gives a slip of the job's key and the order.
pub(super) fn order() -> Effect<Order, Slip> {
    kind("shop.order@1", orders)
}

thread_local! {
    /// When the work of `shop.brief@1` ended.
    pub(super) static ENDED: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
}

/// Ends three tenths of a second after it starts, and records when, in `ENDED`.
pub(super) async fn briefly(job: Job, config: Order) -> Result<Slip, Failed> {
    tokio::time::sleep(Duration::from_millis(300)).await;
    #[expect(
        clippy::disallowed_methods,
        reason = "a test compares when the work ended with when the beat was asked again"
    )]
    let at = std::time::Instant::now();
    ENDED.set(Some(at));
    Ok(Slip {
        slip_id: format!("{}{}", job.key(), config.order_id),
    })
}

/// What the work of a test's kinds did: the keys of the jobs whose work started, and of those whose work was dropped before it was done, each with when.
type Done = (Vec<String>, Vec<(String, std::time::Instant)>);

thread_local! {
    /// What the work of the test's kinds did.
    static DONE: RefCell<Done> = const { RefCell::new((Vec::new(), Vec::new())) };
}

/// Records that the work of a job was dropped before it was done, where it is.
struct Waits(String);

impl Drop for Waits {
    fn drop(&mut self) {
        let key = std::mem::take(&mut self.0);
        #[expect(
            clippy::disallowed_methods,
            reason = "a test compares when the work was dropped with when the next call was asked"
        )]
        let at = std::time::Instant::now();
        DONE.with_borrow_mut(|(_, dropped)| dropped.push((key, at)));
    }
}

/// Records that the work of a job started.
pub(super) fn started(key: &str) {
    DONE.with_borrow_mut(|(started, _)| started.push(key.to_owned()));
}

/// Waits for the desk, which never answers, until its work is dropped.
async fn waits(job: Job, _config: Order) -> Result<Slip, Failed> {
    started(job.key());
    let _dropped = Waits(job.key().to_owned());
    pending::<()>().await;
    Ok(Slip {
        slip_id: String::new(),
    })
}

/// Returns the kind `shop.wait@1`, whose work waits until it is dropped.
pub(super) fn wait() -> Effect<Order, Slip> {
    kind("shop.wait@1", waits)
}

/// Returns what the work of the test's kinds did.
pub(super) fn done() -> Done {
    DONE.with_borrow(Clone::clone)
}

/// The refusal of a `take` that ends each test's worker: the server reads its body as a whole as no take, an object of another form.
pub(super) fn ending() -> Reply {
    let details = json!({"at": "", "expected": "a take", "found": "object"});
    answered(
        400,
        &problem(400, "invalid_input", "malformed", &details).unwrap(),
        &[PROBLEM],
    )
}

/// Returns the first attempt at a job of `shop.order@1`, of the key given.
pub(super) fn plain(key: &str) -> Value {
    job(key, "shop.order@1", None, None, &[])
}

/// Returns the reply to a `take` that hands out the jobs given.
pub(super) fn jobs(handed: &[Value]) -> Reply {
    answered(200, &json!({"jobs": handed}), &[])
}

/// Gives the test server the replies to each call, the next first.
pub(super) fn by_call(desk: &Desk, replies: Vec<(&str, Reply)>) {
    for (call, reply) in replies {
        desk.reply_to(call, reply);
    }
}

/// Returns each call that the test server was asked, by its name and its body.
pub(super) fn calls(desk: &Desk) -> Vec<(String, Value)> {
    (desk.asked().into_iter())
        .map(|asked| (asked.name().to_owned(), asked.body))
        .collect()
}

/// Returns a `take` as a worker that carries the kinds given asks it.
pub(super) fn take(max_jobs: u8, wait_seconds: u8, kinds: &[&str]) -> (String, Value) {
    let body = json!({
        "protocol": 1,
        "name": "",
        "build": "",
        "kinds": kinds,
        "max_jobs": max_jobs,
        "wait_seconds": wait_seconds,
    });
    ("take".to_owned(), body)
}

/// Returns a `beat` as a worker asks it for the attempt at the job `k1`.
pub(super) fn beat() -> (String, Value) {
    ("beat".to_owned(), beat_body())
}

/// Returns why a worker that carries the kinds given ended, against the test server at its quick pace, with `max_jobs` slots and the variables given beside the server and the space.
pub(super) fn served(
    desk: &Desk,
    worker: Worker,
    variables: &[(&str, &str)],
) -> Result<(), NotRun> {
    let worker = Worker {
        pace: QUICK,
        ..worker.server(&desk.address).space("shop")
    };
    lines();
    ran(worker.serve(&told(variables), pending::<()>()))
}

/// The lines that the worker said, by the thread that said them.
static SAID: Mutex<Vec<(ThreadId, String)>> = Mutex::new(Vec::new());

/// The logger of the tests, which keeps each line that the library says, and no record of another crate's: a record is the library's where its target is the crate, or a module of it.
struct Kept;

/// Returns whether a record of `target` is the library's own, by the crate's name as the build gives it.
fn own(target: &str) -> bool {
    let crate_name = env!("CARGO_CRATE_NAME");
    target == crate_name
        || target
            .strip_prefix(crate_name)
            .is_some_and(|rest| rest.starts_with("::"))
}

impl log::Log for Kept {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        own(metadata.target())
    }

    fn log(&self, record: &log::Record<'_>) {
        if own(record.target()) {
            (SAID.lock().unwrap_or_else(PoisonError::into_inner))
                .push((thread::current().id(), record.args().to_string()));
        }
    }

    fn flush(&self) {}
}

/// Returns the lines that the worker said on the test's thread, after installing the tests' logger where none is.
pub(super) fn lines() -> Vec<String> {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    INSTALLED.get_or_init(|| {
        log::set_logger(&Kept).unwrap();
        log::set_max_level(log::LevelFilter::Trace);
    });
    let here = thread::current().id();
    (SAID.lock().unwrap_or_else(PoisonError::into_inner).iter())
        .filter(|(thread, _)| *thread == here)
        .map(|(_, line)| line.clone())
        .collect()
}

/// Returns the refusal that a worker ended with.
pub(super) fn refusal(ended: Result<(), NotRun>) -> Refused {
    match ended {
        Err(NotRun::NotServed(refused)) => refused,
        other => panic!("the worker ended otherwise than refused: {other:?}"),
    }
}

/// Returns the waits between the calls that the test server was asked, from the first.
pub(super) fn gaps(desk: &Desk) -> Vec<Duration> {
    let asked = desk.asked();
    (asked.windows(2))
        .map(|pair| pair[1].at.duration_since(pair[0].at))
        .collect()
}
