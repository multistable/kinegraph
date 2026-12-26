// SPDX-License-Identifier: Apache-2.0
//! How a server is reached: its port, the certificate and the name that verify it, the bound of a call that it does not read, and the connection of a call that its caller gives up; the twin of the Python package's `test_server_reached.py`.
//!
//! The certificate of a server over TLS is made for each test by `openssl`, as `desk.rs` says, and no system holds it.

use std::ffi::OsString;
use std::io::{ErrorKind, Read as _};
use std::net::TcpListener;
use std::time::Duration;

use kinegraph_sdk::{Class, Context, Server};
use runs::BeatReplyRead;
use rustls::crypto::CryptoProvider;
use serde_json::json;

use super::beat;
use crate::aids::desk::{Desk, go_on};
use crate::aids::given::{Folder, certified, told};

/// A server over TLS is verified against this machine's certificates, or those that `SSL_CERT_FILE` names.
///
/// Scenario: a server over TLS is beaten for with the machine's certificates, and then with `SSL_CERT_FILE` naming its certificate.
///
/// Expected behavior:
/// - the first is refused as `refused`'s `server_unverified`, whose fix names `SSL_CERT_FILE`;
/// - the server is asked nothing for it;
/// - the second is answered.
#[test]
fn an_https_server_is_verified_against_this_machines_certificates() {
    let folder = Folder::new();
    let (tls, certificate) = certified(&folder, "IP:127.0.0.1");
    let desk = Desk::serving(Some(tls));
    desk.reply(go_on());
    let trusting = told(&[("SSL_CERT_FILE", certificate.to_str().unwrap())]);

    let unverified = beat(
        &Server::told(Some(&desk.address), Some("shop"), &told(&[])).unwrap(),
        0,
    )
    .unwrap_err();
    let asked_before = desk.asked().len();
    let answered = beat(
        &Server::told(Some(&desk.address), Some("shop"), &trusting).unwrap(),
        0,
    );

    assert_eq!(
        (unverified.class(), unverified.reason()),
        (Class::Refused, "server_unverified")
    );
    assert_eq!(unverified.details()["server"], json!(desk.address));
    assert!(
        unverified.fix().contains("SSL_CERT_FILE"),
        "{}",
        unverified.fix()
    );
    assert_eq!(asked_before, 0);
    assert!(answered.is_ok(), "{answered:?}");
}

/// The folders that `SSL_CERT_DIR` names verify a server by each file that they hold, whatever its name, a link followed.
///
/// Scenario: a server over TLS is beaten for with `SSL_CERT_DIR` naming two folders, joined as the platform joins paths: an empty one, and one that holds a link named `server.crt` to the server's certificate.
///
/// Expected behavior:
/// - the call is answered.
#[test]
fn the_folders_of_ssl_cert_dir_verify_a_server_by_each_file_that_they_hold() {
    let folder = Folder::new();
    let (tls, certificate) = certified(&folder, "IP:127.0.0.1");
    let desk = Desk::serving(Some(tls));
    desk.reply(go_on());
    let (empty, held) = (folder.path().join("empty"), folder.path().join("held"));
    std::fs::create_dir(&empty).unwrap();
    std::fs::create_dir(&held).unwrap();
    std::os::unix::fs::symlink(&certificate, held.join("server.crt")).unwrap();
    let mut trusting = told(&[]);
    trusting.insert(
        OsString::from("SSL_CERT_DIR"),
        std::env::join_paths([empty, held]).unwrap(),
    );

    let answered = beat(
        &Server::told(Some(&desk.address), Some("shop"), &trusting).unwrap(),
        0,
    );

    assert!(answered.is_ok(), "{answered:?}");
}

/// A certificate that is trusted but names another host does not verify the server.
///
/// Scenario: a server over TLS whose certificate, which `SSL_CERT_FILE` names, names another host alone is beaten for at `127.0.0.1`.
///
/// Expected behavior:
/// - the call is refused as `refused`'s `server_unverified`;
/// - the server is asked nothing.
#[test]
fn a_trusted_certificate_of_another_name_is_not_verified() {
    let folder = Folder::new();
    let (tls, certificate) = certified(&folder, "DNS:elsewhere.example");
    let desk = Desk::serving(Some(tls));
    let trusting = told(&[("SSL_CERT_FILE", certificate.to_str().unwrap())]);

    let refusal = beat(
        &Server::told(Some(&desk.address), Some("shop"), &trusting).unwrap(),
        0,
    )
    .unwrap_err();

    assert_eq!(
        (refusal.class(), refusal.reason()),
        (Class::Refused, "server_unverified")
    );
    assert!(desk.asked().is_empty());
}

/// A program that installed a default crypto provider of its own still reaches its server, as the library takes none from the process.
///
/// Scenario: the program installs, for the whole process, a default provider that holds no cipher suite, which no connection can be made with, and a server over TLS is beaten for with `SSL_CERT_FILE` naming its certificate.
///
/// Expected behavior:
/// - the call is answered.
#[test]
fn a_program_that_installed_another_default_provider_still_connects() {
    let folder = Folder::new();
    let (tls, certificate) = certified(&folder, "IP:127.0.0.1");
    let desk = Desk::serving(Some(tls));
    desk.reply(go_on());
    #[expect(
        deprecated,
        reason = "ring's provider is the one that the library takes"
    )]
    let none = CryptoProvider {
        cipher_suites: Vec::new(),
        ..rustls::crypto::ring::default_provider()
    };
    none.install_default().expect(
        "no default provider was installed in this process before this test: the library installs none, and no other test does",
    );
    let trusting = told(&[("SSL_CERT_FILE", certificate.to_str().unwrap())]);

    let answered = beat(
        &Server::told(Some(&desk.address), Some("shop"), &trusting).unwrap(),
        0,
    );

    assert!(answered.is_ok(), "{answered:?}");
}

/// A server whose address names no port is asked at its scheme's own.
///
/// Scenario: a beat is asked of an `https://` address and an `http://` one at `localhost` that name no port, and of one that names its port, at which nothing listens on this machine.
///
/// Expected behavior:
/// - each is refused as `server_unreachable`, saying that the connection to its host failed, at 443, at 80 and at the port named.
#[test]
fn an_address_with_no_port_asks_its_schemes_own() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let named = format!("http://localhost:{port}");

    let whys: Vec<_> = ["https://localhost", "http://localhost", named.as_str()]
        .into_iter()
        .map(|address| {
            let refusal = beat(
                &Server::told(Some(address), Some("shop"), &told(&[])).unwrap(),
                0,
            )
            .unwrap_err();
            assert_eq!(refusal.reason(), "server_unreachable", "{refusal:?}");
            refusal.details()["why"].as_str().unwrap().to_owned()
        })
        .collect();

    for (why, port) in whys.iter().zip(["443", "80", &port.to_string()]) {
        assert!(
            why.starts_with(&format!("the connection failed: localhost:{port}: ")),
            "{why}"
        );
    }
}

/// A call whose body the server never reads ends when no reply has come within its bound.
///
/// Scenario: with the clock stopped, so that time passes only while the program waits, a settle of a text of 16 MB is asked of a server that never reads it. The size passes what the two ends of a connection hold between them unread: Linux, where the checks run, lets them hold up to about 10 MiB. A body held whole would leave nothing unsent, and a call that waited to close its connection would end too.
///
/// Expected behavior:
/// - the call is refused as `server_unreachable` after 60 seconds of the stopped clock, saying so.
#[test]
fn a_call_to_a_server_that_does_not_read_ends_within_its_bound() {
    let deaf = TcpListener::bind("127.0.0.1:0").unwrap();
    let server = Server::told(
        Some(&format!("http://{}", deaf.local_addr().unwrap())),
        Some("shop"),
        &told(&[]),
    )
    .unwrap();
    let settle =
        json!({"protocol": 1, "key": "k1", "attempt": 1, "result": "x".repeat(16_000_000)});
    let stopped = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap();

    let (waited, refusal) = stopped.block_on(async {
        let started = tokio::time::Instant::now();
        let refusal = server
            .call::<BeatReplyRead>(Context::Runs, "settle", &settle, 0)
            .await
            .unwrap_err();
        (started.elapsed(), refusal)
    });

    assert_eq!(waited, Duration::from_secs(60));
    assert_eq!(refusal.reason(), "server_unreachable");
    assert_eq!(
        refusal.details()["why"],
        json!("no reply came within 60 seconds")
    );
}

/// A call that its caller gives up closes its connection, while the program goes on.
///
/// Scenario: a server takes the connection of a settle of a text of 16 MB and reads nothing of it, so that the call is still writing its body; once the server holds the connection, the test gives the call up, a fifth of a second later; then, while the runtime still runs, the server reads the connection to its end. Each wait is bounded, ten seconds at most, so that the test ends however the call goes.
///
/// Expected behavior:
/// - the server takes the call's connection, and the call is still writing when it is given up;
/// - the server then reads part of the body and the connection's end, within ten seconds, where a connection kept open after its call would write the whole body and wait for a reply.
#[test]
fn a_call_that_its_caller_gives_up_closes_its_connection() {
    let mute = TcpListener::bind("127.0.0.1:0").unwrap();
    mute.set_nonblocking(true).unwrap();
    let server = Server::told(
        Some(&format!("http://{}", mute.local_addr().unwrap())),
        Some("shop"),
        &told(&[]),
    )
    .unwrap();
    let settle =
        json!({"protocol": 1, "key": "k1", "attempt": 1, "result": "x".repeat(16_000_000)});
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let step = Duration::from_millis(10);

    let (given_up, ended) = runtime.block_on(async {
        let mut call = Box::pin(server.call::<BeatReplyRead>(Context::Runs, "settle", &settle, 0));
        let mut taken = None;
        for _ in 0..1_000 {
            if tokio::time::timeout(step, &mut call).await.is_ok() {
                break;
            }
            if let Ok((stream, _)) = mute.accept() {
                taken = Some(stream);
                break;
            }
        }
        let given_up = taken.is_some()
            && tokio::time::timeout(Duration::from_millis(200), &mut call)
                .await
                .is_err();
        drop(call);
        let mut ended = false;
        if let Some(mut stream) = taken {
            stream.set_nonblocking(true).unwrap();
            let mut bytes = vec![0; 64 * 1024];
            let mut read = 0;
            for _ in 0..1_000 {
                match stream.read(&mut bytes) {
                    Ok(0) => {
                        ended = read < 16_000_000;
                        break;
                    }
                    Ok(more) => read += more,
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        tokio::time::sleep(step).await;
                    }
                    Err(error) => {
                        ended = error.kind() == ErrorKind::ConnectionReset;
                        break;
                    }
                }
            }
        }
        (given_up, ended)
    });

    assert!(given_up);
    assert!(ended);
}
