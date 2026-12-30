// SPDX-License-Identifier: Apache-2.0
//! A connection that is verified is encrypted or refused: a database that offers no encryption is refused and sent nothing in plain, and the certificates that verify it are read from their file once, as the pool is made.

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::thread;

use kinegraph_postgres::{Database, Encryption, Fault, Pool, Roots, Schema, Unverified};

use crate::place::{PATIENT, database, run};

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
/// Scenario: a listener of the test's own stands where the database is, reads the ask for encryption, answers `N` as a database that offers none does, and then reads all that comes until the connection closes; a connection that is verified is taken from it, with the tests' patient wait.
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
        limit: PATIENT,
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
        let refused = refused(&file);

        assert!(
            matches!(refused, Some(Fault::RootsUnread { said: _ })),
            "{}: {refused:?}",
            file.display()
        );
    }
}

/// A file of certificates that is not in PEM is said by its path, as one that holds no certificate is, and nothing of what it holds is said; one that cannot be read is said in the system's words.
///
/// Scenario: a pool is made verified against a file of one line of 2,000 bytes, a certificate whose line ends are written as `\` and `n`; against a certificate whose last line is missing; against a file that holds a line of text; and against a file that is not there.
///
/// Expected behavior:
/// - each is `RootsUnread`;
/// - the first two say that the file is not a file of certificates in PEM, and the third that it holds no certificate, each with the file's path and nothing else;
/// - the last says that there is no such file, with its path.
#[test]
fn a_file_of_certificates_that_is_not_in_pem_is_said_by_its_path_alone() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("postgres-roots");
    fs::create_dir_all(&folder).unwrap();
    let (begin, end) = ("-----BEGIN CERTIFICATE-----", "-----END CERTIFICATE-----");
    let body = "A".repeat(2_000 - begin.len() - end.len() - 4);
    let texts = [
        ("line.pem", format!("{begin}\\n{body}\\n{end}")),
        ("cut.pem", format!("{begin}\nAAAA\n")),
        ("words.pem", "no certificate\n".to_owned()),
    ];
    assert_eq!(texts[0].1.len(), 2_000);
    let missing = folder.join("nowhere.pem");
    let _ = fs::remove_file(&missing);

    let mut said = Vec::new();
    for (name, text) in &texts {
        fs::write(folder.join(name), text).unwrap();
        said.push(refused(&folder.join(name)));
    }
    let unread = refused(&missing);

    let path = |name: &str| folder.join(name).display().to_string();
    let expected = [
        format!("{} is not a file of certificates in PEM", path("line.pem")),
        format!("{} is not a file of certificates in PEM", path("cut.pem")),
        format!("{} holds no certificate", path("words.pem")),
    ];
    assert_eq!(
        said,
        expected
            .map(|said| Some(Fault::RootsUnread { said }))
            .to_vec()
    );
    assert!(
        matches!(&unread, Some(Fault::RootsUnread { said }) if said.contains("No such file or directory") && said.contains(&path("nowhere.pem"))),
        "{unread:?}"
    );
}

/// Returns why no pool is made that is verified against the certificates of `file`, or none where one is.
fn refused(file: &Path) -> Option<Fault> {
    Pool::new(&Database {
        user: "kinegraph".to_owned(),
        host: "127.0.0.1".to_owned(),
        port: 5432,
        name: "kinegraph".to_owned(),
        encryption: Encryption::Verified(Roots::File(file.to_owned())),
        password_file: None,
        schema: Schema::named("kinegraph").unwrap(),
        connections: NonZeroUsize::MIN,
        limit: PATIENT,
    })
    .err()
}
