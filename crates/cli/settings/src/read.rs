// SPDX-License-Identifier: Apache-2.0
//! The settings that a start runs with, each read from the last of its five layers that gives one (settings §1).

use std::ffi::OsString;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::{Path, PathBuf};

use output::{ProgramRefusal, SettingsRefused};
use principals::Listed;

use crate::file::{Unread, Written, written};
use crate::layer::Read;
use crate::rules::{Ruled, check};
use crate::runner::{Runner, runner};
use crate::store::{AnyStore, Store, Stored};
use crate::table::{ADDRESS, CREDENTIALS, LISTEN, MODE, Setting};
use crate::takes::Takes;
use crate::{Address, Layer, SettingRefusal, credentials};

/// The port that a server listens on unless it is given another.
const PORT: u16 = 5463;

/// The file of a `sqlite` store unless it is given another, read from the folder that the program was started in, or, for `dev`, from the project's folder ([`read_in_project`]).
const DATA: &str = ".kinegraph/dev.db";

/// The change that the refusal of `production` says, of a leaf that serves in development alone.
const IN_DEVELOPMENT: &str = "Leave `mode` out, or set it to `development`: `dev` serves on this machine alone, as the development identity.";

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
    /// The folder that the program was started in, from which a relative path is read, or none where it is gone. It is asked for only where a path is relative.
    pub folder: &'g dyn Fn() -> Option<PathBuf>,
}

/// Why a start does not take its settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// The file that `--config` names is not read.
    File(Unread),
    /// The settings do not pass: every refusal that the start finds, those of the file's keys first, then those of each setting in the order of settings §2, then those of the rules that rest on more than one.
    Refused(Vec<SettingRefusal>),
}

impl From<NotRead> for ProgramRefusal {
    /// Returns the refusal that the program says of settings that it does not take (command line §5): the file's, `no_file`, `read_refused` or `file_unreadable`, with its details; or `settings_refused`, with every setting that does not pass and their count.
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::File(Unread::NoFile(no_file)) => Self::NoFile(no_file),
            NotRead::File(Unread::ReadRefused(refused)) => Self::ReadRefused(refused),
            NotRead::File(Unread::Unreadable(details)) => Self::FileUnreadable(details),
            NotRead::Refused(settings) => Self::SettingsRefused(SettingsRefused {
                count: u32::try_from(settings.len()).unwrap_or(u32::MAX),
                settings,
            }),
        }
    }
}

/// The settings that a start runs with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Where the store is kept, as `store.kind` and `store.data` say.
    store: Store,
    /// Every other setting.
    others: Others,
}

/// The settings that a start runs with, but for those of its store.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Others {
    /// `mode`.
    mode: Read<Mode>,
    /// `listen`.
    listen: Read<SocketAddr>,
    /// `address`, where it is given.
    address: Option<Read<Address>>,
    /// The runner that serves the runs, as the settings of `runner` say, with the layer of `runner.kind`.
    runner: Read<Runner>,
    /// `access.credentials`.
    credentials: Read<Listed>,
}

impl Settings {
    /// Returns how the server runs.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.others.mode.value
    }

    /// Returns where the server listens.
    #[must_use]
    pub const fn listen(&self) -> SocketAddr {
        self.others.listen.value
    }

    /// Returns the server's own address, where the settings give one.
    #[must_use]
    pub fn address(&self) -> Option<&Address> {
        (self.others.address.as_ref()).map(|address| &address.value)
    }

    /// Returns where the store is kept.
    #[must_use]
    pub const fn store(&self) -> &Store {
        &self.store
    }

    /// Returns the runner that serves the server's runs.
    #[must_use]
    pub const fn runner(&self) -> &Runner {
        &self.others.runner.value
    }

    /// Returns the layer that `runner.kind` came from: `default` where the runner is local by default.
    #[must_use]
    pub const fn runner_layer(&self) -> Layer {
        self.others.runner.layer
    }

    /// Returns the listed credentials, in the order that the file lists them.
    #[must_use]
    pub const fn credentials(&self) -> &Listed {
        &self.others.credentials.value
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
/// use kinegraph_settings::{Given, Mode, Store, read};
///
/// let started_in = std::env::temp_dir();
/// let given = Given {
///     config: None,
///     options: &[("--listen", "[::1]:5463")],
///     variables: &|_| None,
///     folder: &|| Some(started_in.clone()),
/// };
/// let settings = read(&given).unwrap();
/// assert_eq!(settings.mode(), Mode::Development);
/// assert_eq!(settings.listen().to_string(), "[::1]:5463");
/// let data = started_in.join(".kinegraph/dev.db");
/// assert_eq!(settings.store(), &Store::Sqlite { data });
/// ```
pub fn read(given: &Given<'_>) -> Result<Settings, NotRead> {
    let (store, others) = read_serving(given, Serving::AsSettingsSay)?;
    Ok(Settings { store, others })
}

/// Reads the settings that `given` gives over their defaults, as [`read`] does, for `migrate`, and returns the store that they name, which may be of any kind that settings §2 names: `store.kind` takes `postgres` too, whose own settings are read, and refused where they do not pass. Every other setting is read and judged as a start does (versions §3), and none is returned.
///
/// # Errors
///
/// As [`read`].
///
/// # Examples
///
/// ```
/// use kinegraph_settings::{AnyStore, Encryption, Given, read_store};
///
/// let given = Given {
///     config: None,
///     options: &[],
///     variables: &|name| match name {
///         "KINEGRAPH_STORE_KIND" => Some("postgres".into()),
///         "KINEGRAPH_STORE_URL" => Some("postgresql://kinegraph@db.example.com:5432/flows".into()),
///         _ => None,
///     },
///     folder: &|| None,
/// };
/// let AnyStore::Postgres(store) = read_store(&given).unwrap() else {
///     panic!("the store is in Postgres");
/// };
/// assert_eq!((store.host.as_str(), store.port), ("db.example.com", 5432));
/// assert_eq!((store.database.as_str(), store.schema.as_str()), ("flows", "kinegraph"));
/// assert_eq!(store.encryption, Encryption::Verified { ca: None });
/// ```
pub fn read_store(given: &Given<'_>) -> Result<AnyStore, NotRead> {
    read_serving(given, Serving::AsSettingsSay).map(|(store, _)| store)
}

/// Reads the settings that `given` gives over their defaults, as [`read`] does, for `dev` over the project's folder `project` (project §5): `dev` serves in development alone, so a `mode` of `production` is refused among the start's refusals, as the first setting's, and is not taken, so that the others are read as in development; and where no layer gives `store.data`, its default is read from `project`, in place of the folder that the program was started in. A `store.data` that a layer gives is read as every path is.
///
/// # Errors
///
/// As [`read`], with `mode` among the settings that do not pass where it says `production`.
///
/// # Examples
///
/// ```
/// use kinegraph_settings::{Given, Store, read_in_project};
///
/// let started_in = std::env::temp_dir();
/// let project = started_in.join("refunds");
/// let given = Given {
///     config: None,
///     options: &[],
///     variables: &|_| None,
///     folder: &|| Some(started_in.clone()),
/// };
/// let settings = read_in_project(&given, &project).unwrap();
/// let data = project.join(".kinegraph/dev.db");
/// assert_eq!(settings.store(), &Store::Sqlite { data });
/// ```
pub fn read_in_project(given: &Given<'_>, project: &Path) -> Result<Settings, NotRead> {
    let (store, others) = read_serving(given, Serving::InProject(project))?;
    Ok(Settings { store, others })
}

/// What a start serves in.
#[derive(Clone, Copy)]
enum Serving<'p> {
    /// The mode that its settings say, as `serve` does, and as `migrate` reads them.
    AsSettingsSay,
    /// Development alone, with the default of `store.data` in the project's folder that it holds, as `dev` serves a project.
    InProject(&'p Path),
}

impl Serving<'_> {
    /// Returns the default of `store.data`: [`DATA`] as it is, read from the folder that the program was started in, or under the project's folder, where the start serves one.
    fn data(self) -> PathBuf {
        match self {
            Self::AsSettingsSay => PathBuf::from(DATA),
            Self::InProject(project) => project.join(DATA),
        }
    }
}

/// Reads the settings that `given` gives over their defaults, refusing `production` where the start serves in development alone, and returns the store, as `S` reads it, and every other setting.
fn read_serving<S: Stored>(
    given: &Given<'_>,
    serving: Serving<'_>,
) -> Result<(S, Others), NotRead> {
    let mut refusals = Vec::new();
    let written = match given.config {
        Some(named) => {
            written(named, given.folder, S::reads, &mut refusals).map_err(NotRead::File)?
        }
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
    let mode = developing(mode, serving, &mut reading.refusals);
    let production = match &mode {
        Ok(Read {
            value: Mode::Production,
            layer: _,
        }) => true,
        Ok(Read {
            value: Mode::Development,
            layer: _,
        })
        | Err(Refused) => false,
    };
    let listened = if production {
        Read {
            value: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, PORT)),
            layer: Layer::Mode,
        }
    } else {
        Read {
            value: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, PORT)),
            layer: Layer::Default,
        }
    };
    let listen = (reading.given(&LISTEN)).map(|listen| listen.unwrap_or(listened));
    let address = reading.given(&ADDRESS);
    let kept = S::told(&mut reading, (!production).then(|| serving.data()));
    let told = reading.runner(mode.as_ref().ok().map(|mode| mode.value));
    let credentials = reading.credentials();
    let Reading { mut refusals, .. } = reading;
    let ruled = Ruled {
        mode: mode.as_ref().ok(),
        listen: listen.as_ref().ok(),
        credentials: credentials.as_ref().ok(),
    };
    check(&ruled, &mut refusals);
    let store = S::stored(&kept, mode.as_ref().ok(), given.folder, &mut refusals);
    let runner = runner(&told, given.folder, &mut refusals);
    match (mode, listen, address, store, runner, credentials) {
        (Ok(mode), Ok(listen), Ok(address), Some(store), Some(runner), Ok(credentials))
            if refusals.is_empty() =>
        {
            let others = Others {
                mode,
                listen,
                address,
                runner,
                credentials,
            };
            Ok((store, others))
        }
        _ => Err(NotRead::Refused(refusals)),
    }
}

/// Returns `mode`, refused, and the refusal put in `refusals`, where it says `production` and the start serves in development alone, as `serving` says.
fn developing(
    mode: Result<Read<Mode>, Refused>,
    serving: Serving<'_>,
    refusals: &mut Vec<SettingRefusal>,
) -> Result<Read<Mode>, Refused> {
    match (mode, serving) {
        (
            Ok(Read {
                value: Mode::Production,
                layer,
            }),
            Serving::InProject(_),
        ) => {
            let change = IN_DEVELOPMENT.to_owned();
            refusals.push(SettingRefusal::new(MODE.name, layer, change));
            Err(Refused)
        }
        (mode, Serving::AsSettingsSay | Serving::InProject(_)) => mode,
    }
}

/// That a layer's value of a setting was refused, and the refusal put among the start's.
pub(crate) struct Refused;

/// A start's reading of its settings: what it was given, what the file writes that is not read yet, and what it has refused.
pub(crate) struct Reading<'r, 'g> {
    /// What the start was given.
    given: &'r Given<'g>,
    /// What the file writes.
    pub(crate) written: Written,
    /// What the start has refused so far.
    pub(crate) refusals: Vec<SettingRefusal>,
}

impl Reading<'_, '_> {
    /// Returns the value of `setting` that the last layer of the file, its variable and its option gives, or none where none gives one. A variable whose option is given is not read (command line §6, §9).
    ///
    /// # Errors
    ///
    /// [`Refused`] where any of them gives one that it does not take, each such refusal put among the start's.
    pub(crate) fn given<T: Takes>(
        &mut self,
        setting: &Setting,
    ) -> Result<Option<Read<T>>, Refused> {
        let file = (self.written.take(setting.name)).map(|value| (Layer::File, T::written(&value)));
        let option = (setting.option).and_then(|option| {
            let given = self.given.options.iter();
            let (_, text) = given.copied().find(|(name, _)| *name == option)?;
            Some((Layer::Option, T::text(text)))
        });
        let variable = (setting.variable)
            .filter(|_| option.is_none())
            .and_then(|variable| (self.given.variables)(variable))
            .map(|text| (Layer::Variable, text.to_str().and_then(T::text)));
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

    /// Returns the value of `setting` that a layer gives, as [`Reading::given`] reads it, or else `default`, from its default, where it has one, and none, from the mode, where it has none, as in production.
    ///
    /// # Errors
    ///
    /// [`Refused`] where a layer gives one that it does not take, each such refusal put among the start's.
    pub(crate) fn given_or<T: Takes>(
        &mut self,
        setting: &Setting,
        default: Option<T>,
    ) -> Result<Read<Option<T>>, Refused> {
        let given = self.given::<T>(setting)?;
        Ok(match (given, default) {
            (Some(Read { value, layer }), _) => Read {
                value: Some(value),
                layer,
            },
            (None, Some(value)) => Read {
                value: Some(value),
                layer: Layer::Default,
            },
            (None, None) => Read {
                value: None,
                layer: Layer::Mode,
            },
        })
    }

    /// Returns the listed credentials that the file writes, or none, which is their default.
    ///
    /// # Errors
    ///
    /// [`Refused`] where any of them is refused, each refusal put among the start's.
    fn credentials(&mut self) -> Result<Read<Listed>, Refused> {
        let Some(value) = self.written.take(CREDENTIALS.name) else {
            let layer = Layer::Default;
            return Ok(Read {
                value: Listed::default(),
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
fn not_taken<T: Takes>(setting: &Setting, layer: Layer) -> SettingRefusal {
    let takes = T::TAKES;
    let in_file = || format!("Write `{}` in the file as {takes}.", setting.name);
    let change = match layer {
        Layer::Variable => setting.variable.map_or_else(in_file, |variable| {
            format!("Set `{variable}` to {takes}, or unset it.")
        }),
        Layer::Option => {
            (setting.option).map_or_else(in_file, |option| format!("Give `{option}` {takes}."))
        }
        Layer::Default | Layer::Mode | Layer::File => in_file(),
    };
    SettingRefusal::new(setting.name, layer, change)
}
