// SPDX-License-Identifier: Apache-2.0
//! One request to the server and its reply, over a connection of its own: TCP, then TLS where the address is `https://`, then HTTP/1.1, which closes after the reply.
//!
//! TLS is rustls's, with ring's cryptography named by the client's own configuration: the library installs no provider for the process, so a program that installed another goes on using its own, and the client its own. The server's certificate and its name are verified against the certificates that `SSL_CERT_FILE` and `SSL_CERT_DIR` name among the variables that the worker is told, each file of a folder whatever its name, a link followed; where neither variable is given, against the machine's, as rustls-native-certs reads them, which honours the same two variables in the process's own environment. HTTP is hyper's, whose reader refuses a reply's head whole once it has read 64 KiB of it without its end, or where it holds more than 100 headers; so such a reply is unread with no status, where the Python package's reader gives the status that it read first. The head is bounded, and the body is read whole: no page bounds a reply, and the server is the one that the worker is told and trusts with its credential. The call's bound is what ends a body that does not end.
//!
//! What fails is a refusal as command line §5 says it: a connection that fails, or closes before the whole reply, is `server_unreachable`, a certificate that is not verified `server_unverified`, and what is not HTTP `reply_unread`.

use std::collections::HashMap;
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::sync::Arc;

use http_body_util::{BodyExt as _, Full};
use hyper::body::Bytes;
use hyper::header::{
    ACCEPT, AUTHORIZATION, CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, HOST, HeaderMap,
};
use hyper::{Method, Request, StatusCode};
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;
use tokio_rustls::TlsConnector;

use super::Refused;
use super::told::Address;

/// The most bytes of a reply's head that the reader takes, as the Python package's reader takes a line of 64 KiB.
const HEAD_BYTES: usize = 64 * 1024;

/// A reply as it came: its status, its headers and its body, read whole.
pub(crate) struct Replied {
    /// The reply's status.
    pub(crate) status: StatusCode,
    /// The reply's headers.
    pub(crate) headers: HeaderMap,
    /// The reply's body.
    pub(crate) body: Bytes,
}

/// What a request is: its address, its body and the credential that it presents.
pub(crate) struct Asked<'a> {
    /// The server's address.
    pub(crate) address: &'a Address,
    /// The request's path.
    pub(crate) path: String,
    /// The body, written.
    pub(crate) body: Vec<u8>,
    /// The credential to present, where there is one.
    pub(crate) credential: Option<String>,
}

/// Returns the TLS configuration of a worker's client: its own provider, ring's, and the certificates that verify a server.
pub(crate) fn configured(
    variables: &HashMap<OsString, OsString>,
) -> Result<Arc<ClientConfig>, rustls::Error> {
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

/// Returns the reply to one request, or the refusal where no reply came or it is not HTTP.
pub(crate) async fn exchanged(
    asked: Asked<'_>,
    tls: Option<&Result<Arc<ClientConfig>, rustls::Error>>,
) -> Result<Replied, Refused> {
    let address = asked.address;
    let failed = |why: &dyn std::fmt::Display| {
        Refused::unreachable(
            &address.written,
            &format!("the connection failed: {why}"),
            None,
        )
    };
    let mut request = Request::builder()
        .method(Method::POST)
        .uri(&asked.path)
        .header(HOST, &address.authority)
        .header(CONTENT_TYPE, "application/json")
        .header(ACCEPT, "application/json, application/problem+json")
        .header(CONTENT_LENGTH, asked.body.len())
        .header(CONNECTION, "close");
    if let Some(credential) = &asked.credential {
        request = request.header(AUTHORIZATION, format!("Bearer {credential}"));
    }
    let request = request
        .body(Full::new(Bytes::from(asked.body)))
        .map_err(|error| failed(&error))?;
    let stream = TcpStream::connect((address.host.as_str(), address.port))
        .await
        .map_err(|error| failed(&format!("{}:{}: {error}", address.host, address.port)))?;
    match tls {
        None => over(TokioIo::new(stream), request, address).await,
        Some(configuration) => {
            let configuration = configuration.as_ref().map_err(|error| failed(error))?;
            let name =
                ServerName::try_from(address.host.clone()).map_err(|error| failed(&error))?;
            let secured = TlsConnector::from(Arc::clone(configuration))
                .connect(name, stream)
                .await
                .map_err(|error| {
                    if unverified(&error) {
                        Refused::unverified(&address.written)
                    } else {
                        failed(&error)
                    }
                })?;
            over(TokioIo::new(secured), request, address).await
        }
    }
}

/// Returns whether a TLS handshake failed for the server's certificate, or its name.
fn unverified(error: &std::io::Error) -> bool {
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
        .is_some_and(|inner| matches!(inner, rustls::Error::InvalidCertificate(_)))
}

/// Returns the reply to a request over a connection that is open, read whole.
async fn over<I>(
    io: TokioIo<I>,
    request: Request<Full<Bytes>>,
    address: &Address,
) -> Result<Replied, Refused>
where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let refused = |error: &hyper::Error| {
        if error.is_parse() {
            Refused::unread(None)
        } else {
            Refused::unreachable(
                &address.written,
                &format!("the connection failed: {}", chained(error)),
                None,
            )
        }
    };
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
    let (parts, body) = response.into_parts();
    let body = body
        .collect()
        .await
        .map_err(|error| refused(&error))?
        .to_bytes();
    drop(driven);
    Ok(Replied {
        status: parts.status,
        headers: parts.headers,
        body,
    })
}

/// The task that drives a connection, which ends with the call: where the call is given up, as at its bound, the connection is dropped with it.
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
