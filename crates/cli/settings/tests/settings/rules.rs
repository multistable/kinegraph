// SPDX-License-Identifier: Apache-2.0
//! What a start refuses that rests on more than one setting (settings §4.1, principals §6.1), and a start that finds several faults.

use kinegraph_settings::{Layer, Mode};

use crate::given::{CREDENTIAL, SQLITE, in_development, named, refused, settings};

/// A server in development listens on `127.0.0.1` or `::1` alone: on any other address, another machine would be given the development identity.
///
/// Scenario: a server in development is given `listen` on `127.0.0.1` and `[::1]`; then on `0.0.0.0` by its option, `[::]` by its variable, and `127.0.0.2` by the file, beside a `mode` of `development` that the file gives.
///
/// Expected behavior:
/// - the first two are read;
/// - each of the others is refused, as `listen` from the layer that gave it, with the change that it needs.
#[test]
fn a_server_in_development_listens_on_this_machine_alone() {
    let change = "Listen on `127.0.0.1` or `::1`, or run in `production`: in development a server gives the development identity, which has every permission, to every request that presents no credential, and another machine reaches this address.";

    for listen in ["127.0.0.1:5463", "[::1]:5463"] {
        let settings = settings(None, &[("--listen", listen)], &[]).unwrap();

        assert_eq!(settings.listen(), listen.parse().unwrap());
    }
    assert_eq!(
        refused(settings(None, &[("--listen", "0.0.0.0:5463")], &[])),
        [("listen".to_owned(), Layer::Option, change.to_owned())]
    );
    assert_eq!(
        named(settings(None, &[], &[("KINEGRAPH_LISTEN", "[::]:5463")])),
        [("listen".to_owned(), Layer::Variable)]
    );
    let file = "mode = \"development\"\nlisten = \"127.0.0.2:5463\"";
    assert_eq!(
        named(settings(Some(file), &[], &[])),
        [("listen".to_owned(), Layer::File)]
    );
}

/// A server in production that lists no credential and names no identity provider does not start: it would believe no one. The refusal names `mode`, the given setting that makes the rule apply, from the layer that gave it.
///
/// Scenario: a start is given `production` by its option, by its variable, and by the file, each with no credential and a `sqlite` store by its variables; then by its option, with the same store and a file that lists one credential, and with one that names an identity provider and lists none; and then, with that one, whose `keys` are at no address.
///
/// Expected behavior:
/// - the first three are each refused as `mode`, from the layer that gave it, with the change that gives the server whom to believe;
/// - the next two are read, in production;
/// - the last is refused as `access.identity_providers` alone: a rule that rests on a setting that was refused is not judged.
#[test]
fn a_server_in_production_with_no_credential_does_not_start() {
    let change = "List a credential in `access.credentials`, or name an identity provider in `access.identity_providers`: in production a server believes the credentials that its settings name and no other, so with none it would refuse every request.";
    let provider = r#"
[[access.identity_providers]]
issuer = "https://id.example.com"
keys = "https://id.example.com/keys"
audience = "kinegraph"
prefix = "ci"
space = "*"
role = "viewer"
"#;
    let production = [("--mode", "production")];

    let option = settings(None, &production, &SQLITE);
    let variable = settings(
        None,
        &[],
        &[("KINEGRAPH_MODE", "production"), SQLITE[0], SQLITE[1]],
    );
    let file = settings(Some("mode = \"production\""), &[], &SQLITE);
    let listed = settings(Some(CREDENTIAL), &production, &SQLITE).unwrap();
    let trusting = settings(Some(provider), &production, &SQLITE).unwrap();
    let nowhere = provider.replace("https://id.example.com/keys", "keys");
    let unread = settings(Some(&nowhere), &production, &SQLITE);

    assert_eq!(
        refused(option),
        [("mode".to_owned(), Layer::Option, change.to_owned())]
    );
    assert_eq!(named(variable), [("mode".to_owned(), Layer::Variable)]);
    assert_eq!(named(file), [("mode".to_owned(), Layer::File)]);
    assert_eq!(listed.mode(), Mode::Production);
    assert_eq!(trusting.mode(), Mode::Production);
    assert_eq!(trusting.credentials().in_order(), []);
    assert_eq!(
        named(unread),
        [("access.identity_providers".to_owned(), Layer::File)]
    );
}

/// A start that finds several faults says every one of them, and not the first alone: those of the file's keys, then each setting's in the order of settings §2, then those of the rules.
///
/// Scenario: a start is given a file with a key that no setting names and a credential with a role that is none of the four, `KINEGRAPH_ADDRESS` with a path, and `--listen` with no port; then a start in production, by its option, with no credential, `--listen` on `0.0.0.0` and a `sqlite` store by its variables; then one with `--mode develop`, which is no mode, and `--listen` on `0.0.0.0`; then one in production, by its option, with the same store and a file whose one credential is refused; then one in production, by its option, with no credential and the store in memory; then a file with a key that no setting names and a store in memory beside a `store.data`; then the same file with `runner.temporal.namespace`, the runner being local.
///
/// Expected behavior:
/// - the first is refused four times: the key, `listen` from the option, `address` from the variable, and the credential;
/// - the second is refused once, as `mode`: in production `0.0.0.0` is no fault;
/// - the third is refused once, as `mode`, and the fourth once, as `access.credentials` from the file: a rule that rests on a setting that was refused is not judged;
/// - the fifth is refused twice, as `mode` for its credentials and then as `store.kind` from the variable, and the sixth twice, the key and then `store.data` from the file: the store is judged beside the refusals found before it;
/// - the last three times, the key, `store.data` and then `runner.temporal.namespace`, each from the file: the runner is judged beside the store, after it.
#[test]
fn settings_with_several_faults_are_refused_with_every_one() {
    let boss = CREDENTIAL.replace("operator", "boss");
    let file = format!("moed = 1\n{boss}");
    let several = settings(
        Some(&file),
        &[("--listen", "127.0.0.1")],
        &[("KINEGRAPH_ADDRESS", "https://kinegraph.example.com/")],
    );
    let production = settings(
        None,
        &[("--mode", "production"), ("--listen", "0.0.0.0:5463")],
        &SQLITE,
    );
    let unknown = settings(
        None,
        &[("--mode", "develop"), ("--listen", "0.0.0.0:5463")],
        &[],
    );
    let unlisted = settings(Some(&boss), &[("--mode", "production")], &SQLITE);
    let in_memory = settings(
        None,
        &[("--mode", "production")],
        &[("KINEGRAPH_STORE_KIND", "memory")],
    );
    let filed = settings(
        Some("moed = 1\n[store]\nkind = \"memory\"\ndata = \"one.db\""),
        &[],
        &[],
    );
    let ran = settings(
        Some(
            "moed = 1\n[store]\nkind = \"memory\"\ndata = \"one.db\"\n[runner.temporal]\nnamespace = \"w\"",
        ),
        &[],
        &[],
    );

    assert_eq!(
        named(several),
        [
            ("moed", Layer::File),
            ("listen", Layer::Option),
            ("address", Layer::Variable),
            ("access.credentials", Layer::File),
        ]
        .map(|(setting, layer)| (setting.to_owned(), layer))
    );
    assert_eq!(named(production), [("mode".to_owned(), Layer::Option)]);
    assert_eq!(named(unknown), [("mode".to_owned(), Layer::Option)]);
    assert_eq!(
        named(unlisted),
        [("access.credentials".to_owned(), Layer::File)]
    );
    assert_eq!(
        named(in_memory),
        [("mode", Layer::Option), ("store.kind", Layer::Variable)]
            .map(|(setting, layer)| (setting.to_owned(), layer))
    );
    assert_eq!(
        named(filed),
        [("moed", Layer::File), ("store.data", Layer::File)]
            .map(|(setting, layer)| (setting.to_owned(), layer))
    );
    assert_eq!(
        named(ran),
        [
            ("moed", Layer::File),
            ("store.data", Layer::File),
            ("runner.temporal.namespace", Layer::File),
        ]
        .map(|(setting, layer)| (setting.to_owned(), layer))
    );
}

/// A start that serves in development alone refuses `production` among every refusal that it finds, as `mode`'s, and reads the other settings as in development, since the mode that it refuses is not taken.
///
/// Scenario: a start that serves in development alone, as `dev` does, is given `--mode production`; then a file with a key that no setting names and `mode = "production"`, beside `KINEGRAPH_ADDRESS` with a path; then `mode = "development"` in the file.
///
/// Expected behavior:
/// - the first is refused once, as `mode` from the option, with the change that it needs;
/// - the second is refused three times, the key, `mode` from the file and `address` from the variable, and neither `store.kind` nor a want of credentials, which production would ask;
/// - the third is read, in development.
#[test]
fn a_start_in_development_alone_refuses_production_among_every_refusal() {
    let change = "Leave `mode` out, or set it to `development`: `dev` serves on this machine alone, as the development identity.";

    let production = in_development(None, &[("--mode", "production")], &[]);
    let several = in_development(
        Some("moed = 1\nmode = \"production\""),
        &[],
        &[("KINEGRAPH_ADDRESS", "https://kinegraph.example.com/")],
    );
    let development = in_development(Some("mode = \"development\""), &[], &[]);

    assert_eq!(
        refused(production),
        [("mode".to_owned(), Layer::Option, change.to_owned())]
    );
    assert_eq!(
        named(several),
        [
            ("moed", Layer::File),
            ("mode", Layer::File),
            ("address", Layer::Variable),
        ]
        .map(|(setting, layer)| (setting.to_owned(), layer))
    );
    assert_eq!(development.unwrap().mode(), Mode::Development);
}
