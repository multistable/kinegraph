// SPDX-License-Identifier: Apache-2.0
//! The pool of a database's connections: made with no connection and no runtime, each connection made as it is first taken, on the runtime that takes it, its password read from its file at that moment, and verified where it is encrypted; and a take that waits for one within the limit of a call.

use std::cell::RefCell;
use std::fs;
use std::future::Future;
use std::io;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use deadpool_postgres::{Manager, ManagerConfig, PoolError, RecyclingMethod};
use rustls::{ClientConfig, RootCertStore};
use rustls_native_certs::ErrorKind;
use tokio::task::JoinHandle;
use tokio::time::{Instant, timeout};
use tokio_postgres::config::SslMode;
use tokio_postgres::{Client, Config, Error, NoTls};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::database::{Database, Encryption, Roots, Schema};
use crate::fault::{Fault, unconnected};
use crate::transaction::Connection;

/// What a session is asked as its connection is made, in the startup parameter `options`: that a transaction of it read only where nothing says that it writes, as the head of the crate says.
const READS_ONLY: &str = "-c default_transaction_read_only=on";

tokio::task_local! {
    /// Why the file of the password could not be read, where a connection that a take made could not be: the pool's package hands back the driver's error alone, so the opener says why here, for the take whose task it runs on.
    static UNREAD: RefCell<Option<String>>;
}

/// A pool of a database's connections, by the settings of a [`Database`].
///
/// A connection lives on the runtime that first took it, which drives it, so a pool is taken from one runtime: where that runtime ends, its connections are found closed, and others are made in their place.
pub struct Pool {
    /// The pool's package's pool.
    connections: deadpool_postgres::Pool,
    /// How long one call may take.
    limit: Duration,
    /// The store's schema.
    schema: Schema,
}

impl Pool {
    /// Makes the pool of the connections to `database`: it holds at most `connections` of them, each made as it is first taken, so making the pool opens none and needs no runtime. Where the connection is verified against a file of certificates, the file is read here, once.
    ///
    /// The pool's package checks a connection that it hands out again for no more than whether its driver has found it closed, and makes another in place of one that it has; its own timeouts are left unset, as [`Pool::take`] bounds the whole take.
    ///
    /// # Errors
    ///
    /// [`Fault::RootsUnread`] where the file of certificates cannot be read, is not in PEM or holds no certificate, and [`Fault::Failed`] where rustls refuses ring's protocols, which it never does.
    pub fn new(database: &Database) -> Result<Self, Fault> {
        let mut config = Config::new();
        config
            .user(&database.user)
            .host(&database.host)
            .port(database.port)
            .dbname(&database.name)
            .options(READS_ONLY);
        let tls = match &database.encryption {
            Encryption::Verified(roots) => {
                config.ssl_mode(SslMode::Require);
                Tls::Verified(MakeRustlsConnect::new(client(roots)?))
            }
            Encryption::Disabled => {
                config.ssl_mode(SslMode::Disable);
                Tls::Disabled
            }
        };
        let opener = Opener {
            tls,
            password: database.password_file.clone(),
        };
        let manager = Manager::from_connect(
            config,
            opener,
            ManagerConfig {
                recycling_method: RecyclingMethod::Fast,
            },
        );
        let pool = deadpool_postgres::Pool::builder(manager)
            .max_size(database.connections.get())
            .build()
            .map_err(|error| Fault::Failed {
                sqlstate: None,
                said: error.to_string(),
            })?;
        Ok(Self {
            connections: pool,
            limit: database.limit,
            schema: database.schema.clone(),
        })
    }

    /// Returns the store's schema.
    #[must_use]
    pub const fn schema(&self) -> &Schema {
        &self.schema
    }

    /// Takes a connection: a free one, or one made where the pool holds fewer than its count, waiting for one to be given back where it holds them all. The whole take is bounded by the pool's limit, and what it took is counted in the first call that the connection is asked. A connection that its driver has found closed is never handed out: another is made in its place.
    ///
    /// # Errors
    ///
    /// [`Fault::Waited`] where no connection was had within the limit; [`Fault::PasswordUnread`] where one was to be made and the file of the password could not be read; otherwise what making it met. Where the database answered with a code, that is [`Fault::Refused`], but [`Fault::CannotServe`], [`Fault::Locked`] or [`Fault::Unreachable`] where the code says that it cannot serve for now, that a lock is not to be had, or that the connection or its session is lost; and where it gave none, [`Fault::Unverified`], [`Fault::Unreachable`] or [`Fault::Failed`], as [`fault()`](crate::fault()) sorts it.
    pub async fn take(&self) -> Result<Connection, Fault> {
        let began = Instant::now();
        UNREAD
            .scope(RefCell::new(None), async {
                let taken = timeout(self.limit, self.connections.get()).await;
                let unread = UNREAD.with(RefCell::take);
                match (taken, unread) {
                    (Err(_) | Ok(Err(PoolError::Timeout(_))), _) => Err(Fault::Waited),
                    (Ok(Ok(object)), _) => {
                        Ok(Connection::held(object, self.limit, began.elapsed()))
                    }
                    (Ok(Err(_)), Some(said)) => Err(Fault::PasswordUnread { said }),
                    // It is met as a connection is made, and nowhere else: a free one that is found closed is dropped, and another is made.
                    (Ok(Err(PoolError::Backend(error))), None) => Err(unconnected(&error)),
                    (
                        Ok(Err(
                            error @ (PoolError::Closed
                            | PoolError::NoRuntimeSpecified
                            | PoolError::PostCreateHook(_)),
                        )),
                        None,
                    ) => Err(Fault::Failed {
                        sqlstate: None,
                        said: error.to_string(),
                    }),
                }
            })
            .await
    }
}

/// How the opener speaks to the database.
#[derive(Clone)]
enum Tls {
    /// Encrypted, through rustls, with the store's own configuration.
    Verified(MakeRustlsConnect),
    /// In plain.
    Disabled,
}

/// What makes each connection for the pool: it reads the password from its file, gives it to a copy of the driver's configuration, connects, and runs the connection's task on the runtime that takes it.
///
/// Where no file is named, the password is empty: Postgres holds no empty password and refuses one, so a database that asks for a password refuses it by its own code, as it refuses a wrong one, and one that asks for none is sent none. With no password at all, the driver would give up on this side as it is asked, and name its configuration in place of the password.
struct Opener {
    /// How it speaks to the database.
    tls: Tls,
    /// The file of the password, where there is one.
    password: Option<std::path::PathBuf>,
}

impl deadpool_postgres::Connect for Opener {
    fn connect(
        &self,
        config: &Config,
    ) -> Pin<Box<dyn Future<Output = Result<(Client, JoinHandle<()>), Error>> + Send + '_>> {
        let mut config = config.clone();
        let tls = self.tls.clone();
        let password = self.password.as_deref().map(password);
        Box::pin(async move {
            match password {
                Some(Ok(password)) => {
                    config.password(password);
                }
                Some(Err(error)) => {
                    let _ = UNREAD.try_with(|unread| unread.replace(Some(error.to_string())));
                    config = Config::new();
                }
                None => {
                    config.password("");
                }
            }
            match tls {
                Tls::Verified(tls) => {
                    let (client, connection) = config.connect(tls).await?;
                    Ok((client, tokio::spawn(async move { drop(connection.await) })))
                }
                Tls::Disabled => {
                    let (client, connection) = config.connect(NoTls).await?;
                    Ok((client, tokio::spawn(async move { drop(connection.await) })))
                }
            }
        })
    }
}

/// Returns the password that the file at `path` holds: its bytes, less one line's end at the last, `\n` or `\r\n`; or the system's error where it cannot be read.
///
/// Where it cannot be read, the opener connects with a configuration that names no host, which the driver refuses before it opens any socket, and the take reads why from [`UNREAD`].
fn password(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = fs::read(path)?;
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
    }
    Ok(bytes)
}

/// Returns the TLS configuration of the store's connections: ring's provider, named here, so nothing is installed for the process; and the certificates of `roots`.
fn client(roots: &Roots) -> Result<ClientConfig, Fault> {
    let certificates = match roots {
        Roots::File(path) => {
            let loaded = rustls_native_certs::load_certs_from_paths(Some(path), None);
            if let Some(error) = loaded.errors.first() {
                return Err(Fault::RootsUnread {
                    // The package's own words of a file that is not in PEM hold the bytes that it met, which may be the whole file.
                    said: if matches!(error.kind, ErrorKind::Pem(_)) {
                        format!("{} is not a file of certificates in PEM", path.display())
                    } else {
                        error.to_string()
                    },
                });
            }
            loaded.certs
        }
        Roots::Machine => rustls_native_certs::load_native_certs().certs,
    };
    let mut store = RootCertStore::empty();
    let (added, _) = store.add_parsable_certificates(certificates);
    if added == 0
        && let Roots::File(path) = roots
    {
        return Err(Fault::RootsUnread {
            said: format!("{} holds no certificate", path.display()),
        });
    }
    #[expect(
        deprecated,
        reason = "rustls deprecates ring's provider for its want of post-quantum key exchange; ring is the provider that this build takes"
    )]
    let provider = rustls::crypto::ring::default_provider();
    Ok(ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|error| Fault::Failed {
            sqlstate: None,
            said: error.to_string(),
        })?
        .with_root_certificates(store)
        .with_no_client_auth())
}
