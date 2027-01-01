// SPDX-License-Identifier: Apache-2.0
//! Where a document is, as it is written: over TLS, or on the machine itself (principals §6.3).

use kinegraph_exchange::Place;

/// A place is an address of `https://`, whatever its host, with the path and the query after it as they are written, and `/` where there is none; or one of `http://` on the machine itself.
///
/// Scenario: places are read: with a path, with a path and a query, with a query alone, with a port and nothing after it, with every character that a path and a query hold for themselves and one written by its digits; and `http://` at `127.0.0.1`, `[::1]` written in full and in short, and `localhost` in capitals.
///
/// Expected behavior:
/// - each is read, with its host, its port and its path.
#[test]
fn a_place_is_over_tls_or_on_the_machine_itself() {
    let signs = "/a-._~!$&'()*+,;=:@/%7B?b=/?c";
    let whole = format!("https://id.example.com{signs}");
    for (text, host, port, path) in [
        (
            "https://id.example.com/keys",
            "id.example.com",
            443,
            "/keys",
        ),
        (
            "https://id.example.com/k?v=2",
            "id.example.com",
            443,
            "/k?v=2",
        ),
        ("https://id.example.com?v=2", "id.example.com", 443, "/?v=2"),
        ("https://192.0.2.7:8443", "192.0.2.7", 8443, "/"),
        (&whole, "id.example.com", 443, signs),
        ("http://127.0.0.1:8080/keys", "127.0.0.1", 8080, "/keys"),
        ("http://[::1]/keys", "::1", 80, "/keys"),
        ("http://[0:0:0:0:0:0:0:1]:81/", "0:0:0:0:0:0:0:1", 81, "/"),
        ("http://LOCALHOST/keys", "localhost", 80, "/keys"),
    ] {
        let place = Place::parse(text).unwrap_or_else(|| panic!("{text} is a place"));

        assert_eq!(
            (place.address().host(), place.address().port(), place.path()),
            (host, port, path),
            "{text}"
        );
    }
}

/// What is no place is none: no address, another scheme, `http://` at any host but the machine itself, a user, a fragment, or a path or a query with a character that is to be escaped.
///
/// Scenario: texts are read as places: with no scheme, of `ftp://`, with no host; of `http://` at a name, at a private address, at another loopback address, at a name that begins as `localhost` does; with a user, in the address and written in the path's place; with a fragment after a host, a path and a query; and with a space, a control character, a brace, a letter of no ASCII, and a `%` with one digit or none that is hexadecimal after it.
///
/// Expected behavior:
/// - each is none.
#[test]
fn what_is_over_no_tls_or_written_otherwise_is_no_place() {
    let user = format!("https://{}@id.example.com/keys", "someone");
    for text in [
        "",
        "id.example.com/keys",
        "ftp://id.example.com/keys",
        "https:///keys",
        "http://id.example.com/keys",
        "http://10.0.0.7/keys",
        "http://127.0.0.2/keys",
        "http://localhost.example.com/keys",
        user.as_str(),
        "https://id.example.com#a",
        "https://id.example.com/keys#",
        "https://id.example.com/keys?v=2#a",
        "https://id.example.com/a b",
        "https://id.example.com/a\r\nhost:b",
        "https://id.example.com/{a}",
        "https://id.example.com/é",
        "https://id.example.com/%7",
        "https://id.example.com/%zz",
        "https://id.example.com/?a=%",
    ] {
        assert_eq!(Place::parse(text), None, "{text:?}");
    }
}
