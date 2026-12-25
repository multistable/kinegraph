// SPDX-License-Identifier: Apache-2.0
//! The replies that the test server of `desk.rs` writes, and when it writes each: at once, after a wait, once it has been asked a call as many times as its test waits for, or only at its stop, so that a test orders a reply after what the worker asks by what happened, not by the clock. A reply held for a call or for the stop is held for the server's longest hold at most, `LONGEST_HOLD` of `desk.rs` or another that its test gives through `Desk::holding_at_most`; past it, the server writes the reply and records a fault, which fails the test.

use std::time::Duration;

use hyper::StatusCode;
use serde_json::{Value, json};

/// When the test server writes a reply. A reply held for a call or for the stop is held for the server's longest hold at most, and then written with a fault.
#[derive(Clone, Debug)]
pub(super) enum Written {
    /// After a wait, or at once where the server stops first.
    Late(Duration),
    /// Once the server has been asked the call of the name given as many times as given, or where it stops first, or past its longest hold, with a fault.
    After(String, usize),
    /// Where the server stops, or past its longest hold, with a fault.
    AtStop,
}

/// A reply that the test server writes: its bytes, whether they are judged, and when it writes them.
pub(crate) struct Reply {
    /// The bytes written, after which the connection closes.
    pub(super) bytes: Vec<u8>,
    /// Whether the reply is judged by its schema.
    pub(super) judged: bool,
    /// When the server writes the reply.
    pub(super) written: Written,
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
        Self {
            written: Written::Late(wait),
            ..self
        }
    }

    /// Returns the reply, written once the server has been asked the call of the name given as many times as given, counting those asked before, or where it stops first, or past the server's longest hold, with a fault that fails the test: a reply that its test orders after what the worker asks, whatever the scheduler does.
    pub(crate) fn after(self, call: &str, times: usize) -> Self {
        Self {
            written: Written::After(call.to_owned(), times),
            ..self
        }
    }

    /// Returns the reply, written only where the server stops, or past its longest hold, with a fault that fails the test: a call that the worker asks and that is answered only after its test is done.
    pub(crate) fn held(self) -> Self {
        Self {
            written: Written::AtStop,
            ..self
        }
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
        written: Written::Late(Duration::ZERO),
    }
}

/// Returns the reply to a `beat` that says `go_on`: the worker goes on with the attempt.
pub(crate) fn go_on() -> Reply {
    answered(200, &json!({"verdict": "go_on"}), &[])
}

/// Returns the reply to a `settle` that says `accepted`: the attempt is settled as it was given.
pub(crate) fn accepted() -> Reply {
    answered(200, &json!({"verdict": "accepted"}), &[])
}
