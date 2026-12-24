// SPDX-License-Identifier: Apache-2.0
//! The built program, run as its caller runs it.

#[cfg(test)]
mod describing;
#[cfg(test)]
mod migrating;
#[cfg(test)]
mod routes;
#[cfg(test)]
mod running;
#[cfg(test)]
mod settings;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the program's tests give no busy time, and take its folders alone"
)]
mod shared;
#[cfg(test)]
mod starting;
#[cfg(test)]
mod stops;

use std::process::{Command, Output};

/// Runs the program with `words` and no variable, and returns its two streams and its exit.
fn run(words: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .env_clear()
        .output()
}

/// A value of `--listen` that is no address with a port is refused as the setting's, on standard error, until the settings' refusals are lines.
///
/// Scenario: the program is run with `serve` and `--listen` given a port alone, an address alone, and a name.
///
/// Expected behavior:
/// - standard output is empty each time;
/// - standard error says the refusal of `listen` from the option, with what to give;
/// - the program exits 6, `invalid_input` (command line §4).
#[test]
fn a_value_of_listen_that_is_no_address_with_a_port_is_refused_as_the_settings() {
    const LISTEN: &str = "kinegraph: `listen` (option): Give `--listen` an IP address and a port, as `127.0.0.1:5463` or `[::1]:5463`.\n";
    for value in ["5463", "127.0.0.1", "localhost:5463"] {
        let ran = run(&["serve", "--listen", value]).unwrap();

        assert_eq!(String::from_utf8(ran.stdout).unwrap(), "", "{value}");
        assert_eq!(String::from_utf8(ran.stderr).unwrap(), LISTEN, "{value}");
        assert_eq!(ran.status.code(), Some(6), "{value}");
    }
}
