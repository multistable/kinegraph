// SPDX-License-Identifier: Apache-2.0
//! A `postgres` store, as the six settings that are its own say it (settings §2), and what a leaf that reads them refuses of them (settings §4): a store with no `store.url` (3), a `store.url` that turns the verification of the database off in production (2), and a `store.ca` or a `store.password_file` that cannot be read (8).
//!
//! The settings are judged by their forms and by their files alone: no database is reached. The file of the password is opened to learn that it can be read, and nothing of it is kept, since whoever connects reads it at each connection (settings §1). A `store.ca` beside a `store.url` that turns the verification off refuses nothing, and verifies nothing: it is read as any file that a setting names, and is not among what [`Encryption::Disabled`] holds.

use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::time::Duration;

use reach::is_host_and_port;
use serde_json::{Value, json};

use crate::layer::{Read, opened, or};
use crate::read::{Reading, Refused};
use crate::readable::readable;
use crate::store::is_given;
use crate::table::{
    STORE_CA, STORE_KIND, STORE_PASSWORD_FILE, STORE_POOL, STORE_SCHEMA, STORE_TIMEOUT, STORE_URL,
    Setting,
};
use crate::takes::{HOST, PORT, Takes};
use crate::{Layer, Mode, SettingRefusal};

/// The schema of a `postgres` store unless it is given another.
const SCHEMA: &str = "kinegraph";

/// How many connections to its database are held unless the settings say another count.
const POOL: u16 = 8;

/// The most connections to its database that the settings may say.
const MOST_CONNECTIONS: u16 = 64;

/// The most seconds that one call to its database may take, its wait for a connection among them, unless the settings say another number.
const TIMEOUT: u16 = 10;

/// The most seconds that the settings may say.
const MOST_SECONDS: u16 = 300;

/// The most bytes of the name of a user, of a database or of a schema: those that Postgres keeps of any name. It cuts a longer one there, so two names that begin alike would be one.
const NAME_BYTES: usize = 63;

/// The query of `store.url` that turns encryption, and with it the verification of the database, off: the one that it may hold.
const DISABLED: &str = "sslmode=disable";

/// A `postgres` store: the database that `store.url` names, and how it is reached. It holds no password, but the file of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Postgres {
    /// The user that the database is asked as: 1 to 63 bytes.
    pub user: String,
    /// The database's host: its name, or its IP address, an IPv6 one with no brackets.
    pub host: String,
    /// The port at which the database listens.
    pub port: u16,
    /// The database's name: 1 to 63 bytes.
    pub database: String,
    /// Whether each connection is encrypted, and against what the database is verified.
    pub encryption: Encryption,
    /// The file that holds the user's password, where `store.password_file` gives one.
    pub password_file: Option<PathBuf>,
    /// The name of the schema in which the store's tables are: 1 to 63 bytes, none of them 0.
    pub schema: String,
    /// How many connections to the database are held: 1 to 64.
    pub pool: NonZeroUsize,
    /// The most that one call to the database may take, its wait for a connection among them: 1 to 300 seconds.
    pub timeout: Duration,
}

/// Whether a connection to the database of a `postgres` store is encrypted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Encryption {
    /// It is, and the database's certificate and its name are verified.
    Verified {
        /// The file of certificates against which the database's is verified, where `store.ca` gives one, in place of the system's own.
        ca: Option<PathBuf>,
    },
    /// It is not, since `store.url` says `sslmode=disable`.
    Disabled,
}

/// The database that `store.url` names: its user, its host, its port and its name, and whether a connection to it is encrypted.
pub(crate) struct Url {
    /// The user.
    user: String,
    /// The host, with no brackets.
    host: String,
    /// The port.
    port: u16,
    /// The database's name.
    database: String,
    /// Whether the query leaves encryption on.
    encrypted: bool,
}

impl Takes for Url {
    const TAKES: &'static str = "`postgresql://<user>@<host>:<port>/<database>`, with a user and a database of 1 to 63 bytes each, and with no password, no `%` and no query but `sslmode=disable`";

    fn schema() -> Value {
        let name = format!(r"[^\s:/?#\[\]@%]{{1,{NAME_BYTES}}}");
        let query = DISABLED;
        json!({
            "type": "string",
            "pattern": format!(r"^postgresql://{name}@{HOST}:{PORT}/{name}(\?{query})?$"),
        })
    }

    /// Returns what `text` names, where it is of the form of [`Url::TAKES`]: a user and a database, each a name that [`is_name`] takes; and a host and a port, as [`is_host_and_port`] takes them.
    fn text(text: &str) -> Option<Self> {
        let rest = text.strip_prefix("postgresql://")?;
        let (rest, encrypted) = match rest.split_once('?') {
            None => (rest, true),
            Some((rest, DISABLED)) => (rest, false),
            Some(_) => return None,
        };
        let (user, rest) = rest.split_once('@')?;
        let (place, database) = rest.split_once('/')?;
        if !(is_name(user) && is_name(database) && is_host_and_port(place)) {
            return None;
        }
        let (host, port) = place.rsplit_once(':')?;
        let host = (host.strip_prefix('['))
            .and_then(|host| host.strip_suffix(']'))
            .unwrap_or(host);
        Some(Self {
            user: user.to_owned(),
            host: host.to_owned(),
            port: port.parse().ok()?,
            database: database.to_owned(),
            encrypted,
        })
    }
}

/// Returns whether `text` names a user or a database as `store.url` writes one: 1 to [`NAME_BYTES`] bytes, and no character of it white space or a control character, none that parts a URL, and no `%`, which would write a character by its code: a name is read as it is written.
fn is_name(text: &str) -> bool {
    (1..=NAME_BYTES).contains(&text.len())
        && !text
            .chars()
            .any(|char| char.is_whitespace() || char.is_control() || ":/?#[]@%".contains(char))
}

/// The name of a schema of the database.
pub(crate) struct SchemaName(String);

impl Takes for SchemaName {
    const TAKES: &'static str = "a text of 1 to 63 bytes in UTF-8, with no U+0000";

    fn schema() -> Value {
        json!({"type": "string", "minLength": 1, "maxLength": NAME_BYTES})
    }

    fn text(text: &str) -> Option<Self> {
        ((1..=NAME_BYTES).contains(&text.len()) && !text.contains('\0'))
            .then(|| Self(text.to_owned()))
    }
}

/// How many connections to the database are held.
pub(crate) struct Connections(u16);

impl Takes for Connections {
    const TAKES: &'static str = "an integer from 1 to 64";

    fn schema() -> Value {
        json!({"type": "integer", "minimum": 1, "maximum": MOST_CONNECTIONS})
    }

    fn text(text: &str) -> Option<Self> {
        whole(text).and_then(Self::counted)
    }

    fn written(value: &toml::Value) -> Option<Self> {
        value.as_integer().and_then(Self::counted)
    }
}

impl Connections {
    /// Returns the count that `number` is, where the setting takes it.
    fn counted(number: i64) -> Option<Self> {
        within(number, MOST_CONNECTIONS).map(Self)
    }
}

/// The most seconds that one call to the database may take, its wait for a connection among them.
pub(crate) struct Seconds(u16);

impl Takes for Seconds {
    const TAKES: &'static str = "an integer from 1 to 300";

    fn schema() -> Value {
        json!({"type": "integer", "minimum": 1, "maximum": MOST_SECONDS})
    }

    fn text(text: &str) -> Option<Self> {
        whole(text).and_then(Self::counted)
    }

    fn written(value: &toml::Value) -> Option<Self> {
        value.as_integer().and_then(Self::counted)
    }
}

impl Seconds {
    /// Returns the seconds that `number` counts, where the setting takes it.
    fn counted(number: i64) -> Option<Self> {
        within(number, MOST_SECONDS).map(Self)
    }
}

/// Returns `number` where it is from 1 to `most`.
fn within(number: i64, most: u16) -> Option<u16> {
    let number = u16::try_from(number).ok()?;
    (1..=most).contains(&number).then_some(number)
}

/// Returns the integer that `text` writes in digits alone, with no sign and no leading zero.
fn whole(text: &str) -> Option<i64> {
    let digits = !text.starts_with('0') && text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

/// The settings of a `postgres` store as they are read, each from its last layer, or refused.
pub(crate) struct Told {
    /// `store.url`, where it is given.
    url: Result<Option<Read<Url>>, Refused>,
    /// `store.ca`, where it is given.
    ca: Result<Option<Read<PathBuf>>, Refused>,
    /// `store.password_file`, where it is given.
    password_file: Result<Option<Read<PathBuf>>, Refused>,
    /// `store.schema`.
    schema: Result<Read<SchemaName>, Refused>,
    /// `store.pool`.
    pool: Result<Read<Connections>, Refused>,
    /// `store.timeout`.
    timeout: Result<Read<Seconds>, Refused>,
}

impl Told {
    /// Returns each of them that was read with no refusal and is given, with the layer that gave it, in the order of settings §2.
    pub(crate) fn given(&self) -> Vec<(&'static Setting, Layer)> {
        let schema = self.schema.as_ref().ok().map(|read| read.layer);
        let pool = self.pool.as_ref().ok().map(|read| read.layer);
        let timeout = self.timeout.as_ref().ok().map(|read| read.layer);
        [
            (&STORE_URL, opened(&self.url)),
            (&STORE_CA, opened(&self.ca)),
            (&STORE_PASSWORD_FILE, opened(&self.password_file)),
            (&STORE_SCHEMA, schema),
            (&STORE_POOL, pool),
            (&STORE_TIMEOUT, timeout),
        ]
        .into_iter()
        .filter_map(|(setting, layer)| Some((setting, layer.filter(|layer| is_given(*layer))?)))
        .collect()
    }
}

impl Reading<'_, '_> {
    /// Returns the settings of a `postgres` store, each from the last layer that gives it, or from its default. Each value that a layer gives and that its setting does not take is refused among the start's.
    pub(crate) fn postgres(&mut self) -> Told {
        let layer = Layer::Default;
        let schema = Read {
            value: SchemaName(SCHEMA.to_owned()),
            layer,
        };
        let pool = Read {
            value: Connections(POOL),
            layer,
        };
        let timeout = Read {
            value: Seconds(TIMEOUT),
            layer,
        };
        Told {
            url: self.given(&STORE_URL),
            ca: self.given(&STORE_CA),
            password_file: self.given(&STORE_PASSWORD_FILE),
            schema: self.given(&STORE_SCHEMA).map(or(schema)),
            pool: self.given(&STORE_POOL).map(or(pool)),
            timeout: self.given(&STORE_TIMEOUT).map(or(timeout)),
        }
    }
}

/// Returns the `postgres` store that `told` says, `store.kind` given by `kind`, its files' paths read from the folder that `folder` gives where they are relative, and only then; or none, where a setting that it rests on was refused, or it breaks a rule, each such refusal put in `refusals`. A database that is not to be verified is refused where `mode`, which is none where it was refused, is production.
pub(crate) fn postgres(
    told: &Told,
    kind: Layer,
    mode: Option<Mode>,
    folder: &dyn Fn() -> Option<PathBuf>,
    refusals: &mut Vec<SettingRefusal>,
) -> Option<Postgres> {
    match &told.url {
        Ok(Some(url)) if mode == Some(Mode::Production) && !url.value.encrypted => {
            let change = "Leave `sslmode=disable` out of `store.url`, or run in `development`: in production the database's certificate and its name are verified.";
            refusals.push(SettingRefusal::new(
                STORE_URL.name,
                url.layer,
                change.to_owned(),
            ));
        }
        Ok(None) => {
            let change = "Give `store.url`, the database of a `postgres` store: it has no default.";
            refusals.push(SettingRefusal::new(
                STORE_KIND.name,
                kind,
                change.to_owned(),
            ));
        }
        Ok(Some(_)) | Err(Refused) => {}
    }
    let mut file = |setting, read: &Result<Option<Read<PathBuf>>, Refused>| match read {
        Ok(Some(path)) => readable(setting, path, folder, refusals).map(Some),
        Ok(None) => Ok(None),
        Err(Refused) => Err(Refused),
    };
    let ca = file(&STORE_CA, &told.ca).ok();
    let password_file = file(&STORE_PASSWORD_FILE, &told.password_file).ok();
    let url = &told.url.as_ref().ok()?.as_ref()?.value;
    let ca = ca?;
    Some(Postgres {
        user: url.user.clone(),
        host: url.host.clone(),
        port: url.port,
        database: url.database.clone(),
        encryption: if url.encrypted {
            Encryption::Verified { ca }
        } else {
            Encryption::Disabled
        },
        password_file: password_file?,
        schema: told.schema.as_ref().ok()?.value.0.clone(),
        pool: NonZeroUsize::new(told.pool.as_ref().ok()?.value.0.into())?,
        timeout: Duration::from_secs(told.timeout.as_ref().ok()?.value.0.into()),
    })
}
