// SPDX-License-Identifier: Apache-2.0
//! What a worker for the Temporal runner is told, judged where it starts (worker §5).
//!
//! It is told Temporal as a server is (settings §2): by the variables of the rows for Temporal's address, the Temporal namespace, TLS, the file of certificates and the file of the API key, each with its row's default where the variable says nothing. What the code that makes the worker names wins over the variable, which is then not read. It does not start where settings §4 would refuse a server of the Temporal runner that is told the same, and [`NotTold`] says why. Of several refusals, the first of the command line's order is given (command line §5): a variable's, then an argument's of the code, then that no space is named. No variable of a server's address or of a credential of kinegraph's is read.
//!
//! The file of certificates and the file of the API key are found here, as a start of a server finds them: each is a file that this machine can open, or the start is refused, with no path in the refusal. What either holds refuses no start: each try to reach Temporal reads both.
//!
//! The worker asks on the queue of each namespace of the kinds that it carries: the namespace's own name, unless the code names another, as `runner.temporal.queues` names one for a server. `{space}` in a queue's name stands for the space's name, and only where a queue's name holds it is a space read, from the code or else from `KINEGRAPH_SPACE`.

mod files;
mod refused;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use access::Space;
use exchange::SPACE_VARIABLE;
use reach::{BOOLEAN, HOST_AND_PORT, PATH, TEXT, is_host_and_port};
use runs::{
    DEFAULT_TEMPORAL_NAMESPACE, QUEUE_NAME, SPACE_IN_A_QUEUE, TEMPORAL_ADDRESS_VARIABLE,
    TEMPORAL_API_KEY_FILE_VARIABLE, TEMPORAL_CA_VARIABLE, TEMPORAL_NAMESPACE_VARIABLE,
    TEMPORAL_TLS_VARIABLE, is_queue,
};

use files::{API_KEY_FILE, CA, Files, Spoken};
pub use refused::{NotTold, Of};
use refused::{argument, variable};

/// What a namespace of kinds is, as a refusal of a text that is none says it.
const NAMESPACE: &str =
    "a namespace of kinds: a lower-case letter, then lower-case letters, digits and `_`";

/// What the code that makes a worker for the Temporal runner names, each none where it is not named. Each wins over its variable, which is then not read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Named {
    /// Where Temporal is reached: a host and a port.
    pub address: Option<String>,
    /// The Temporal namespace.
    pub temporal_namespace: Option<String>,
    /// Whether Temporal is spoken to over TLS.
    pub tls: Option<bool>,
    /// The file of certificates against which Temporal's is verified.
    pub ca: Option<PathBuf>,
    /// The file that holds the API key.
    pub api_key_file: Option<PathBuf>,
    /// The queue's name of each namespace of kinds that has another than its own name. A namespace that the worker carries no kind of says nothing.
    pub queues: BTreeMap<String, String>,
    /// The space that stands for `{space}` in a queue's name.
    pub space: Option<String>,
}

/// What a worker for the Temporal runner is told, judged: how it reaches Temporal, and where it asks for jobs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    /// Where Temporal is reached.
    pub(crate) address: String,
    /// The Temporal namespace.
    pub(crate) temporal_namespace: String,
    /// How the worker speaks TLS to Temporal, or none where it speaks none.
    pub(crate) tls: Option<Tls>,
    /// Each queue that the worker asks on, once, with the space's name in place of `{space}`.
    pub(crate) queues: BTreeSet<String>,
}

/// How a worker speaks TLS to Temporal, verifying its certificate and its name: each file by a path that holds in any folder where the program's own was known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tls {
    /// The file of certificates against which Temporal's is verified, in place of the machine's own.
    pub(crate) ca: Option<PathBuf>,
    /// The file that holds the API key that proves the worker to Temporal.
    pub(crate) api_key_file: Option<PathBuf>,
}

impl Told {
    /// Returns what a worker that carries kinds of `namespaces` is told, judged: by `named`, what its code names, and by `variables`, the program's environment as `std::env::vars_os` gives it. A relative path is read from the folder that `folder` gives, which is asked for only then.
    ///
    /// # Errors
    ///
    /// [`NotTold`] where settings §4 would refuse a server that is told the same, of the five rows or of the queues, and where a queue's name holds `{space}` and no space is named, or what is named is no space's name.
    pub fn read(
        named: &Named,
        namespaces: &BTreeSet<String>,
        variables: &HashMap<OsString, OsString>,
        folder: &dyn Fn() -> Option<PathBuf>,
    ) -> Result<Self, NotTold> {
        let asked: BTreeSet<&String> = (namespaces.iter())
            .map(|namespace| named.queues.get(namespace).unwrap_or(namespace))
            .collect();
        let read = Read::of(named, variables)?;
        let space = Spaced::of(named, variables, &asked)?;
        let files = Files {
            tls: match named.tls {
                Some(true) => Spoken::Tls,
                Some(false) => Spoken::OffByTheCode,
                None if read.tls == Some(true) => Spoken::Tls,
                None => Spoken::OffByTheVariable,
            },
            folder,
        };
        let told_ca = files.told(read.ca.as_deref(), &CA)?;
        let told_key = files.told(read.api_key_file.as_deref(), &API_KEY_FILE)?;
        judged(named)?;
        let ca = told_ca.or(files.named(named.ca.as_deref(), &CA)?);
        let api_key_file = told_key.or(files.named(named.api_key_file.as_deref(), &API_KEY_FILE)?);
        let address = (named.address.clone().or(read.address)).ok_or_else(no_address)?;
        let queues = space.queues(&asked)?;
        Ok(Self {
            address,
            temporal_namespace: (named.temporal_namespace.clone())
                .or(read.temporal_namespace)
                .unwrap_or_else(|| DEFAULT_TEMPORAL_NAMESPACE.to_owned()),
            tls: match files.tls {
                Spoken::Tls => Some(Tls { ca, api_key_file }),
                Spoken::OffByTheCode | Spoken::OffByTheVariable => None,
            },
            queues,
        })
    }

    /// Returns where Temporal is reached, a host and a port.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Returns the Temporal namespace.
    #[must_use]
    pub fn temporal_namespace(&self) -> &str {
        &self.temporal_namespace
    }

    /// Returns how the worker speaks TLS to Temporal, or none where it speaks none.
    #[must_use]
    pub const fn tls(&self) -> Option<&Tls> {
        self.tls.as_ref()
    }

    /// Returns each queue that the worker asks on.
    #[must_use]
    pub const fn queues(&self) -> &BTreeSet<String> {
        &self.queues
    }
}

impl Tls {
    /// Returns the file of certificates against which Temporal's is verified, or none where the machine's own verify it.
    #[must_use]
    pub fn ca(&self) -> Option<&Path> {
        self.ca.as_deref()
    }

    /// Returns the file that holds the API key, or none where no key proves the worker to Temporal.
    #[must_use]
    pub fn api_key_file(&self) -> Option<&Path> {
        self.api_key_file.as_deref()
    }
}

/// What the variables of the five rows hold, each none where it is not set or the code names its row.
struct Read {
    /// Of the address.
    address: Option<String>,
    /// Of the Temporal namespace.
    temporal_namespace: Option<String>,
    /// Of TLS.
    tls: Option<bool>,
    /// Of the file of certificates.
    ca: Option<PathBuf>,
    /// Of the file of the API key.
    api_key_file: Option<PathBuf>,
}

impl Read {
    /// Returns what `variables` hold of each row that `named` does not name, in the rows' order.
    ///
    /// # Errors
    ///
    /// [`NotTold`] of the first variable that holds what its row does not take.
    fn of(named: &Named, variables: &HashMap<OsString, OsString>) -> Result<Self, NotTold> {
        let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        Ok(Self {
            address: unnamed(
                named.address.as_ref(),
                variables,
                (TEMPORAL_ADDRESS_VARIABLE, HOST_AND_PORT),
                |text| is_host_and_port(text).then(|| text.to_owned()),
            )?,
            temporal_namespace: unnamed(
                named.temporal_namespace.as_ref(),
                variables,
                (TEMPORAL_NAMESPACE_VARIABLE, TEXT),
                some,
            )?,
            tls: unnamed(
                named.tls.as_ref(),
                variables,
                (TEMPORAL_TLS_VARIABLE, BOOLEAN),
                |text| text.parse().ok(),
            )?,
            ca: unnamed(
                named.ca.as_ref(),
                variables,
                (TEMPORAL_CA_VARIABLE, PATH),
                |text| some(text).map(PathBuf::from),
            )?,
            api_key_file: unnamed(
                named.api_key_file.as_ref(),
                variables,
                (TEMPORAL_API_KEY_FILE_VARIABLE, PATH),
                |text| some(text).map(PathBuf::from),
            )?,
        })
    }
}

/// Returns what the variable of a row holds, `row` its name and what the row takes, as `reads` reads it, or none where it is not set or the code names the row, as `named` says.
///
/// # Errors
///
/// [`NotTold`] of the variable where it holds what the row does not take, or what is not UTF-8.
fn unnamed<T>(
    named: Option<&T>,
    variables: &HashMap<OsString, OsString>,
    (name, takes): (&'static str, &'static str),
    reads: impl FnOnce(&str) -> Option<T>,
) -> Result<Option<T>, NotTold> {
    let held = variables.get(OsStr::new(name));
    let (None, Some(held)) = (named, held) else {
        return Ok(None);
    };
    match held.to_str().and_then(reads) {
        Some(read) => Ok(Some(read)),
        None => Err(variable(
            name,
            takes,
            format!("{name} holds what it does not take: set it to {takes}, or unset it"),
        )),
    }
}

/// Judges the texts that the code names: the address, the Temporal namespace, and each namespace of kinds with its queue's name.
///
/// # Errors
///
/// [`NotTold`] of the first argument that is not what it takes.
fn judged(named: &Named) -> Result<(), NotTold> {
    let refused = |name: &'static str, takes: &str| {
        Err(argument(
            name,
            takes,
            format!("`{name}` is not what it takes: name {takes}"),
        ))
    };
    if (named.address.as_deref()).is_some_and(|address| !is_host_and_port(address)) {
        return refused("address", HOST_AND_PORT);
    }
    if named.temporal_namespace.as_deref() == Some("") {
        return refused("temporal_namespace", TEXT);
    }
    for (namespace, queue) in &named.queues {
        if !graphs::is_namespace(namespace) {
            return refused("queues", NAMESPACE);
        }
        if !is_queue(queue) {
            return refused("queues", QUEUE_NAME);
        }
    }
    Ok(())
}

/// Returns the refusal of a start that is told no address of Temporal.
fn no_address() -> NotTold {
    argument(
        "address",
        HOST_AND_PORT,
        format!(
            "no address of Temporal is told: name `address` where the worker is made, or set {TEMPORAL_ADDRESS_VARIABLE} to {HOST_AND_PORT}"
        ),
    )
}

/// Where the space that stands for `{space}` in a queue's name comes from.
enum Spaced<'a> {
    /// No queue's name holds `{space}`: no space is read.
    Unread,
    /// The code names it, as the text that is judged once the variables are.
    Named(&'a str),
    /// `KINEGRAPH_SPACE` names it.
    Told(Space),
    /// Nothing names it.
    Missing,
}

impl<'a> Spaced<'a> {
    /// Returns where the space of `queues` comes from: from `named`, or else from `KINEGRAPH_SPACE` of `variables`, and from neither where no name of `queues` holds `{space}`.
    ///
    /// # Errors
    ///
    /// [`NotTold`] of `KINEGRAPH_SPACE` where it is read and holds no space's name.
    fn of(
        named: &'a Named,
        variables: &HashMap<OsString, OsString>,
        queues: &BTreeSet<&String>,
    ) -> Result<Self, NotTold> {
        if !(queues.iter()).any(|queue| queue.contains(SPACE_IN_A_QUEUE)) {
            return Ok(Self::Unread);
        }
        if let Some(space) = &named.space {
            return Ok(Self::Named(space));
        }
        let Some(held) = variables.get(OsStr::new(SPACE_VARIABLE)) else {
            return Ok(Self::Missing);
        };
        let space = held.to_str().and_then(|held| held.parse().ok());
        space.map(Self::Told).ok_or_else(|| {
            let takes = space_said();
            let said = format!("{SPACE_VARIABLE} holds no space's name: set it to {takes}");
            variable(SPACE_VARIABLE, &takes, said)
        })
    }

    /// Returns each of `queues` with the space's name in place of `{space}`, each once.
    ///
    /// # Errors
    ///
    /// [`NotTold`] of `space` where the code names what is no space's name, and [`Of::NoSpace`] where nothing names one.
    fn queues(self, queues: &BTreeSet<&String>) -> Result<BTreeSet<String>, NotTold> {
        let space = match self {
            Self::Unread => return Ok(queues.iter().map(|queue| (*queue).clone()).collect()),
            Self::Told(space) => space,
            Self::Named(space) => space.parse().map_err(|_| {
                let takes = space_said();
                let said =
                    format!("the space that the code names is no space's name: name {takes}");
                argument("space", &takes, said)
            })?,
            Self::Missing => {
                return Err(NotTold {
                    of: Of::NoSpace,
                    said: format!(
                        "no space is named, and a queue's name holds `{SPACE_IN_A_QUEUE}`: set {SPACE_VARIABLE} to the space whose jobs the worker takes, or name it where the worker is made"
                    ),
                });
            }
        };
        Ok((queues.iter())
            .map(|queue| queue.replace(SPACE_IN_A_QUEUE, space.as_str()))
            .collect())
    }
}

/// Returns what a space's name is, as a refusal of a text that is none says it.
fn space_said() -> String {
    format!("a space's name: {}", Space::FORM)
}
