// SPDX-License-Identifier: Apache-2.0
//! The refusal of a variable that holds no address of Temporal. The form itself, and its edges, are held by the tests of `kinegraph-reach`, whose form it is.

use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;

use kinegraph_sdk_temporal::{Named, Told};

use crate::given::{ADDRESS, HOST_AND_PORT, of_variable, told};

/// A variable that holds what its row does not take refuses the start as `invalid_variable`.
///
/// Scenario: the address's variable holds no port, a port of 0, a URL, an IPv6 address with a zone, nothing, or bytes that are not UTF-8.
///
/// Expected behavior:
/// - each refuses the start, naming the variable and what it takes, and nothing of what it holds.
#[test]
fn a_variable_that_its_row_does_not_take_refuses_the_start() {
    let said =
        format!("{ADDRESS} holds what it does not take: set it to {HOST_AND_PORT}, or unset it");
    for address in [
        "localhost",
        "localhost:0",
        "http://localhost:7233",
        "[fe80::1%eth0]:7233",
        "",
    ] {
        let refused = told(&Named::default(), &[(ADDRESS, address)]).unwrap_err();

        assert_eq!(refused.of, of_variable(ADDRESS, HOST_AND_PORT), "{address}");
        assert_eq!(refused.to_string(), said, "{address}");
    }

    let bytes = OsString::from_vec(b"\xff:7233".to_vec());
    let variables = HashMap::from([(OsString::from(ADDRESS), bytes)]);
    let read = Told::read(&Named::default(), &BTreeSet::new(), &variables, &|| None);
    assert_eq!(read.unwrap_err().said, said);
}

/// An address in its form is taken as it is written (settings §7).
///
/// Scenario: the address's variable holds a host's name, an IPv4 address and an IPv6 address in brackets, each with a port.
///
/// Expected behavior:
/// - the worker is told each as it is written.
#[test]
fn a_host_and_port_in_its_form_is_taken_as_it_is_written() {
    for address in ["t.example:7233", "127.0.0.1:1", "[::1]:65535"] {
        let read = told(&Named::default(), &[(ADDRESS, address)]).unwrap();

        assert_eq!(read.address(), address);
    }
}
