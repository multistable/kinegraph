// SPDX-License-Identifier: Apache-2.0
//! The server's own address (settings §2, API §3): where a person's browser reaches it.

use std::net::Ipv6Addr;

use reach::{is_host, is_port};
use serde_json::{Value, json};

use crate::takes::{HOST, PORT, Takes};

/// The server's own address: `https://` or `http://`, a host, and a port where it is not the scheme's own, with nothing after it (settings §2). The origin rule compares a request's `Origin` header with this text as it is written, the case of letters apart (API §3), so an address is written as the browser shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address(String);

impl Address {
    /// Returns the address, as it was written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Takes for Address {
    const TAKES: &'static str = "`https://` or `http://`, a host, and a port where it is not the scheme's own, with nothing after it, as `https://kinegraph.example.com`";

    fn schema() -> Value {
        json!({"type": "string", "pattern": format!("^https?://{HOST}(:{PORT})?$")})
    }

    fn text(text: &str) -> Option<Self> {
        let (rest, own) = (text.strip_prefix("https://").map(|rest| (rest, 443)))
            .or_else(|| text.strip_prefix("http://").map(|rest| (rest, 80)))?;
        let (host, port) = match rest.strip_prefix('[') {
            Some(bracketed) => {
                let (ip, after) = bracketed.split_once(']')?;
                ip.parse::<Ipv6Addr>().ok()?;
                let port = (!after.is_empty()).then(|| after.strip_prefix(':'));
                (None, port.map(Option::unwrap_or_default))
            }
            None => match rest.split_once(':') {
                Some((host, port)) => (Some(host), Some(port)),
                None => (Some(rest), None),
            },
        };
        let named = host.is_none_or(is_host);
        let ported = port.is_none_or(|port| is_port(port, own));
        (named && ported).then(|| Self(text.to_owned()))
    }
}
