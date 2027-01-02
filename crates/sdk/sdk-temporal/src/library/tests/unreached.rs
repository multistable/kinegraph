// SPDX-License-Identifier: Apache-2.0
//! What a try that does not reach Temporal meets, by its cause, and the line that the worker says of it: over what stands in for a Temporal that refuses, which the Temporal runner's tests keep.

use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::select;
use log::Level;
use reach::temporal::Met;
use runs::MaxJobs;
use temporalio_sdk::Runtime;
use temporalio_sdk::runtime::RuntimeOptions;

use self::named::first_call;
use self::refusing::{Answer, Folder, certified, refusing};
use super::super::{Library, met, target};
use super::{Kind, activities, told};
use crate::Tls;
use crate::connect::{Handed, Reaches as _, reached};
use crate::given::said;

#[path = "../../../../../contexts/runs/processes/runner-temporal/tests/runner-temporal/serving/named.rs"]
mod named;
#[path = "../../../../../contexts/runs/processes/runner-temporal/tests/runner-temporal/serving/refusing.rs"]
mod refusing;

/// What each answer of the stand-in says beside its code.
const MESSAGE: &str = "the server's own words";

/// The answer that the call is not authenticated.
const UNAUTHENTICATED: Answer = Answer::Grpc {
    code: 16,
    message: MESSAGE,
};

/// The answer that the server is unavailable.
const UNAVAILABLE: Answer = Answer::Grpc {
    code: 14,
    message: MESSAGE,
};

/// Returns what a future gives, run to its end on a runtime of one thread whose clock is the machine's, since the tries reach a server of another thread.
fn ran<F: Future>(work: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(work)
}

/// Returns the worker's part of Temporal's library at `address`, over TLS where `tls` is some.
fn library(address: &str, tls: Option<Tls>) -> Library<Kind> {
    Library {
        target: target(&told(address, tls)).unwrap(),
        namespace: "prod".to_owned(),
        runtime: Runtime::from_current_tokio(RuntimeOptions::default()).unwrap(),
        max_jobs: MaxJobs::FEWEST,
        activities: activities(&[]),
    }
}

/// Returns what a try meets at `address`, over TLS that the certificate in the file `ca` verifies where there is one.
fn met_at(address: &str, ca: Option<&Path>) -> Option<Met> {
    ran(async {
        let library = library(address, ca.map(|_| Tls::default()));
        let handed = ca.map(|ca| Handed {
            ca: Some(std::fs::read(ca).unwrap()),
            api_key: None,
        });
        library.tried(handed).await.err()
    })
}

/// Returns what a status of the code `code` is met as.
fn refused(code: &str) -> Met {
    Met::Refused {
        code: code.to_owned(),
    }
}

/// Returns an address of this machine at which nothing listens.
fn nothing() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .unwrap()
}

/// A try that does not reach Temporal meets its cause: the code that Temporal answered, a certificate that is not verified, a name that is not found, or that no connection was made (Temporal runner §1).
///
/// Scenario: a try is made over TLS at a server whose certificate verifies it, and which answers that the call is not authenticated; over no TLS at one that answers that it is unavailable; over TLS at the first with another certificate to verify it, and at one whose certificate names another host; at the name `temporal.invalid`, which no resolver finds; and at an address of this machine at which nothing listens.
///
/// Expected behavior:
/// - the first two meet what the server answered, each by its code;
/// - the next two meet a certificate that is not verified;
/// - the last two meet that the name is not found, and that no connection was made.
#[test]
fn a_try_that_does_not_reach_temporal_meets_its_cause() {
    let folders = [Folder::new(), Folder::new(), Folder::new()];
    let (tls, own) = certified(&folders[0], "IP:127.0.0.1");
    let (_, another) = certified(&folders[1], "IP:127.0.0.1");
    let (elsewhere, its_own) = certified(&folders[2], "DNS:elsewhere.example");
    let over_tls = refusing(UNAUTHENTICATED, Some(tls)).to_string();
    let over_none = refusing(UNAVAILABLE, None).to_string();
    let elsewhere = refusing(UNAUTHENTICATED, Some(elsewhere)).to_string();

    let met = [
        met_at(&over_tls, Some(&own)),
        met_at(&over_none, None),
        met_at(&over_tls, Some(&another)),
        met_at(&elsewhere, Some(&its_own)),
        met_at("temporal.invalid:7233", None),
        met_at(&nothing().to_string(), None),
    ];

    assert_eq!(
        met.map(Option::unwrap),
        [
            refused("Unauthenticated"),
            refused("Unavailable"),
            Met::Unverified,
            Met::Unverified,
            Met::NameNotFound,
            Met::NotReached,
        ]
    );
}

/// What fails on the way to an address that holds a name is told by its cause, though Temporal's library gives it as the status of its first call, as it gives what Temporal answers.
///
/// Scenario: the library's first call is made, as it makes one to an address that holds a name, over TLS, to a server whose certificate names `t.example`: with the name `t.example` and the server's own certificate to verify it, where the server answers that it is unavailable; with the name `other.example`; with another certificate to verify it; with the first two at an address at which nothing listens; and with them at a server that answers in HTML, as a proxy before Temporal may.
///
/// Expected behavior:
/// - the first meets what the server answered, by its code;
/// - the next two meet a certificate that is not verified;
/// - the last two meet that no connection was made.
#[test]
fn a_failure_on_the_way_to_a_name_is_no_answer_of_temporal_s() {
    let (folder, other) = (Folder::new(), Folder::new());
    let (tls, own) = certified(&folder, "DNS:t.example");
    let (_, another) = certified(&other, "DNS:t.example");
    let listens = refusing(UNAVAILABLE, Some(Arc::clone(&tls)));
    let proxy = refusing(Answer::Html(""), Some(tls));

    let met = [
        (listens, "t.example", &own),
        (listens, "other.example", &own),
        (listens, "t.example", &another),
        (nothing(), "t.example", &own),
        (proxy, "t.example", &own),
    ]
    .map(|(address, name, ca)| {
        let ca = std::fs::read(ca).unwrap();
        met(&ran(first_call(address, name, &ca)))
    });

    assert_eq!(
        met,
        [
            refused("Unavailable"),
            Met::Unverified,
            Met::Unverified,
            Met::NotReached,
            Met::NotReached,
        ]
    );
}

/// An answer that is not gRPC's, as a proxy before Temporal gives one, is no answer of Temporal's, though its library makes a status of it, with a code.
///
/// Scenario: a try is made at a server that answers HTTP's status 401 in HTML with no page, and at one that answers it with a page.
///
/// Expected behavior:
/// - each meets that no connection was made.
#[test]
fn an_answer_that_is_not_grpc_s_is_no_answer_of_temporal_s() {
    let met = ["", "<h1>Sign in</h1>"]
        .map(|page| met_at(&refusing(Answer::Html(page), None).to_string(), None));

    assert_eq!(met.map(Option::unwrap), [Met::NotReached, Met::NotReached]);
}

/// An API key that Temporal does not take is said by the code that Temporal answered, and the line holds nothing of the key, of the address and of the status's message (security §4).
///
/// Scenario: a worker told TLS, a file of certificates and one of the API key tries to reach Temporal at a server that the certificates verify, and which answers that the call is not authenticated, with a message of its own, until it has said a line.
///
/// Expected behavior:
/// - one line is said, at warning: that Temporal is not reached, since it answers `Unauthenticated`, and when it is tried again, and nothing more.
#[test]
fn a_key_that_temporal_refuses_is_said_by_the_status_s_code_alone() {
    let folder = Folder::new();
    let (tls, ca) = certified(&folder, "IP:127.0.0.1");
    let key = folder.path().join("the-key");
    std::fs::write(&key, "a key of the shop's\n").unwrap();
    let address = refusing(UNAUTHENTICATED, Some(tls)).to_string();
    let tls = Tls {
        ca: Some(ca),
        api_key_file: Some(key),
    };
    said();

    ran(async {
        let library = library(&address, Some(Tls::default()));
        let warned = async {
            while said().is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        select(pin!(reached(&library, Some(&tls))), pin!(warned)).await;
    });

    let line =
        "Temporal is not reached: Temporal answers Unauthenticated; it is tried again in 1 s";
    assert_eq!(said(), [(Level::Warn, line.to_owned())]);
}
