// SPDX-License-Identifier: Apache-2.0
//! The built program, run as its caller runs it.

extern crate deployments as kinegraph_deployments;
extern crate postgres as kinegraph_postgres;
extern crate sdk as kinegraph_sdk;

#[cfg(test)]
mod asking;
#[cfg(test)]
mod bounds;
#[cfg(test)]
#[path = "../../../../sdk/sdk/tests/sdk/aids/built.rs"]
mod built;
#[cfg(test)]
#[path = "authoring/changing.rs"]
mod changing;
#[cfg(test)]
#[path = "authoring/converting.rs"]
mod converting;
#[cfg(test)]
mod describing;
#[cfg(test)]
#[path = "../../../../contexts/runs/processes/runner-temporal/tests/runner-temporal/dev/process.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the program's tests reach a server by its address alone"
)]
mod dev_process;
#[cfg(test)]
#[path = "authoring/developed.rs"]
mod developed;
#[cfg(test)]
#[path = "authoring/developing.rs"]
mod developing;
#[cfg(test)]
#[path = "authoring/first_session.rs"]
mod first_session;
#[cfg(test)]
#[path = "../../../../utils/exchange/tests/exchange/giving.rs"]
mod giving;
#[cfg(test)]
mod going_on;
#[cfg(test)]
mod in_space;
#[cfg(test)]
#[path = "authoring/initialized.rs"]
mod initialized;
#[cfg(test)]
#[path = "../../../../contexts/access/domain/principals/tests/principals/jws.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the program's tests sign at the system's time, since the program judges by it"
)]
mod jws;
#[cfg(test)]
#[path = "../../../../contexts/releases/domain/deployments/tests/deployments/kept_texts.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the program's tests keep one revision by `kept`, and work out a revision's digest by `named`, alone"
)]
mod kept_texts;
#[cfg(test)]
#[path = "authoring/libraries.rs"]
mod libraries;
#[cfg(test)]
mod lines;
#[cfg(test)]
#[path = "log/logged.rs"]
mod logged;
#[cfg(test)]
#[path = "log/logging.rs"]
mod logging;
#[cfg(test)]
#[path = "authoring/making_the_lock.rs"]
mod making_the_lock;
#[cfg(test)]
mod migrating;
#[cfg(test)]
#[path = "authoring/ordered.rs"]
mod ordered;
#[cfg(test)]
#[path = "../../../../utils/postgres/tests/postgres/place.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the program's tests drive no two movers at once, read no process of the database's, take no row by `first`, give no pool the limit `HURRIED`, and ask no call again"
)]
mod place;
#[cfg(test)]
#[path = "authoring/ran.rs"]
mod ran;
#[cfg(test)]
#[path = "authoring/rehearsing/receiving.rs"]
mod receiving;
#[cfg(test)]
#[path = "authoring/rehearsing.rs"]
mod rehearsing;
#[cfg(test)]
mod routes;
#[cfg(test)]
mod running;
#[cfg(test)]
mod serving;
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
#[path = "../../../../sdk/sdk/tests/sdk/shop.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the program's tests carry its kind, `refund`, alone"
)]
mod shop;
#[cfg(test)]
#[path = "../../../../contexts/access/infrastructure/identity-provider-keys-http/tests/identity-provider-keys-http/signing.rs"]
mod signing;
#[cfg(test)]
mod starting;
#[cfg(test)]
mod stops;
#[cfg(test)]
#[path = "authoring/storing.rs"]
mod storing;
#[cfg(test)]
#[path = "authoring/telling_the_runner.rs"]
mod telling_the_runner;
#[cfg(test)]
mod walked;
#[cfg(test)]
#[path = "authoring/words.rs"]
mod words;
#[cfg(test)]
#[path = "authoring/workers_programs.rs"]
mod workers_programs;

use std::process::{Command, Output};

use output::{Layer, ProgramRefusal, SettingRefusal, SettingsRefused};

use crate::lines::{parts, said};

/// Runs the program with `words` and no variable, and returns its two streams and its exit.
fn run(words: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .env_clear()
        .output()
}

/// A value of `--listen` that is no address with a port is refused as the setting's: the line of `settings_refused`, with what it ran with.
///
/// Scenario: the program is run with `serve` and `--listen` given a port alone, an address alone, and a name.
///
/// Expected behavior:
/// - standard error is empty each time;
/// - standard output is the line of `settings_refused`, of `listen` from the option alone, with what to give, and `args` holding the value as it was given, followed by the descriptions of `serve` and of the program;
/// - the program exits 6, `invalid_input` (command line §4).
#[test]
fn a_value_of_listen_that_is_no_address_with_a_port_is_refused_as_the_settings() {
    let change = "Give `--listen` an IP address and a port, as `127.0.0.1:5463` or `[::1]:5463`.";
    for value in ["5463", "127.0.0.1", "localhost:5463"] {
        let ran = run(&["serve", "--listen", value]).unwrap();

        let line: serde_json::Value = serde_json::from_slice(&ran.stdout).unwrap();
        let refusal = ProgramRefusal::SettingsRefused(SettingsRefused {
            count: 1,
            settings: vec![SettingRefusal::new(
                "listen",
                Layer::Option,
                change.to_owned(),
            )],
        });
        assert_eq!(String::from_utf8(ran.stderr).unwrap(), "", "{value}");
        assert_eq!(parts(&line.to_string()), said("serve", &refusal), "{value}");
        assert_eq!(
            line["args"],
            serde_json::json!({"listen": value}),
            "{value}"
        );
        assert_eq!(ran.status.code(), Some(6), "{value}");
    }
}
