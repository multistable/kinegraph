// SPDX-License-Identifier: Apache-2.0
//! A route's reply as its tests read it, and what a request is sent within: the listener's bounds, the space `shop`, a reply's status, headers and body, and a problem's reason and details. It is `run-calls`' tests' own; the tests of another context's routes include this file by its path, as they include a port's adapter, and name the crates as this file does.

use std::time::Duration;

use access::Space;
use at_once::at_once;
use http_body_util::{BodyExt as _, Full};
use hyper::Response;
use hyper::body::Bytes;
use hyper::header::HeaderMap;
use listen::Bounds;
use serde_json::Value;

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
#[derive(Clone, Debug)]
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
