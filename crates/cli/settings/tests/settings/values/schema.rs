// SPDX-License-Identifier: Apache-2.0
//! The schema of the file against the program that reads it: both are asked of the same files, so that the schema refuses nothing that a start takes, and refuses what a setting does not take.

use std::collections::BTreeSet;

use kinegraph_settings::{generated, names};
use serde_json::Value;

use crate::given::{named, settings, written};

/// What a server in production gives beside its `mode`.
const PRODUCTION: &str = r#"
store.kind = "sqlite"
store.data = "production.db"
access.credentials = [{ name = "ci", role = "viewer", space = "*", sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }]
"#;

/// A `postgres` store, whose other settings may then be given.
const POSTGRES: &str = r#"
store.kind = "postgres"
store.url = "postgresql://kinegraph@db.example.com:5432/flows"
"#;

/// The `postgres` store alone, whose `store.url` may then be given.
const URL: &str = r#"store.kind = "postgres""#;

/// The Temporal runner, whose other settings may then be given.
const TEMPORAL: &str = r#"
runner.kind = "temporal"
runner.temporal.address = "127.0.0.1:7233"
"#;

/// The Temporal runner alone, whose address may then be given.
const ADDRESS: &str = r#"runner.kind = "temporal""#;

/// The Temporal runner over TLS, whose files may then be given.
const TLS: &str = r#"
runner.kind = "temporal"
runner.temporal.address = "127.0.0.1:7233"
runner.temporal.tls = true
"#;

/// Settings that a start takes, each after what else its file writes. `<file>` stands for a file that is there.
const TAKEN: &[(&str, &str)] = &[
    (PRODUCTION, r#"mode = "production""#),
    ("", r#"mode = "development""#),
    ("", r#"listen = "127.0.0.1:0""#),
    ("", r#"listen = "[::1]:5463""#),
    ("", r#"listen = "[::1%1]:5463""#),
    ("", r#"address = "https://kinegraph.example.com""#),
    ("", r#"address = "https://Kinegraph.Example.com""#),
    ("", r#"address = "http://[::1]:8443""#),
    ("", r#"store.kind = "memory""#),
    ("", r#"store.kind = "sqlite""#),
    ("", r#"store.data = "flows.db""#),
    (
        r#"store.url = "postgresql://k@[::1]:5432/flows""#,
        r#"store.kind = "postgres""#,
    ),
    (
        URL,
        r#"store.url = "postgresql://k@db.example.com:5432/a-b""#,
    ),
    (
        URL,
        r#"store.url = "postgresql://k@10.0.0.1:5432/a?sslmode=disable""#,
    ),
    (
        URL,
        r#"store.url = "postgresql://a23456789012345678901234567890123456789012345678901234567890123@db.example.com:5432/a23456789012345678901234567890123456789012345678901234567890123""#,
    ),
    (POSTGRES, r#"store.ca = "<file>""#),
    (POSTGRES, r#"store.password_file = "<file>""#),
    (POSTGRES, r#"store.schema = "flows of a shop""#),
    (
        POSTGRES,
        r#"store.schema = "a23456789012345678901234567890123456789012345678901234567890123""#,
    ),
    (POSTGRES, "store.pool = 1"),
    (POSTGRES, "store.pool = 64"),
    (POSTGRES, "store.timeout = 1"),
    (POSTGRES, "store.timeout = 300"),
    ("", r#"runner.kind = "local""#),
    (
        r#"runner.temporal.address = "127.0.0.1:7233""#,
        r#"runner.kind = "temporal""#,
    ),
    (
        ADDRESS,
        r#"runner.temporal.address = "temporal.example.com:7233""#,
    ),
    (ADDRESS, r#"runner.temporal.address = "[::1]:7233""#),
    (TEMPORAL, r#"runner.temporal.namespace = "workflows""#),
    (TEMPORAL, "runner.temporal.tls = true"),
    (TEMPORAL, "runner.temporal.tls = false"),
    (TLS, r#"runner.temporal.ca = "<file>""#),
    (TLS, r#"runner.temporal.api_key_file = "<file>""#),
    (TEMPORAL, r#"runner.temporal.queue = "flows""#),
    (
        TEMPORAL,
        r#"runner.temporal.queues = { shop_2 = "shop-{space}", desk = "desk" }"#,
    ),
    ("", "access.identity_providers = []"),
    ("", "access.credentials = []"),
];

/// Settings that a start does not take, each after what else its file writes.
const REFUSED: &[(&str, &str)] = &[
    ("", r#"mode = "Production""#),
    ("", "mode = 1"),
    ("", r#"listen = "localhost:5463""#),
    ("", r#"listen = "127.0.0.1""#),
    ("", "listen = 5463"),
    ("", r#"address = "kinegraph.example.com""#),
    ("", r#"address = "https://kinegraph.example.com/""#),
    ("", r#"address = "https://kinegraph.example.com:08443""#),
    ("", r#"store.kind = "disk""#),
    ("", r#"store.data = """#),
    ("", "store.data = 1"),
    (URL, r#"store.url = "postgresql://db.example.com:5432/a""#),
    (URL, r#"store.url = "postgresql://k@db.example.com/a""#),
    (
        URL,
        r#"store.url = "postgresql://k:@db.example.com:5432/a""#,
    ),
    (
        URL,
        r#"store.url = "postgresql://k@db.example.com:5432/a?sslmode=require""#,
    ),
    (POSTGRES, r#"store.ca = """#),
    (POSTGRES, "store.password_file = 1"),
    (POSTGRES, r#"store.schema = """#),
    (
        POSTGRES,
        r#"store.schema = "a234567890123456789012345678901234567890123456789012345678901234""#,
    ),
    (POSTGRES, "store.pool = 0"),
    (POSTGRES, "store.pool = 65"),
    (POSTGRES, "store.pool = 1.5"),
    (POSTGRES, r#"store.pool = "8""#),
    (POSTGRES, "store.timeout = 0"),
    (POSTGRES, "store.timeout = 301"),
    ("", r#"runner.kind = "rehearsal""#),
    (
        ADDRESS,
        r#"runner.temporal.address = "temporal.example.com""#,
    ),
    (
        ADDRESS,
        r#"runner.temporal.address = "https://temporal.example.com:7233""#,
    ),
    (ADDRESS, r#"runner.temporal.address = "127.0.0.1:0""#),
    (TEMPORAL, r#"runner.temporal.namespace = """#),
    (TEMPORAL, r#"runner.temporal.tls = "true""#),
    (TLS, r#"runner.temporal.ca = """#),
    (TLS, "runner.temporal.api_key_file = 1"),
    (TEMPORAL, r#"runner.temporal.queue = """#),
    (TEMPORAL, r#"runner.temporal.queues = "shop""#),
    (TEMPORAL, r#"runner.temporal.queues = { Shop = "shop" }"#),
    (
        TEMPORAL,
        r#"runner.temporal.queues = { shop = "shop-{run}" }"#,
    ),
    (TEMPORAL, r#"runner.temporal.queues = { shop = "" }"#),
    (TEMPORAL, "runner.temporal.queues = { shop = 1 }"),
    ("", r#"access.identity_providers = "id""#),
    ("", "access.identity_providers = [1]"),
    ("", r#"access.credentials = "ci""#),
    ("", "access.credentials = [1]"),
    ("", r#"moed = "production""#),
    ("", r#"store.knd = "memory""#),
    ("", r#"runner.knd = "local""#),
    (TEMPORAL, r#"runner.temporal.adress = "127.0.0.1:7233""#),
    ("", "access.credential = []"),
];

/// A listed credential, as the file writes one in a list.
const CREDENTIAL: &str = r#"{ name = "ci", role = "viewer", space = "north", sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" }"#;

/// Changes of [`CREDENTIAL`] that a start takes: a text of it, and what stands in its place.
const CREDENTIAL_TAKEN: &[(&str, &str)] = &[
    ("north", "*"),
    ("viewer", "worker"),
    (
        r#""ci""#,
        r#""a23456789012345678901234567890123456789012345678901234567890123""#,
    ),
];

/// Changes of [`CREDENTIAL`] that a start does not take.
const CREDENTIAL_REFUSED: &[(&str, &str)] = &[
    (r#"name = "ci", "#, ""),
    (r#"role = "viewer", "#, ""),
    (r#"space = "north", "#, ""),
    (
        r#", sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef""#,
        "",
    ),
    ("{ ", r#"{ hash = "", "#),
    (r#""ci""#, r#""CI""#),
    (
        r#""ci""#,
        r#""a234567890123456789012345678901234567890123456789012345678901234""#,
    ),
    ("viewer", "owner"),
    ("north", "North"),
    ("abcdef0123", "ABCDEF0123"),
];

/// An identity provider, as the file writes one in a list, with each key that this server reads.
const PROVIDER: &str = r#"{ issuer = "https://id.example.com", keys = "https://id.example.com/keys", audience = "kinegraph", prefix = "ci", name = "client", required = { branch = "main", tier = 8, share = 0.5, protected = true }, space = { claim = "team" }, role = { claim = "groups", gives = [{ value = "support", role = "operator" }] } }"#;

/// Changes of [`PROVIDER`] that a start takes.
const PROVIDER_TAKEN: &[(&str, &str)] = &[
    (r#"name = "client", "#, ""),
    (
        r#"required = { branch = "main", tier = 8, share = 0.5, protected = true }, "#,
        "",
    ),
    (
        "https://id.example.com/keys",
        "http://127.0.0.1:8080/keys?v=2",
    ),
    ("https://id.example.com/keys", "HTTPS://id.example.com"),
    (r#"{ claim = "team" }"#, r#""north""#),
    (r#"{ claim = "team" }"#, r#""*""#),
    (
        r#"{ claim = "groups", gives = [{ value = "support", role = "operator" }] }"#,
        r#""viewer""#,
    ),
    (r#"value = "support""#, "value = 7"),
    (r#""ci""#, r#""a2345678901234567890123456789012""#),
];

/// Changes of [`PROVIDER`] that a start does not take.
const PROVIDER_REFUSED: &[(&str, &str)] = &[
    (r#"issuer = "https://id.example.com", "#, ""),
    (r#"keys = "https://id.example.com/keys", "#, ""),
    (r#"audience = "kinegraph", "#, ""),
    (r#"prefix = "ci", "#, ""),
    (r#"space = { claim = "team" }, "#, ""),
    (
        r#", role = { claim = "groups", gives = [{ value = "support", role = "operator" }] }"#,
        "",
    ),
    ("{ issuer", "{ people = true, issuer"),
    (r#""https://id.example.com""#, r#""""#),
    ("https://id.example.com/keys", "id.example.com/keys"),
    (
        "https://id.example.com/keys",
        "https://id.example.com/keys#1",
    ),
    (r#""kinegraph""#, "1"),
    (r#""ci""#, r#""2-ci""#),
    (r#""ci""#, r#""a23456789012345678901234567890123""#),
    (r#""client""#, r#""""#),
    (
        r#"{ branch = "main", tier = 8, share = 0.5, protected = true }"#,
        r#""main""#,
    ),
    (r#""main""#, r#"["main"]"#),
    ("branch = ", r#""" = "#),
    (r#"{ claim = "team" }"#, r#""North""#),
    (r#"{ claim = "team" }"#, r#"{ claim = "" }"#),
    (r#"{ claim = "team" }"#, r#"{ claim = "team", of = "a" }"#),
    (
        r#"{ claim = "groups", gives = [{ value = "support", role = "operator" }] }"#,
        r#""owner""#,
    ),
    (r#"{ claim = "groups", "#, "{ "),
    (
        r#", gives = [{ value = "support", role = "operator" }]"#,
        "",
    ),
    (r#"value = "support", "#, ""),
    (
        r#"gives = [{ value = "support", role = "operator" }]"#,
        "gives = 1",
    ),
    (r#", role = "operator" }"#, " }"),
    (r#""support""#, r#"["support"]"#),
];

/// Returns whether the schema takes the file `text`, as the JSON of its keys and values.
fn passes(text: &str) -> bool {
    let schema: Value = serde_json::from_str(&generated().text).unwrap();
    let file: toml::Table = text.parse().unwrap();
    let file = serde_json::to_value(file).unwrap();
    jsonschema::validator_for(&schema).unwrap().is_valid(&file)
}

/// Returns a file for each of `settings`, with the setting that it is of: the key of its last line.
fn files(settings: &[(&str, &str)]) -> Vec<(String, String)> {
    let there = written(b"");
    (settings.iter())
        .map(|(beside, setting)| {
            let (name, _) = setting.split_once(" = ").unwrap();
            let text = format!("{beside}\n{setting}\n").replace("<file>", &there);
            (name.to_owned(), text)
        })
        .collect()
}

/// Returns a file for each of `changes`, which writes `setting` as the list of `item` with that change made in it, with the setting.
fn changed(setting: &str, item: &str, changes: &[(&str, &str)]) -> Vec<(String, String)> {
    (changes.iter())
        .map(|(text, instead)| {
            let other = item.replacen(text, instead, 1);
            assert_ne!(other, item, "{text}");
            (setting.to_owned(), format!("{setting} = [{other}]\n"))
        })
        .collect()
}

/// Returns a file that names `count` identity providers, each [`PROVIDER`] with an `issuer` and a `prefix` of its own, with the setting.
fn trusted(count: usize) -> (String, String) {
    let setting = "access.identity_providers";
    let named: Vec<String> = (1..=count)
        .map(|at| {
            PROVIDER
                .replacen("//id.", &format!("//id-{at}."), 1)
                .replacen(r#""ci""#, &format!(r#""ci-{at}""#), 1)
        })
        .collect();
    (
        setting.to_owned(),
        format!("{setting} = [{}]\n", named.join(", ")),
    )
}

/// The schema of the file and a start agree of what each setting takes: the schema takes each file that a start takes, and refuses each that writes for a setting what it does not take, that writes a key which no setting, no credential and no identity provider has, or that leaves out a key which a credential or an identity provider must have.
///
/// Scenario: a start and the schema are asked of files that each write one setting, beside what a start asks with it, for every setting that the program reads: first with values that the setting takes, and then with values that it does not take, and with keys that name nothing. Each key of a credential and of an identity provider, those of its tables among them, is asked the same way, by one change at a time of one that is whole. Where only so much is taken, the most is among the first, and one more among the others: the connections to a database and the seconds that it is waited for, the bytes of a schema's name, the characters of a prefix and of a credential's name, and the identity providers. A user and a database of the most bytes are among the first alone.
///
/// Expected behavior:
/// - each setting that the program reads is among the first;
/// - a start takes each of the first, and the schema too;
/// - a start refuses each of the others, by its setting, and the schema refuses it too.
#[test]
fn the_schema_and_a_start_agree_of_what_each_setting_takes() {
    let providers = "access.identity_providers";
    let credentials = "access.credentials";
    let mut taken = files(TAKEN);
    taken.push(trusted(8));
    taken.extend(changed(credentials, CREDENTIAL, CREDENTIAL_TAKEN));
    taken.extend(changed(providers, PROVIDER, PROVIDER_TAKEN));
    let mut refused = files(REFUSED);
    refused.push(trusted(9));
    refused.extend(changed(credentials, CREDENTIAL, CREDENTIAL_REFUSED));
    refused.extend(changed(providers, PROVIDER, PROVIDER_REFUSED));

    let asked: BTreeSet<&str> = taken.iter().map(|(setting, _)| setting.as_str()).collect();
    assert_eq!(asked, names().collect());
    for (_, text) in &taken {
        let read = settings(Some(text), &[], &[]);
        assert!(read.is_ok(), "{text}: {read:?}");
        assert!(passes(text), "the schema refuses {text}");
    }
    for (setting, text) in &refused {
        let refusals = named(settings(Some(text), &[], &[]));
        assert!(
            refusals.iter().any(|(named, _)| named == setting),
            "{text}: {refusals:?}"
        );
        assert!(!passes(text), "the schema takes {text}");
    }
}

/// What the schema cannot say, a start says: a file that passes the schema may be refused.
///
/// Scenario: a start and the schema are asked of six files: the Temporal runner with no address; a setting of a `postgres` store, for a store in SQLite; a file of certificates that is not there; a server in production that believes no one; two credentials of one name; and an address with its scheme's own port.
///
/// Expected behavior:
/// - the schema takes each;
/// - a start refuses each, by the setting that is wrong.
#[test]
fn what_the_schema_cannot_say_a_start_says() {
    let twice = format!("access.credentials = [{CREDENTIAL}, {CREDENTIAL}]");
    let missing = format!("{POSTGRES}store.ca = \"missing.pem\"");
    for (text, setting) in [
        (ADDRESS, "runner.kind"),
        ("store.pool = 8", "store.pool"),
        (missing.as_str(), "store.ca"),
        (
            "mode = \"production\"\nstore.kind = \"sqlite\"\nstore.data = \"a.db\"",
            "mode",
        ),
        (twice.as_str(), "access.credentials"),
        (
            r#"address = "https://kinegraph.example.com:443""#,
            "address",
        ),
    ] {
        let refusals = named(settings(Some(text), &[], &[]));

        assert!(passes(text), "the schema refuses {text}");
        assert!(
            refusals.iter().any(|(named, _)| named == setting),
            "{text}: {refusals:?}"
        );
    }
}
