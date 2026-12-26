// SPDX-License-Identifier: Apache-2.0
//! What a worker is told: its server, its space and its credential, and the refusals of a start; the twin of the Python package's `test_server_told.py`.
//!
//! How a call is made with them is in `calls.rs`. A space that the code names is a Rust text, which UTF-8 always writes, so the Python package's case of one that it does not write has no twin here.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;

use kinegraph_sdk::{NotStarted, Server, Unstarted};

use crate::aids::given::{CREDENTIAL_FILE, Folder, told};

/// What the details of a refusal expect of a server's address.
const ADDRESS: &str = "`http://` or `https://`, a host, and a port where it is not the scheme's own, such as `http://127.0.0.1:5463`";

/// What the details of a refusal expect of a space.
const SPACE: &str = "a space's name, of text that UTF-8 writes";

/// A start that a leaf would refuse: what the code names as the server, the variable told beside a credential that would be refused too, and the refusal's reason, details and sentence.
type Case<'a> = (
    Option<&'a str>,
    (&'a str, OsString),
    Unstarted,
    &'a [(&'a str, &'a str)],
    &'a str,
);

/// Returns the refusal of a start, of what the worker is told.
fn refused(
    server: Option<&str>,
    space: Option<&str>,
    variables: &HashMap<OsString, OsString>,
) -> NotStarted {
    Server::told(server, space, variables).unwrap_err()
}

/// Returns the details of a refusal, of the pairs given.
fn details(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

/// Returns a variable that holds the bytes given, which UTF-8 need not write.
fn bytes(text: &[u8]) -> OsString {
    OsString::from_vec(text.to_vec())
}

/// Where neither the code nor a variable names a server or a credential, none is presented.
///
/// Scenario: a worker is told its space alone, by its variable.
///
/// Expected behavior:
/// - it asks the address where a server in development listens;
/// - it asks in that space;
/// - it has no credential to present.
#[test]
fn a_worker_told_nothing_asks_the_development_server_with_no_credential() {
    let told = Server::told(None, None, &told(&[("KINEGRAPH_SPACE", "shop")])).unwrap();

    assert_eq!(told.address(), "http://127.0.0.1:5463");
    assert_eq!(told.space(), "shop");
    assert_eq!(told.credential(), None);
}

/// The server and the space that the code names win over their variables, as options do.
///
/// Scenario: the code names a server and a space, and the variables name others, the server's one that is no address and the space's one of bytes that are not UTF-8.
///
/// Expected behavior:
/// - the worker asks the code's server, in the code's space;
/// - neither variable refuses anything, as neither is read.
#[test]
fn what_the_code_names_wins_over_its_variable_which_is_not_read() {
    let mut variables = told(&[("KINEGRAPH_SERVER", "not an address")]);
    variables.insert(OsString::from("KINEGRAPH_SPACE"), bytes(b"oth\xffer"));

    let told = Server::told(Some("https://kinegraph.example"), Some("shop"), &variables).unwrap();

    assert_eq!(
        (told.address(), told.space()),
        ("https://kinegraph.example", "shop")
    );
}

/// An address is `http://` or `https://`, a host, and a port where it is not the scheme's own.
///
/// Scenario: a worker is told each of four addresses: a port, none, a host of IPv6, and a `/`.
///
/// Expected behavior:
/// - each is taken as it is written.
#[test]
fn an_address_of_a_scheme_a_host_and_a_port_is_taken() {
    for address in [
        "http://127.0.0.1:5463",
        "https://kinegraph.example",
        "http://[::1]:5463",
        "http://a.b/",
    ] {
        let told = Server::told(Some(address), Some("shop"), &HashMap::new()).unwrap();

        assert_eq!(told.address(), address);
    }
}

/// What is not a scheme, a host and a port alone is no server's address.
///
/// Scenario: the code names each address that holds one thing that an address may not: another scheme, no host, a host of another form, a user, a port past the last, a path, a query and a fragment, white space or a control character after, before and inside, an empty query and an empty fragment, an IPv6 host with a zone, the port 0, a bracketed host that is no IPv6 address, and text before a bracketed host.
///
/// Expected behavior:
/// - the start is refused as `invalid_argument`, whose details name the server, and say how an address is written;
/// - the message says that what the code names is no address, and how to write one.
#[test]
fn an_address_of_anything_more_or_less_is_refused() {
    for address in [
        "ftp://a.b",
        "http://",
        "http://a_b",
        "http://u@a.b",
        "http://a.b:99999",
        "http://a.b/v1",
        "http://a.b?q=1",
        "http://a.b#f",
        "http://a.b\n",
        " http://a.b",
        "http://a\t.b",
        "http://a.b?",
        "http://a.b#",
        "http://[fe80::1%25eth0]:5463",
        "http://a.b:0",
        "http://[v1.x]:5463",
        // Text before a bracket: the host's form refuses it, as a bracket opens a host or is none of it.
        "http://a[::1]:5463",
    ] {
        let refusal = refused(Some(address), Some("shop"), &HashMap::new());

        assert_eq!(refusal.reason, Unstarted::InvalidArgument, "{address}");
        assert_eq!(
            refusal.details,
            details(&[("argument", "server"), ("expected", ADDRESS)])
        );
        assert!(
            refusal.to_string().contains(
                "the server that the code names is no server's address: name `http://` or"
            ),
            "{refusal}"
        );
    }
}

/// A worker does not start where what it is told would refuse a leaf, and says what is wrong.
///
/// Scenario: a worker is told a server's variable that is no address, and one that is empty, both of the credential's variables, a space's variable whose bytes are not UTF-8, a server in the code that is no address beside a variable that would be refused, and an empty space, each with a credential that would also refuse it.
///
/// Expected behavior:
/// - the start is refused with the command line's reason, the first of its order that holds;
/// - its details hold the reason's keys: they name the variable, or what the code names, and say what is expected there;
/// - the message says which variable, or what the code names, and what to set.
#[test]
fn a_worker_that_a_leaf_would_refuse_does_not_start() {
    let server = |value: &str| ("KINEGRAPH_SERVER", OsString::from(value));
    let cases: [Case<'_>; 6] = [
        (
            None,
            server("ftp://a.b"),
            Unstarted::InvalidVariable,
            &[("variable", "KINEGRAPH_SERVER"), ("expected", ADDRESS)],
            "KINEGRAPH_SERVER holds no server's address: set it to `http://`",
        ),
        (
            None,
            server(""),
            Unstarted::InvalidVariable,
            &[("variable", "KINEGRAPH_SERVER"), ("expected", ADDRESS)],
            "KINEGRAPH_SERVER holds no server's address: set it to `http://`",
        ),
        (
            None,
            (CREDENTIAL_FILE, OsString::from("c.txt")),
            Unstarted::InvalidVariable,
            &[
                ("variable", "KINEGRAPH_CREDENTIAL_FILE"),
                ("expected", "no value where KINEGRAPH_CREDENTIAL is set"),
            ],
            "KINEGRAPH_CREDENTIAL and KINEGRAPH_CREDENTIAL_FILE are both set: unset one",
        ),
        (
            None,
            ("KINEGRAPH_SPACE", bytes(b"sh\xffop")),
            Unstarted::InvalidVariable,
            &[("variable", "KINEGRAPH_SPACE"), ("expected", SPACE)],
            "KINEGRAPH_SPACE holds bytes that are not UTF-8: set it to a space's name",
        ),
        (
            Some("ftp://a.b"),
            server("ftp://a.b"),
            Unstarted::InvalidArgument,
            &[("argument", "server"), ("expected", ADDRESS)],
            "the server that the code names is no server's address: name `http://`",
        ),
        (
            None,
            ("KINEGRAPH_SPACE", OsString::new()),
            Unstarted::NoSpace,
            &[],
            "no space is named: set KINEGRAPH_SPACE",
        ),
    ];

    for (code, (name, value), reason, expected, said) in cases {
        let mut variables = told(&[("KINEGRAPH_CREDENTIAL", " ")]);
        variables.insert(OsString::from(name), value);

        let refusal = refused(code, None, &variables);

        assert_eq!(refusal.reason, reason, "{said}");
        assert_eq!(refusal.details, details(expected), "{said}");
        assert!(refusal.to_string().contains(said), "{refusal}");
    }
}

/// A credential is not empty, 8 KiB at most, and holds no white space inside and no control.
///
/// Scenario: each credential that is none is given by its variable, and then in a file: an empty one, one of 8,193 bytes, which is one byte past 8 KiB, one of 8,193 bytes that holds a space too, one with white space inside, one with the separator U+001C inside, which Python's `str.isspace` takes as white space, and one with a control character.
///
/// Expected behavior:
/// - each start is refused as `credential_unusable`, whose details say where it was read, and why it is none: the long one that holds a space as too long, since the length is judged first, and the one with U+001C as holding white space inside;
/// - the message names the variable, says why, and says what to set;
/// - the refusal holds nothing of what was read.
#[test]
fn what_is_no_credential_does_not_start_a_worker() {
    let folder = Folder::new();
    let held = folder.path().join("credential");
    let long = format!("{}s3c", "s3cr3t".repeat(1365));
    let spaced_long = format!("s3cr3t {}s3", "s3cr3t".repeat(1364));
    for (credential, said) in [
        (" \n", "it is empty"),
        (long.as_str(), "it is longer than 8 KiB"),
        (spaced_long.as_str(), "it is longer than 8 KiB"),
        ("s3cr3t s3cr3t", "it holds white space inside"),
        ("s3cr3t\u{1c}s3cr3t", "it holds white space inside"),
        ("s3cr3t\u{7f}", "it holds a control character"),
    ] {
        std::fs::write(&held, credential).unwrap();

        let given = refused(
            None,
            Some("shop"),
            &told(&[("KINEGRAPH_CREDENTIAL", credential)]),
        );
        let named = refused(
            None,
            Some("shop"),
            &told(&[(CREDENTIAL_FILE, held.to_str().unwrap())]),
        );

        let why = format!("holds no credential: {said}");
        assert_eq!(
            (given.reason, named.reason),
            (Unstarted::CredentialUnusable, Unstarted::CredentialUnusable)
        );
        assert_eq!(
            given.details,
            details(&[("source", "variable"), ("why", &why)])
        );
        assert_eq!(named.details, details(&[("source", "file"), ("why", &why)]));
        assert!(given.to_string().contains(&format!(
            "KINEGRAPH_CREDENTIAL {why}: set it to the credential"
        )));
        assert!(named.to_string().contains(&format!(
            "{CREDENTIAL_FILE} names {why}: set {CREDENTIAL_FILE}"
        )));
        assert!(!format!("{given}{named}{given:?}{named:?}").contains("s3cr3t"));
    }
}

/// The white space around a credential is left out, the four separators that Python's `str.isspace` takes among it.
///
/// Scenario: a worker is told by its variable a credential with a space, U+001C and U+001D before it, and a line feed, U+001E and U+001F after it.
///
/// Expected behavior:
/// - it starts, and presents the credential alone.
#[test]
fn the_white_space_around_a_credential_is_left_out_the_separators_among_it() {
    let given = "\u{1c}\u{1d} s3cr3t\n\u{1e}\u{1f}";

    let separated = Server::told(
        None,
        Some("shop"),
        &told(&[("KINEGRAPH_CREDENTIAL", given)]),
    )
    .unwrap();

    assert_eq!(separated.credential().as_deref(), Some("s3cr3t"));
}

/// The file that is to hold the credential must be read.
///
/// Scenario: the credential's file is missing.
///
/// Expected behavior:
/// - the start is refused as `credential_unusable`, whose details say that the file cannot be read;
/// - the message names the variable and what to set.
#[test]
fn a_credential_file_that_cannot_be_read_does_not_start_a_worker() {
    let folder = Folder::new();
    let missing = folder.path().join("credential");

    let named = refused(
        None,
        Some("shop"),
        &told(&[(CREDENTIAL_FILE, missing.to_str().unwrap())]),
    );

    let said = named.to_string();
    assert!(
        said.starts_with("the file that KINEGRAPH_CREDENTIAL_FILE names cannot be"),
        "{said}"
    );
    assert!(
        said.ends_with(&format!(
            "set {CREDENTIAL_FILE} to a file that holds the credential alone"
        )),
        "{said}"
    );
    assert_eq!(named.reason, Unstarted::CredentialUnusable);
    assert_eq!(named.details["source"], "file");
    assert!(named.details["why"].starts_with("cannot be read: "));
}

/// A credential whose bytes are not UTF-8 refuses the start, and no error holds it.
///
/// Scenario: a credential with a byte that is not UTF-8 is given by its variable, and then in a file.
///
/// Expected behavior:
/// - each start is refused as `credential_unusable`, whose details say that it is not UTF-8;
/// - the message names the variable, says why, and says what to set;
/// - neither the refusal nor what it writes of itself holds what was read.
#[test]
fn a_credential_that_is_not_utf_8_does_not_start_a_worker_and_is_held_nowhere() {
    let folder = Folder::new();
    let held = folder.path().join("credential");
    std::fs::write(&held, b"s3cr3t\xff").unwrap();
    let mut variables = HashMap::new();
    variables.insert(OsString::from("KINEGRAPH_CREDENTIAL"), bytes(b"s3cr3t\xff"));

    let given = refused(None, Some("shop"), &variables);
    let named = refused(
        None,
        Some("shop"),
        &told(&[(CREDENTIAL_FILE, held.to_str().unwrap())]),
    );

    let why = "holds text that is not UTF-8";
    assert_eq!(
        given.details,
        details(&[("source", "variable"), ("why", why)])
    );
    assert_eq!(named.details, details(&[("source", "file"), ("why", why)]));
    assert!(given.to_string().contains(&format!(
        "KINEGRAPH_CREDENTIAL {why}: set it to the credential"
    )));
    assert!(named.to_string().contains(&format!(
        "{CREDENTIAL_FILE} names {why}: set {CREDENTIAL_FILE}"
    )));
    assert!(!format!("{given}{named}{given:?}{named:?}").contains("s3cr3t"));
}

/// A credential changed in its file is the next call's, and one that is none changes nothing.
///
/// Scenario: the credential's file holds one credential of 8 KiB with a line feed after it, then another, then nothing, and then it is removed.
///
/// Expected behavior:
/// - the first is read without the white space around it;
/// - the second is read when it is changed;
/// - the second stays the one presented once the file holds none, and once it is gone;
/// - what the server writes of itself holds no credential.
#[test]
fn the_credential_is_read_for_each_call_and_the_last_good_one_kept() {
    let folder = Folder::new();
    let held = folder.path().join("credential");
    let first = "a".repeat(8192);
    std::fs::write(&held, format!("{first}\n")).unwrap();
    let told = Server::told(
        None,
        Some("shop"),
        &told(&[(CREDENTIAL_FILE, held.to_str().unwrap())]),
    )
    .unwrap();
    let mut read = vec![told.credential()];
    std::fs::write(&held, "second").unwrap();
    read.push(told.credential());
    std::fs::write(&held, "").unwrap();
    read.push(told.credential());
    std::fs::remove_file(&held).unwrap();
    read.push(told.credential());

    let second = Some("second".to_owned());
    assert_eq!(read, [Some(first), second.clone(), second.clone(), second]);
    assert!(!format!("{told:?}").contains("second"));
}
