// SPDX-License-Identifier: Apache-2.0
//! The runner that serves the server's runs, as `runner.kind` and the settings under `runner.temporal` say (settings §2), and what a start refuses of them (settings §4): the `temporal` runner with no address, a setting under `runner.temporal` given where the runner is `local`, and a `ca` or an `api_key_file` where `tls` is `false` (4); a key of `queues` that is no namespace of kinds, and a queue's name that holds `{` or `}` other than in `{space}` (5); and a `ca` or an `api_key_file` that the server cannot read (8).
//!
//! What a worker's program is told so that it serves the same runner is made here too, [`Runner::variables`], since the table of settings names each variable that a server and a worker are both told by (worker §5).
//!
//! A start says every refusal that it finds (settings §4), and judges a rule only over settings that were read: each of `ca` and `api_key_file` is judged where the other was refused, a setting given where the runner is local is not judged for TLS, and a file where TLS is off is not opened. `runner.temporal.worker_deployment` and `runner.temporal.build` are not read yet, and the file refuses each as a key that names no setting.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use graphs::{NAMESPACE_OF_KINDS, is_namespace};
use reach::{HOST_AND_PORT, Probed, is_host_and_port, probed};
use runs::{
    DEFAULT_TEMPORAL_NAMESPACE, QUEUE_NAME, ServerRunner, ServerTemporal, TemporalTls, is_queue,
};

use crate::file::as_written;
use crate::layer::Read;
use crate::read::{Reading, Refused};
use crate::readable::no_folder;
use crate::store::is_given;
use crate::table::{
    RUNNER_ADDRESS, RUNNER_API_KEY_FILE, RUNNER_CA, RUNNER_KIND, RUNNER_NAMESPACE, RUNNER_QUEUE,
    RUNNER_QUEUES, RUNNER_TLS, Setting,
};
use crate::takes::Takes;
use crate::{Layer, Mode, SettingRefusal};

/// The server's queue unless it is given another.
const QUEUE: &str = "kinegraph";

/// The runner that serves the server's runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Runner {
    /// The local runner, on this one server.
    Local,
    /// The Temporal runner, with what the settings under `runner.temporal` say.
    Temporal(ServerTemporal),
}

impl Runner {
    /// Returns what a worker's program is told so that it serves this runner (worker §5): each variable, by its name in the table of settings, with the value that the settings say, whichever layer gave it, a default among them. Of the local runner that is the variable of `runner.kind` alone; of the Temporal runner, those of its address, its Temporal namespace and TLS too, and those of the file of certificates and the file of the API key where the settings give them, each as the path that the server itself opens, which is whole from the root. The server's queue and the queues of the namespaces are not among them: a worker is told neither by a variable.
    #[must_use]
    pub fn variables(&self) -> Vec<(&'static str, OsString)> {
        let kind = |runner: ServerRunner| (&RUNNER_KIND, OsString::from(runner.name()));
        let said = match self {
            Self::Local => vec![kind(ServerRunner::Local)],
            Self::Temporal(ServerTemporal {
                address,
                namespace,
                tls,
                queue: _,
                queues: _,
            }) => {
                let files = (tls.iter()).flat_map(|TemporalTls { ca, api_key_file }| {
                    let ca = ca.iter().map(|file| (&RUNNER_CA, file.into()));
                    let key = (api_key_file.iter()).map(|file| (&RUNNER_API_KEY_FILE, file.into()));
                    ca.chain(key)
                });
                let mut said = vec![
                    kind(ServerRunner::Temporal),
                    (&RUNNER_ADDRESS, address.into()),
                    (&RUNNER_NAMESPACE, namespace.into()),
                    (&RUNNER_TLS, tls.is_some().to_string().into()),
                ];
                said.extend(files);
                said
            }
        };
        (said.into_iter())
            .filter_map(|(setting, value)| Some((setting.variable?, value)))
            .collect()
    }
}

/// Where Temporal is reached: a host and a port, as [`is_host_and_port`] takes them.
pub(crate) struct HostAndPort(String);

impl Takes for HostAndPort {
    const TAKES: &'static str = HOST_AND_PORT;

    fn text(text: &str) -> Option<Self> {
        is_host_and_port(text).then(|| Self(text.to_owned()))
    }
}

/// The settings of `runner` as a start reads them, each from its last layer, or refused.
pub(crate) struct Told {
    /// `runner.kind`.
    kind: Result<Read<ServerRunner>, Refused>,
    /// `runner.temporal.address`, where it is given.
    address: Result<Option<Read<HostAndPort>>, Refused>,
    /// `runner.temporal.namespace`.
    namespace: Result<Read<String>, Refused>,
    /// `runner.temporal.tls`.
    tls: Result<Read<bool>, Refused>,
    /// `runner.temporal.ca`, where it is given.
    ca: Result<Option<Read<PathBuf>>, Refused>,
    /// `runner.temporal.api_key_file`, where it is given.
    api_key_file: Result<Option<Read<PathBuf>>, Refused>,
    /// `runner.temporal.queue`.
    queue: Result<Read<String>, Refused>,
    /// `runner.temporal.queues`, as the file writes it, where it does.
    queues: Result<Option<Read<toml::Table>>, Refused>,
}

impl Told {
    /// Returns each setting under `runner.temporal` that was read with no refusal and is given, with the layer that gave it, in the order of settings §2.
    fn given(&self) -> Vec<(&'static Setting, Layer)> {
        let layer = |setting, read: Option<Layer>| {
            Some((setting, read?)).filter(|(_, layer)| is_given(*layer))
        };
        [
            layer(&RUNNER_ADDRESS, opened(&self.address)),
            layer(
                &RUNNER_NAMESPACE,
                self.namespace.as_ref().ok().map(|read| read.layer),
            ),
            layer(&RUNNER_TLS, self.tls.as_ref().ok().map(|read| read.layer)),
            layer(&RUNNER_CA, opened(&self.ca)),
            layer(&RUNNER_API_KEY_FILE, opened(&self.api_key_file)),
            layer(
                &RUNNER_QUEUE,
                self.queue.as_ref().ok().map(|read| read.layer),
            ),
            layer(&RUNNER_QUEUES, opened(&self.queues)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// Returns a reading's value of a setting, or `default` where no layer gives one.
fn or<T>(default: Read<T>) -> impl FnOnce(Option<Read<T>>) -> Read<T> {
    move |given| given.unwrap_or(default)
}

/// Returns the layer of a setting that has no default, where it was read with no refusal and is given.
fn opened<T>(read: &Result<Option<Read<T>>, Refused>) -> Option<Layer> {
    read.as_ref().ok()?.as_ref().map(|read| read.layer)
}

impl Reading<'_, '_> {
    /// Returns the settings of `runner`, each from the last layer that gives it, or from its default: `tls`'s is `true` in production, from the mode, and `false` in development. `mode` is none where it was refused, and then `tls` has no default: where no layer gives it, it counts as refused, so that no rule of TLS is judged over a mode that was not read. Each value that a layer gives and that its setting does not take is refused among the start's.
    pub(crate) fn runner(&mut self, mode: Option<Mode>) -> Told {
        let text = |value: &str| Read {
            value: value.to_owned(),
            layer: Layer::Default,
        };
        let tls = mode.map(|mode| match mode {
            Mode::Production => Read {
                value: true,
                layer: Layer::Mode,
            },
            Mode::Development => Read {
                value: false,
                layer: Layer::Default,
            },
        });
        let kind = Read {
            value: ServerRunner::Local,
            layer: Layer::Default,
        };
        Told {
            kind: self.given(&RUNNER_KIND).map(or(kind)),
            address: self.given(&RUNNER_ADDRESS),
            namespace: self
                .given(&RUNNER_NAMESPACE)
                .map(or(text(DEFAULT_TEMPORAL_NAMESPACE))),
            tls: (self.given(&RUNNER_TLS)).and_then(|given| given.or(tls).ok_or(Refused)),
            ca: self.given(&RUNNER_CA),
            api_key_file: self.given(&RUNNER_API_KEY_FILE),
            queue: self.given(&RUNNER_QUEUE).map(or(text(QUEUE))),
            queues: self.queues(),
        }
    }

    /// Returns the table that the file writes for `runner.temporal.queues`, where it writes one.
    ///
    /// # Errors
    ///
    /// [`Refused`] where it writes anything else, with its refusal put among the start's.
    fn queues(&mut self) -> Result<Option<Read<toml::Table>>, Refused> {
        let Some(value) = self.written.take(RUNNER_QUEUES.name) else {
            return Ok(None);
        };
        let toml::Value::Table(table) = value else {
            let change = "Write `runner.temporal.queues` in the file as a table from a namespace of kinds to a queue's name.";
            self.refusals.push(SettingRefusal::new(
                RUNNER_QUEUES.name,
                Layer::File,
                change.to_owned(),
            ));
            return Err(Refused);
        };
        Ok(Some(Read {
            value: table,
            layer: Layer::File,
        }))
    }
}

/// Returns the runner that `told` says, with the layer of `runner.kind`, its files' paths read from the folder that `folder` gives where they are relative, and only then; or none, where a setting that it rests on was refused, or it breaks a rule, each such refusal put in `refusals`.
pub(crate) fn runner(
    told: &Told,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<Read<Runner>> {
    let kind = told.kind.as_ref().ok()?;
    let before = refusals.len();
    let value = match kind.value {
        ServerRunner::Local => {
            for (setting, layer) in told.given() {
                let name = setting.name;
                let change = format!(
                    "Remove `{name}`, or set `runner.kind` to `temporal`: the settings under `runner.temporal` are the Temporal runner's, and this server's runner is local."
                );
                refusals.push(SettingRefusal::new(name, layer, change));
            }
            Some(Runner::Local)
        }
        ServerRunner::Temporal => {
            temporal(told, kind.layer, folder, refusals).map(Runner::Temporal)
        }
    };
    let value = value.filter(|_| refusals.len() == before)?;
    Some(Read {
        value,
        layer: kind.layer,
    })
}

/// Returns the Temporal runner that `told` says, `runner.kind` given by `kind`, or none, each refusal put in `refusals`.
fn temporal(
    told: &Told,
    kind: Layer,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<ServerTemporal> {
    let address = match &told.address {
        Ok(Some(address)) => Some(address.value.0.clone()),
        Ok(None) => {
            let change = "Give `runner.temporal.address`, where Temporal is reached, or set `runner.kind` to `local`: the Temporal runner has no address by default.";
            refusals.push(SettingRefusal::new(
                RUNNER_KIND.name,
                kind,
                change.to_owned(),
            ));
            None
        }
        Err(Refused) => None,
    };
    let tls = tls(told, folder, refusals).ok();
    let queues = match &told.queues {
        Ok(Some(queues)) => queued(&queues.value, refusals),
        Ok(None) => Some(BTreeMap::new()),
        Err(Refused) => None,
    };
    let namespace = told.namespace.as_ref().ok()?.value.clone();
    let queue = told.queue.as_ref().ok()?.value.clone();
    Some(ServerTemporal {
        address: address?,
        namespace,
        tls: tls?,
        queue,
        queues: queues?,
    })
}

/// Returns how the server speaks TLS to Temporal as `told` says, which is none where `tls` is `false`. Each of `ca` and `api_key_file` is judged where the other was refused, so that a start says the refusals of both.
///
/// # Errors
///
/// [`Refused`] where `tls`, `ca` or `api_key_file` was refused, or a rule refuses them, each refusal put in `refusals`.
fn tls(
    told: &Told,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Result<Option<TemporalTls>, Refused> {
    let Ok(tls) = &told.tls else {
        return Err(Refused);
    };
    let ca = "Remove `runner.temporal.ca`, or set `runner.temporal.tls` to `true`: the file of certificates verifies Temporal's certificate over TLS, which this server does not speak to Temporal.";
    let ca = file(&RUNNER_CA, &told.ca, (tls.value, ca), folder, refusals);
    let api_key_file = "Remove `runner.temporal.api_key_file`, or set `runner.temporal.tls` to `true`: the API key is sent to Temporal over TLS alone, which this server does not speak to Temporal.";
    let api_key_file = file(
        &RUNNER_API_KEY_FILE,
        &told.api_key_file,
        (tls.value, api_key_file),
        folder,
        refusals,
    );
    let (ca, api_key_file) = (ca?, api_key_file?);
    Ok(tls.value.then_some(TemporalTls { ca, api_key_file }))
}

/// Returns the file that `read`, the reading of `setting`, names, where it names one, as [`readable`] reads it with `folder`, where `tls` says that TLS is on: where it is off, it is refused with `off`, the change that removes it, and its file is not opened.
///
/// # Errors
///
/// [`Refused`] where `read` was refused, or where it names a file and TLS is off or the server cannot read it, each refusal put in `refusals`.
fn file(
    setting: &Setting,
    read: &Result<Option<Read<PathBuf>>, Refused>,
    (tls, off): (bool, &str),
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Result<Option<PathBuf>, Refused> {
    let Some(path) = read.as_ref().map_err(|_| Refused)? else {
        return Ok(None);
    };
    if !tls {
        refusals.push(SettingRefusal::new(
            setting.name,
            path.layer,
            off.to_owned(),
        ));
        return Err(Refused);
    }
    readable(setting, path, folder, refusals).map(Some)
}

/// Returns the file that `path`, the value of `setting`, names, read from the folder that `folder` gives where it is relative, where the server can read it. A file that is not there is refused: nothing makes it. No refusal repeats the path.
///
/// # Errors
///
/// [`Refused`] where the server cannot read it, with its refusal put in `refusals`.
fn readable(
    setting: &Setting,
    path: &Read<PathBuf>,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Result<PathBuf, Refused> {
    let name = setting.name;
    let change = match probed(&path.value, folder) {
        Probed::Readable(file) => return Ok(file),
        Probed::Missing(_) => {
            format!("Name in `{name}` a file that this server can read: it is not there.")
        }
        Probed::NoFolder => no_folder(name),
        Probed::Unreadable(why) => {
            format!("Name in `{name}` a file that this server can read: {why}.")
        }
    };
    refusals.push(SettingRefusal::new(name, path.layer, change));
    Err(Refused)
}

/// Returns the queue's name of each namespace that `queues` names, or none where a key is no namespace of kinds or a name is not one that a queue takes, with a refusal in `refusals` for each, in the file's order. A refusal names the key, cut as a text that the caller gave, and never the queue's name.
fn queued(
    queues: &toml::Table,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<BTreeMap<String, String>> {
    let before = refusals.len();
    let mut named = BTreeMap::new();
    for (key, value) in queues {
        let written = cli_runtime::cut(&as_written("", key));
        if !is_namespace(key) {
            let change = format!(
                "Write each key of `runner.temporal.queues` as {NAMESPACE_OF_KINDS}. `{written}` is none."
            );
            refusals.push(refused(change));
        }
        let name = value.as_str().filter(|name| is_queue(name));
        let Some(name) = name else {
            let change = format!("Give `{written}` in `runner.temporal.queues` {QUEUE_NAME}.");
            refusals.push(refused(change));
            continue;
        };
        named.insert(key.clone(), name.to_owned());
    }
    (refusals.len() == before).then_some(named)
}

/// Returns the refusal of `runner.temporal.queues`, which the file alone writes, that needs `change`.
fn refused(change: String) -> SettingRefusal {
    SettingRefusal::new(RUNNER_QUEUES.name, Layer::File, change)
}
