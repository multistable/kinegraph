// SPDX-License-Identifier: Apache-2.0
//! What the serving says of a try that does not reach Temporal, by its cause, as its line of the log holds it: over what stands in for a Temporal that refuses (`refusing.rs`), with no development server. Each test reads the lines that its own thread said, since none of them holds a text of the test's own. The server's clock never moves, so a serving makes one try.

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use futures_util::future::select;
use kinegraph_runner_temporal::TemporalRunner;
use kinegraph_runs::{ServerTemporal, TemporalTls};
use log::Level;

use super::refusing::{Answer, Folder, certified, refusing};
use super::{AT, on_one_thread};
use crate::deployed::Deployed;
use crate::instant;
use crate::moved::MovedClock;
use crate::said::{listen, said_by};
use crate::stored::Stored;
use crate::temporal::graphs;

/// What each answer of the stand-in says beside its code.
const MESSAGE: &str = "the server's own words";

/// Returns each line that a serving says, with its level, of its first try to reach Temporal at `address`, over TLS as `tls` says where it is some.
fn said_of(address: &str, tls: Option<TemporalTls>) -> Vec<(Level, String)> {
    listen();
    let said = || said_by(Some(thread::current().id()), "Temporal is not reached");
    let before = said().len();
    let temporal = ServerTemporal {
        address: address.to_owned(),
        namespace: "default".to_owned(),
        tls,
        queue: "kinegraph".to_owned(),
        queues: BTreeMap::new(),
    };
    let (_, serving) = TemporalRunner::new(
        temporal,
        Arc::new(Stored::default()),
        Arc::new(Deployed::default()),
        graphs(),
        Arc::default(),
        Arc::new(MovedClock::new(instant(AT))),
    )
    .unwrap();
    on_one_thread(|| async {
        let warned = async {
            while said().len() == before {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        select(pin!(serving.serve()), pin!(warned)).await;
    });
    said().split_off(before)
}

/// Returns TLS whose CA's certificate is the file `ca`, with no API key.
fn verified_by(ca: &Path) -> TemporalTls {
    TemporalTls {
        ca: Some(ca.to_owned()),
        api_key_file: None,
    }
}

/// A try that does not reach Temporal is said by its cause: the code that Temporal answered, a certificate that is not verified, a name that is not found, or that no connection was made (Temporal runner §1).
///
/// Scenario: a serving makes its first try at a server with no TLS that answers that it is unavailable; over TLS at one whose certificate another CA's file is to verify, and at one whose certificate names another host; at the name `temporal.invalid`, which no resolver finds; and at an address of this machine at which nothing listens.
///
/// Expected behavior:
/// - each is said once, at `warn`, in the words of its cause, with when it is tried again.
///
/// It breaks where one code is said of every status, and where any of the causes is said as another.
#[test]
fn a_try_that_does_not_reach_temporal_is_said_by_its_cause() {
    let folders = [Folder::new(), Folder::new(), Folder::new()];
    let (tls, _) = certified(&folders[0], "IP:127.0.0.1");
    let (_, another) = certified(&folders[1], "IP:127.0.0.1");
    let (elsewhere, its_own) = certified(&folders[2], "DNS:elsewhere.example");
    let answer = Answer::Grpc {
        code: 14,
        message: MESSAGE,
    };
    let at = |tls| refusing(answer, tls).to_string();
    let nothing = TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .unwrap()
        .to_string();

    for (address, tls, cause) in [
        (at(None), None, "Temporal answers Unavailable"),
        (
            at(Some(tls)),
            Some(verified_by(&another)),
            "Temporal's certificate, or its name, is not verified",
        ),
        (
            at(Some(elsewhere)),
            Some(verified_by(&its_own)),
            "Temporal's certificate, or its name, is not verified",
        ),
        (
            "temporal.invalid:7233".to_owned(),
            None,
            "its name is not found",
        ),
        (nothing, None, "no connection was made"),
    ] {
        let line = format!("Temporal is not reached: {cause}; it is tried again in 1 s");
        assert_eq!(said_of(&address, tls), [(Level::Warn, line)], "{address}");
    }
}

/// An answer that is not gRPC's, as a proxy before Temporal gives one, is said as no connection, and never as Temporal's own by the code that the library makes of it (Temporal runner §1).
///
/// Scenario: a serving makes its first try at a server that answers HTTP's status 401 in HTML with no page, and at one that answers it with a page.
///
/// Expected behavior:
/// - each is said once, at `warn`: that no connection was made, and when it is tried again.
///
/// It breaks where each status that holds no cause is taken for an answer of Temporal's.
#[test]
fn an_answer_that_is_not_grpc_s_is_no_answer_of_temporal_s() {
    let said = ["", "<h1>Sign in</h1>"].map(|page| {
        let address = refusing(Answer::Html(page), None).to_string();
        said_of(&address, None)
    });

    let line = "Temporal is not reached: no connection was made; it is tried again in 1 s";
    let once = || vec![(Level::Warn, line.to_owned())];
    assert_eq!(said, [once(), once()]);
}

/// An API key that Temporal does not take is said by the code that Temporal answered, and the line holds nothing of the key, of the address and of the status's message (security §4).
///
/// Scenario: a serving makes its first try over TLS, with an API key, at a server whose certificate the CA's file verifies, and which answers that the call is not authenticated, with a message of its own.
///
/// Expected behavior:
/// - one line is said, at `warn`: that Temporal is not reached, since it answers `Unauthenticated`, and when it is tried again, and nothing more.
///
/// It breaks where the line says that no connection was made, and where it holds the status's message.
#[test]
fn a_key_that_temporal_refuses_is_said_by_the_status_s_code_alone() {
    let folder = Folder::new();
    let (tls, ca) = certified(&folder, "IP:127.0.0.1");
    let key = folder.path().join("the-key");
    std::fs::write(&key, "a key of the shop's\n").unwrap();
    let answer = Answer::Grpc {
        code: 16,
        message: MESSAGE,
    };
    let address = refusing(answer, Some(tls)).to_string();
    let tls = TemporalTls {
        ca: Some(ca),
        api_key_file: Some(key),
    };

    let said = said_of(&address, Some(tls));

    let line =
        "Temporal is not reached: Temporal answers Unauthenticated; it is tried again in 1 s";
    assert_eq!(said, [(Level::Warn, line.to_owned())]);
}
