// SPDX-License-Identifier: Apache-2.0
//! The runner that serves the server's runs, as `runner.kind` and the settings under `runner.temporal` say (settings §2), and what a start refuses of them (settings §4, rules 4, 5 and 8).

use std::collections::BTreeMap;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use kinegraph_settings::{Layer, NotRead, Runner, Settings, Temporal, Tls};

use crate::given::{SQLITE, folder, named, refused, settings, written};
use crate::layers::cell;

/// One listed credential, as the file writes it, so that a server in production is refused for its runner alone.
const CREDENTIAL: &str = r#"
[[access.credentials]]
name = "ci"
role = "operator"
space = "north"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
"#;

/// The variables of the Temporal runner, reached at the page's example address.
const TEMPORAL: [(&str, &str); 2] = [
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
fn temporal(read: Result<Settings, NotRead>) -> Temporal {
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
    let defaults = Temporal {
        address: "127.0.0.1:7233".to_owned(),
        namespace: "default".to_owned(),
        tls: None,
        queue: "kinegraph".to_owned(),
        queues: BTreeMap::new(),
    };
    assert_eq!(developed.runner_layer(), Layer::Variable);
    assert_eq!(developed.runner(), &Runner::Temporal(defaults.clone()));
    let with_tls = Some(Tls {
        ca: None,
        api_key_file: None,
    });
    assert_eq!(
        produced,
        Temporal {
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
        &Runner::Temporal(Temporal {
            address: "temporal.example.com:7233".to_owned(),
            namespace: "workflows".to_owned(),
            tls: Some(Tls {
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
        &Runner::Temporal(Temporal {
            address: "[::1]:7233".to_owned(),
            namespace: "theirs".to_owned(),
            tls: Some(Tls {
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
/// Scenario: `runner.kind` is given `remote` by its variable; the address is given, by its variable beside `temporal`, a host with no port, a port of 0, of 65536, with a leading zero, an IPv6 address unclosed, and a path after the port; `tls` is given `"true"`, a text, by the file and `yes` by its variable; the namespace is given nothing by its variable, the runner being local; `queue` is given a number by the file; `queues` a text.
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
        "temporal.example.com:7233/",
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

/// The Temporal runner with no address is refused, as `runner.kind`, the given setting that makes the rule apply, from the layer that gave it.
///
/// Scenario: `runner.kind` is given `temporal` by the file, and then by its variable, each with no address.
///
/// Expected behavior:
/// - each is refused once, as `runner.kind`, from the file and then from the variable, with the change that gives the address.
#[test]
fn the_temporal_runner_with_no_address_is_refused() {
    let change = "Give `runner.temporal.address`, where Temporal is reached, or set `runner.kind` to `local`: the Temporal runner has no address by default.";

    let file = settings(Some("[runner]\nkind = \"temporal\""), &[], &[]);
    let variable = settings(None, &[], &[TEMPORAL[0]]);

    assert_eq!(
        refused(file),
        [("runner.kind".to_owned(), Layer::File, change.to_owned())]
    );
    assert_eq!(
        refused(variable),
        [("runner.kind".to_owned(), Layer::Variable, change.to_owned())]
    );
}

/// A setting under `runner.temporal` that is given where the runner is local is refused, each once, by its own name and layer, and judged for nothing else; where `runner.kind` is refused, none is judged.
///
/// Scenario: no `runner.kind`, with a file that gives `namespace` and `queues` and `tls` by its variable; then `runner.kind = "local"` by the file, with `ca` naming a file that is not there; then `runner.kind` given `remote` by its variable, with `namespace` by the file.
///
/// Expected behavior:
/// - the first is refused three times, in the order of settings §2: `namespace` from the file, `tls` from the variable, `queues` from the file, each with the change that removes it;
/// - the second once, as `ca` from the file: its file is not opened, so it is not refused as missing;
/// - the third once, as `runner.kind` from the variable.
#[test]
fn a_temporal_setting_given_for_the_local_runner_is_refused() {
    let removed = |name: &str, layer: Layer| {
        let change = format!(
            "Remove `{name}`, or set `runner.kind` to `temporal`: the settings under `runner.temporal` are the Temporal runner's, and this server's runner is local."
        );
        (name.to_owned(), layer, change)
    };

    let defaulted = settings(
        Some(
            "[runner.temporal]\nnamespace = \"workflows\"\n[runner.temporal.queues]\nshop = \"shop\"",
        ),
        &[],
        &[("KINEGRAPH_RUNNER_TEMPORAL_TLS", "true")],
    );
    let local = settings(
        Some("[runner]\nkind = \"local\"\n[runner.temporal]\nca = \"missing.pem\""),
        &[],
        &[],
    );
    let unknown = settings(
        Some("[runner.temporal]\nnamespace = \"workflows\""),
        &[],
        &[("KINEGRAPH_RUNNER_KIND", "remote")],
    );

    assert_eq!(
        refused(defaulted),
        [
            removed("runner.temporal.namespace", Layer::File),
            removed("runner.temporal.tls", Layer::Variable),
            removed("runner.temporal.queues", Layer::File),
        ]
    );
    assert_eq!(refused(local), [removed("runner.temporal.ca", Layer::File)]);
    assert_eq!(
        named(unknown),
        [("runner.kind".to_owned(), Layer::Variable)]
    );
}

/// A `ca` or an `api_key_file` where `tls` is `false`, by default or given, is refused, and its file is not opened; in production `tls` is `true` from the mode, and a `ca` passes.
///
/// Scenario: the Temporal runner in development, `tls` unsaid, with `ca` by its variable naming a file that is not there; then with `tls = false` and `api_key_file` by the file; then in production, with a credential and a `sqlite` store, `tls` unsaid, and a `ca` that is there.
///
/// Expected behavior:
/// - the first is refused once, as `ca` from the variable, with the change that removes it or sets `tls`;
/// - the second once, as `api_key_file` from the file;
/// - the third is read, speaking TLS with that file of certificates.
#[test]
fn a_ca_or_an_api_key_file_where_tls_is_off_is_refused() {
    let ca = folder().join(written(b"certificates"));
    let in_development = [
        TEMPORAL[0],
        TEMPORAL[1],
        ("KINEGRAPH_RUNNER_TEMPORAL_CA", "missing.pem"),
    ];
    let in_production = [
        TEMPORAL[0],
        TEMPORAL[1],
        ("KINEGRAPH_RUNNER_TEMPORAL_CA", ca.to_str().unwrap()),
        SQLITE[0],
        SQLITE[1],
    ];

    let unsaid = settings(None, &[], &in_development);
    let off = settings(
        Some("[runner.temporal]\ntls = false\napi_key_file = \"key\""),
        &[],
        &TEMPORAL,
    );
    let produced = temporal(settings(
        Some(CREDENTIAL),
        &[("--mode", "production")],
        &in_production,
    ));

    assert_eq!(
        refused(unsaid),
        [(
            "runner.temporal.ca".to_owned(),
            Layer::Variable,
            "Remove `runner.temporal.ca`, or set `runner.temporal.tls` to `true`: the file of certificates verifies Temporal's certificate over TLS, which this server does not speak to Temporal.".to_owned()
        )]
    );
    assert_eq!(
        refused(off),
        [(
            "runner.temporal.api_key_file".to_owned(),
            Layer::File,
            "Remove `runner.temporal.api_key_file`, or set `runner.temporal.tls` to `true`: the API key is sent to Temporal over TLS alone, which this server does not speak to Temporal.".to_owned()
        )]
    );
    assert_eq!(
        produced.tls,
        Some(Tls {
            ca: Some(ca),
            api_key_file: None
        })
    );
}

/// Each key of `runner.temporal.queues` is a namespace of kinds, and each queue's name a text that holds no `{` or `}` but in `{space}`; each fault is refused, in the file's order, naming the key and never the queue's name.
///
/// Scenario: the Temporal runner, with a file whose queues are `shop`, `both` and `a_2`, which are taken, beside the keys `Shop`, `1shop`, `"shop.refunds"` and `""`, each with a taken name; and the names `{spaces}`, `a{b`, `a}`, `{space`, `{{space}}`, `""` and `1`, under keys that are taken.
///
/// Expected behavior:
/// - eleven refusals of `runner.temporal.queues`, from the file, in its order: the four keys, each said as TOML writes it, then the seven names, each by its key;
/// - no change holds the refused name `{spaces}`;
/// - the same queues with the faults left out are read, `{space}` kept in each name.
#[test]
fn a_queues_key_that_is_no_namespace_or_a_queue_name_with_a_brace_is_refused() {
    let taken = "shop = \"shop-{space}\"\nboth = \"{space}-both-{space}\"\na_2 = \"two\"\n";
    let keys = "Shop = \"q\"\n1shop = \"q\"\n\"shop.refunds\" = \"q\"\n\"\" = \"q\"\n";
    let names = "c1 = \"{spaces}\"\nc2 = \"a{b\"\nc3 = \"a}\"\nc4 = \"{space\"\nc5 = \"{{space}}\"\nc6 = \"\"\nc7 = 1\n";
    let runner = "[runner]\nkind = \"temporal\"\n[runner.temporal]\naddress = \"a:1\"\n[runner.temporal.queues]\n";

    let faults = refused(settings(
        Some(&format!("{runner}{taken}{keys}{names}")),
        &[],
        &[],
    ));
    let read = temporal(settings(Some(&format!("{runner}{taken}")), &[], &[]));

    let key = |written: &str| {
        let change = format!(
            "Write each key of `runner.temporal.queues` as a namespace of kinds, a lower-case letter and then lower-case letters, digits and `_`: `{written}` is none."
        );
        ("runner.temporal.queues".to_owned(), Layer::File, change)
    };
    let name = |key: &str| {
        let change = format!(
            "Give `{key}` in `runner.temporal.queues` a queue's name: a text of one character or more that holds no `{{` or `}}` but in `{{space}}`, which stands for the job's space."
        );
        ("runner.temporal.queues".to_owned(), Layer::File, change)
    };
    let mut expected = vec![
        key("Shop"),
        key("1shop"),
        key("\"shop.refunds\""),
        key("\"\""),
    ];
    expected.extend(["c1", "c2", "c3", "c4", "c5", "c6", "c7"].map(name));
    assert_eq!(faults, expected);
    assert!(
        faults
            .iter()
            .all(|(_, _, change)| !change.contains("{spaces}"))
    );
    assert_eq!(
        read.queues,
        BTreeMap::from([
            ("a_2".to_owned(), "two".to_owned()),
            ("both".to_owned(), "{space}-both-{space}".to_owned()),
            ("shop".to_owned(), "shop-{space}".to_owned()),
        ])
    );
}

/// A `ca` or an `api_key_file` that the server cannot read is refused, saying why and not repeating its path, and so is one that is not there, which nothing makes (settings §4.8); a relative path is read from the folder that the program was started in.
///
/// Scenario: the Temporal runner with `tls = true` by the file is given, as `ca` by its variable, a folder; the null device; a file that no one may read, which is let be read again once it has been tried; a path under a file; a path that ends in `/..`; a file that is not there; then, as `api_key_file`, a file that is not there; then a file that is there, by its name in the tests' folder.
///
/// Expected behavior:
/// - each of the first six is refused once, as `ca` from the variable, with the change that names a file that the server can read and says why: a folder; not a file; what the system says as the file is opened, and as the path under a file is asked; a folder's name; not there;
/// - the seventh as `api_key_file`, not there;
/// - the last is read, with that file of certificates under the tests' folder.
#[test]
fn a_ca_or_an_api_key_file_that_cannot_be_read_is_refused() {
    let there = written(b"certificates");
    let closed = folder().join(written(b"certificates"));
    std::fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let under = folder().join(&there).join("ca.pem");
    let named_as = |path: &PathBuf| path.to_str().unwrap().to_owned();
    let dot_dot = format!("{}/..", named_as(&folder().join("missing")));
    let missing = named_as(&folder().join("missing.pem"));
    let said = |path: &PathBuf| std::fs::File::open(path).unwrap_err().to_string();
    let tls = Some("[runner.temporal]\ntls = true");
    let given = |variable: &str, path: &str| {
        settings(tls, &[], &[TEMPORAL[0], TEMPORAL[1], (variable, path)])
    };
    let ca = |path: &str| refused(given("KINEGRAPH_RUNNER_TEMPORAL_CA", path));

    let a_folder = ca(&named_as(&folder()));
    let null = ca("/dev/null");
    let unread = ca(&named_as(&closed));
    let closed_said = said(&closed);
    std::fs::set_permissions(&closed, Permissions::from_mode(0o600)).unwrap();
    let under_a_file = ca(&named_as(&under));
    let under_said = said(&under);
    let ending_in_dot_dot = ca(&dot_dot);
    let not_there = ca(&missing);
    let key_not_there = refused(given("KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE", &missing));
    let read = temporal(given("KINEGRAPH_RUNNER_TEMPORAL_CA", &there));

    let change = |name: &str, why: &str| {
        let change = format!("Name in `{name}` a file that this server can read: {why}.");
        [(name.to_owned(), Layer::Variable, change)]
    };
    let of_ca = |why: &str| change("runner.temporal.ca", why);
    assert_eq!(a_folder, of_ca("it is a folder"));
    assert_eq!(null, of_ca("it is not a file"));
    assert_eq!(unread, of_ca(&format!("it is not read: {closed_said}")));
    assert_eq!(
        under_a_file,
        of_ca(&format!("it is not read: {under_said}"))
    );
    assert_eq!(ending_in_dot_dot, of_ca("it names a folder, not a file"));
    assert_eq!(not_there, of_ca("it is not there"));
    assert_eq!(
        key_not_there,
        change("runner.temporal.api_key_file", "it is not there")
    );
    assert_eq!(
        read.tls,
        Some(Tls {
            ca: Some(folder().join(&there)),
            api_key_file: None
        })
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
