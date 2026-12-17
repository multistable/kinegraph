// SPDX-License-Identifier: Apache-2.0
//! What the words after the program's name ask of it.

use std::ffi::OsString;
use std::fmt;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

/// The address that `serve` listens on unless it is given another: this machine alone can reach it.
const LOCAL: SocketAddr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 5463));

/// What the words ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    /// The program's description, printed.
    Describe,
    /// A server on this address.
    Serve(SocketAddr),
}

/// Why the words ask for nothing that the program does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// They are no command.
    Words,
    /// They give `--listen` this, which is no address with a port.
    Address(String),
}

impl Asked {
    /// Returns what `words` ask for.
    ///
    /// # Errors
    ///
    /// [`Refused`] where they ask for nothing that the program does.
    pub(crate) fn read(words: &[OsString]) -> Result<Self, Refused> {
        let words: Option<Vec<&str>> = words.iter().map(|word| word.to_str()).collect();
        match words.as_deref() {
            Some(["describe"]) => Ok(Self::Describe),
            Some(["serve"]) => Ok(Self::Serve(LOCAL)),
            Some(["serve", "--listen", given]) => match given.parse() {
                Ok(address) => Ok(Self::Serve(address)),
                Err(_) => Err(Refused::Address((*given).to_owned())),
            },
            Some(_) | None => Err(Refused::Words),
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Words => formatter.write_str(
                "usage: kinegraph describe\n       kinegraph serve [--listen <address>:<port>]",
            ),
            Self::Address(given) => write!(
                formatter,
                "kinegraph: `--listen` takes an address and a port, such as `{LOCAL}` or `[::1]:5463`, and not `{given}`"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, Refused};

    /// Returns what the words of `line` ask for.
    fn read(line: &str) -> Result<Asked, Refused> {
        let words: Vec<_> = line.split_whitespace().map(Into::into).collect();
        Asked::read(&words)
    }

    /// A server listens on this machine alone unless its words say otherwise.
    ///
    /// Scenario: `serve` with no other word; then with `--listen` and an address of IPv4, and of IPv6.
    ///
    /// Expected behavior:
    /// - the first listens on `127.0.0.1:5463`;
    /// - each of the others listens on the address that it was given.
    #[test]
    fn a_server_listens_on_this_machine_alone_unless_told_otherwise() {
        let asked = [
            ("serve", "127.0.0.1:5463"),
            ("serve --listen 0.0.0.0:80", "0.0.0.0:80"),
            ("serve --listen [::1]:5463", "[::1]:5463"),
        ];
        for (line, address) in asked {
            assert_eq!(read(line), Ok(Asked::Serve(address.parse().unwrap())));
        }
    }
}
