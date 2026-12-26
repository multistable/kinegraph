// SPDX-License-Identifier: Apache-2.0
//! Each setting's value from the last of its five layers that gives one (settings §1), and the defaults of settings §2.

use std::net::SocketAddr;
use std::path::Path;

use kinegraph_settings::Mode;

use crate::given::{CREDENTIAL, SQLITE, folder, read_named, settings, written};
use crate::tables::{quoted, table};

/// The page that states the settings, as the repository holds it.
const PAGE: &str = include_str!("../../../../../docs/spec/settings.md");

/// Returns the cell of the page's table of settings §2 in the row of `setting` and the column `column`, counted from 1, as its first word in backticks.
pub(crate) fn cell(setting: &str, column: usize) -> String {
    let rows = table(PAGE, "| Setting | Takes |").unwrap();
    let row = (rows.iter())
        .find(|row| quoted(&row[1]).first().map(String::as_str) == Some(setting))
        .unwrap();
    quoted(&row[column]).into_iter().next().unwrap()
}

/// A start that is given nothing runs in development, on this machine, as the page's defaults say, with no address and no credential.
///
/// Scenario: the settings are read with no file, no variable and no option.
///
/// Expected behavior:
/// - `mode` is `development`, and `listen` is `127.0.0.1:5463`: the defaults of the page's table;
/// - there is no address, and no listed credential.
#[test]
fn a_start_given_nothing_runs_in_development_on_this_machine() {
    let settings = settings(None, &[], &[]).unwrap();

    assert_eq!(cell("mode", 3), "development");
    assert_eq!(settings.mode(), Mode::Development);
    assert_eq!(settings.listen(), cell("listen", 3).parse().unwrap());
    assert_eq!(settings.address(), None);
    assert_eq!(settings.credentials().in_order(), []);
}

/// A server whose settings give nothing listens where a caller that is told no server asks (command line §6).
///
/// Scenario: the settings are read with no file, no variable and no option, and `kinegraph_exchange::DEVELOPMENT` is parsed as an address.
///
/// Expected behavior:
/// - `listen` is the host and the port of that address.
#[test]
fn a_server_given_nothing_listens_where_a_caller_told_no_server_asks() {
    let settings = settings(None, &[], &[]).unwrap();
    let asked = exchange::Address::parse(exchange::DEVELOPMENT).unwrap();

    let host = asked.host().parse().unwrap();
    assert_eq!(settings.listen(), SocketAddr::new(host, asked.port()));
}

/// A server in production listens on every address of its machine, as the page's column for production says, unless it is told where.
///
/// Scenario: a start in production, whose file lists one credential, with a `sqlite` store by its variables, is read with no `listen`; then with `--listen 127.0.0.1:9`.
///
/// Expected behavior:
/// - the first listens on `0.0.0.0:5463`, production's own default in the page's table;
/// - the second on `127.0.0.1:9`.
#[test]
fn a_server_in_production_listens_on_every_address_unless_told_where() {
    let production = [("--mode", "production")];
    let told = [("--mode", "production"), ("--listen", "127.0.0.1:9")];

    let everywhere = settings(Some(CREDENTIAL), &production, &SQLITE).unwrap();
    let told = settings(Some(CREDENTIAL), &told, &SQLITE).unwrap();

    assert_eq!(everywhere.mode(), Mode::Production);
    assert_eq!(everywhere.listen(), cell("listen", 4).parse().unwrap());
    assert_eq!(told.listen(), "127.0.0.1:9".parse().unwrap());
}

/// A setting's value is the one that the last layer that gives one gives: the file over the default, the variable over the file, and the option over both.
///
/// Scenario: `listen` is given port 1 by the file, port 2 by its variable and port 3 by its option, in each set of the three layers.
///
/// Expected behavior:
/// - the file alone gives port 1; the file and the variable, port 2; the variable and the option, and all three, port 3; the option alone, port 3.
#[test]
fn each_layer_is_read_over_the_one_before() {
    let file = Some(r#"listen = "127.0.0.1:1""#);
    let variable = [("KINEGRAPH_LISTEN", "127.0.0.1:2")];
    let option = [("--listen", "127.0.0.1:3")];
    let given: [(Option<&str>, &[_], &[_], u16); 5] = [
        (file, &[], &[], 1),
        (file, &[], &variable, 2),
        (None, &option, &variable, 3),
        (file, &option, &variable, 3),
        (None, &option, &[], 3),
    ];

    for (file, options, variables, port) in given {
        let listen = settings(file, options, variables).unwrap().listen();

        assert_eq!(listen, SocketAddr::from(([127, 0, 0, 1], port)));
    }
}

/// A relative path is read from the folder that the program was started in, and an absolute one as it is.
///
/// Scenario: a file that says `listen` is written in the tests' folder; it is named by its name alone, read from that folder, and then by its whole path.
///
/// Expected behavior:
/// - both are read, and give the file's `listen`.
#[test]
fn a_relative_path_is_read_from_the_folder_the_program_was_started_in() {
    let name = written(br#"listen = "[::1]:7""#);
    let whole = folder().join(&name);

    let relative = read_named(Some(Path::new(&name)), &[], &[]).unwrap();
    let absolute = read_named(Some(&whole), &[], &[]).unwrap();

    assert_eq!(relative.listen(), "[::1]:7".parse().unwrap());
    assert_eq!(absolute.listen(), "[::1]:7".parse().unwrap());
}
