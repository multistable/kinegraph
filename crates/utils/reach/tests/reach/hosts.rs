// SPDX-License-Identifier: Apache-2.0
//! The forms of a host's name, of a port, and of a host and a port (settings §7).

use kinegraph_reach::{is_host, is_host_and_port, is_port};

/// A host and a port at the edge of its form is taken, and one just past it is not.
///
/// Scenario: `a:1` and `a:65535`; a host of 253 characters and a label of 63; `a-b.c1:7233` and `[::1]:7233`; then the port 0, 65536, with a leading zero, with a sign, empty, and with no colon; no host, a host of 254 characters and a label of 64; a label that opens or ends with `-`, an empty one, one with `_`, and one with a letter beyond ASCII; and an IPv6 address with no bracket that closes it, with a zone, with no colon before its port, and with no port.
///
/// Expected behavior:
/// - each of the first six is taken;
/// - none of the others is.
#[test]
fn a_host_and_port_at_the_edge_of_its_form_is_taken() {
    let label = "a".repeat(63);
    let longest = format!("{label}.{label}.{label}.{}", "a".repeat(61));
    assert_eq!(longest.len(), 253);
    let taken = [
        "a:1".to_owned(),
        "a:65535".to_owned(),
        format!("{longest}:7233"),
        format!("{label}:7233"),
        "a-b.c1:7233".to_owned(),
        "[::1]:7233".to_owned(),
    ];
    let refused = [
        "a:0".to_owned(),
        "a:65536".to_owned(),
        "a:07233".to_owned(),
        "a:+7233".to_owned(),
        "a:".to_owned(),
        "a".to_owned(),
        ":7233".to_owned(),
        format!("{longest}a:7233"),
        format!("{label}a:7233"),
        "-a:7233".to_owned(),
        "a-:7233".to_owned(),
        "a..b:7233".to_owned(),
        "a_b:7233".to_owned(),
        "é.example:7233".to_owned(),
        "[::1:7233".to_owned(),
        "[fe80::1%en0]:7233".to_owned(),
        "[::1]7233".to_owned(),
        "[::1]".to_owned(),
    ];

    for text in taken {
        assert!(is_host_and_port(&text), "{text}");
    }
    for text in refused {
        assert!(!is_host_and_port(&text), "{text}");
    }
}

/// A host that ends in a number, as the URL standard reads one, is taken with its port only where it is an IPv4 address of four decimal parts; as a host's name alone, it is one.
///
/// Scenario: `10.0.0.255`, `7a.example`, `123.example` and `example.0xg`, then `999.0.0.1`, `1.2.3`, `1.0x2`, `example.0X1F` and `example.0x`, each on the port 7233 and as a host's name alone.
///
/// Expected behavior:
/// - each of the first four is taken with its port, and none of the last five;
/// - each of the nine is a host's name.
#[test]
fn a_host_that_ends_in_a_number_is_taken_with_a_port_only_as_an_ipv4_address() {
    let taken = ["10.0.0.255", "7a.example", "123.example", "example.0xg"];
    let refused = ["999.0.0.1", "1.2.3", "1.0x2", "example.0X1F", "example.0x"];

    for host in taken {
        assert!(is_host_and_port(&format!("{host}:7233")), "{host}");
    }
    for host in refused {
        assert!(!is_host_and_port(&format!("{host}:7233")), "{host}");
    }
    assert!(taken.into_iter().chain(refused).all(is_host));
}

/// The scheme's own port is no port of an address, which a browser leaves out.
///
/// Scenario: the port 443 is asked where the scheme's own is 443, where it is 80, and where there is none, 0.
///
/// Expected behavior:
/// - it is no port in the first, and one in the other two.
#[test]
fn the_scheme_s_own_port_is_not_taken() {
    assert_eq!(
        [443, 80, 0].map(|own| is_port("443", own)),
        [false, true, true]
    );
}
