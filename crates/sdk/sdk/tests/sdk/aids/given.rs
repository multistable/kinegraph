// SPDX-License-Identifier: Apache-2.0
//! What the tests of a worker and its server share beside the test server: the runtime that a call runs on, the variables that a worker is told, a job that it is handed, a beat of it and how it names its attempt, a folder for a test's files, and the certificate of a server over TLS, which `openssl` makes for the test.
//!
//! The library's own tests of its worker read this file too, beside the loop, as they read the test server's: it names nothing of the library, so that both trees build it.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use runs::Instant;
use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use serde_json::{Value, json};

/// The variable of the environment that names the file which holds a worker's credential.
pub(crate) const CREDENTIAL_FILE: &str = "KINEGRAPH_CREDENTIAL_FILE";

/// Returns what a future gives, run to its end on a runtime of one thread with tokio's sockets and time.
pub(crate) fn ran<F: Future>(work: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(work)
}

/// Returns the variables that a worker is told, of the names and values given.
pub(crate) fn told(pairs: &[(&str, &str)]) -> HashMap<OsString, OsString> {
    pairs
        .iter()
        .map(|(name, value)| (OsString::from(name), OsString::from(value)))
        .collect()
}

/// How a worker names the attempt at a job that `job` makes in what it says: its run, its node and the SHA-256 of its tag.
pub(crate) const NAMED: &str =
    "run `r1`, node `n1`, tag 628b49d96dcde97a430dd4f597705899e09a968f793491e4b704cae33a40dc02";

/// Returns the instant that is the seconds given away, as a job's deadline is written.
pub(crate) fn instant(seconds: f64) -> String {
    #[expect(
        clippy::disallowed_methods,
        reason = "a deadline is an instant of the wall's clock, as the engine writes one"
    )]
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let epoch: Instant = "1970-01-01T00:00:00Z".parse().unwrap();
    epoch
        .later_by(since + Duration::from_secs_f64(seconds))
        .to_string()
}

/// Returns the first attempt at a job of a kind, with the deadline, the configuration and the reads of secrets given, or half a minute away, an order's, and none.
pub(crate) fn job(
    key: &str,
    kind: &str,
    deadline: Option<String>,
    config: Option<Value>,
    reads: &[(&str, &str)],
) -> Value {
    let (name, version) = kind.split_once('@').unwrap();
    json!({
        "key": key,
        "attempt": 1,
        "kind": name,
        "version": version,
        "run": "r1",
        "node": "n1",
        "tag": "t1",
        "space": "shop",
        "given": {"config": config.unwrap_or_else(|| json!({"order_id": "o1"}))},
        "secrets": reads.iter().map(|(name, at)| json!({"name": name, "at": at})).collect::<Vec<_>>(),
        "deadline": deadline.unwrap_or_else(|| instant(30.0)),
        "trace": format!("00-{}-{}-01", "1".repeat(32), "2".repeat(16)),
    })
}

/// Returns the body of a beat of the job `k1`'s first attempt.
pub(crate) fn beat_body() -> Value {
    json!({"protocol": 1, "key": "k1", "attempt": 1})
}

/// A folder of a test's own, under the system's folder for temporary files, which is removed with it. It is not under the build's folder for tests, which cargo names to the integration tree alone, as the library's own tests read this file too.
pub(crate) struct Folder(PathBuf);

impl Folder {
    /// Makes an empty folder that no other test holds.
    pub(crate) fn new() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "kinegraph-sdk-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// Returns the folder's path.
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    /// Writes the secret `name` of the space `shop`, its file holding the bytes given, where the folder is one of secrets.
    pub(crate) fn holds(&self, name: &str, bytes: &[u8]) -> &Self {
        let space = self.0.join("shop");
        std::fs::create_dir_all(&space).unwrap();
        std::fs::write(space.join(name), bytes).unwrap();
        self
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Returns the TLS configuration of a test server whose certificate, made for the test by `openssl`, names the name given as `subjectAltName` writes it, and the path of the certificate. The certificate says that it is no authority, as a server's own must for rustls to take it. No system holds it.
pub(crate) fn certified(folder: &Folder, name: &str) -> (Arc<ServerConfig>, PathBuf) {
    let key = folder.path().join("key.pem");
    let certificate = folder.path().join("certificate.pem");
    let made = Command::new("openssl")
        .args([
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:prime256v1",
        ])
        .args(["-nodes", "-subj", "/CN=localhost", "-addext"])
        .arg(format!("subjectAltName={name}"))
        .args(["-addext", "basicConstraints=critical,CA:FALSE"])
        .args(["-days", "1", "-keyout"])
        .arg(&key)
        .arg("-out")
        .arg(&certificate)
        .output()
        .expect("the TLS tests make their certificate with the system's `openssl`, which is to be found on the path");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let chain = CertificateDer::pem_file_iter(&certificate)
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let key = PrivateKeyDer::from_pem_file(&key).unwrap();
    #[expect(
        deprecated,
        reason = "ring's provider is the one that the library takes"
    )]
    let provider = rustls::crypto::ring::default_provider();
    let configuration = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .unwrap();
    (Arc::new(configuration), certificate)
}
