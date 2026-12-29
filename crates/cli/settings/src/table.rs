// SPDX-License-Identifier: Apache-2.0
//! The settings that a start reads, each with its name, its variable and its option (settings §2). The variable of `runner.kind`, and the five by which a worker is told Temporal too (worker §5), are named once, by `runs`.

use runs::{
    RUNNER_KIND_VARIABLE, TEMPORAL_ADDRESS_VARIABLE, TEMPORAL_API_KEY_FILE_VARIABLE,
    TEMPORAL_CA_VARIABLE, TEMPORAL_NAMESPACE_VARIABLE, TEMPORAL_TLS_VARIABLE,
};

/// One setting: its name, and where beside the file it may be given.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Setting {
    /// Its name: its key in the file, after its tables' keys and a dot.
    pub(crate) name: &'static str,
    /// Its variable, where it has one. A list and a table have none: they are written in the file alone.
    pub(crate) variable: Option<&'static str>,
    /// Its option, where it has one.
    pub(crate) option: Option<&'static str>,
}

/// `mode`: how the server runs.
pub(crate) const MODE: Setting = Setting {
    name: "mode",
    variable: Some("KINEGRAPH_MODE"),
    option: Some("--mode"),
};

/// `listen`: where the server listens.
pub(crate) const LISTEN: Setting = Setting {
    name: "listen",
    variable: Some("KINEGRAPH_LISTEN"),
    option: Some("--listen"),
};

/// `address`: the server's own address.
pub(crate) const ADDRESS: Setting = Setting {
    name: "address",
    variable: Some("KINEGRAPH_ADDRESS"),
    option: None,
};

/// `store.kind`: where the store is kept.
pub(crate) const STORE_KIND: Setting = Setting {
    name: "store.kind",
    variable: Some("KINEGRAPH_STORE_KIND"),
    option: None,
};

/// `store.data`: the file of a `sqlite` store.
pub(crate) const STORE_DATA: Setting = Setting {
    name: "store.data",
    variable: Some("KINEGRAPH_STORE_DATA"),
    option: None,
};

/// `runner.kind`: which runner serves the server's runs.
pub(crate) const RUNNER_KIND: Setting = Setting {
    name: "runner.kind",
    variable: Some(RUNNER_KIND_VARIABLE),
    option: None,
};

/// `runner.temporal.address`: where Temporal is reached.
pub(crate) const RUNNER_ADDRESS: Setting = Setting {
    name: "runner.temporal.address",
    variable: Some(TEMPORAL_ADDRESS_VARIABLE),
    option: None,
};

/// `runner.temporal.namespace`: the Temporal namespace that the server works in.
pub(crate) const RUNNER_NAMESPACE: Setting = Setting {
    name: "runner.temporal.namespace",
    variable: Some(TEMPORAL_NAMESPACE_VARIABLE),
    option: None,
};

/// `runner.temporal.tls`: whether the server speaks TLS to Temporal.
pub(crate) const RUNNER_TLS: Setting = Setting {
    name: "runner.temporal.tls",
    variable: Some(TEMPORAL_TLS_VARIABLE),
    option: None,
};

/// `runner.temporal.ca`: the certificates against which Temporal's is verified.
pub(crate) const RUNNER_CA: Setting = Setting {
    name: "runner.temporal.ca",
    variable: Some(TEMPORAL_CA_VARIABLE),
    option: None,
};

/// `runner.temporal.api_key_file`: the file that holds the API key that proves the server to Temporal, read at each try to connect to Temporal (settings §1).
pub(crate) const RUNNER_API_KEY_FILE: Setting = Setting {
    name: "runner.temporal.api_key_file",
    variable: Some(TEMPORAL_API_KEY_FILE_VARIABLE),
    option: None,
};

/// `runner.temporal.queue`: the server's queue.
pub(crate) const RUNNER_QUEUE: Setting = Setting {
    name: "runner.temporal.queue",
    variable: Some("KINEGRAPH_RUNNER_TEMPORAL_QUEUE"),
    option: None,
};

/// `runner.temporal.queues`: the queue of each namespace's jobs.
pub(crate) const RUNNER_QUEUES: Setting = Setting {
    name: "runner.temporal.queues",
    variable: None,
    option: None,
};

/// `access.credentials`: the listed credentials.
pub(crate) const CREDENTIALS: Setting = Setting {
    name: "access.credentials",
    variable: None,
    option: None,
};

/// Every setting that a start reads, in the order of settings §2.
pub(crate) const SETTINGS: [&Setting; 14] = [
    &MODE,
    &LISTEN,
    &ADDRESS,
    &STORE_KIND,
    &STORE_DATA,
    &RUNNER_KIND,
    &RUNNER_ADDRESS,
    &RUNNER_NAMESPACE,
    &RUNNER_TLS,
    &RUNNER_CA,
    &RUNNER_API_KEY_FILE,
    &RUNNER_QUEUE,
    &RUNNER_QUEUES,
    &CREDENTIALS,
];

/// Returns the option of each setting that a start takes as an option, in the order of settings §2: those that an invocation may give it, beside `--config`.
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

/// Returns the name of each setting that a start reads, as a file writes it, in the order of settings §2: the settings whose names `describe` answers (command line §7).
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
///         "runner.kind",
///         "runner.temporal.address",
///         "runner.temporal.namespace",
///         "runner.temporal.tls",
///         "runner.temporal.ca",
///         "runner.temporal.api_key_file",
///         "runner.temporal.queue",
///         "runner.temporal.queues",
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
            } = setting;
            let held = (variable.map(str::to_owned), option.map(str::to_owned));
            assert_eq!(held, paged(name), "{name}");
        }
    }
}
