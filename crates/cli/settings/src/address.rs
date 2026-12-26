// SPDX-License-Identifier: Apache-2.0
//! The server's own address (settings §2, API §3): where a person's browser reaches it.

use std::net::Ipv6Addr;

use crate::takes::Takes;

/// The longest name of a host, in characters, as the domain name system takes it.
const LONGEST_HOST: usize = 253;

/// The longest label of a host's name, in characters.
const LONGEST_LABEL: usize = 63;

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
        let named = host.is_none_or(is_name);
        let ported = port.is_none_or(|port| is_port(port, own));
        (named && ported).then(|| Self(text.to_owned()))
    }
}

/// Returns whether `host` is a host's name: labels of letters, digits and `-`, joined by dots, none empty and none opening or ending with `-`. An IPv4 address is one.
pub(crate) fn is_name(host: &str) -> bool {
    let label = |label: &str| {
        (1..=LONGEST_LABEL).contains(&label.len())
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    host.len() <= LONGEST_HOST && host.split('.').all(label)
}

/// Returns whether `port` is a port written as a browser writes it, in digits with no leading zero, and is not `own`, the scheme's own, which a browser leaves out.
pub(crate) fn is_port(port: &str, own: u16) -> bool {
    !port.starts_with('0')
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && port.parse::<u16>().is_ok_and(|port| port != own)
}
