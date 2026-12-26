// SPDX-License-Identifier: Apache-2.0
//! A server's address, as it is written.
//!
//! An address is `http://` or `https://`, a host, and a port, from 1 to 65535, and nothing else: no user, no path but `/`, no query and no fragment, not even an empty one, no zone of an IPv6 host, and no white space or control character.

use std::net::Ipv6Addr;

/// Where a server in development listens (settings §2), written once for [`DEVELOPMENT`], for [`Address::FORM`] and for a caller's sentence that names it, which `concat!` takes as it is.
#[macro_export]
macro_rules! development {
    () => {
        "http://127.0.0.1:5463"
    };
}

/// Where a server in development listens, and so where a caller that is told no server asks (command line §6).
pub const DEVELOPMENT: &str = development!();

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
    /// Whether the address writes its port.
    writes_port: bool,
    /// The host and the port as the address writes them, which the `Host` header names.
    authority: String,
}

impl Address {
    /// How an address is written, as a sentence that a caller's refusal of one or a description of where to ask says: the form that [`Address::parse`] reads, with the development address as its example.
    pub const FORM: &str = concat!(
        "`http://` or `https://`, a host, and a port where it is not the scheme's own, such as `",
        development!(),
        "`"
    );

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
        Some(Self {
            written: text.to_owned(),
            secure,
            host,
            port: port.unwrap_or(if secure { 443 } else { 80 }),
            writes_port: port.is_some(),
            authority: authority.to_owned(),
        })
    }

    /// Returns the address as it was written.
    #[must_use]
    pub fn written(&self) -> &str {
        &self.written
    }

    /// Returns the scheme, as it was parsed: `http` or `https`.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_exchange::Address;
    ///
    /// let address = Address::parse("HTTPS://Example.ORG:0443/").ok_or("an address")?;
    /// assert_eq!(address.scheme(), "https");
    /// assert_eq!(address.host(), "example.org");
    /// assert_eq!((address.port(), address.writes_port()), (443, true));
    /// let local = Address::parse("http://[::1]").ok_or("an address")?;
    /// assert_eq!((local.host(), local.port(), local.writes_port()), ("::1", 80, false));
    /// # Ok::<(), &str>(())
    /// ```
    #[must_use]
    pub const fn scheme(&self) -> &'static str {
        if self.secure { "https" } else { "http" }
    }

    /// Returns whether the address is `https://`, so that a connection to it is over TLS.
    #[must_use]
    pub const fn is_secure(&self) -> bool {
        self.secure
    }

    /// Returns the host as it was parsed: a name in small letters, an IPv4 address, or an IPv6 address as it was written, without its brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Returns the port: the one that the address writes, or the scheme's own where it writes none.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// Returns whether the address writes its port; where it does not, the port is the scheme's own.
    #[must_use]
    pub const fn writes_port(&self) -> bool {
        self.writes_port
    }

    /// Returns the host and the port as the address writes them, which the `Host` header names.
    pub(crate) fn authority(&self) -> &str {
        &self.authority
    }
}
