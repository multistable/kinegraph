// SPDX-License-Identifier: Apache-2.0
//! What a start refuses of the runner's settings that rests on more than one, or on what a file holds (settings §4, rules 4, 5 and 8): the Temporal runner with no address, a setting of the Temporal runner given for the local runner, a file of TLS where TLS is off, the keys and the names of `runner.temporal.queues`, and a file that the server cannot read, or a relative path where the folder that the program was started in is gone.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use kinegraph_settings::{Given, Layer, Tls, read};

use crate::given::{CREDENTIAL, SQLITE, folder, named, refused, settings, written};
use crate::runner::{TEMPORAL, temporal};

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

/// Each of `ca` and `api_key_file` is judged where the other was refused as a value that it does not take, so that a start says the refusals of both.
///
/// Scenario: the Temporal runner with `tls = true` and an empty `ca` by the file, and `api_key_file` by its variable naming a file that is not there; then, with `tls` unsaid in development, `ca = 1` and `api_key_file = "key"` by the file.
///
/// Expected behavior:
/// - the first is refused twice: `ca` from the file as no path, then `api_key_file` from the variable, not there;
/// - the second twice: `ca` from the file as no path, then `api_key_file` from the file, with the change that removes it or sets `tls`.
#[test]
fn each_of_a_ca_and_an_api_key_file_is_judged_where_the_other_is_refused() {
    let missing = folder().join("missing.pem");
    let on = settings(
        Some("[runner.temporal]\ntls = true\nca = \"\""),
        &[],
        &[
            TEMPORAL[0],
            TEMPORAL[1],
            (
                "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE",
                missing.to_str().unwrap(),
            ),
        ],
    );
    let off = settings(
        Some("[runner.temporal]\nca = 1\napi_key_file = \"key\""),
        &[],
        &TEMPORAL,
    );

    let no_path = (
        "runner.temporal.ca".to_owned(),
        Layer::File,
        "Write `runner.temporal.ca` in the file as a path.".to_owned(),
    );
    assert_eq!(
        refused(on),
        [
            no_path.clone(),
            (
                "runner.temporal.api_key_file".to_owned(),
                Layer::Variable,
                "Name in `runner.temporal.api_key_file` a file that this server can read: it is not there.".to_owned()
            )
        ]
    );
    assert_eq!(
        refused(off),
        [
            no_path,
            (
                "runner.temporal.api_key_file".to_owned(),
                Layer::File,
                "Remove `runner.temporal.api_key_file`, or set `runner.temporal.tls` to `true`: the API key is sent to Temporal over TLS alone, which this server does not speak to Temporal.".to_owned()
            )
        ]
    );
}

/// A `mode` that is refused says nothing of `tls`, whose default rests on it: no rule of TLS is judged over it.
///
/// Scenario: `--mode prod`, which is no mode, with the Temporal runner and its address, `tls` unsaid, and `api_key_file` by its variable naming a file that is there.
///
/// Expected behavior:
/// - one refusal, `mode` from the option: `api_key_file` is not refused as given where TLS is off.
#[test]
fn a_refused_mode_says_nothing_of_tls() {
    let key = folder().join(written(b"key"));

    let read = settings(
        None,
        &[("--mode", "prod")],
        &[
            TEMPORAL[0],
            TEMPORAL[1],
            (
                "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE",
                key.to_str().unwrap(),
            ),
        ],
    );

    assert_eq!(named(read), [("mode".to_owned(), Layer::Option)]);
}

/// A `tls` that a layer gives is judged whatever `mode` is, since it stands over both modes' defaults (settings §1): where `mode` is refused, its rules are judged still.
///
/// Scenario: `--mode prod`, which is no mode, with the Temporal runner and its address, `tls = false` by the file, and `api_key_file` by its variable naming a file that is there.
///
/// Expected behavior:
/// - two refusals: `mode` from the option, then `api_key_file` from the variable, with the change that removes it or sets `tls`.
#[test]
fn a_given_tls_is_judged_where_mode_is_refused() {
    let key = folder().join(written(b"key"));

    let refusals = refused(settings(
        Some("[runner.temporal]\ntls = false"),
        &[("--mode", "prod")],
        &[
            TEMPORAL[0],
            TEMPORAL[1],
            (
                "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE",
                key.to_str().unwrap(),
            ),
        ],
    ));

    assert_eq!(refusals.len(), 2, "{refusals:?}");
    assert_eq!(
        (&refusals[0].0, refusals[0].1),
        (&"mode".to_owned(), Layer::Option)
    );
    assert_eq!(
        refusals[1],
        (
            "runner.temporal.api_key_file".to_owned(),
            Layer::Variable,
            "Remove `runner.temporal.api_key_file`, or set `runner.temporal.tls` to `true`: the API key is sent to Temporal over TLS alone, which this server does not speak to Temporal.".to_owned()
        )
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

/// A relative `ca` where the folder that the program was started in is gone is refused, since its file cannot be read from it.
///
/// Scenario: a start whose folder cannot be asked for is given, by their variables, the Temporal runner and its address, `tls = true`, a store in memory, and `ca = ca.pem`.
///
/// Expected behavior:
/// - one refusal, `ca` from the variable, with the change that gives an absolute path.
#[test]
fn a_relative_ca_where_the_folder_is_gone_is_refused() {
    let variables = [
        TEMPORAL[0],
        TEMPORAL[1],
        ("KINEGRAPH_RUNNER_TEMPORAL_TLS", "true"),
        ("KINEGRAPH_STORE_KIND", "memory"),
        ("KINEGRAPH_RUNNER_TEMPORAL_CA", "ca.pem"),
    ];
    let variables = |name: &str| {
        (variables.iter())
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| OsString::from(value))
    };

    let gone = read(&Given {
        config: None,
        options: &[],
        variables: &variables,
        folder: &|| None,
    });

    assert_eq!(
        refused(gone),
        [(
            "runner.temporal.ca".to_owned(),
            Layer::Variable,
            "Give `runner.temporal.ca` an absolute path, or start the server in a folder that is there: a relative path is read from the folder that the program was started in, which is gone.".to_owned()
        )]
    );
}
