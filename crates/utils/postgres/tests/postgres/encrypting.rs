// SPDX-License-Identifier: Apache-2.0
//! A connection that is verified is encrypted or refused: a database that offers no encryption is refused and sent nothing in plain, and the certificates that verify it are read from their file once, as the pool is made.

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use kinegraph_postgres::{Database, Encryption, Fault, Pool, Roots, Schema, Unverified};

use crate::place::{database, run};

/// What a client sends first to ask a database for encryption: Postgres's `SSLRequest`, its length 8 and its code 80877103.
const ASKED: [u8; 8] = [0, 0, 0, 8, 0x04, 0xd2, 0x16, 0x2f];

/// A connection that is verified, to a database that offers no encryption, is refused as not verified.
///
/// Scenario: the tests' database, which offers no encryption, is given as verified against the machine's certificates, and a connection is taken.
///
/// Expected behavior:
/// - the take is `Unverified` with `NoEncryption`.
#[test]
fn a_verified_connection_to_a_database_that_offers_no_encryption_is_refused() {
    let Some(mut tests) = database("noencryption") else {
        return;
    };
    tests.encryption = Encryption::Verified(Roots::Machine);

    let taken = run(async { Pool::new(&tests).unwrap().take().await.map(drop) });

    assert_eq!(
        taken,
        Err(Fault::Unverified(Unverified::NoEncryption)),
        "{taken:?}"
    );
}

/// A database that offers no encryption, where it is asked for, is sent nothing after the ask: no user, no database's name, nothing in plain.
///
/// Scenario: a listener of the test's own stands where the database is, reads the ask for encryption, answers `N` as a database that offers none does, and then reads all that comes until the connection closes; a connection that is verified is taken from it, with a wait of two seconds.
///
/// Expected behavior:
/// - the take is `Unverified` with `NoEncryption`;
/// - the listener read the ask alone, and nothing after it.
#[test]
fn nothing_is_sent_in_plain_to_a_database_that_offers_no_encryption() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let heard = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut asked = [0; 8];
        stream.read_exact(&mut asked).unwrap();
        stream.write_all(b"N").unwrap();
        let mut after = Vec::new();
        stream.read_to_end(&mut after).unwrap();
        (asked, after)
    });
    let verified = Database {
        user: "kinegraph".to_owned(),
        host: "127.0.0.1".to_owned(),
        port,
        name: "kinegraph".to_owned(),
        encryption: Encryption::Verified(Roots::Machine),
        password_file: None,
        schema: Schema::named("kinegraph").unwrap(),
        connections: NonZeroUsize::MIN,
        wait: Duration::from_secs(2),
    };

    let taken = run(async { Pool::new(&verified).unwrap().take().await.map(drop) });
    let (asked, after) = heard.join().unwrap();

    assert_eq!(
        taken,
        Err(Fault::Unverified(Unverified::NoEncryption)),
        "{taken:?}"
    );
    assert_eq!((asked, after), (ASKED, Vec::new()));
}

/// The file of certificates is read as the pool is made, and one that cannot be read, or that holds no certificate, makes no pool.
///
/// Scenario: a pool is made verified against a file that is not there, and against a file that holds a line of text and no certificate.
///
/// Expected behavior:
/// - each is `RootsUnread`.
#[test]
fn a_file_of_certificates_that_holds_none_makes_no_pool() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("postgres-roots");
    fs::create_dir_all(&folder).unwrap();
    let empty = folder.join("empty.pem");
    fs::write(&empty, "no certificate\n").unwrap();
    let missing = folder.join("missing.pem");
    let _ = fs::remove_file(&missing);

    for file in [missing, empty] {
        let made = Pool::new(&Database {
            user: "kinegraph".to_owned(),
            host: "127.0.0.1".to_owned(),
            port: 5432,
            name: "kinegraph".to_owned(),
            encryption: Encryption::Verified(Roots::File(file.clone())),
            password_file: None,
            schema: Schema::named("kinegraph").unwrap(),
            connections: NonZeroUsize::MIN,
            wait: Duration::from_secs(2),
        });

        assert!(
            matches!(made, Err(Fault::RootsUnread { said: _ })),
            "{}: {:?}",
            file.display(),
            made.err()
        );
    }
}
