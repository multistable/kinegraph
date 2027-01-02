// SPDX-License-Identifier: Apache-2.0
//! What a try that does not reach Temporal meets, by its cause, and the line that the worker says of it: over what stands in for a Temporal that refuses, which the Temporal runner's tests keep.

use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::pin::pin;
use std::time::Duration;

use futures_util::future::select;
use log::Level;
use reach::temporal::Met;
use runs::MaxJobs;
use temporalio_sdk::Runtime;
use temporalio_sdk::runtime::RuntimeOptions;

use self::refusing::given::ran;
use self::refusing::{Answer, Folder, beside_a_dead_one, certified, refusing};
use super::super::{Library, target};
use super::{Kind, activities, told};
use crate::Tls;
use crate::connect::{Handed, Reaches as _, reached};
use crate::given::said;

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

/// Returns the worker's part of Temporal's library at `address`, over TLS where `tls` is some.
fn library(address: &str, tls: Option<Tls>) -> Library<Kind> {
    Library {
        address: address.to_owned(),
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

/// Temporal is reached though its name gives an address that no connection can be made to, beside the one where it serves (Temporal runner §1).
///
/// Scenario: a try is made at the name `localhost.`, which gives an address of IPv6 and one of IPv4, with the port of a server that listens on the second alone, over TLS that the certificate verifies, and answers that it is unavailable.
///
/// Expected behavior:
/// - it meets what the server answered, so it reached it.
#[test]
fn a_name_is_reached_though_one_of_its_addresses_is_not() {
    let folder = Folder::new();
    let (tls, ca) = certified(&folder, "DNS:localhost");
    let address = beside_a_dead_one(UNAVAILABLE, tls);

    assert_eq!(met_at(&address, Some(&ca)), Some(refused("Unavailable")));
}

/// An answer that is not gRPC's, as a proxy before Temporal gives one, or that is cut before its status, is no answer of Temporal's, though its library makes a status of it, with a code.
///
/// Scenario: a try is made at a server that answers HTTP's status 401 in HTML with no page, at one that answers it with a page, and at one that resets the call after the head of an answer of gRPC's.
///
/// Expected behavior:
/// - each meets that no connection was made.
#[test]
fn an_answer_that_is_not_grpc_s_is_no_answer_of_temporal_s() {
    let answers = [
        Answer::Html(""),
        Answer::Html("<h1>Sign in</h1>"),
        Answer::Cut,
    ];

    let met = answers.map(|answer| met_at(&refusing(answer, None).to_string(), None));

    let not_reached = || Some(Met::NotReached);
    assert_eq!(met, [not_reached(), not_reached(), not_reached()]);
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
