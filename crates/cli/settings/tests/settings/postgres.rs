// SPDX-License-Identifier: Apache-2.0
//! The store that `migrate` moves, of any kind that settings §2 names: what each setting of a `postgres` store takes, what is read of one, and what is refused of it (settings §4, rules 2, 3 and 8). No database is reached.

use std::fs::Permissions;
use std::num::NonZeroUsize;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::time::Duration;

use kinegraph_settings::{AnyStore, Encryption, Layer, NotRead, Postgres, Store};

use crate::given::{
    CREDENTIAL, SQLITE, folder, in_development, named, refused, settings, store_in, written,
};
use crate::layers::cell;

/// The database of these tests' stores, which nothing reaches, as `store.url` names it.
const URL: &str = "postgresql://kinegraph@db.example.com:5432/flows";

/// The variables of a `postgres` store in that database.
const POSTGRES: [(&str, &str); 2] = [
    ("KINEGRAPH_STORE_KIND", "postgres"),
    ("KINEGRAPH_STORE_URL", URL),
];

/// What `store.url` takes, as a refusal says it.
const TAKES: &str = "`postgresql://<user>@<host>:<port>/<database>`, with no password, no `%` and no query but `sslmode=disable`";

/// Returns the store that `migrate` moves, given the file that `text` holds, where it holds one, and `variables`, in the tests' folder.
fn read(text: Option<&str>, variables: &[(&str, &str)]) -> Result<AnyStore, NotRead> {
    store_in(&|| Some(folder()), text, &[], variables)
}

/// Returns the `postgres` store that `read` gives.
///
/// # Panics
///
/// Where the settings are not read, or the store is of another kind.
fn postgres(read: Result<AnyStore, NotRead>) -> Postgres {
    match read {
        Ok(AnyStore::Postgres(postgres)) => postgres,
        Ok(AnyStore::Served(store)) => panic!("the store is not in Postgres: {store:?}"),
        Err(not_read) => panic!("the settings are not read: {not_read:?}"),
    }
}

/// Returns the store in the database of [`URL`], with every other setting at its default.
fn defaulted() -> Postgres {
    Postgres {
        user: "kinegraph".to_owned(),
        host: "db.example.com".to_owned(),
        port: 5432,
        database: "flows".to_owned(),
        encryption: Encryption::Verified { ca: None },
        password_file: None,
        schema: "kinegraph".to_owned(),
        pool: NonZeroUsize::new(8).unwrap(),
        timeout: Duration::from_secs(10),
    }
}

/// Returns the refusal of `name`, given by the variable `variable`, which takes `takes`.
fn by_variable(name: &str, variable: &str, takes: &str) -> (String, Layer, String) {
    let change = format!("Set `{variable}` to {takes}, or unset it.");
    (name.to_owned(), Layer::Variable, change)
}

/// A `postgres` store that is given its database alone has the page's default for each other setting, no password, and its database verified against the system's certificates; a query of `sslmode=disable` turns the verification off.
///
/// Scenario: `migrate` is given `postgres` and a `store.url` by their variables; then the same address with `?sslmode=disable`.
///
/// Expected behavior:
/// - the defaults of the page's table are `kinegraph`, `8` and `10`;
/// - the first store is in that database, with them, verified with no file of certificates, and with no file of a password;
/// - the second is the same, and is not verified.
#[test]
fn a_postgres_store_given_its_database_alone_has_the_page_s_defaults() {
    let plain = format!("{URL}?sslmode=disable");

    let verified = postgres(read(None, &POSTGRES));
    let disabled = postgres(read(
        None,
        &[POSTGRES[0], ("KINEGRAPH_STORE_URL", plain.as_str())],
    ));

    assert_eq!(cell("store.schema", 3), "kinegraph");
    assert_eq!(cell("store.pool", 3), "8");
    assert_eq!(cell("store.timeout", 3), "10");
    assert_eq!(verified, defaulted());
    assert_eq!(
        disabled,
        Postgres {
            encryption: Encryption::Disabled,
            ..defaulted()
        }
    );
}

/// Each setting of a `postgres` store is read from the last layer that gives it, the file's two paths from the folder that the program was started in, in production as in development.
///
/// Scenario: a file in production that lists a credential writes the seven settings of a `postgres` store, its `ca` and its `password_file` relative and there; it is read alone; then with each setting but `store.kind` given another value by its variable.
///
/// Expected behavior:
/// - the first store holds what the file writes, each path whole from the tests' folder;
/// - the second holds what the variables say, and nothing of the file's.
#[test]
fn each_setting_of_a_postgres_store_is_read_from_its_last_layer() {
    let [ca, password, other_ca, other_password] =
        [(); 4].map(|()| written(b"a file that the settings name"));
    let text = format!(
        "mode = \"production\"\n[store]\nkind = \"postgres\"\nurl = \"{URL}\"\nca = \"{ca}\"\npassword_file = \"{password}\"\nschema = \"flows of north\"\npool = 64\ntimeout = 300\n{CREDENTIAL}"
    );
    let variables = [
        (
            "KINEGRAPH_STORE_URL",
            "postgresql://north@[::1]:6432/north-flows",
        ),
        ("KINEGRAPH_STORE_CA", other_ca.as_str()),
        ("KINEGRAPH_STORE_PASSWORD_FILE", other_password.as_str()),
        ("KINEGRAPH_STORE_SCHEMA", "north"),
        ("KINEGRAPH_STORE_POOL", "1"),
        ("KINEGRAPH_STORE_TIMEOUT", "1"),
    ];

    let file = postgres(read(Some(&text), &[]));
    let over = postgres(read(Some(&text), &variables));

    assert_eq!(
        file,
        Postgres {
            encryption: Encryption::Verified {
                ca: Some(folder().join(ca))
            },
            password_file: Some(folder().join(password)),
            schema: "flows of north".to_owned(),
            pool: NonZeroUsize::new(64).unwrap(),
            timeout: Duration::from_secs(300),
            ..defaulted()
        }
    );
    assert_eq!(
        over,
        Postgres {
            user: "north".to_owned(),
            host: "::1".to_owned(),
            port: 6432,
            database: "north-flows".to_owned(),
            encryption: Encryption::Verified {
                ca: Some(folder().join(other_ca))
            },
            password_file: Some(folder().join(other_password)),
            schema: "north".to_owned(),
            pool: NonZeroUsize::MIN,
            timeout: Duration::from_secs(1),
        }
    );
}

/// `store.url` is an address of the page's form and no other, and its refusal repeats nothing of it, so that no password that it was given is said (settings §2).
///
/// Scenario: `store.url` is given, by its variable, each of five addresses of that form: a host's name, an IPv4 address, an IPv6 address in brackets, names of a user and of a database with characters that part no URL, and the query `sslmode=disable`; then each of the addresses below that are not: another scheme, a password, an empty one, no user, no host, no port, a port of 0, of 65536 and with a leading zero, no database, an empty one, a `%` in the user, in the host's name, in an IPv6 address and in the database, a second path, a fragment, white space, another `sslmode`, a second query, an empty query, and a host that is no name.
///
/// Expected behavior:
/// - each of the first is the database that it names: its user, its host with no brackets, its port and its name;
/// - each of the others is refused once, as `store.url` from the variable, with the one change that says the form.
#[test]
fn a_postgres_store_s_address_is_of_the_page_s_form() {
    let named = [
        (URL, ("kinegraph", "db.example.com", 5432, "flows")),
        ("postgresql://k@127.0.0.1:1/f", ("k", "127.0.0.1", 1, "f")),
        ("postgresql://k@[::1]:65535/f", ("k", "::1", 65535, "f")),
        (
            "postgresql://k.o'n+é@db:5432/a_b-c=1&d",
            ("k.o'n+é", "db", 5432, "a_b-c=1&d"),
        ),
        (
            "postgresql://k@db:5432/f?sslmode=disable",
            ("k", "db", 5432, "f"),
        ),
    ];
    let not_taken = [
        "postgres://k@db:5432/f",
        "k@db:5432/f",
        "postgresql://k:hunter2@db:5432/f",
        "postgresql://k:@db:5432/f",
        "postgresql://db:5432/f",
        "postgresql://@db:5432/f",
        "postgresql://k@:5432/f",
        "postgresql://k@db/f",
        "postgresql://k@db:/f",
        "postgresql://k@db:0/f",
        "postgresql://k@db:65536/f",
        "postgresql://k@db:05432/f",
        "postgresql://k@db:5432",
        "postgresql://k@db:5432/",
        "postgresql://k%40x@db:5432/f",
        "postgresql://k@d%62:5432/f",
        "postgresql://k@[fe80::1%en0]:5432/f",
        "postgresql://k@db:5432/f%20s",
        "postgresql://k@db:5432/f/g",
        "postgresql://k@db:5432/f#g",
        "postgresql://k@db:5432/f g",
        "postgresql://k@db:5432/f?sslmode=require",
        "postgresql://k@db:5432/f?sslmode=disable&connect_timeout=1",
        "postgresql://k@db:5432/f?",
        "postgresql://k@d_b:5432/f",
        "",
    ];
    let given = |url: &str| read(None, &[POSTGRES[0], ("KINEGRAPH_STORE_URL", url)]);

    for (url, (user, host, port, database)) in named {
        let store = postgres(given(url));

        assert_eq!(
            (
                store.user.as_str(),
                store.host.as_str(),
                store.port,
                store.database.as_str()
            ),
            (user, host, port, database),
            "{url}"
        );
    }
    for url in not_taken {
        assert_eq!(
            refused(given(url)),
            [by_variable("store.url", "KINEGRAPH_STORE_URL", TAKES)],
            "{url}"
        );
    }
}

/// `store.schema` is a text of 1 to 63 bytes with no U+0000, `store.pool` an integer from 1 to 64 and `store.timeout` one from 1 to 300, each in a file as TOML writes it and in a variable in plain digits.
///
/// Scenario: a `postgres` store is given, by its variables, a schema of 63 bytes, 1 and 64 connections, and 1 and 300 seconds; then each value past a bound: a schema of no byte, of 64 bytes and of 32 characters of two bytes each, 0, 65 and `+8` and `08` connections, and 0 and 301 seconds; then, by a file, a schema that holds U+0000, a `pool` of `"8"`, and a `timeout` of `-1`.
///
/// Expected behavior:
/// - each of the first is read as it is;
/// - each of the others is refused once, by its name and its layer, with the change that says what the setting takes.
#[test]
fn a_postgres_store_s_schema_pool_and_timeout_are_bounded() {
    let schema = "a text of 1 to 63 bytes in UTF-8, with no U+0000";
    let pool = "an integer from 1 to 64";
    let timeout = "an integer from 1 to 300";
    let given =
        |variable: &str, value: &str| read(None, &[POSTGRES[0], POSTGRES[1], (variable, value)]);
    let longest = "s".repeat(63);

    assert_eq!(
        postgres(given("KINEGRAPH_STORE_SCHEMA", &longest)).schema,
        longest
    );
    for count in [1, 64] {
        let store = postgres(given("KINEGRAPH_STORE_POOL", &count.to_string()));
        assert_eq!(store.pool.get(), count);
    }
    for seconds in [1, 300] {
        let store = postgres(given("KINEGRAPH_STORE_TIMEOUT", &seconds.to_string()));
        assert_eq!(store.timeout, Duration::from_secs(seconds));
    }

    for (name, variable, takes, values) in [
        (
            "store.schema",
            "KINEGRAPH_STORE_SCHEMA",
            schema,
            vec![String::new(), "s".repeat(64), "é".repeat(32)],
        ),
        (
            "store.pool",
            "KINEGRAPH_STORE_POOL",
            pool,
            ["0", "65", "+8", "08", ""].map(str::to_owned).to_vec(),
        ),
        (
            "store.timeout",
            "KINEGRAPH_STORE_TIMEOUT",
            timeout,
            ["0", "301"].map(str::to_owned).to_vec(),
        ),
    ] {
        for value in values {
            assert_eq!(
                refused(given(variable, &value)),
                [by_variable(name, variable, takes)],
                "{name}: {value:?}"
            );
        }
    }
    for (name, line, takes) in [
        ("store.schema", r#"schema = "a\u0000b""#, schema),
        ("store.pool", r#"pool = "8""#, pool),
        ("store.timeout", "timeout = -1", timeout),
    ] {
        let file = read(Some(&format!("[store]\n{line}")), &POSTGRES);
        let change = format!("Write `{name}` in the file as {takes}.");
        assert_eq!(
            refused(file),
            [(name.to_owned(), Layer::File, change)],
            "{line}"
        );
    }
}

/// A `postgres` store with no `store.url` is refused, and so is one in production whose `store.url` turns the verification of its database off, each as the given setting that makes the rule apply (settings §4.2, §4.3).
///
/// Scenario: `postgres` is given by its variable alone, and then by a file in production that lists a credential; then a store whose `store.url` says `sslmode=disable` is given by its variables to a start in production, whose mode is given by the option, and to one whose `mode` is no mode.
///
/// Expected behavior:
/// - the first two are refused once, as `store.kind`, from the layer that gave it, with the change that gives `store.url`;
/// - the third is refused once, as `store.url` from the variable, with the change that leaves `sslmode=disable` out;
/// - the last is refused as `mode` alone: the rule is not judged over a mode that was not read.
#[test]
fn a_postgres_store_has_its_database_verified_in_production() {
    let unsaid = "Give `store.url`, the database of a `postgres` store: it has no default.";
    let unverified = "Leave `sslmode=disable` out of `store.url`, or run in `development`: in production the database's certificate and its name are verified.";
    let plain = format!("{URL}?sslmode=disable");
    let disabled = [POSTGRES[0], ("KINEGRAPH_STORE_URL", plain.as_str())];
    let kind = format!("mode = \"production\"\n[store]\nkind = \"postgres\"\n{CREDENTIAL}");
    let in_mode = |mode: &str| {
        store_in(
            &|| Some(folder()),
            Some(CREDENTIAL),
            &[("--mode", mode)],
            &disabled,
        )
    };

    let by_variable = read(None, &POSTGRES[..1]);
    let by_file = read(Some(&kind), &[]);
    let production = in_mode("production");
    let no_mode = in_mode("staging");

    assert_eq!(
        refused(by_variable),
        [("store.kind".to_owned(), Layer::Variable, unsaid.to_owned())]
    );
    assert_eq!(
        refused(by_file),
        [("store.kind".to_owned(), Layer::File, unsaid.to_owned())]
    );
    assert_eq!(
        refused(production),
        [(
            "store.url".to_owned(),
            Layer::Variable,
            unverified.to_owned()
        )]
    );
    assert_eq!(named(no_mode), [("mode".to_owned(), Layer::Option)]);
}

/// A setting of a store that is given for a kind that `store.kind` does not say is refused, each once, by its own name and layer, and judged for nothing else (settings §4.3).
///
/// Scenario: `migrate` is given a file with the six settings of a `postgres` store, its `ca` and its `password_file` naming files that are not there, and no `store.kind`, so that the store is in `sqlite`; then with `memory` by the variable of `store.kind`; then in production, with a credential and no `store.kind`; then `postgres` with a `store.data` that names a folder.
///
/// Expected behavior:
/// - the first and the second are refused six times, in the order of settings §2, each as its setting from the file, with the change that removes it and names the kind that the store is in;
/// - the third is refused once, as `mode`, since no kind is said;
/// - the fourth once, as `store.data`, with the change that removes it, and its path is not read.
#[test]
fn a_setting_given_for_a_store_of_another_kind_is_refused() {
    let store = format!(
        "[store]\nurl = \"{URL}\"\nca = \"missing.pem\"\npassword_file = \"missing\"\nschema = \"flows\"\npool = 2\ntimeout = 20\n"
    );
    let removed = |kept: &str| {
        ["url", "ca", "password_file", "schema", "pool", "timeout"].map(|key| {
            let name = format!("store.{key}");
            let change = format!(
                "Remove `{name}`, or set `store.kind` to `postgres`: `{name}` is of a `postgres` store, and this one is in `{kept}`."
            );
            (name, Layer::File, change)
        })
    };
    let a_folder = folder();

    let sqlite = read(Some(&store), &[]);
    let memory = read(Some(&store), &[("KINEGRAPH_STORE_KIND", "memory")]);
    let unsaid = store_in(
        &|| Some(folder()),
        Some(&format!("{store}{CREDENTIAL}")),
        &[("--mode", "production")],
        &[],
    );
    let filed = read(
        None,
        &[
            POSTGRES[0],
            POSTGRES[1],
            ("KINEGRAPH_STORE_DATA", a_folder.to_str().unwrap()),
        ],
    );

    assert_eq!(refused(sqlite), removed("sqlite"));
    assert_eq!(refused(memory), removed("memory"));
    assert_eq!(named(unsaid), [("mode".to_owned(), Layer::Option)]);
    assert_eq!(
        refused(filed),
        [(
            "store.data".to_owned(),
            Layer::Variable,
            "Remove `store.data`, or keep the store in `sqlite`: `store.data` is the file of a `sqlite` store, and this one is in `postgres`.".to_owned()
        )]
    );
}

/// A `store.ca` or a `store.password_file` that the server cannot read is refused, saying why and not repeating its path, whatever `store.url` says of the verification; what either holds is not judged (settings §4.8).
///
/// Scenario: a `postgres` store is given both, by their variables: two files that are not there; a folder and a file that no one may read, which is let be read again once it has been tried; two relative paths where the folder that the program was started in is gone; a `ca` that is not there beside `sslmode=disable`; then a `ca` that holds no certificate and an empty file of a password; and that `ca` beside `sslmode=disable`.
///
/// Expected behavior:
/// - each of the first four is refused for each file that it gives, in the order of settings §2, with the change that names a file and says why;
/// - the fifth is read, with both files;
/// - the last is read, and is not verified.
#[test]
fn a_file_of_a_postgres_store_that_cannot_be_read_is_refused() {
    let closed = folder().join(written(b"a password"));
    std::fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let said = std::fs::File::open(&closed).unwrap_err().to_string();
    let no_certificate = folder().join(written(b"no certificate"));
    let empty = folder().join(written(b""));
    let missing = [folder().join("missing.pem"), folder().join("missing")];
    let text = |path: &PathBuf| path.to_str().unwrap().to_owned();
    let disabled = format!("{URL}?sslmode=disable");
    let given = |url: &str, ca: &str, password: Option<&str>, here: Option<PathBuf>| {
        let mut variables = vec![
            POSTGRES[0],
            ("KINEGRAPH_STORE_URL", url),
            ("KINEGRAPH_STORE_CA", ca),
        ];
        variables.extend(password.map(|path| ("KINEGRAPH_STORE_PASSWORD_FILE", path)));
        store_in(&|| here.clone(), None, &[], &variables)
    };
    let here = Some(folder());

    let not_there = given(
        URL,
        &text(&missing[0]),
        Some(&text(&missing[1])),
        here.clone(),
    );
    let unread = given(URL, &text(&folder()), Some(&text(&closed)), here.clone());
    std::fs::set_permissions(&closed, Permissions::from_mode(0o600)).unwrap();
    let gone = given(URL, "ca.pem", Some("password"), None);
    let beside = given(&disabled, &text(&missing[0]), None, here.clone());
    let read = given(
        URL,
        &text(&no_certificate),
        Some(&text(&empty)),
        here.clone(),
    );
    let read_disabled = given(&disabled, &text(&no_certificate), None, here);

    let refusal = |name: &str, change: String| (name.to_owned(), Layer::Variable, change);
    let named = |name: &str, why: &str| {
        refusal(
            name,
            format!("Name in `{name}` a file that this server can read: {why}."),
        )
    };
    let relative = |name: &str| {
        refusal(
            name,
            format!(
                "Give `{name}` an absolute path, or start the server in a folder that is there: a relative path is read from the folder that the program was started in, which is gone."
            ),
        )
    };
    assert_eq!(
        refused(not_there),
        [
            named("store.ca", "it is not there"),
            named("store.password_file", "it is not there"),
        ]
    );
    assert_eq!(
        refused(unread),
        [
            named("store.ca", "it is a folder"),
            named("store.password_file", &format!("it is not read: {said}")),
        ]
    );
    assert_eq!(
        refused(gone),
        [relative("store.ca"), relative("store.password_file")]
    );
    assert_eq!(refused(beside), [named("store.ca", "it is not there")]);
    assert_eq!(
        postgres(read),
        Postgres {
            encryption: Encryption::Verified {
                ca: Some(no_certificate)
            },
            password_file: Some(empty),
            ..defaulted()
        }
    );
    assert_eq!(postgres(read_disabled).encryption, Encryption::Disabled);
}

/// `migrate` reads a store in memory and one in a file as a server does, refuses a kind that is none of the three, and judges every other setting as a start does (versions §3).
///
/// Scenario: `migrate` is given `memory`; then nothing; then a `sqlite` store in production, with a credential; then a `store.kind` of `mysql`; then a `postgres` store with a `listen` that is no address, and with a file whose key names no setting.
///
/// Expected behavior:
/// - the first three are the stores that a start with the same settings has;
/// - the fourth is refused as `store.kind`, with the change that names the three kinds;
/// - the last is refused twice, as the key from the file and as `listen` from the option.
#[test]
fn migrate_reads_a_store_of_every_kind_and_judges_every_other_setting() {
    let production = [("--mode", "production")];
    let memory = [("KINEGRAPH_STORE_KIND", "memory")];
    let in_production = store_in(&|| Some(folder()), Some(CREDENTIAL), &production, &SQLITE);
    let other = read(None, &[("KINEGRAPH_STORE_KIND", "mysql")]);
    let faults = store_in(
        &|| Some(folder()),
        Some("held = 5"),
        &[("--listen", "5463")],
        &POSTGRES,
    );

    let started = [
        settings(None, &[], &memory),
        settings(None, &[], &[]),
        settings(Some(CREDENTIAL), &production, &SQLITE),
    ]
    .map(|read| AnyStore::Served(read.unwrap().store().clone()));
    assert_eq!(
        [read(None, &memory), read(None, &[]), in_production].map(Result::unwrap),
        started
    );
    assert_eq!(started[0], AnyStore::Served(Store::Memory));
    assert_eq!(
        refused(other),
        [by_variable(
            "store.kind",
            "KINEGRAPH_STORE_KIND",
            "`memory`, `sqlite` or `postgres`"
        )]
    );
    assert_eq!(
        named(faults),
        [
            ("held".to_owned(), Layer::File),
            ("listen".to_owned(), Layer::Option),
        ]
    );
}

/// `dev` refuses a `postgres` store in the words in which `serve` does: its kind as a value that `store.kind` does not take, and each of its settings as a key that names no setting.
///
/// Scenario: a file writes `[store]` with `kind = "postgres"` and each of the six settings of that kind; it is read as `serve` reads it, and as `dev` does; then `postgres` is given by its variable, with a `store.url` by its own, to each.
///
/// Expected behavior:
/// - `dev`'s refusals of the file are `serve`'s: seven, `store.kind` the last;
/// - its refusal of the variables is `serve`'s: `store.kind` alone, since a variable that names no setting of theirs is not read.
#[test]
fn dev_refuses_a_postgres_store_as_serve_does() {
    let text = format!(
        "[store]\nkind = \"postgres\"\nurl = \"{URL}\"\nca = \"ca.pem\"\npassword_file = \"password\"\nschema = \"flows\"\npool = 2\ntimeout = 20\n"
    );

    let file = refused(in_development(Some(&text), &[], &[]));
    let variables = refused(in_development(None, &[], &POSTGRES));

    assert_eq!(file, refused(settings(Some(&text), &[], &[])));
    assert_eq!(file.len(), 7);
    assert_eq!(file[6].0, "store.kind");
    assert_eq!(variables, refused(settings(None, &[], &POSTGRES)));
    assert_eq!(
        variables,
        [by_variable(
            "store.kind",
            "KINEGRAPH_STORE_KIND",
            "`memory` or `sqlite`"
        )]
    );
}
