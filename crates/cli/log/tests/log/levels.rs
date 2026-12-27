// SPDX-License-Identifier: Apache-2.0
//! The level of the log: the switch, the variable's four values and its refusal (command line §1 item 4).

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use kinegraph_cli_log::{EXPECTED, VARIABLE, Verbose, level};
use log::LevelFilter;
use output::InvalidVariable;

/// Each of the variable's four values gives its level, and a variable that is empty or not set gives `warn`.
///
/// Scenario: the level is judged with no `--verbose`, and the variable given as each of `error`, `warn`, `info` and `debug`, as empty, and not set.
///
/// Expected behavior:
/// - `error`, `warn`, `info` and `debug` give their own levels;
/// - an empty variable and none give `warn`.
#[test]
fn each_of_the_four_values_gives_its_level_and_none_or_empty_gives_warn() {
    let given = [
        (Some("error"), LevelFilter::Error),
        (Some("warn"), LevelFilter::Warn),
        (Some("info"), LevelFilter::Info),
        (Some("debug"), LevelFilter::Debug),
        (Some(""), LevelFilter::Warn),
        (None, LevelFilter::Warn),
    ];
    for (value, expected) in given {
        let judged = level(Verbose::NotGiven, || value.map(OsStr::new));
        assert_eq!(judged, Ok(expected), "{value:?}");
    }
}

/// `--verbose` gives `debug`, and the variable is then not read.
///
/// Scenario: the level is judged with `--verbose`, and a variable that fails the test where it is read.
///
/// Expected behavior:
/// - the level is `debug`, and the variable was never asked.
#[test]
fn verbose_gives_debug_and_reads_no_variable() {
    let judged = level(Verbose::Given, || -> Option<&OsStr> {
        panic!("the variable is read where `--verbose` is given")
    });

    assert_eq!(judged, Ok(LevelFilter::Debug));
}

/// A value of the variable outside the four is refused as `invalid_variable` of `KINEGRAPH_LOG`, whose `expected` names the four.
///
/// Scenario: the level is judged with no `--verbose`, and the variable given as `WARN`, `Debug`, ` warn`, `warn\n`, `trace`, `off`, `verbose` and bytes that are not UTF-8.
///
/// Expected behavior:
/// - each is refused with the variable `KINEGRAPH_LOG` and [`EXPECTED`];
/// - [`EXPECTED`] names `error`, `warn`, `info` and `debug`.
#[test]
fn a_value_outside_the_four_is_refused_with_the_variable_and_the_four() {
    let refusal = InvalidVariable {
        variable: VARIABLE.to_owned(),
        expected: EXPECTED.to_owned(),
    };
    let values: [&[u8]; 8] = [
        b"WARN", b"Debug", b" warn", b"warn\n", b"trace", b"off", b"verbose", b"w\xffrn",
    ];
    for value in values {
        let judged = level(Verbose::NotGiven, || Some(OsStr::from_bytes(value)));
        assert_eq!(judged, Err(refusal.clone()), "{value:?}");
    }
    assert_eq!(VARIABLE, "KINEGRAPH_LOG");
    for word in ["`error`", "`warn`", "`info`", "`debug`"] {
        assert!(EXPECTED.contains(word), "{word}");
    }
}
