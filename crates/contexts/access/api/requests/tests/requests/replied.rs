// SPDX-License-Identifier: Apache-2.0
//! A route's reply as a test reads it, and what a request is sent within and judged by: the listener's bounds, the space `shop`, a runtime of one thread, a listed credential of a role for `shop` and what knows those of the roles that a test names, a reply's status, headers and body, and a problem's reason and details. It is access's `requests`' tests' own, since every route reads its requests through `requests`; the tests of each crate of routes include this file by its path, as they include a port's adapter, and name the crates as this file does. A test that needs another bound states that member alone over [`BOUNDS`].

use std::future::Future;
use std::time::Duration;

use access::{Role, Space};
use at_once::at_once;
use http_body_util::{BodyExt as _, Full};
use hyper::Response;
use hyper::body::Bytes;
use hyper::header::HeaderMap;
use listen::Bounds;
use principals::{Gate, Listed, ListedCredential, Mode, Spaces};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

/// The listener's bounds, within which the judge reads a body off.
pub(crate) const BOUNDS: Bounds = Bounds {
    head: 16_384,
    head_time: Duration::from_secs(1),
    body: 4_096,
    body_time: Duration::from_secs(1),
    connections: 1,
    drain_time: Duration::from_secs(1),
};

/// A reply, as a test reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Replied {
    /// Its status.
    pub(crate) status: u16,
    /// Its headers.
    pub(crate) headers: HeaderMap,
    /// Its body.
    pub(crate) body: Vec<u8>,
}

impl Replied {
    /// Returns its body, read as JSON.
    pub(crate) fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }

    /// Returns the reason of a problem, and its details.
    pub(crate) fn problem(&self) -> (String, Value) {
        let problem = self.json();
        assert_eq!(
            self.headers["content-type"], "application/problem+json",
            "{problem}"
        );
        assert_eq!(problem["status"], self.status, "{problem}");
        (
            problem["reason"].as_str().unwrap().to_owned(),
            problem["details"].clone(),
        )
    }
}

/// Returns `reply` as a test reads it.
pub(crate) fn replied(reply: Response<Full<Bytes>>) -> Replied {
    let (parts, body) = reply.into_parts();
    let body = at_once(body.collect())
        .unwrap()
        .unwrap()
        .to_bytes()
        .to_vec();
    Replied {
        status: parts.status.as_u16(),
        headers: parts.headers,
        body,
    }
}

/// Returns the space `shop`.
pub(crate) fn shop() -> Space {
    "shop".parse().unwrap()
}

/// Runs `test` to its end on a runtime of one thread with a timer; what is still spawned is dropped with the runtime.
pub(crate) fn on_one_thread<T>(test: impl Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(test)
}

/// Returns the listed credential of `role` for `shop`, of the listed form: 43 characters.
pub(crate) fn credential(role: Role) -> String {
    format!("{:_<43}", format!("{}-shop", role.name()))
}

/// Returns what knows the credentials of a server in production mode, which lists one for `shop` of each of `roles`.
pub(crate) fn gate(roles: &[Role]) -> Gate {
    let listed = roles.iter().map(|&role| ListedCredential {
        name: format!("{}-shop", role.name()),
        role,
        spaces: Spaces::One(shop()),
        sha256: Sha256::digest(credential(role).as_bytes()).into(),
    });
    Gate {
        listed: Listed::new(listed).unwrap(),
        mode: Mode::Production,
    }
}
