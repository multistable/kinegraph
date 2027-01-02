// SPDX-License-Identifier: Apache-2.0
//! The settings that a server and `migrate` read, each with its name, its variable and its option (settings §2), and with what the schema of the file states of it. The variable of `runner.kind`, and the five by which a worker is told Temporal too (worker §5), are named once, by `runs`.

use std::net::SocketAddr;
use std::path::PathBuf;

use runs::{
    RUNNER_KIND_VARIABLE, ServerRunner, TEMPORAL_ADDRESS_VARIABLE, TEMPORAL_API_KEY_FILE_VARIABLE,
    TEMPORAL_CA_VARIABLE, TEMPORAL_NAMESPACE_VARIABLE, TEMPORAL_TLS_VARIABLE,
};

use crate::postgres::{Connections, SchemaName, Seconds, Url};
use crate::runner::{HostAndPort, queues_taken};
use crate::store::Kind;
use crate::takes::schema::{Taken, taken};
use crate::{Address, Mode, credentials, identity_providers};

/// One setting: its name, where beside the file it may be given, and what the schema of the file states of it.
#[derive(Debug)]
pub(crate) struct Setting {
    /// Its name: its key in the file, after its tables' keys and a dot.
    pub(crate) name: &'static str,
    /// Its variable, where it has one. A list and a table have none: they are written in the file alone.
    pub(crate) variable: Option<&'static str>,
    /// Its option, where it has one.
    pub(crate) option: Option<&'static str>,
    /// What it says, as a sentence.
    pub(crate) says: &'static str,
    /// What the file may write for it, as the schema of the file states it: what the type that its value is read into takes, by [`taken`], or what its own reader gives.
    pub(crate) takes: fn() -> Taken,
}

/// `mode`: how the server runs.
pub(crate) const MODE: Setting = Setting {
    name: "mode",
    variable: Some("KINEGRAPH_MODE"),
    option: Some("--mode"),
    says: "How the server runs: in `development` on this machine alone, as the development identity, and in `production` believing the credentials that its settings name, and no other.",
    takes: taken::<Mode>,
};

/// `listen`: where the server listens.
pub(crate) const LISTEN: Setting = Setting {
    name: "listen",
    variable: Some("KINEGRAPH_LISTEN"),
    option: Some("--listen"),
    says: "Where the server listens.",
    takes: taken::<SocketAddr>,
};

/// `address`: the server's own address.
pub(crate) const ADDRESS: Setting = Setting {
    name: "address",
    variable: Some("KINEGRAPH_ADDRESS"),
    option: None,
    says: "The server's own address, where a person's browser reaches it.",
    takes: taken::<Address>,
};

/// `store.kind`: where the store is kept.
pub(crate) const STORE_KIND: Setting = Setting {
    name: "store.kind",
    variable: Some("KINEGRAPH_STORE_KIND"),
    option: None,
    says: "Where the store is kept: in memory, in the SQLite file that `store.data` names, or in the Postgres database that `store.url` names.",
    takes: taken::<Kind>,
};

/// `store.data`: the file of a `sqlite` store.
pub(crate) const STORE_DATA: Setting = Setting {
    name: "store.data",
    variable: Some("KINEGRAPH_STORE_DATA"),
    option: None,
    says: "The file of a `sqlite` store.",
    takes: taken::<PathBuf>,
};

/// `store.url`: the database of a `postgres` store.
pub(crate) const STORE_URL: Setting = Setting {
    name: "store.url",
    variable: Some("KINEGRAPH_STORE_URL"),
    option: None,
    says: "The database of a `postgres` store.",
    takes: taken::<Url>,
};

/// `store.ca`: the certificates against which the database's is verified.
pub(crate) const STORE_CA: Setting = Setting {
    name: "store.ca",
    variable: Some("KINEGRAPH_STORE_CA"),
    option: None,
    says: "A file of certificates, in PEM, against which the database's certificate is verified, in place of the system's own.",
    takes: taken::<PathBuf>,
};

/// `store.password_file`: the file that holds the password of the database's user, read each time that a connection is made (settings §1).
pub(crate) const STORE_PASSWORD_FILE: Setting = Setting {
    name: "store.password_file",
    variable: Some("KINEGRAPH_STORE_PASSWORD_FILE"),
    option: None,
    says: "The file that holds the password of the user that `store.url` names.",
    takes: taken::<PathBuf>,
};

/// `store.schema`: the schema of the database in which the store's tables are.
pub(crate) const STORE_SCHEMA: Setting = Setting {
    name: "store.schema",
    variable: Some("KINEGRAPH_STORE_SCHEMA"),
    option: None,
    says: "The schema of the database in which the store's tables are.",
    takes: taken::<SchemaName>,
};

/// `store.pool`: how many connections to the database are held.
pub(crate) const STORE_POOL: Setting = Setting {
    name: "store.pool",
    variable: Some("KINEGRAPH_STORE_POOL"),
    option: None,
    says: "How many connections to the database the server holds.",
    takes: taken::<Connections>,
};

/// `store.timeout`: the most seconds that one call to the database may take, its wait for a connection among them.
pub(crate) const STORE_TIMEOUT: Setting = Setting {
    name: "store.timeout",
    variable: Some("KINEGRAPH_STORE_TIMEOUT"),
    option: None,
    says: "The most seconds that one call to the database may take.",
    takes: taken::<Seconds>,
};

/// `runner.kind`: which runner serves the server's runs.
pub(crate) const RUNNER_KIND: Setting = Setting {
    name: "runner.kind",
    variable: Some(RUNNER_KIND_VARIABLE),
    option: None,
    says: "Which runner carries the server's runs.",
    takes: taken::<ServerRunner>,
};

/// `runner.temporal.address`: where Temporal is reached.
pub(crate) const RUNNER_ADDRESS: Setting = Setting {
    name: "runner.temporal.address",
    variable: Some(TEMPORAL_ADDRESS_VARIABLE),
    option: None,
    says: "Where Temporal is reached.",
    takes: taken::<HostAndPort>,
};

/// `runner.temporal.namespace`: the Temporal namespace that the server works in.
pub(crate) const RUNNER_NAMESPACE: Setting = Setting {
    name: "runner.temporal.namespace",
    variable: Some(TEMPORAL_NAMESPACE_VARIABLE),
    option: None,
    says: "The Temporal namespace that the server works in.",
    takes: taken::<String>,
};

/// `runner.temporal.tls`: whether the server speaks TLS to Temporal.
pub(crate) const RUNNER_TLS: Setting = Setting {
    name: "runner.temporal.tls",
    variable: Some(TEMPORAL_TLS_VARIABLE),
    option: None,
    says: "Whether the server speaks TLS to Temporal, and verifies its certificate and its name.",
    takes: taken::<bool>,
};

/// `runner.temporal.ca`: the certificates against which Temporal's is verified.
pub(crate) const RUNNER_CA: Setting = Setting {
    name: "runner.temporal.ca",
    variable: Some(TEMPORAL_CA_VARIABLE),
    option: None,
    says: "A file of certificates, in PEM, against which Temporal's certificate is verified, in place of the system's own.",
    takes: taken::<PathBuf>,
};

/// `runner.temporal.api_key_file`: the file that holds the API key that proves the server to Temporal, read at each try to connect to Temporal (settings §1).
pub(crate) const RUNNER_API_KEY_FILE: Setting = Setting {
    name: "runner.temporal.api_key_file",
    variable: Some(TEMPORAL_API_KEY_FILE_VARIABLE),
    option: None,
    says: "The file that holds the API key that proves the server to Temporal.",
    takes: taken::<PathBuf>,
};

/// `runner.temporal.queue`: the server's queue.
pub(crate) const RUNNER_QUEUE: Setting = Setting {
    name: "runner.temporal.queue",
    variable: Some("KINEGRAPH_RUNNER_TEMPORAL_QUEUE"),
    option: None,
    says: "The server's queue.",
    takes: taken::<String>,
};

/// `runner.temporal.queues`: the queue of each namespace's jobs.
pub(crate) const RUNNER_QUEUES: Setting = Setting {
    name: "runner.temporal.queues",
    variable: None,
    option: None,
    says: "The queue of each namespace's jobs. A namespace that it leaves out has the queue of its own name.",
    takes: queues_taken,
};

/// `access.identity_providers`: the identity providers that the server trusts.
pub(crate) const IDENTITY_PROVIDERS: Setting = Setting {
    name: "access.identity_providers",
    variable: None,
    option: None,
    says: "The identity providers that the server trusts.",
    takes: identity_providers::taken,
};

/// `access.credentials`: the listed credentials.
pub(crate) const CREDENTIALS: Setting = Setting {
    name: "access.credentials",
    variable: None,
    option: None,
    says: "The listed credentials that the server believes.",
    takes: credentials::taken,
};

/// Every setting that a leaf reads, in the order of settings §2.
pub(crate) const SETTINGS: [&Setting; 21] = [
    &MODE,
    &LISTEN,
    &ADDRESS,
    &STORE_KIND,
    &STORE_DATA,
    &STORE_URL,
    &STORE_CA,
    &STORE_PASSWORD_FILE,
    &STORE_SCHEMA,
    &STORE_POOL,
    &STORE_TIMEOUT,
    &RUNNER_KIND,
    &RUNNER_ADDRESS,
    &RUNNER_NAMESPACE,
    &RUNNER_TLS,
    &RUNNER_CA,
    &RUNNER_API_KEY_FILE,
    &RUNNER_QUEUE,
    &RUNNER_QUEUES,
    &IDENTITY_PROVIDERS,
    &CREDENTIALS,
];

/// Returns the option of each setting that a leaf takes as an option, in the order of settings §2: those that an invocation may give it, beside `--config`.
///
/// # Examples
///
/// ```
/// let options: Vec<&str> = kinegraph_settings::options().collect();
/// assert_eq!(options, ["--mode", "--listen"]);
/// ```
pub fn options() -> impl Iterator<Item = &'static str> {
    SETTINGS.iter().filter_map(|setting| setting.option)
}

/// Returns the name of each setting that a leaf reads, as a file writes it, in the order of settings §2: the settings whose names `describe` answers (command line §7).
///
/// # Examples
///
/// ```
/// let names: Vec<&str> = kinegraph_settings::names().collect();
/// assert_eq!(
///     names,
///     [
///         "mode",
///         "listen",
///         "address",
///         "store.kind",
///         "store.data",
///         "store.url",
///         "store.ca",
///         "store.password_file",
///         "store.schema",
///         "store.pool",
///         "store.timeout",
///         "runner.kind",
///         "runner.temporal.address",
///         "runner.temporal.namespace",
///         "runner.temporal.tls",
///         "runner.temporal.ca",
///         "runner.temporal.api_key_file",
///         "runner.temporal.queue",
///         "runner.temporal.queues",
///         "access.identity_providers",
///         "access.credentials",
///     ]
/// );
/// ```
pub fn names() -> impl Iterator<Item = &'static str> {
    SETTINGS.iter().map(|setting| setting.name)
}

#[cfg(test)]
#[path = "../../../formats/access/tests/access/tables.rs"]
mod tables;

#[cfg(test)]
mod tests {
    use super::tables::{quoted, table};
    use super::{SETTINGS, Setting};

    /// The page that states the settings, as the repository holds it.
    const PAGE: &str = include_str!("../../../../docs/spec/settings.md");

    /// Each setting that is read has the name, the variable and the option that the page's table gives it.
    ///
    /// Scenario: the table of settings §2 is read, and the row of each setting of the table here is looked up by its name.
    ///
    /// Expected behavior:
    /// - each has the page's variable and option, or none where the page's cell names none.
    #[test]
    fn each_setting_is_named_as_the_page_names_it() {
        let rows = table(PAGE, "| Setting | Takes |").unwrap();
        let paged = |name: &str| {
            let row = rows
                .iter()
                .find(|row| quoted(&row[1]).first().map(String::as_str) == Some(name))
                .unwrap();
            let named = |cell: &String| quoted(cell).into_iter().next();
            (named(&row[5]), named(&row[6]))
        };

        for setting in SETTINGS {
            let Setting {
                name,
                variable,
                option,
                says: _,
                takes: _,
            } = setting;
            let held = (variable.map(str::to_owned), option.map(str::to_owned));
            assert_eq!(held, paged(name), "{name}");
        }
    }
}
