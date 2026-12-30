// SPDX-License-Identifier: Apache-2.0
//! Where a Postgres database is, as typed values and never as the text of an address: its user, host, port and name, whether a connection to it is encrypted, the file of its password, the schema of the store, how many connections a pool holds and how long one call may take.

use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::time::Duration;

/// The most bytes of a name that Postgres keeps: a longer one it cuts there, so two names that begin alike would be one.
const NAME_BYTES: usize = 63;

/// Where a Postgres database is, and how a pool reaches it. The settings make it; nothing here reads a setting, a variable or the text of an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Database {
    /// The user that the connections log in as.
    pub user: String,
    /// The host: a name, which a verified connection checks the certificate against, or an IP address.
    pub host: String,
    /// The port.
    pub port: u16,
    /// The database's name.
    pub name: String,
    /// Whether a connection is encrypted, and against what it is verified.
    pub encryption: Encryption,
    /// The file that holds the user's password, read each time a connection is made; none where the database asks for no password. One that asks for a password all the same is sent an empty one, and refuses it.
    pub password_file: Option<PathBuf>,
    /// The schema in which the store's tables are.
    pub schema: Schema,
    /// How many connections the pool holds at most.
    pub connections: NonZeroUsize,
    /// How long one call to the database may take before it is given up: a take, which waits for a connection or makes one, and each call of a transaction, the time that the take took counted in the first. A move's calls alone have no limit, since a move takes as long as what the store holds asks.
    pub limit: Duration,
}

/// Whether a connection to the database is encrypted: one of two cases, matched whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Encryption {
    /// Encrypted, with the database's certificate and its name verified against `Roots`; a database that offers no encryption, or that is not verified, is refused, and is sent nothing in plain.
    Verified(Roots),
    /// Not encrypted, as an address's `sslmode=disable` alone asks.
    Disabled,
}

/// The certificates against which a database's certificate is verified.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Roots {
    /// Those of a file in PEM, in place of the machine's own.
    File(PathBuf),
    /// The machine's, as rustls-native-certs reads them, which honours `SSL_CERT_FILE` and `SSL_CERT_DIR` in the process's environment.
    Machine,
}

/// A schema of the database, by its name, and the one way to write a table's name in it: the schema's name quoted once, so that no statement rests on a session's `search_path`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    /// Its name, as given.
    name: String,
    /// Its name as an identifier quoted by Postgres's rule: between double quotes, each double quote in it doubled.
    quoted: String,
}

impl Schema {
    /// Returns the schema named `name`; none where the name is empty, holds the byte 0, which no name of Postgres's holds, or is longer than the 63 bytes that Postgres keeps of a name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        (!name.is_empty() && name.len() <= NAME_BYTES && !name.contains('\0')).then(|| Self {
            name: name.to_owned(),
            quoted: format!("\"{}\"", name.replace('"', "\"\"")),
        })
    }

    /// Returns the schema's name, as given.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the schema's name as a statement writes it, quoted.
    #[must_use]
    pub fn quoted(&self) -> &str {
        &self.quoted
    }

    /// Returns the name of the table `table` in this schema, as a statement writes it: the quoted schema, a dot, and `table` as it is given, which an adapter writes as one of its own fixed names.
    #[must_use]
    pub fn table(&self, table: &str) -> String {
        format!("{}.{table}", self.quoted)
    }
}
