// SPDX-License-Identifier: Apache-2.0
//! The runner that serves the server's runs, as `runner.kind` and the settings under `runner.temporal` say (settings §2), each from its layers or its default; a value that one does not take; and the two settings of the page that are not read yet.

use std::collections::BTreeMap;

use kinegraph_settings::{Layer, NotRead, Runner, Settings};
use runs::{ServerTemporal, TemporalTls};

use crate::given::{CREDENTIAL, SQLITE, folder, named, refused, settings, written};
use crate::layers::cell;

/// The variables of the Temporal runner, reached at the page's example address.
pub(crate) const TEMPORAL: [(&str, &str); 2] = [
    ("KINEGRAPH_RUNNER_KIND", "temporal"),
    ("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", "127.0.0.1:7233"),
];

/// Returns the runner of the settings that `read` gives.
///
/// # Panics
///
/// Where the settings are not read.
fn served(read: Result<Settings, NotRead>) -> Runner {
    match read {
        Ok(settings) => settings.runner().clone(),
        Err(not_read) => panic!("the settings are not read: {not_read:?}"),
    }
}

/// Returns the Temporal runner of the settings that `read` gives.
///
/// # Panics
///
/// Where the settings are not read, or their runner is local.
pub(crate) fn temporal(read: Result<Settings, NotRead>) -> ServerTemporal {
    match served(read) {
        Runner::Temporal(temporal) => temporal,
        Runner::Local => panic!("the runner is local"),
    }
}

/// A start that is given nothing serves its runs with the local runner, as the page's default says, from the default's layer.
///
/// Scenario: the settings are read with no file, no variable and no option.
///
/// Expected behavior:
/// - the page's default of `runner.kind` is `local`;
/// - the runner is local, and `runner.kind` came from `default`.
#[test]
fn a_start_given_nothing_serves_its_runs_with_the_local_runner() {
    let read = settings(None, &[], &[]).unwrap();

    assert_eq!(cell("runner.kind", 3), "local");
    assert_eq!(read.runner(), &Runner::Local);
    assert_eq!(read.runner_layer(), Layer::Default);
}

/// The Temporal runner takes the page's defaults where its settings are not given, and speaks TLS in production, from the mode.
///
/// Scenario: `runner.kind` and the address are given by their variables, in development; then the same in production, with a credential and a `sqlite` store.
///
/// Expected behavior:
/// - the page's defaults are `default`, `false`, `true` in production, and `kinegraph`;
/// - in development, the runner is Temporal's at the given address, in the namespace `default`, on the queue `kinegraph`, with no TLS and no queue for a namespace, and `runner.kind` came from the variable;
/// - in production it is the same but that it speaks TLS, with no file of certificates and no API key.
#[test]
fn the_temporal_runner_takes_the_page_s_defaults_and_production_s_tls() {
    let production = [TEMPORAL[0], TEMPORAL[1], SQLITE[0], SQLITE[1]];

    let developed = settings(None, &[], &TEMPORAL).unwrap();
    let produced = temporal(settings(
        Some(CREDENTIAL),
        &[("--mode", "production")],
        &production,
    ));

    assert_eq!(cell("runner.temporal.namespace", 3), "default");
    assert_eq!(cell("runner.temporal.tls", 3), "false");
    assert_eq!(cell("runner.temporal.tls", 4), "true");
    assert_eq!(cell("runner.temporal.queue", 3), "kinegraph");
    let defaults = ServerTemporal {
        address: "127.0.0.1:7233".to_owned(),
        namespace: "default".to_owned(),
        tls: None,
        queue: "kinegraph".to_owned(),
        queues: BTreeMap::new(),
    };
    assert_eq!(developed.runner_layer(), Layer::Variable);
    assert_eq!(developed.runner(), &Runner::Temporal(defaults.clone()));
    let with_tls = Some(TemporalTls {
        ca: None,
        api_key_file: None,
    });
    assert_eq!(
        produced,
        ServerTemporal {
            tls: with_tls,
            ..defaults
        }
    );
}

/// Each setting of the runner is read from the file, and from its variable over the file; a relative path is read from the folder that the program was started in; `queues` is written in the file alone.
///
/// Scenario: a file gives all eight, with `tls = true`, a `ca` and an `api_key_file` by relative paths to files that are there, and two queues; then the seven that have a variable are given by it over the same file, `tls` as `true`, the two files by absolute paths.
///
/// Expected behavior:
/// - the first is the file's runner, its files under the tests' folder, `runner.kind` from the file;
/// - the second is the variables' runner, with the file's queues, `runner.kind` from the variable.
#[test]
fn each_runner_setting_is_read_from_the_file_and_from_its_variable() {
    let ca = written(b"certificates");
    let key = written(b"a key");
    let file = format!(
        r#"[runner]
kind = "temporal"

[runner.temporal]
address = "temporal.example.com:7233"
namespace = "workflows"
tls = true
ca = "{ca}"
api_key_file = "{key}"
queue = "ours"

[runner.temporal.queues]
shop = "shop-{{space}}"
mail = "mail"
"#
    );
    let other_ca = folder().join(written(b"other certificates"));
    let other_key = folder().join(written(b"another key"));
    let variables = [
        ("KINEGRAPH_RUNNER_KIND", "temporal"),
        ("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", "[::1]:7233"),
        ("KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE", "theirs"),
        ("KINEGRAPH_RUNNER_TEMPORAL_TLS", "true"),
        ("KINEGRAPH_RUNNER_TEMPORAL_CA", other_ca.to_str().unwrap()),
        (
            "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE",
            other_key.to_str().unwrap(),
        ),
        ("KINEGRAPH_RUNNER_TEMPORAL_QUEUE", "theirs"),
    ];

    let filed = settings(Some(&file), &[], &[]).unwrap();
    let over = settings(Some(&file), &[], &variables).unwrap();

    let queues = BTreeMap::from([
        ("mail".to_owned(), "mail".to_owned()),
        ("shop".to_owned(), "shop-{space}".to_owned()),
    ]);
    assert_eq!(filed.runner_layer(), Layer::File);
    assert_eq!(
        filed.runner(),
        &Runner::Temporal(ServerTemporal {
            address: "temporal.example.com:7233".to_owned(),
            namespace: "workflows".to_owned(),
            tls: Some(TemporalTls {
                ca: Some(folder().join(&ca)),
                api_key_file: Some(folder().join(&key)),
            }),
            queue: "ours".to_owned(),
            queues: queues.clone(),
        })
    );
    assert_eq!(over.runner_layer(), Layer::Variable);
    assert_eq!(
        over.runner(),
        &Runner::Temporal(ServerTemporal {
            address: "[::1]:7233".to_owned(),
            namespace: "theirs".to_owned(),
            tls: Some(TemporalTls {
                ca: Some(other_ca),
                api_key_file: Some(other_key),
            }),
            queue: "theirs".to_owned(),
            queues,
        })
    );
}

/// A value that a setting of the runner does not take is refused in each layer that gives it, with the change that the layer needs, and judges no rule: a variable set to nothing is given, and refused as such alone.
///
/// Scenario: `runner.kind` is given `remote` by its variable; the address is given, by its variable beside `temporal`, a host with no port, a port of 0, of 65536, with a leading zero, an IPv6 address unclosed, an IPv6 address with a zone, a path after the port, no host, a host that begins with `-`, and a host with an empty label; `tls` is given `"true"`, a text, by the file and `yes` by its variable; the namespace is given nothing by its variable, the runner being local; `queue` is given a number by the file; `queues` a text.
///
/// Expected behavior:
/// - `runner.kind` is refused from the variable, to be set to `local` or `temporal`;
/// - each address is refused once, as `runner.temporal.address`, from the variable: no refusal of `runner.kind` for a missing address beside it;
/// - `tls` is refused from the file and from the variable, the file's change saying `true` or `false`;
/// - the empty namespace is refused once, from the variable, and not as given where the runner is local;
/// - `queue` and `queues` are each refused once, from the file.
#[test]
fn a_value_that_a_runner_setting_does_not_take_is_refused_in_each_layer() {
    let kind = settings(None, &[], &[("KINEGRAPH_RUNNER_KIND", "remote")]);
    let tls = settings(
        Some("[runner.temporal]\ntls = \"true\""),
        &[],
        &[
            TEMPORAL[0],
            TEMPORAL[1],
            ("KINEGRAPH_RUNNER_TEMPORAL_TLS", "yes"),
        ],
    );
    let empty = settings(None, &[], &[("KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE", "")]);
    let queue = settings(
        Some(
            "[runner]\nkind = \"temporal\"\n[runner.temporal]\naddress = \"a:1\"\nqueue = 1\nqueues = \"shop\"",
        ),
        &[],
        &[],
    );

    let variable = |name: &str, takes: &str| (name.to_owned(), Layer::Variable, takes.to_owned());
    assert_eq!(
        refused(kind),
        [variable(
            "runner.kind",
            "Set `KINEGRAPH_RUNNER_KIND` to `local` or `temporal`, or unset it."
        )]
    );
    let address = "Set `KINEGRAPH_RUNNER_TEMPORAL_ADDRESS` to a host and a port, as `127.0.0.1:7233`, or unset it.";
    for given in [
        "temporal.example.com",
        "temporal.example.com:0",
        "temporal.example.com:65536",
        "temporal.example.com:07233",
        "[::1:7233",
        "[fe80::1%eth0]:7233",
        "temporal.example.com:7233/",
        ":7233",
        "-temporal:7233",
        "temporal..example.com:7233",
    ] {
        let read = settings(
            None,
            &[],
            &[TEMPORAL[0], ("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", given)],
        );

        assert_eq!(
            refused(read),
            [variable("runner.temporal.address", address)],
            "{given}"
        );
    }
    assert_eq!(
        refused(tls),
        [
            (
                "runner.temporal.tls".to_owned(),
                Layer::File,
                "Write `runner.temporal.tls` in the file as `true` or `false`.".to_owned()
            ),
            variable(
                "runner.temporal.tls",
                "Set `KINEGRAPH_RUNNER_TEMPORAL_TLS` to `true` or `false`, or unset it."
            ),
        ]
    );
    assert_eq!(
        refused(empty),
        [variable(
            "runner.temporal.namespace",
            "Set `KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE` to a text of one character or more, or unset it."
        )]
    );
    assert_eq!(
        named(queue),
        [
            ("runner.temporal.queue".to_owned(), Layer::File),
            ("runner.temporal.queues".to_owned(), Layer::File),
        ]
    );
}

/// `runner.temporal.worker_deployment`, `runner.temporal.build` and `held`, which this server does not read, are each refused as a key that names no setting, by its whole name, beside a setting of the runner that is read.
///
/// Scenario: a file gives `held`, and under `[runner.temporal]` `worker_deployment` and `build` beside `queue`, with the Temporal runner and its address by their variables.
///
/// Expected behavior:
/// - three refusals of the file, in its order: `held`, `runner.temporal.worker_deployment` and `runner.temporal.build`, each to be removed; none of `runner.temporal.queue`.
#[test]
fn worker_deployment_build_and_held_are_refused_as_keys_that_name_no_setting() {
    let file = "held = 500\n[runner.temporal]\nworker_deployment = \"kinegraph\"\nbuild = \"1\"\nqueue = \"ours\"";

    let refusals = refused(settings(Some(file), &[], &TEMPORAL));

    let removed = |name: &str| {
        let change = format!("Remove `{name}`: this server reads no setting by that name.");
        (name.to_owned(), Layer::File, change)
    };
    assert_eq!(
        refusals,
        [
            removed("held"),
            removed("runner.temporal.worker_deployment"),
            removed("runner.temporal.build"),
        ]
    );
}

/// An address of Temporal's whose host ends in a number, as the URL standard reads one, is taken only where the host is an IPv4 address of four decimal parts, since the standard reads any other such host as an IPv4 address that is none, or another than it says; a host that ends in no number is taken as a name.
///
/// Scenario: the address is given by its variable beside `temporal`, with each host in turn: `999.0.0.1`, `10.0.0.256`, `1.2.3.4.5`, `1.2.3`, `7`, `01.2.3.4`, `1.0x2`, `example.0x1F`, `example.0X1F`, `example.0x` and `example.123`; then `10.0.0.255`, `0.0.0.0`, `temporal.example.com`, `7a.example`, `123.example` and `example.1a`, each on the port 7233.
///
/// Expected behavior:
/// - each of the first eleven is refused once, as `runner.temporal.address`, from the variable, with the change that a host and a port need;
/// - each of the last six is read, and the runner is Temporal's at that address.
#[test]
fn a_host_that_ends_in_a_number_is_taken_only_as_an_ipv4_address_of_four_decimal_parts() {
    let given = |host: &str| {
        let address = format!("{host}:7233");
        let read = settings(
            None,
            &[],
            &[TEMPORAL[0], ("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", &address)],
        );
        (address, read)
    };
    let refused_hosts = [
        "999.0.0.1",
        "10.0.0.256",
        "1.2.3.4.5",
        "1.2.3",
        "7",
        "01.2.3.4",
        "1.0x2",
        "example.0x1F",
        "example.0X1F",
        "example.0x",
        "example.123",
    ];
    let taken_hosts = [
        "10.0.0.255",
        "0.0.0.0",
        "temporal.example.com",
        "7a.example",
        "123.example",
        "example.1a",
    ];

    let change = "Set `KINEGRAPH_RUNNER_TEMPORAL_ADDRESS` to a host and a port, as `127.0.0.1:7233`, or unset it.";
    for host in refused_hosts {
        let (_, read) = given(host);
        assert_eq!(
            refused(read),
            [(
                "runner.temporal.address".to_owned(),
                Layer::Variable,
                change.to_owned()
            )],
            "{host}"
        );
    }
    for host in taken_hosts {
        let (address, read) = given(host);
        assert_eq!(temporal(read).address, address, "{host}");
    }
}
