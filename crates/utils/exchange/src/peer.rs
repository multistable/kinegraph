// SPDX-License-Identifier: Apache-2.0
//! A peer, the server at the other end of an exchange, and one exchange: a `POST` and its reply, or a `GET` and its reply, over a connection of its own.
//!
//! TLS is rustls's, with ring's cryptography named by the exchange's own configuration: nothing is installed for the process, so a program that installed another provider goes on using its own, and the exchange its own. The server's certificate and its name are verified against the certificates that `SSL_CERT_FILE` and `SSL_CERT_DIR` name among the variables that the peer is given, each file of a folder whatever its name, a link followed; where neither variable is given, against the machine's, as rustls-native-certs reads them, which honours the same two variables in the process's own environment. rustls takes a server's own certificate only where it says that it is no authority.
//!
//! HTTP is hyper's, whose reader refuses a reply's head whole once it has read 64 KiB of it without its end, or where it holds more than 100 headers, or a length that is no number: such a reply is not HTTP's, with no status. The head is bounded. The body of the reply to a `POST` is read whole: the server is the one that the caller names and trusts with its credential, and the caller's bound on time is what ends a body that does not end. That of the reply to a `GET` is read to the bound that the caller gives and no further, as it comes, whatever length the reply states. The body of a request is written whole before the reply is read, so a reply that a server gives before it has read the body, and then closes on it, may be lost as the body is written.

use std::collections::HashMap;
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::sync::Arc;

use http_body_util::{BodyExt as _, Full};
use hyper::body::{Bytes, Incoming};
use hyper::header::{
    ACCEPT, AUTHORIZATION, CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, HOST, HeaderMap, RETRY_AFTER,
};
use hyper::{Method, Request, Response};
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;
use tokio_rustls::TlsConnector;

use crate::Address;

/// The most bytes of a reply's head that the reader takes.
const HEAD_BYTES: usize = 64 * 1024;

/// A peer: the server at the other end of an exchange, by its address, with the TLS configuration that verifies it where the address is `https://`.
pub struct Peer {
    /// The server's address.
    address: Address,
    /// The TLS configuration, where the address is `https://`, or why none was made.
    tls: Option<Result<Arc<ClientConfig>, rustls::Error>>,
}

impl fmt::Debug for Peer {
    /// Writes the address alone.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Peer")
            .field("address", &self.address.written())
            .finish_non_exhaustive()
    }
}

/// A reply as it came: its status, the wait that its `Retry-After` header gives, and its body, read whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replied {
    /// The reply's status.
    pub status: u16,
    /// The wait that the reply's `Retry-After` header gives in whole seconds, where it gives one so (RFC 9110, `delay-seconds`); none for a date.
    pub retry_after_seconds: Option<u64>,
    /// The reply's body.
    pub body: Vec<u8>,
}

/// Why an exchange got no reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unreplied {
    /// The connection failed, or closed before the whole reply: why, in the words of io, rustls and hyper.
    Connection(String),
    /// The server's certificate, or its name, is not verified.
    Unverified,
    /// What came is not an HTTP reply.
    NotHttp,
}

/// Why a `GET` got no reply that its caller takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotGot {
    /// No reply came.
    Unreplied(Unreplied),
    /// The reply's body is longer than the caller takes, and was read no further.
    TooLong,
}

impl Peer {
    /// Returns the peer at `address`. Where it is `https://`, the certificates that verify it are read here, once: those that `SSL_CERT_FILE` and `SSL_CERT_DIR` name, where `variables` holds either, and where it holds neither, the machine's.
    #[must_use]
    pub fn new(address: Address, variables: &HashMap<OsString, OsString>) -> Self {
        let tls = address.is_secure().then(|| configured(variables));
        Self { address, tls }
    }

    /// Returns the server's address.
    #[must_use]
    pub const fn address(&self) -> &Address {
        &self.address
    }

    /// Returns the reply to one `POST` of `body`, a JSON text, at `path`, presenting `credential` where one is given, or why none came.
    ///
    /// The request names its host, its body's type and length, the two types of reply that it takes, `application/json` and `application/problem+json`, the credential as a bearer's, and that the connection closes after the reply. It names no origin.
    ///
    /// # Errors
    ///
    /// Returns [`Unreplied`] where no reply came, or what came is not HTTP's.
    pub async fn exchanged(
        &self,
        path: &str,
        body: Vec<u8>,
        credential: Option<&str>,
    ) -> Result<Replied, Unreplied> {
        let address = &self.address;
        let mut request = Request::builder()
            .method(Method::POST)
            .uri(path)
            .header(HOST, address.authority())
            .header(CONTENT_TYPE, "application/json")
            .header(ACCEPT, "application/json, application/problem+json")
            .header(CONTENT_LENGTH, body.len())
            .header(CONNECTION, "close");
        if let Some(credential) = credential {
            request = request.header(AUTHORIZATION, format!("Bearer {credential}"));
        }
        let request = request
            .body(Full::new(Bytes::from(body)))
            .map_err(|error| broken(&error))?;
        let (response, driven) = self.answered(request).await?;
        let (parts, body) = response.into_parts();
        let body = body.collect().await.map_err(|error| refused(&error))?;
        drop(driven);
        Ok(Replied {
            status: parts.status.as_u16(),
            retry_after_seconds: retry_after(&parts.headers),
            body: Vec::from(body.to_bytes()),
        })
    }

    /// Returns the reply to one `GET` of `path`, a path with its query where it has one, as [`Place::path`](crate::Place::path) gives it, whose body is of at most `longest` bytes, or why none that is taken came.
    ///
    /// The request names its host, and that the connection closes after the reply. It presents no credential, and names no type that it takes. A reply that sends the caller elsewhere is a reply as any other, and is not followed.
    ///
    /// # Errors
    ///
    /// Returns [`NotGot`] where no reply came, what came is not HTTP's, or its body is longer: nothing is read past the piece of it in which that is found.
    pub async fn got(&self, path: &str, longest: usize) -> Result<Replied, NotGot> {
        let request = Request::builder()
            .method(Method::GET)
            .uri(path)
            .header(HOST, self.address.authority())
            .header(CONNECTION, "close")
            .body(Full::new(Bytes::new()))
            .map_err(|error| NotGot::Unreplied(broken(&error)))?;
        let (response, driven) = self.answered(request).await.map_err(NotGot::Unreplied)?;
        let (parts, mut body) = response.into_parts();
        let mut read = Vec::new();
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|error| NotGot::Unreplied(refused(&error)))?;
            // A frame that holds no data holds the trailers, which say nothing here.
            let Ok(data) = frame.into_data() else {
                continue;
            };
            if data.len() > longest.saturating_sub(read.len()) {
                return Err(NotGot::TooLong);
            }
            read.extend_from_slice(&data);
        }
        drop(driven);
        Ok(Replied {
            status: parts.status.as_u16(),
            retry_after_seconds: retry_after(&parts.headers),
            body: read,
        })
    }

    /// Returns the reply to `request`, its body still to come, over a connection of its own, which ends as what drives it is dropped; or why none came.
    async fn answered(
        &self,
        request: Request<Full<Bytes>>,
    ) -> Result<(Response<Incoming>, Driven), Unreplied> {
        let address = &self.address;
        let stream = TcpStream::connect((address.host(), address.port()))
            .await
            .map_err(|error| broken(&format!("{}:{}: {error}", address.host(), address.port())))?;
        match &self.tls {
            None => over(TokioIo::new(stream), request).await,
            Some(configuration) => {
                let configuration = configuration.as_ref().map_err(|error| broken(error))?;
                let name = ServerName::try_from(address.host().to_owned())
                    .map_err(|error| broken(&error))?;
                let secured = TlsConnector::from(Arc::clone(configuration))
                    .connect(name, stream)
                    .await
                    .map_err(|error| {
                        if unverified(&error) {
                            Unreplied::Unverified
                        } else {
                            broken(&error)
                        }
                    })?;
                over(TokioIo::new(secured), request).await
            }
        }
    }
}

/// Returns why a connection got no reply: it failed, as `why` says.
fn broken(why: &dyn fmt::Display) -> Unreplied {
    Unreplied::Connection(why.to_string())
}

/// Returns the TLS configuration of an exchange: its own provider, ring's, and the certificates that verify a server.
fn configured(variables: &HashMap<OsString, OsString>) -> Result<Arc<ClientConfig>, rustls::Error> {
    let file = variables.get(OsStr::new("SSL_CERT_FILE"));
    let dirs = variables.get(OsStr::new("SSL_CERT_DIR"));
    let certificates = if file.is_some() || dirs.is_some() {
        let mut found =
            rustls_native_certs::load_certs_from_paths(file.map(std::path::Path::new), None).certs;
        for dir in dirs.into_iter().flat_map(std::env::split_paths) {
            if !dir.as_os_str().is_empty() {
                found.extend(rustls_native_certs::load_certs_from_paths(None, Some(&dir)).certs);
            }
        }
        found
    } else {
        rustls_native_certs::load_native_certs().certs
    };
    let mut roots = RootCertStore::empty();
    #[expect(
        deprecated,
        reason = "rustls deprecates ring's provider for its want of post-quantum key exchange; ring is the provider that this build takes"
    )]
    let provider = rustls::crypto::ring::default_provider();
    let _ = roots.add_parsable_certificates(certificates);
    Ok(Arc::new(
        ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()?
            .with_root_certificates(roots)
            .with_no_client_auth(),
    ))
}

/// Returns whether a TLS handshake failed for the server's certificate, or its name.
fn unverified(error: &std::io::Error) -> bool {
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
        .is_some_and(|inner| matches!(inner, rustls::Error::InvalidCertificate(_)))
}

/// Returns why a connection got no reply, where HTTP says `error` of it.
fn refused(error: &hyper::Error) -> Unreplied {
    if error.is_parse() {
        Unreplied::NotHttp
    } else {
        broken(&chained(error))
    }
}

/// Returns the reply to a request over a connection that is open, its body still to come, and what drives the connection.
async fn over<I>(
    io: TokioIo<I>,
    request: Request<Full<Bytes>>,
) -> Result<(Response<Incoming>, Driven), Unreplied>
where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sender, connection) = hyper::client::conn::http1::Builder::new()
        .max_buf_size(HEAD_BYTES)
        .handshake(io)
        .await
        .map_err(|error| refused(&error))?;
    let driven = Driven(tokio::spawn(connection));
    let response = sender
        .send_request(request)
        .await
        .map_err(|error| refused(&error))?;
    Ok((response, driven))
}

/// Returns the wait that a `Retry-After` header gives in whole seconds, where it is written so.
fn retry_after(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|value| value.parse().ok())
}

/// The task that drives a connection, which ends with the exchange: where the exchange is given up, as at its caller's bound, the connection is dropped with it.
struct Driven(JoinHandle<Result<(), hyper::Error>>);

impl Drop for Driven {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Returns an error's sentence and those of the errors under it, joined by colons.
fn chained(error: &dyn Error) -> String {
    let mut said = error.to_string();
    let mut under = error.source();
    while let Some(cause) = under {
        said.push_str(": ");
        said.push_str(&cause.to_string());
        under = cause.source();
    }
    said
}

/// Returns the path of a call in a space (API §1): `/v1/spaces/`, the space's name as [`quoted`] writes it, the context's name and the call's name, each a segment, as the caller names them.
///
/// # Examples
///
/// ```
/// assert_eq!(kinegraph_exchange::call_path("a/b", "runs", "start"), "/v1/spaces/a%2Fb/runs/start");
/// ```
#[must_use]
pub fn call_path(space: &str, context: &str, call: &str) -> String {
    format!("/v1/spaces/{}/{context}/{call}", quoted(space))
}

/// Returns a space's name as one segment of a call's path (API §1): each byte but a letter, a digit and `-._~` written as `%` and its two hexadecimal digits.
///
/// # Examples
///
/// ```
/// assert_eq!(kinegraph_exchange::quoted("team-a_2"), "team-a_2");
/// assert_eq!(kinegraph_exchange::quoted("a/b c"), "a%2Fb%20c");
/// ```
#[must_use]
pub fn quoted(space: &str) -> String {
    space
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}
