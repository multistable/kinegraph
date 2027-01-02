// SPDX-License-Identifier: Apache-2.0
//! The Temporal runner made from plain values, on Temporal's development server: its serving connects by itself, looks at its runs and wakes held `read`s. Each test serves on tokio's runtime of one thread, as a host serves, with the server's clock one that the test moves (`moved.rs` of the runner port's tests), so that no test waits for a look's 5 minutes or a try's wait. What the serving says of a try that fails, by its cause, `serving/unreached.rs` holds, with no development server.

mod refusing;
mod unreached;

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::Duration;

use access::Space;
use futures_util::future::{join, select};
use graphs::Name;
use kinegraph_kept_runs::NotRead;
use kinegraph_runner::{Clock, NotAnswered, Runner, Unavailable, case};
use kinegraph_runner_temporal::{NotAnAddress, Serving, TemporalRunner};
use kinegraph_runs::{
    ArrivalId, Message, MessageFor, MessageReply, Read, RunId, Sender, ServerTemporal,
};
use kinegraph_starting::{CheckedGraphs, Waiters, read};
use log::Level;
use serde_json::{Value, json};
use temporalio_client::Client;

use crate::deployed::Deployed;
use crate::dev_server::DevServer;
use crate::limits::{begins, within};
use crate::moved::MovedClock;
use crate::said::{listen, said_by, said_with};
use crate::stored::Stored;
use crate::temporal::{Rig, graphs};
use crate::{instant, shop};

/// The longest that a test of the serving runs, its server's start counted.
const LIMIT: Duration = Duration::from_secs(60);

/// How long apart the runner looks at its runs (Temporal runner §8).
const LOOKED_AGAIN: Duration = Duration::from_mins(5);

/// How long a test lets the wall run between two moves of the clock.
const BETWEEN_MOVES: Duration = Duration::from_millis(10);

/// The instant at which the server's clock stands as a test begins.
const AT: &str = "2026-12-26T09:30:00Z";

/// A runner that carries out no run and hands none a message: a start that it is handed stays written, as one whose server stopped before it started the run's program.
struct Unstarted;

impl Runner for Unstarted {
    fn carry_out(
        &self,
        _space: &Space,
        _run: &RunId,
    ) -> impl Future<Output = Result<(), Unavailable>> + Send {
        ready(Err(Unavailable))
    }

    fn message(
        &self,
        _space: &Space,
        _run: &RunId,
        _message: Message,
    ) -> impl Future<Output = Result<MessageReply, NotAnswered>> + Send {
        ready(Err(NotAnswered::Unavailable))
    }
}

/// The look starts the program of a start that no server carried out, once; a look whose list the store did not serve says so at each look, one that the store cannot read back says so once, and the next look lists again, `LOOKED_AGAIN` after a look ends.
///
/// Scenario: on one thread, the case `thin_small` is started in `shop` through runs' start with a runner that carries out no run, and each reading of its start is held unserved, so that its program, once started, stays live; the serving is made over the development server. The first two lists of the starts of pending runs are not served, and the next two cannot be read back. The serving looks at once, and then at each move of the clock 5 minutes on, until the store has been asked for the list eight times; the readings are then let go, the server skips time for the program, and the program ends.
///
/// Expected behavior:
/// - the first look and the second each say at `warn` that the list is not served, and that the next look lists again; the third and the fourth say once, at `error`, that the list cannot be read back;
/// - the second list is asked for 5 minutes after the first, on the server's clock;
/// - the fifth look starts the run's program, and the sixth and the seventh, which meet that program live, start none: the execution that the run's id names at the sixth list is the one that it names at the eighth, and the one that ends by the program's end. The case of a program that has ended is `a_start_carried_out_twice_counts_once`'s;
/// - the serving ends at its stop, with no error.
///
/// It breaks where a look carries out none of the starts that it lists; where a look whose list was not served says nothing, or says so at the first such look alone; where a list that cannot be read back is said at each look, or at `warn`; where the next look comes an hour after a look; and where Temporal is asked to end a live program of the run's id as another is asked for. Since it serves on one thread, it breaks too where the look holds its thread while it waits, in place of waiting on the clock: the test then does not end within its limit.
#[test]
fn a_start_that_no_server_carried_out_is_started_by_the_look_once() {
    listen();
    on_one_thread(|| async {
        let (server, client) = DevServer::answering().await;
        let rig = rig(client);
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        let clock = Arc::new(MovedClock::new(instant(AT)));
        let (document, event) = (case.document, &case.event);
        let run = (rig.start_with(document, event, &graphs, &*clock, &Unstarted)).await;
        rig.store.hold_starts();
        rig.store.time_lists_by(&clock);
        let lists = [
            NotRead::Unavailable,
            NotRead::Unavailable,
            NotRead::Unreadable,
            NotRead::Unreadable,
        ];
        rig.store.fail_lists(&lists);
        let (_, serving) = made(&rig, server.address(), &graphs, &clock).unwrap();
        let stop = serving.stop();
        let looked = async {
            rig.store.looked(1).await;
            looks_until(&clock, &rig.store, 6).await;
            let started = rig.execution(&run).await;
            looks_until(&clock, &rig.store, 8).await;
            assert_eq!(rig.execution(&run).await, started);
            rig.store.let_starts_go();
            rig.skip_time(&run).await;
            rig.ended(&run).await;
            stop.stop();
            begins("the stop of the serving");
            started
        };
        let (outcome, started) = Box::pin(join(serving.serve(), looked)).await;
        outcome.unwrap();
        let said = |text, level| {
            let said = said_with(text);
            let at = (said.iter()).filter(|(said, _)| *said == level).count();
            (at, said)
        };
        let (warned, lines) = said(
            "the starts of pending runs are not listed: the store did not serve",
            Level::Warn,
        );
        assert_eq!(warned, 2, "{lines:?}");
        let (errors, lines) = said(
            "the starts of pending runs are not listed: the store cannot read back",
            Level::Error,
        );
        assert_eq!((errors, lines.len()), (1, 1), "{lines:?}");
        let listed = rig.store.listed_at();
        assert_eq!(listed[1], listed[0].later_by(LOOKED_AGAIN));
        assert_eq!(rig.execution(&run).await, started);
    });
}

/// A held `read` is answered at a write of its run's record that the serving's worker makes, and not at its wait's end.
///
/// Scenario: on one thread, the case `thin_small` is started in `shop` with a runner that carries out no run; a `read` of its run after 1, held for 30 seconds on a clock that never moves, is begun; and the serving is made over the development server, and looks at once.
///
/// Expected behavior:
/// - the held `read` is answered with the record numbered 2, which the run's first step wrote;
/// - the serving ends at its stop, with no error.
///
/// It breaks where the write of the record tells the waiters nothing: the `read` then waits on a clock that never moves, and the test does not end within its limit.
#[test]
fn a_held_read_is_answered_at_a_write_of_its_run_s_record() {
    on_one_thread(|| async {
        let (server, client) = DevServer::answering().await;
        let rig = rig(client);
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        let clock = Arc::new(MovedClock::new(instant(AT)));
        let (document, event) = (case.document, &case.event);
        let run = (rig.start_with(document, event, &graphs, &*clock, &Unstarted)).await;
        let body: Read =
            serde_json::from_value(json!({"run": run, "after": 1, "wait_seconds": 30})).unwrap();
        let (_, serving) = made(&rig, server.address(), &graphs, &clock).unwrap();
        let stop = serving.stop();
        let held = async {
            begins("a held read");
            let reply = read(&*rig.store, &rig.waiters, &*clock, &shop(), &body).await;
            stop.stop();
            begins("the stop of the serving");
            reply.unwrap()
        };
        let (reply, outcome) = Box::pin(join(held, serving.serve())).await;
        outcome.unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(reply["number"], json!(2));
    });
}

/// A start taken while Temporal is away is kept, and runs once Temporal is back: the serving tries again, on the server's clock, until it connects, and its look then carries the start out.
///
/// Scenario: on one thread, a development server is started and stopped, and the serving is made over its address, where nothing answers now; the runner is asked to carry a run out, and the case `thin_small` is started in `shop` through runs' start and that runner. A development server is then started at that address, started again there where one ends before it answers, and the clock is moved a minute on, again and again, until the run's first step is written; the server skips time for the program, and the program ends.
///
/// Expected behavior:
/// - the runner answers that it is unavailable, and the start is answered and kept as a start of a pending run;
/// - a try that did not reach Temporal is said at `warn`, in fixed words that hold neither the address nor the library's;
/// - the run's program ends by its end, and the serving ends at its stop, with no error.
///
/// It breaks where the serving stops trying after a try that fails: the run's first step is then never written, and the test does not end within its limit.
#[test]
fn a_start_taken_while_temporal_is_away_runs_once_temporal_is_back() {
    listen();
    on_one_thread(|| async {
        let (first, client) = DevServer::answering().await;
        let (address, port) = (first.address(), first.port());
        drop(first);
        let rig = rig(client);
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        let clock = Arc::new(MovedClock::new(instant(AT)));
        let (runner, serving) = made(&rig, address.clone(), &graphs, &clock).unwrap();
        let stop = serving.stop();
        let away = async {
            let unknown = RunId("0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a51".to_owned());
            assert_eq!(runner.carry_out(&shop(), &unknown).await, Err(Unavailable));
            let (document, event) = (case.document, &case.event);
            let run = (rig.start_with(document, event, &graphs, &*clock, &runner)).await;
            let pending = kinegraph_kept_starts::KeptStarts::pending(&*rig.store).await;
            assert!(pending.unwrap().iter().any(|start| start.run == run));
            let (back, _) = DevServer::answering_at(port).await;
            moving(&clock, Duration::from_mins(1), rig.store.made(2)).await;
            rig.skip_time(&run).await;
            rig.ended(&run).await;
            stop.stop();
            begins("the stop of the serving");
            back
        };
        let (outcome, _back) = Box::pin(join(serving.serve(), away)).await;
        outcome.unwrap();
        let said = said_by(
            Some(thread::current().id()),
            "Temporal is not reached: no connection was made; it is tried again in",
        );
        assert!(
            said.iter().any(|(level, _)| *level == Level::Warn),
            "{said:?}"
        );
        assert_eq!(said_with(&address), [], "{said:?}");
    });
}

/// The maker refuses an address of which no URL can be written, and connects to nothing.
///
/// Scenario: the runner and its serving are made over `127.0.0.1:99999`, whose port is past the most, with no server.
///
/// Expected behavior:
/// - the maker answers that it is no address.
///
/// It breaks where the maker writes another URL in place of one that it cannot write.
#[test]
fn an_address_of_which_no_url_can_be_written_is_refused() {
    let (store, deployments) = (Arc::new(Stored::default()), Arc::new(Deployed::default()));
    let clock = Arc::new(MovedClock::new(instant(AT)));
    let waiters = Arc::default();
    let made = made_over(
        &store,
        &deployments,
        &waiters,
        "127.0.0.1:99999".to_owned(),
        "default",
        &graphs(),
        &clock,
    );
    assert!(matches!(made, Err(NotAnAddress)));
}

/// Until its serving has connected, the Temporal runner hands a run no message: it answers each at once as not served, and one line at `warn` says so and why, which names the run and its space, and nothing that the message holds.
///
/// Scenario: the runner, made over `127.0.0.1:1` with no server and with its serving never polled, is handed a message `m-1` for the receive `payment` of a run of `shop`, which carries the text `a secret of the shop`, and is polled once, by no runtime.
///
/// Expected behavior:
/// - the poll answers that the runner did not serve the message;
/// - one line at `warn` says that the serving has not connected, and names the run and the space, and neither the message's id, nor its receive, nor what it carries, nor who sent it.
///
/// It breaks where the line holds the message, and where the runner waits for the serving.
#[test]
fn a_message_before_the_serving_has_connected_is_not_served_and_said_without_what_it_holds() {
    listen();
    let (store, deployments) = (Arc::new(Stored::default()), Arc::new(Deployed::default()));
    let (runner, _) = made_over(
        &store,
        &deployments,
        &Arc::default(),
        "127.0.0.1:1".to_owned(),
        "default",
        &graphs(),
        &Arc::new(MovedClock::new(instant(AT))),
    )
    .unwrap();
    let (space, run) = (shop(), RunId("run-sent-a-message".to_owned()));
    let message = Message {
        id: ArrivalId("m-1".to_owned()),
        r#for: MessageFor::Receive(Name("payment".to_owned())),
        payload: json!("a secret of the shop"),
        sender: Sender::Principal("ci-bot".to_owned()),
    };
    let mut asked = pin!(runner.message(&space, &run, message));
    let polled = asked.as_mut().poll(&mut Context::from_waker(Waker::noop()));
    assert_eq!(polled, Poll::Ready(Err(NotAnswered::Unavailable)));
    let said = said_with(&run.0);
    assert_eq!(said.len(), 1, "{said:?}");
    let (level, line) = &said[0];
    assert_eq!(*level, Level::Warn);
    let why = "of the space shop is not served: the serving has not connected to Temporal";
    assert!(line.ends_with(why), "{line}");
    for held in ["m-1", "payment", "a secret of the shop", "ci-bot"] {
        assert!(!line.contains(held), "{line}");
    }
}

/// A serving that is polled outside a runtime of tokio's says so at `error`, in fixed words, and ends, before it tries to connect; the error that it stops with names the cause, in the words that Temporal's library gave it, and the log holds none of them.
///
/// Scenario: the serving, made over `127.0.0.1:1` with no server, is polled once, by no runtime.
///
/// Expected behavior:
/// - the poll ends the serving with an error, which says that the server's worker of Temporal's was not made, since no runtime of tokio's is active on the thread, in the library's words;
/// - the serving says at `error`, once, that it ends, since it is polled outside a runtime of tokio's, with neither the Temporal namespace nor the library's words.
///
/// It breaks where the serving tries to connect before it reads the runtime: Temporal's library then panics, or the poll does not end; where the error that it stops with is a fixed sentence that names no cause; and where the log holds the library's words.
#[test]
fn a_serving_polled_outside_a_runtime_of_tokio_s_says_so_and_ends() {
    listen();
    let (store, deployments) = (Arc::new(Stored::default()), Arc::new(Deployed::default()));
    let clock = Arc::new(MovedClock::new(instant(AT)));
    let waiters = Arc::default();
    let (_, serving) = made_over(
        &store,
        &deployments,
        &waiters,
        "127.0.0.1:1".to_owned(),
        "default",
        &graphs(),
        &clock,
    )
    .unwrap();
    let mut serve = pin!(serving.serve());
    let polled = serve.as_mut().poll(&mut Context::from_waker(Waker::noop()));
    let cause = "no Tokio runtime is active on the current thread";
    let Poll::Ready(Err(stopped)) = polled else {
        panic!("the poll did not end the serving with an error: {polled:?}");
    };
    assert_eq!(
        stopped.to_string(),
        format!("the server's worker of Temporal's was not made: {cause}")
    );
    let said = said_with(
        "the serving in Temporal ends: the server's worker of Temporal's is not made, since it is polled outside a runtime of tokio's",
    );
    assert_eq!(said.len(), 1, "{said:?}");
    let (level, line) = &said[0];
    assert_eq!(*level, Level::Error);
    assert!(!line.contains(cause), "{line}");
}

/// A worker that Temporal's library ends ends the serving, which says why at `error`, once, in fixed words.
///
/// Scenario: on one thread, the serving is made over the development server in the Temporal namespace `nowhere`, which the server does not hold, and is served, never stopped.
///
/// Expected behavior:
/// - the serving ends with an error;
/// - it says at `error`, once, that it ends, since Temporal's library ended the server's worker, and nothing more: neither the Temporal namespace nor the library's words.
///
/// It breaks where the serving ends with the library's error and says nothing.
#[test]
fn a_worker_that_temporal_s_library_ends_ends_the_serving_and_says_why() {
    listen();
    on_one_thread(|| async {
        let (server, _) = DevServer::answering().await;
        let (store, deployments) = (Arc::new(Stored::default()), Arc::new(Deployed::default()));
        let clock = Arc::new(MovedClock::new(instant(AT)));
        let waiters = Arc::default();
        let (_, serving) = made_over(
            &store,
            &deployments,
            &waiters,
            server.address(),
            "nowhere",
            &graphs(),
            &clock,
        )
        .unwrap();
        begins("the wait for the serving's end");
        assert!(serving.serve().await.is_err());
        let said = said_with("the serving in Temporal ends");
        let ended: Vec<_> = (said.iter())
            .filter(|(_, line)| line.contains("Temporal's library ended the server's worker"))
            .collect();
        assert_eq!(ended.len(), 1, "{said:?}");
        let (level, line) = ended[0];
        assert_eq!(*level, Level::Error);
        assert_eq!(
            line,
            "the serving in Temporal ends: Temporal's library ended the server's worker"
        );
    });
}

/// Runs `test` on tokio's runtime of one thread, and fails as [`within`] does where it has not ended within [`LIMIT`].
fn on_one_thread<F: Future<Output = ()>>(test: impl FnOnce() -> F) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async { within(LIMIT, "the test", test()).await });
}

/// Returns a rig over `client`, a store with no fault and no deployment, the server's queue `kinegraph` and none of a namespace's own.
fn rig(client: Client) -> Rig {
    Rig {
        client,
        store: Arc::new(Stored::default()),
        deployments: Arc::new(Deployed::default()),
        queues: kinegraph_runner_temporal::Queues::new("kinegraph".to_owned(), BTreeMap::new()),
        watcher: None,
        interceptor: None,
        waiters: Arc::default(),
    }
}

/// Returns the runner and its serving, made as [`made_over`] makes them over the rig's store, deployments and waiters, in the Temporal namespace `default`.
fn made(
    rig: &Rig,
    address: String,
    graphs: &Arc<CheckedGraphs>,
    clock: &Arc<MovedClock>,
) -> Result<(TemporalRunner, Serving<Stored, Deployed, MovedClock>), NotAnAddress> {
    made_over(
        &rig.store,
        &rig.deployments,
        &rig.waiters,
        address,
        "default",
        graphs,
        clock,
    )
}

/// Returns the runner and its serving, made from plain values: Temporal at `address`, with no TLS, in the Temporal namespace `namespace`, the server's queue `kinegraph`, over `store`, `deployments`, `waiters`, `graphs` and `clock`; or the maker's refusal.
fn made_over(
    store: &Arc<Stored>,
    deployments: &Arc<Deployed>,
    waiters: &Arc<Waiters>,
    address: String,
    namespace: &str,
    graphs: &Arc<CheckedGraphs>,
    clock: &Arc<MovedClock>,
) -> Result<(TemporalRunner, Serving<Stored, Deployed, MovedClock>), NotAnAddress> {
    let temporal = ServerTemporal {
        address,
        namespace: namespace.to_owned(),
        tls: None,
        queue: "kinegraph".to_owned(),
        queues: BTreeMap::new(),
    };
    let (store, deployments) = (Arc::clone(store), Arc::clone(deployments));
    let (waiters, graphs, clock) = (Arc::clone(waiters), Arc::clone(graphs), Arc::clone(clock));
    TemporalRunner::new(temporal, store, deployments, graphs, waiters, clock)
}

/// Moves `clock` on by a look's 5 minutes, again and again, until `store` has been asked for the starts of pending runs `looks` times.
async fn looks_until(clock: &MovedClock, store: &Stored, looks: u64) {
    moving(clock, LOOKED_AGAIN, store.looked(looks)).await;
}

/// Moves `clock` on by `by` after each [`BETWEEN_MOVES`] of the wall, until `until` ends: a wait on the clock that began after one move ends at a later one.
async fn moving(clock: &MovedClock, by: Duration, until: impl Future<Output = ()>) {
    let moves = async {
        loop {
            clock.move_to(clock.now().later_by(by));
            tokio::time::sleep(BETWEEN_MOVES).await;
        }
    };
    select(pin!(until), pin!(moves)).await;
}
