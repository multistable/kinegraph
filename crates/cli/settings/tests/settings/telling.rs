// SPDX-License-Identifier: Apache-2.0
//! What a worker's program is told so that it serves the runner of a server's settings (worker §5): the variables that `Runner::variables` gives, which `dev` tells each program that it starts (project §5). Each case reads the settings as `dev` does, in the tests' folder, which stands for the one that the program was started in.

use std::ffi::OsString;

use kinegraph_settings::{NotRead, Settings};

use crate::given::{folder, in_development, written};
use crate::runner::TEMPORAL;

/// Returns the variables that a worker is told of the runner of the settings that `read` gives.
///
/// # Panics
///
/// Where the settings are not read.
fn told(read: Result<Settings, NotRead>) -> Vec<(&'static str, OsString)> {
    match read {
        Ok(settings) => settings.runner().variables(),
        Err(not_read) => panic!("the settings are not read: {not_read:?}"),
    }
}

/// Returns `pairs`, each a variable's name with its value, as a worker is told them.
fn variables(
    pairs: impl IntoIterator<Item = (&'static str, impl Into<OsString>)>,
) -> Vec<(&'static str, OsString)> {
    (pairs.into_iter())
        .map(|(name, value)| (name, value.into()))
        .collect()
}

/// Under the local runner a worker is told that runner's word, and nothing of Temporal's.
///
/// Scenario: the settings of `dev` are read with nothing given, then with a file that names the local runner.
///
/// Expected behavior:
/// - each time, `KINEGRAPH_RUNNER_KIND` is `local`, and no other variable is told.
#[test]
fn a_worker_is_told_the_local_runner_and_nothing_of_temporal_s() {
    let by_default = told(in_development(None, &[], &[]));
    let by_a_file = told(in_development(Some("[runner]\nkind = \"local\""), &[], &[]));

    let local = variables([("KINEGRAPH_RUNNER_KIND", "local")]);
    assert_eq!(by_default, local);
    assert_eq!(by_a_file, local);
}

/// Under the Temporal runner a worker is told what the settings say of how Temporal is reached, by whichever layer: each file by the path that the server opens, whole from the root and through a link as it was written, and neither of the queues, which are the server's to read.
///
/// Scenario: a file gives every setting of the runner, with a file of certificates and one of the API key by relative paths, a queue and a table of queues; then six of them are given by their variables over that file, the file of certificates by a relative path that goes through a link to a folder.
///
/// Expected behavior:
/// - of the file, the six variables are told, each with the file's value, the two paths under the folder that the program was started in;
/// - of the variables, the same six, each with its variable's value but the two paths, which stand under that folder too, the link in the one as it was written;
/// - that folder is written whole from the root.
#[test]
fn a_worker_is_told_what_the_settings_say_of_the_temporal_runner() {
    let (ca, key) = (written(b"certificates"), written(b"a key"));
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
"#
    );
    let (other_ca, other_key) = (written(b"other certificates"), written(b"another key"));
    let link = format!("{other_ca}-linked");
    let _left = std::fs::remove_file(folder().join(&link));
    std::os::unix::fs::symlink(".", folder().join(&link)).unwrap();
    let other_ca = format!("{link}/{other_ca}");
    let over = [
        ("KINEGRAPH_RUNNER_KIND", "temporal"),
        ("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", "[::1]:7233"),
        ("KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE", "theirs"),
        ("KINEGRAPH_RUNNER_TEMPORAL_TLS", "true"),
        ("KINEGRAPH_RUNNER_TEMPORAL_CA", other_ca.as_str()),
        ("KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE", other_key.as_str()),
    ];

    let by_the_file = told(in_development(Some(&file), &[], &[]));
    let by_variables = told(in_development(Some(&file), &[], &over));

    let expected = |address: &str, namespace: &str, ca: &str, key: &str| {
        variables([
            ("KINEGRAPH_RUNNER_KIND", OsString::from("temporal")),
            ("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", address.into()),
            ("KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE", namespace.into()),
            ("KINEGRAPH_RUNNER_TEMPORAL_TLS", "true".into()),
            ("KINEGRAPH_RUNNER_TEMPORAL_CA", folder().join(ca).into()),
            (
                "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE",
                folder().join(key).into(),
            ),
        ])
    };
    assert_eq!(
        by_the_file,
        expected("temporal.example.com:7233", "workflows", &ca, &key)
    );
    assert_eq!(
        by_variables,
        expected("[::1]:7233", "theirs", &other_ca, &other_key)
    );
    assert!(folder().is_absolute());
}

/// Under the Temporal runner a worker is told the settings' defaults as it is told what a layer gives, and no file where the settings give none.
///
/// Scenario: the settings of `dev` are read with the Temporal runner and its address alone; then with TLS too, and no file.
///
/// Expected behavior:
/// - each time, the runner's word and the address are told, the Temporal namespace is `default`, and neither the variable of the certificates' file nor that of the API key's is told;
/// - TLS is `false`, then `true`.
#[test]
fn a_worker_is_told_the_defaults_and_no_file_that_the_settings_do_not_give() {
    let with_tls = [
        TEMPORAL[0],
        TEMPORAL[1],
        ("KINEGRAPH_RUNNER_TEMPORAL_TLS", "true"),
    ];

    let by_default = told(in_development(None, &[], &TEMPORAL));
    let over_tls = told(in_development(None, &[], &with_tls));

    for (told, tls) in [(by_default, "false"), (over_tls, "true")] {
        assert_eq!(
            told,
            variables([
                ("KINEGRAPH_RUNNER_KIND", "temporal"),
                ("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", "127.0.0.1:7233"),
                ("KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE", "default"),
                ("KINEGRAPH_RUNNER_TEMPORAL_TLS", tls),
            ])
        );
    }
}
