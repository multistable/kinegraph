// SPDX-License-Identifier: Apache-2.0
//! What the worker hands Temporal's library: what a try connects with and its limit, what Temporal's worker of a queue is made with, and the types that it names. How a worker ends with work in hand, whatever Temporal's library delivers, `in_hand` holds, and what a try that fails meets, `unreached`. What needs a server of Temporal's, `tests/sdk-temporal/served.rs` holds.

mod in_hand;
mod unreached;

use std::future::pending;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::{Either, select};
use reach::temporal::Met;
use runs::{Job, MaxJobs, Settle};
use temporalio_sdk::Runtime;
use temporalio_sdk::activities::{ActivityDefinitions, ActivityImplementer as _};
use temporalio_sdk::runtime::RuntimeOptions;
use temporalio_sdk::runtime::worker_tuner::{SlotSupplier, WorkerTuner};
use tokio::net::TcpListener;
use tokio::time::{Instant, timeout};

use super::{Activities, Library, connection, options, target};
use crate::activity::Stop;
use crate::connect::{Handed, Reaches as _};
use crate::{Attempted, NotInForm, Tls, Told, Work};

/// A kind of the name given, which refuses each job.
struct Kind(&'static str);

/// The body of an attempt that no test here does.
enum Never {}

impl AsRef<Settle> for Never {
    fn as_ref(&self) -> &Settle {
        match *self {}
    }
}

impl Work for Kind {
    type Body = Never;

    fn kind(&self) -> &str {
        self.0
    }

    fn attempt<'a>(&'a self, _: &'a Job) -> Attempted<'a, Never> {
        Box::pin(async { Err(NotInForm) })
    }
}

/// Returns the activities of a worker that carries the kinds given, at a beat of 10 seconds.
fn activities(kinds: &[&'static str]) -> Activities<Kind> {
    Activities {
        carried: kinds.iter().map(|kind| Arc::new(Kind(kind))).collect(),
        beat: Duration::from_secs(10),
        stop: Stop::default(),
    }
}

/// Returns what a worker is told of an address, with TLS where `tls` is some.
fn told(address: &str, tls: Option<Tls>) -> Told {
    Told {
        address: address.to_owned(),
        temporal_namespace: "prod".to_owned(),
        tls,
        queues: ["shop".to_owned()].into(),
    }
}

/// The worker names to Temporal's library one type for each kind and version that it carries.
///
/// Scenario: the activities of a worker that carries `shop.beat@1`, `shop.beat@2`, `shop.order@1` and `shop.wait@1` are registered, and the types that Temporal's library then holds are read.
///
/// Expected behavior:
/// - there is one for each kind and version, each named as a node writes the kind, and none that takes any type (Temporal runner §5).
#[test]
fn the_worker_names_one_type_for_each_kind_and_version_that_it_carries() {
    let kinds = ["shop.beat@1", "shop.beat@2", "shop.order@1", "shop.wait@1"];
    let activities = activities(&kinds);
    let mut definitions = ActivityDefinitions::default();

    for work in &activities.carried {
        Arc::new(activities.of(work)).register_all(&mut definitions);
    }

    let printed = format!("{definitions:?}");
    let mut named: Vec<&str> = printed.split('"').skip(1).step_by(2).collect();
    named.sort_unstable();
    assert_eq!(named, kinds, "{printed}");
}

/// Temporal's worker is made with the slots that the code names, at the pace of a beat, and with no grace.
///
/// Scenario: what Temporal's worker of the queue `shop` is made with is worked out, for a worker of two slots and a beat of 10 seconds.
///
/// Expected behavior:
/// - it asks on `shop`, and holds two activities at once;
/// - its library holds a heartbeat back no longer than a beat, and cancels the work of a stopped worker at once;
/// - Temporal is told no build of the worker's.
#[test]
fn temporal_s_worker_is_made_at_the_pace_of_a_beat_and_with_no_grace() {
    let beat = Duration::from_secs(10);

    let made = options(
        "shop",
        MaxJobs::new(2).unwrap(),
        &activities(&["shop.order@1"]),
    );

    assert_eq!(made.task_queue, "shop");
    let WorkerTuner::TunerHolder(tuner) = made.tuner else {
        panic!("its slots are of a fixed number");
    };
    let SlotSupplier::FixedSize(slots) = tuner.activity_task_slot_supplier else {
        panic!("its slots are of a fixed number");
    };
    assert_eq!(slots.num_slots, 2);
    assert_eq!(made.max_heartbeat_throttle_interval, beat);
    assert_eq!(made.default_heartbeat_throttle_interval, beat);
    assert_eq!(made.graceful_shutdown_period, Some(Duration::ZERO));
    assert_eq!(made.deployment_options.version.build_id, "");
    assert!(!made.deployment_options.use_worker_versioning);
}

/// A try connects over TLS where the worker is told so, with what the files held, and over none otherwise.
///
/// Scenario: a worker is told no TLS; TLS with certificates and a key; and TLS with neither.
///
/// Expected behavior:
/// - with no TLS, the address is reached by `http`, with no TLS and no key;
/// - with TLS, it is reached by `https`, with the certificates in place of the machine's own where there are some, and with the key;
/// - Temporal's library is given 10 seconds for the opening of each connection's socket.
#[test]
fn a_try_connects_with_what_the_worker_is_told() {
    let handed = |ca: Option<&str>, key: Option<&str>| Handed {
        ca: ca.map(|ca| ca.as_bytes().to_vec()),
        api_key: key.map(str::to_owned),
    };
    let to = |tls: Option<Tls>| target(&told("t.example:7233", tls)).unwrap();
    for (tls, given, url) in [
        (None, None, "http://t.example:7233/"),
        (
            Some(Tls::default()),
            Some((Some("held"), Some("the-key"))),
            "https://t.example:7233/",
        ),
        (
            Some(Tls::default()),
            Some((None, None)),
            "https://t.example:7233/",
        ),
    ] {
        let (ca, key) = given.unwrap_or_default();

        let made = connection(&to(tls), given.map(|(ca, key)| handed(ca, key)));

        assert_eq!(made.target.as_str(), url);
        assert_eq!(made.api_key.as_deref(), key);
        assert_eq!(made.connect_timeout, Some(Duration::from_secs(10)));
        let certificates = made.tls_options.map(|tls| tls.server_root_ca_cert);
        assert_eq!(
            certificates,
            given.map(|_| ca.map(|ca| ca.as_bytes().to_vec()))
        );
    }
}

/// A try that nothing answers is given up at the limit of a try (Temporal runner §1).
///
/// Scenario: an address of this machine takes a connection and answers nothing, and a try speaks TLS to it; once the try's first bytes are there, so that its socket is connected, the clock stands still, and moves to the next wait's end wherever nothing else is to be done.
///
/// Expected behavior:
/// - the try meets that Temporal is not reached, 10 seconds after its start, and not sooner or later.
#[test]
fn a_try_that_is_not_answered_is_given_up_at_the_limit() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    let (met, took) = runtime.block_on(async {
        let listens = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listens.local_addr().unwrap().to_string();
        let silent = async {
            let (taken, _) = listens.accept().await.unwrap();
            taken.readable().await.unwrap();
            tokio::time::pause();
            pending::<()>().await;
            drop(taken);
        };
        let library = Library {
            address: address.clone(),
            target: target(&told(&address, Some(Tls::default()))).unwrap(),
            namespace: "prod".to_owned(),
            runtime: Runtime::from_current_tokio(RuntimeOptions::default()).unwrap(),
            max_jobs: MaxJobs::FEWEST,
            activities: activities(&[]),
        };
        let handed = Handed {
            ca: None,
            api_key: None,
        };
        let from = Instant::now();
        let trying = timeout(Duration::from_mins(1), library.tried(Some(handed)));
        let Either::Right((met, _)) = select(pin!(silent), pin!(trying)).await else {
            panic!("the address never answers");
        };
        (met.unwrap().err(), from.elapsed())
    });

    assert_eq!(met, Some(Met::NotReached));
    assert_eq!(took.as_secs(), 10);
}
