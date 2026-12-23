// SPDX-License-Identifier: Apache-2.0
//! The replies that the test server of `desk.rs` writes, and when it writes each.

use std::time::Duration;

use hyper::StatusCode;
use serde_json::{Value, json};

/// A reply that the test server writes: its bytes, whether they are judged, and how long it waits first.
pub(crate) struct Reply {
    /// The bytes written, after which the connection closes.
    pub(super) bytes: Vec<u8>,
    /// Whether the reply is judged by its schema.
    pub(super) judged: bool,
    /// How long the server waits before it writes the reply, unless it stops.
    pub(super) late: Duration,
}

impl Reply {
    /// Returns the reply, written without judging it by its schema: one that a test's scenario says is out of the schema on purpose. The body that the call was asked is still judged.
    pub(crate) fn unjudged(self) -> Self {
        Self {
            judged: false,
            ..self
        }
    }

    /// Returns the reply, written after a wait, or at once where the server stops first.
    pub(crate) fn late(self, wait: Duration) -> Self {
        Self { late: wait, ..self }
    }
}

/// Returns a reply of a status and a body, with its length and the headers given.
pub(crate) fn replied(status: u16, content: &[u8], headers: &[(&str, &str)]) -> Reply {
    let reason = StatusCode::from_u16(status)
        .ok()
        .and_then(|status| status.canonical_reason())
        .unwrap_or("");
    let mut bytes = format!("HTTP/1.1 {status} {reason}\r\n").into_bytes();
    for (name, value) in headers {
        bytes.extend(format!("{name}: {value}\r\n").bytes());
    }
    bytes.extend(format!("Content-Length: {}\r\n\r\n", content.len()).bytes());
    bytes.extend(content);
    raw(&bytes)
}

/// Returns a reply of a status and a JSON body.
pub(crate) fn answered(status: u16, value: &Value, headers: &[(&str, &str)]) -> Reply {
    replied(status, value.to_string().as_bytes(), headers)
}

/// Returns a reply of the bytes given and nothing else, after which the connection closes.
pub(crate) fn raw(bytes: &[u8]) -> Reply {
    Reply {
        bytes: bytes.to_vec(),
        judged: true,
        late: Duration::ZERO,
    }
}

/// Returns the reply to a `beat` that says `go_on`: the worker goes on with the attempt.
pub(crate) fn go_on() -> Reply {
    answered(200, &json!({"verdict": "go_on"}), &[])
}
