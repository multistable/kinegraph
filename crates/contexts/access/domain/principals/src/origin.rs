// SPDX-License-Identifier: Apache-2.0
//! The server's own address, by which the origin rule judges a request that would be given the development identity (API §3).

/// The origins that are the server's own: those of the address at which it is reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnAddresses(Vec<String>);

impl OwnAddresses {
    /// Returns the server's own addresses where its settings name one: each a scheme, a host and a port where it is not the scheme's own, as a browser writes an `Origin`.
    #[must_use]
    pub const fn new(addresses: Vec<String>) -> Self {
        Self(addresses)
    }

    /// Returns those of a server in development mode that its settings say no address of: `http://127.0.0.1`, `http://localhost` and `http://[::1]`, each with the port that it listens on (API §3).
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_principals::OwnAddresses;
    ///
    /// let own = OwnAddresses::local(5463);
    /// assert!(own.admits(Some(b"http://localhost:5463")));
    /// assert!(!own.admits(Some(b"http://localhost:8080")));
    /// assert!(own.admits(None));
    /// ```
    #[must_use]
    pub fn local(port: u16) -> Self {
        let port = if port == 80 {
            String::new()
        } else {
            format!(":{port}")
        };
        Self(
            ["127.0.0.1", "localhost", "[::1]"]
                .iter()
                .map(|host| format!("http://{host}{port}"))
                .collect(),
        )
    }

    /// Returns whether a request with `origin`, the text of its `Origin` header where it has one, comes from where the rule lets the development identity act: from no page, or from the server's own.
    #[must_use]
    pub fn admits(&self, origin: Option<&[u8]>) -> bool {
        origin.is_none_or(|origin| {
            self.0
                .iter()
                .any(|own| own.as_bytes().eq_ignore_ascii_case(origin))
        })
    }
}
