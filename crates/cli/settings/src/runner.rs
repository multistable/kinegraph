// SPDX-License-Identifier: Apache-2.0
//! The runner that serves the server's runs, as `runner.kind` and the settings under `runner.temporal` say (settings §2), and what a start refuses of them (settings §4): the `temporal` runner with no address, a setting under `runner.temporal` given where the runner is `local`, and a `ca` or an `api_key_file` where `tls` is `false` (4); a key of `queues` that is no namespace of kinds, and a queue's name that holds `{` or `}` other than in `{space}` (5); and a `ca` or an `api_key_file` that the server cannot read (8).
//!
//! A start says every refusal that it finds (settings §4), and judges a rule only over settings that were read: each of `ca` and `api_key_file` is judged where the other was refused, a setting given where the runner is local is not judged for TLS, and a file where TLS is off is not opened. `runner.temporal.worker_deployment` and `runner.temporal.build` are not read yet, and the file refuses each as a key that names no setting.

use std::collections::BTreeMap;
use std::net::Ipv6Addr;
use std::path::PathBuf;

use runs::ServerRunner;

use crate::address::{is_name, is_port};
use crate::file::as_written;
use crate::layer::Read;
use crate::read::{Reading, Refused};
use crate::readable::{Probed, probed};
use crate::store::is_given;
use crate::table::{
    RUNNER_ADDRESS, RUNNER_API_KEY_FILE, RUNNER_CA, RUNNER_KIND, RUNNER_NAMESPACE, RUNNER_QUEUE,
    RUNNER_QUEUES, RUNNER_TLS, Setting,
};
use crate::takes::Takes;
use crate::{Layer, Mode, SettingRefusal};

/// The Temporal namespace that the server works in unless it is given another.
const NAMESPACE: &str = "default";

/// The server's queue unless it is given another.
const QUEUE: &str = "kinegraph";

/// What a queue's name of `runner.temporal.queues` writes for the job's space.
const SPACE: &str = "{space}";

/// The runner that serves the server's runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Runner {
    /// The local runner, on this one server.
    Local,
    /// The Temporal runner, with what the settings under `runner.temporal` say.
    Temporal(Temporal),
}

/// What the settings under `runner.temporal` say of the Temporal runner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Temporal {
    /// Where Temporal is reached: a host and a port, as `runner.temporal.address` writes them.
    pub address: String,
    /// The Temporal namespace that the server works in.
    pub namespace: String,
    /// How the server speaks TLS to Temporal, or none where `runner.temporal.tls` is `false`.
    pub tls: Option<Tls>,
    /// The server's queue.
    pub queue: String,
    /// The queue's name of each namespace of kinds that `runner.temporal.queues` names, by the namespace, `{space}` in it as it is written.
    pub queues: BTreeMap<String, String>,
}

/// How the server speaks TLS to Temporal, verifying its certificate and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tls {
    /// The file of certificates against which Temporal's is verified, in place of the system's own, read from the folder that the program was started in where `runner.temporal.ca` is relative.
    pub ca: Option<PathBuf>,
    /// The file that holds the API key that proves the server to Temporal, read as `ca` is.
    pub api_key_file: Option<PathBuf>,
}

/// Where Temporal is reached: a host's name, an IPv4 address or an IPv6 address in brackets, a colon, and a port of 1 to 65535 in digits with no leading zero.
pub(crate) struct HostAndPort(String);

impl Takes for HostAndPort {
    const TAKES: &'static str = "a host and a port, as `127.0.0.1:7233`";

    fn text(text: &str) -> Option<Self> {
        let (host, port) = if let Some(bracketed) = text.strip_prefix('[') {
            let (ip, after) = bracketed.split_once(']')?;
            ip.parse::<Ipv6Addr>().ok()?;
            (None, after.strip_prefix(':')?)
        } else {
            let (host, port) = text.split_once(':')?;
            (Some(host), port)
        };
        let named = host.is_none_or(is_name);
        (named && is_port(port, 0)).then(|| Self(text.to_owned()))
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
            namespace: self.given(&RUNNER_NAMESPACE).map(or(text(NAMESPACE))),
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
) -> Option<Temporal> {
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
    Some(Temporal {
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
) -> Result<Option<Tls>, Refused> {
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
    Ok(tls.value.then_some(Tls { ca, api_key_file }))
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
        Probed::NoFolder => format!(
            "Give `{name}` an absolute path, or start the server in a folder that is there: a relative path is read from the folder that the program was started in, which is gone."
        ),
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
        if !graphs::is_namespace(key) {
            let change = format!(
                "Write each key of `runner.temporal.queues` as a namespace of kinds, a lower-case letter and then lower-case letters, digits and `_`: `{written}` is none."
            );
            refusals.push(refused(change));
        }
        let name = value.as_str().filter(|name| is_queue(name));
        let Some(name) = name else {
            let change = format!(
                "Give `{written}` in `runner.temporal.queues` a queue's name: a text of one character or more that holds no `{{` or `}}` but in `{{space}}`, which stands for the job's space."
            );
            refusals.push(refused(change));
            continue;
        };
        named.insert(key.clone(), name.to_owned());
    }
    (refusals.len() == before).then_some(named)
}

/// Returns whether `name` is a queue's name of `runner.temporal.queues`: a text of one character or more that holds no `{` or `}` once each `{space}` is taken out of it.
fn is_queue(name: &str) -> bool {
    !name.is_empty() && !name.replace(SPACE, "").contains(['{', '}'])
}

/// Returns the refusal of `runner.temporal.queues`, which the file alone writes, that needs `change`.
fn refused(change: String) -> SettingRefusal {
    SettingRefusal::new(RUNNER_QUEUES.name, Layer::File, change)
}
