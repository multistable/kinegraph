// SPDX-License-Identifier: Apache-2.0
//! The listed credentials (settings §3), and what a start refuses of them (principals §6.4 to §6.6).

use access::{Role, Space};
use kinegraph_settings::Layer;
use principals::{ListedCredential, Spaces};
use sha2::{Digest as _, Sha256};

use crate::given::{refused, settings};

/// The SHA-256 of the text `ci`, in lower-case hexadecimal digits.
const CI: &str = "1b158839f8aa339e89bb50b1603e90ec68e0fd5565fe10a7cb32729fddf7070a";

/// The SHA-256 of the text `watch`, in lower-case hexadecimal digits.
const WATCH: &str = "baed831623943be39ebf0ef44ae1e9c8fc3eeab51b5f89c113ca410d76a34c1d";

/// Returns the refusal of `access.credentials` that needs `change`, as the tests compare it.
fn credentials(change: &str) -> (String, Layer, String) {
    (
        "access.credentials".to_owned(),
        Layer::File,
        change.to_owned(),
    )
}

/// The credentials are read in the file's order, each with its name, its role, its spaces and its SHA-256.
///
/// Scenario: a file lists a credential for the space `north` and one for every space, written once as tables and once as an inline list.
///
/// Expected behavior:
/// - both read the two credentials, in their order, with their SHA-256 as 32 bytes.
#[test]
fn listed_credentials_are_read_in_their_order() {
    let tables = format!(
        r#"
[[access.credentials]]
name = "ci"
role = "operator"
space = "north"
sha256 = "{CI}"

[[access.credentials]]
name = "watch"
role = "viewer"
space = "*"
sha256 = "{WATCH}"
"#
    );
    let inline = format!(
        r#"access.credentials = [
  {{ name = "ci", role = "operator", space = "north", sha256 = "{CI}" }},
  {{ name = "watch", role = "viewer", space = "*", sha256 = "{WATCH}" }},
]"#
    );
    let listed = [
        ListedCredential {
            name: "ci".to_owned(),
            role: Role::Operator,
            spaces: Spaces::One("north".parse::<Space>().unwrap()),
            sha256: Sha256::digest(b"ci").into(),
        },
        ListedCredential {
            name: "watch".to_owned(),
            role: Role::Viewer,
            spaces: Spaces::Every,
            sha256: Sha256::digest(b"watch").into(),
        },
    ];

    for file in [tables, inline] {
        let settings = settings(Some(&file), &[], &[]).unwrap();

        assert_eq!(settings.credentials().in_order(), listed);
    }
}

/// Each fault of each credential is refused, with where the credential is among them: a missing key, a key that no credential has, a role that is none of the four, a space or a name that §1 does not admit, a SHA-256 that is not 64 lower-case hexadecimal digits, and an item that is no table.
///
/// Scenario: a file lists three items: a credential with no `role`; one with `note`, `"a b"`, the role `boss`, the space `North`, the name `CI` and a SHA-256 in capitals; and the number 3.
///
/// Expected behavior:
/// - eight refusals of `access.credentials`, from the file, in the order of the items, and within one, each key that no credential has first, named as TOML writes it, then `name`, `role`, `space` and `sha256`.
#[test]
fn each_fault_of_a_credential_is_refused() {
    let file = format!(
        r#"access.credentials = [
  {{ name = "ci", space = "north", sha256 = "{CI}" }},
  {{ name = "CI", role = "boss", space = "North", sha256 = "{}", note = "", "a b" = 1 }},
  3,
]"#,
        CI.to_uppercase()
    );

    let refusals = refused(settings(Some(&file), &[], &[]));

    assert_eq!(
        refusals,
        [
            "Give credential 1 its `role`: one of `viewer`, `operator`, `admin` and `worker`.",
            "Remove `note` from credential 2: a credential has the keys `name`, `role`, `space` and `sha256` alone.",
            "Remove `\"a b\"` from credential 2: a credential has the keys `name`, `role`, `space` and `sha256` alone.",
            "Write the `name` of credential 2 as a space's name is written: lower-case letters and digits, in groups joined by one `-` or `_`, of 63 characters at most.",
            "Write the `role` of credential 2 as one of `viewer`, `operator`, `admin` and `worker`.",
            "Write the `space` of credential 2 as a space's name, or `\"*\"` for every space.",
            "Write the `sha256` of credential 2 as the SHA-256 of the credential as it is presented, in 64 lower-case hexadecimal digits.",
            "Write credential 3 as a table of `name`, `role`, `space` and `sha256`.",
        ]
        .map(credentials)
    );
}

/// A key of a credential that no credential has is cut where its refusal names it, as a text that the caller gave (command line §10).
///
/// Scenario: a file lists one credential, whole, with a key of 200 letters beside its four.
///
/// Expected behavior:
/// - one refusal of `access.credentials`, which names the key's first 128 letters and `…`.
#[test]
fn a_long_key_of_a_credential_is_cut_where_its_refusal_names_it() {
    let key = "k".repeat(200);
    let file = format!(
        r#"access.credentials = [
  {{ name = "ci", role = "operator", space = "north", sha256 = "{CI}", {key} = 1 }},
]"#
    );

    let refusals = refused(settings(Some(&file), &[], &[]));

    let change = format!(
        "Remove `{}…` from credential 1: a credential has the keys `name`, `role`, `space` and `sha256` alone.",
        "k".repeat(128)
    );
    assert_eq!(refusals, [credentials(&change)]);
}

/// Two credentials under one name are refused (principals §6.4), and so are two of one SHA-256, which would find one credential alone, each pair by its places in the file; a credential refused for another key keeps its place, and is compared with none. Credentials written as no list are refused too.
///
/// Scenario: a file lists four credentials: the first with the role `boss` and the third's SHA-256, the third with the second's name, and the fourth with the second's SHA-256; then a file writes `access.credentials` as a text.
///
/// Expected behavior:
/// - three refusals of the first file: the first credential's role, the third's name, and the SHA-256 of the second and the fourth;
/// - one of the second, which says to write a list of tables.
#[test]
fn a_name_or_a_sha256_listed_twice_is_refused() {
    let twice = format!(
        r#"access.credentials = [
  {{ name = "boss", role = "boss", space = "north", sha256 = "{WATCH}" }},
  {{ name = "ci", role = "operator", space = "north", sha256 = "{CI}" }},
  {{ name = "ci", role = "viewer", space = "*", sha256 = "{WATCH}" }},
  {{ name = "deploy", role = "admin", space = "*", sha256 = "{CI}" }},
]"#
    );

    let twice = refused(settings(Some(&twice), &[], &[]));
    let text = refused(settings(Some(r#"access.credentials = "ci""#), &[], &[]));

    assert_eq!(
        twice,
        [
            "Write the `role` of credential 1 as one of `viewer`, `operator`, `admin` and `worker`.",
            "Give credential 3 a name of its own: credential 2 has that name.",
            "List each credential once: credentials 2 and 4 have one SHA-256.",
        ]
        .map(credentials)
    );
    assert_eq!(
        text,
        ["Write `access.credentials` as a list of tables, each under `[[access.credentials]]`."]
            .map(credentials)
    );
}
