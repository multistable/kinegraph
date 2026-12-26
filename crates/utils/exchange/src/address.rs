// SPDX-License-Identifier: Apache-2.0
//! A server's address, as it is written.
//!
//! An address is `http://` or `https://`, a host, and a port, from 1 to 65535, and nothing else: no user, no path but `/`, no query and no fragment, not even an empty one, no zone of an IPv6 host, and no white space or control character.

use std::net::Ipv6Addr;

/// A server's address: as it is written, and where a connection to it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// The address as it was written.
    written: String,
    /// Whether the scheme is `https`, so that the connection is over TLS.
    secure: bool,
    /// The host, an IPv6 address without its brackets.
    host: String,
    /// The port, the scheme's own where none is written.
    port: u16,
    /// The host and the port as the address writes them, which the `Host` header names.
    authority: String,
    /// The address as it was parsed, written again.
    rewritten: String,
}

impl Address {
    /// Returns the address that `text` writes, or none where it writes none.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_exchange::Address;
    ///
    /// assert!(Address::parse("https://example.org").is_some_and(|address| address.is_secure()));
    /// assert!(Address::parse("http://127.0.0.1:0").is_none());
    /// ```
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (scheme, rest) = text.split_once("://")?;
        let secure = match scheme.to_ascii_lowercase().as_str() {
            "https" => true,
            "http" => false,
            _ => return None,
        };
        let (authority, after) = rest
            .find(['/', '?', '#'])
            .map_or((rest, ""), |at| rest.split_at(at));
        if !(after.is_empty() || after == "/") || authority.contains('@') {
            return None;
        }
        let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
            let (inside, port) = bracketed.split_once(']')?;
            inside.parse::<Ipv6Addr>().ok()?;
            (inside.to_owned(), port)
        } else {
            let (host, port) = authority
                .rfind(':')
                .map_or((authority, ""), |at| authority.split_at(at));
            let host = host.to_ascii_lowercase();
            let named = host.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'.' || byte == b'-'
            }) && host.starts_with(|first: char| first.is_ascii_alphanumeric())
                && host.ends_with(|last: char| last.is_ascii_alphanumeric());
            if !named {
                return None;
            }
            (host, port)
        };
        let port = if port.is_empty() {
            None
        } else {
            let digits = port.strip_prefix(':')?;
            if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let port = (!digits.is_empty())
                .then(|| digits.parse::<u16>())
                .transpose()
                .ok()?;
            if port == Some(0) {
                return None;
            }
            port
        };
        let scheme = if secure { "https" } else { "http" };
        let bracketed = host
            .parse::<Ipv6Addr>()
            .map_or_else(|_| host.clone(), |ip| format!("[{ip}]"));
        let rewritten = port.map_or_else(
            || format!("{scheme}://{bracketed}"),
            |port| format!("{scheme}://{bracketed}:{port}"),
        );
        Some(Self {
            written: text.to_owned(),
            secure,
            host,
            port: port.unwrap_or(if secure { 443 } else { 80 }),
            authority: authority.to_owned(),
            rewritten,
        })
    }

    /// Returns the address as it was written.
    #[must_use]
    pub fn written(&self) -> &str {
        &self.written
    }

    /// Returns the address as it was parsed, written again: its scheme and its host in small letters, an IPv6 host in its shortest form, and its port where one is written, with no `/` after it.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_exchange::Address;
    ///
    /// let address = Address::parse("HTTPS://Example.ORG:0443/").unwrap();
    /// assert_eq!(address.rewritten(), "https://example.org:443");
    /// let local = Address::parse("http://[0:0:0:0:0:0:0:1]").unwrap();
    /// assert_eq!(local.rewritten(), "http://[::1]");
    /// ```
    #[must_use]
    pub fn rewritten(&self) -> &str {
        &self.rewritten
    }

    /// Returns whether the address is `https://`, so that a connection to it is over TLS.
    #[must_use]
    pub const fn is_secure(&self) -> bool {
        self.secure
    }

    /// Returns the host, an IPv6 address without its brackets.
    pub(crate) fn host(&self) -> &str {
        &self.host
    }

    /// Returns the port, the scheme's own where none is written.
    pub(crate) const fn port(&self) -> u16 {
        self.port
    }

    /// Returns the host and the port as the address writes them, which the `Host` header names.
    pub(crate) fn authority(&self) -> &str {
        &self.authority
    }
}
