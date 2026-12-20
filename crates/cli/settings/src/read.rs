// SPDX-License-Identifier: Apache-2.0
//! The settings that a start runs with, each read from the last of its five layers that gives one (settings §1).

use std::ffi::OsString;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::Path;

use principals::ListedCredential;

use crate::file::{Unread, Written, written};
use crate::layer::Read;
use crate::rules::{Ruled, check};
use crate::table::{ADDRESS, CREDENTIALS, LISTEN, MODE, Setting};
use crate::takes::Takes;
use crate::{Address, Layer, Refusal, credentials};

/// The port that a server listens on unless it is given another.
const PORT: u16 = 5463;

/// How the server runs (settings §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// On this machine alone, giving the development identity to a request that presents no credential.
    Development,
    /// Believing the credentials that the settings name, and no other.
    Production,
}

/// What a start is given beside the settings' defaults: the invocation's options, the process's variables, and the folder that the program was started in.
pub struct Given<'g> {
    /// The file that `--config` names, where it names one.
    pub config: Option<&'g Path>,
    /// Each other option that the invocation gives, once, by its name, as `--listen`, with its value.
    pub options: &'g [(&'g str, &'g str)],
    /// The process's variable of each name, where it has one.
    pub variables: &'g dyn Fn(&str) -> Option<OsString>,
    /// The folder that the program was started in, from which a relative path is read.
    pub folder: &'g Path,
}

/// Why a start does not take its settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// The file that `--config` names is not read.
    File(Unread),
    /// The settings do not pass: every refusal that the start finds, those of the file's keys first, then those of each setting in the order of settings §2, then those of the rules that rest on more than one.
    Refused(Vec<Refusal>),
}

/// The settings that a start runs with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// `mode`.
    mode: Read<Mode>,
    /// `listen`.
    listen: Read<SocketAddr>,
    /// `address`, where it is given.
    address: Option<Read<Address>>,
    /// `access.credentials`.
    credentials: Read<Vec<ListedCredential>>,
}

impl Settings {
    /// Returns how the server runs.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode.value
    }

    /// Returns where the server listens.
    #[must_use]
    pub const fn listen(&self) -> SocketAddr {
        self.listen.value
    }

    /// Returns the server's own address, where the settings give one.
    #[must_use]
    pub fn address(&self) -> Option<&Address> {
        self.address.as_ref().map(|address| &address.value)
    }

    /// Returns the listed credentials, in the order that the file lists them.
    #[must_use]
    pub fn credentials(&self) -> &[ListedCredential] {
        &self.credentials.value
    }
}

/// Reads the settings that `given` gives over their defaults.
///
/// # Errors
///
/// [`NotRead::File`] where the file that `--config` names is not read, and [`NotRead::Refused`] where the settings do not pass.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use kinegraph_settings::{Given, Mode, read};
///
/// let given = Given {
///     config: None,
///     options: &[("--listen", "[::1]:5463")],
///     variables: &|_| None,
///     folder: Path::new("."),
/// };
/// let settings = read(&given).unwrap();
/// assert_eq!(settings.mode(), Mode::Development);
/// assert_eq!(settings.listen().to_string(), "[::1]:5463");
/// ```
pub fn read(given: &Given<'_>) -> Result<Settings, NotRead> {
    let mut refusals = Vec::new();
    let written = match given.config {
        Some(named) => written(named, given.folder, &mut refusals).map_err(NotRead::File)?,
        None => Written::default(),
    };
    let mut reading = Reading {
        given,
        written,
        refusals,
    };
    let mode = reading.given(&MODE).map(|mode| {
        mode.unwrap_or(Read {
            value: Mode::Development,
            layer: Layer::Default,
        })
    });
    let production = matches!(
        &mode,
        Ok(Read {
            value: Mode::Production,
            ..
        })
    );
    let listen = reading.given(&LISTEN).map(|listen| {
        listen.unwrap_or(if production {
            Read {
                value: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, PORT)),
                layer: Layer::Mode,
            }
        } else {
            Read {
                value: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, PORT)),
                layer: Layer::Default,
            }
        })
    });
    let address = reading.given(&ADDRESS);
    let credentials = reading.credentials();
    let Reading { mut refusals, .. } = reading;
    let ruled = Ruled {
        mode: mode.as_ref().ok(),
        listen: listen.as_ref().ok(),
        credentials: credentials.as_ref().ok(),
    };
    check(&ruled, &mut refusals);
    match (mode, listen, address, credentials) {
        (Ok(mode), Ok(listen), Ok(address), Ok(credentials)) if refusals.is_empty() => {
            Ok(Settings {
                mode,
                listen,
                address,
                credentials,
            })
        }
        _ => Err(NotRead::Refused(refusals)),
    }
}

/// That a layer's value of a setting was refused, and the refusal put among the start's.
struct Refused;

/// A start's reading of its settings: what it was given, what the file writes that is not read yet, and what it has refused.
struct Reading<'r, 'g> {
    /// What the start was given.
    given: &'r Given<'g>,
    /// What the file writes.
    written: Written,
    /// What the start has refused so far.
    refusals: Vec<Refusal>,
}

impl Reading<'_, '_> {
    /// Returns the value of `setting` that the last layer of the file, its variable and its option gives, or none where none gives one.
    ///
    /// # Errors
    ///
    /// [`Refused`] where any of them gives one that it does not take, each such refusal put among the start's.
    fn given<T: Takes>(&mut self, setting: &Setting) -> Result<Option<Read<T>>, Refused> {
        let file = (self.written.take(setting.name)).map(|value| (Layer::File, T::written(&value)));
        let variable = (setting.variable)
            .and_then(|variable| (self.given.variables)(variable))
            .map(|text| (Layer::Variable, text.to_str().and_then(T::text)));
        let option = (setting.option).and_then(|option| {
            let given = self.given.options.iter();
            let (_, text) = given.copied().find(|(name, _)| *name == option)?;
            Some((Layer::Option, T::text(text)))
        });
        let mut read = Ok(None);
        for (layer, value) in [file, variable, option].into_iter().flatten() {
            if let Some(value) = value {
                read = read.map(|_| Some(Read { value, layer }));
            } else {
                self.refusals.push(not_taken::<T>(setting, layer));
                read = Err(Refused);
            }
        }
        read
    }

    /// Returns the listed credentials that the file writes, or none, which is their default.
    ///
    /// # Errors
    ///
    /// [`Refused`] where any of them is refused, each refusal put among the start's.
    fn credentials(&mut self) -> Result<Read<Vec<ListedCredential>>, Refused> {
        let Some(value) = self.written.take(CREDENTIALS.name) else {
            let layer = Layer::Default;
            return Ok(Read {
                value: Vec::new(),
                layer,
            });
        };
        let value = credentials::read(&value, &mut self.refusals).ok_or(Refused)?;
        Ok(Read {
            value,
            layer: Layer::File,
        })
    }
}

/// Returns the refusal of the value of `setting` that `layer` gives, which is not one that it takes.
fn not_taken<T: Takes>(setting: &Setting, layer: Layer) -> Refusal {
    let takes = T::TAKES;
    let change = match (layer, setting.variable, setting.option) {
        (Layer::Variable, Some(variable), _) => {
            format!("Set `{variable}` to {takes}, or unset it.")
        }
        (Layer::Option, _, Some(option)) => format!("Give `{option}` {takes}."),
        _ => format!("Write `{}` in the file as {takes}.", setting.name),
    };
    Refusal::new(setting.name, layer, change)
}
