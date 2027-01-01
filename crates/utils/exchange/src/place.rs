// SPDX-License-Identifier: Apache-2.0
//! Where a document is that a server gives to anyone who asks: a server's address, and the path and the query after it.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::Address;

/// Where a document is: an [`Address`], with the path and the query at which its server gives it.
///
/// It is `https://`, or `http://` where its host is the machine itself, `127.0.0.1`, `[::1]` or `localhost` (principals §6.3). It names no user and no fragment, and its path and its query are written as RFC 3986 writes them, with no character that is to be escaped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The server's address.
    address: Address,
    /// The path and the query, `/` where none is written.
    path: String,
}

impl Place {
    /// Returns the place that `text` writes, or none where it writes none.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_exchange::Place;
    ///
    /// let place = Place::parse("https://id.example.com/keys?v=2").ok_or("a place")?;
    /// assert_eq!((place.address().host(), place.path()), ("id.example.com", "/keys?v=2"));
    /// assert!(Place::parse("http://127.0.0.1:8080/keys").is_some());
    /// assert!(Place::parse("http://id.example.com/keys").is_none());
    /// # Ok::<(), &str>(())
    /// ```
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (scheme, rest) = text.split_once("://")?;
        let (authority, path) = rest
            .find(['/', '?', '#'])
            .map_or((rest, ""), |at| rest.split_at(at));
        let address = Address::parse(&format!("{scheme}://{authority}"))?;
        let path = if path.starts_with('/') {
            path.to_owned()
        } else {
            format!("/{path}")
        };
        (is_written(&path) && (address.is_secure() || is_own(address.host())))
            .then_some(Self { address, path })
    }

    /// Returns the server's address.
    #[must_use]
    pub const fn address(&self) -> &Address {
        &self.address
    }

    /// Returns the path and the query, as they were written, and `/` for a path that was not.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }
}

/// Returns whether `host` is the machine itself: `localhost`, `127.0.0.1` or `::1`.
fn is_own(host: &str) -> bool {
    let own = [
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ];
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| own.contains(&ip))
}

/// Returns whether a path and its query are written as RFC 3986 §3.3 and §3.4 write them: of the characters that stand there for themselves, and `%` with two hexadecimal digits after it. A `#` is none of them.
fn is_written(path: &str) -> bool {
    let mut bytes = path.bytes();
    while let Some(byte) = bytes.next() {
        let itself = byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/?".contains(&byte);
        let mut escaped = || {
            let mut digit = || bytes.next().is_some_and(|byte| byte.is_ascii_hexdigit());
            digit() && digit()
        };
        if !(itself || byte == b'%' && escaped()) {
            return false;
        }
    }
    true
}
