// SPDX-License-Identifier: Apache-2.0
//! What a worker is told: its server's address, its space and its credential, each judged as a leaf of the command line judges it (command line §5, §6).
//!
//! An address is `http://` or `https://`, a host, and a port, from 1 to 65535, and nothing else: no user, no path but `/`, no query and no fragment, not even an empty one, no zone of an IPv6 host, and no white space or control character. A credential is what its variable or its file holds, less the white space around it, and is none where what is left is empty, not UTF-8, longer than 8 KiB, or holds white space inside or a control character. White space is what Python's `str.isspace` takes, so that both libraries judge one credential alike: Rust's own, and the four separators from U+001C to U+001F.

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::net::Ipv6Addr;
use std::path::PathBuf;

/// Where a server in development listens, written once for [`DEVELOPMENT`] and for the example of [`ADDRESS`].
macro_rules! development {
    () => {
        "http://127.0.0.1:5463"
    };
}

/// Where a server in development listens, and so where a worker that is told none asks.
pub(crate) const DEVELOPMENT: &str = development!();

/// How an address is written, said in each refusal of one.
pub(crate) const ADDRESS: &str = concat!(
    "`http://` or `https://`, a host, and a port where it is not the scheme's own, such as `",
    development!(),
    "`"
);

/// How a space's name is written, said in each refusal of one.
pub(crate) const SPACE: &str = "a space's name, of text that UTF-8 writes";

/// A server's address, judged: as it is written, and where a connection goes.
#[derive(Clone, Debug)]
pub(crate) struct Address {
    /// The address as it was written.
    pub(crate) written: String,
    /// Whether the scheme is `https`, so that the connection is over TLS.
    pub(crate) secure: bool,
    /// The host, an IPv6 address without its brackets.
    pub(crate) host: String,
    /// The port, the scheme's own where none is written.
    pub(crate) port: u16,
    /// The host and the port as the address writes them, which the `Host` header names.
    pub(crate) authority: String,
}

/// Returns a server's address, or none where the text is none (command line §6).
pub(crate) fn address(text: &str) -> Option<Address> {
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
    Some(Address {
        written: text.to_owned(),
        secure,
        host,
        port: port.unwrap_or(if secure { 443 } else { 80 }),
        authority: authority.to_owned(),
    })
}

/// Where a credential is read: the text of its variable, or the file that its other variable names.
#[derive(Clone, Debug)]
pub(crate) enum Source {
    /// What `KINEGRAPH_CREDENTIAL` holds.
    Given(OsString),
    /// The file that `KINEGRAPH_CREDENTIAL_FILE` names.
    File(PathBuf),
}

/// Why what a variable or a file holds is no credential. What it says holds nothing of what was read.
#[derive(Debug)]
pub(crate) enum Unusable {
    /// It holds nothing but white space.
    Empty,
    /// Its bytes are not UTF-8.
    NotUtf8,
    /// It is longer than 8 KiB.
    TooLong,
    /// It holds white space inside.
    SpaceInside,
    /// It holds a control character.
    Control,
    /// The file cannot be read.
    Unread(std::io::Error),
}

impl fmt::Display for Unusable {
    /// Writes why, as the refusal of a start says it after the variable or the file.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("holds no credential: it is empty"),
            Self::NotUtf8 => formatter.write_str("holds text that is not UTF-8"),
            Self::TooLong => formatter.write_str("holds no credential: it is longer than 8 KiB"),
            Self::SpaceInside => {
                formatter.write_str("holds no credential: it holds white space inside")
            }
            Self::Control => {
                formatter.write_str("holds no credential: it holds a control character")
            }
            Self::Unread(error) => write!(formatter, "cannot be read: {error}"),
        }
    }
}

/// Returns the credential that a variable or a file holds, or why what it holds is none.
pub(crate) fn credential(source: &Source) -> Result<String, Unusable> {
    let bytes = match source {
        Source::Given(text) => text.as_encoded_bytes().to_vec(),
        Source::File(path) => fs::read(path).map_err(Unusable::Unread)?,
    };
    let lossy = String::from_utf8_lossy(&bytes);
    judged(match std::str::from_utf8(&bytes) {
        Ok(text) => Read::Whole(text),
        Err(_) => Read::Replaced(&lossy),
    })
}

/// The text that a credential is read from.
#[derive(Clone, Copy)]
enum Read<'a> {
    /// The text, where its bytes are UTF-8.
    Whole(&'a str),
    /// The text with each byte that is not UTF-8 replaced, where one is not.
    Replaced(&'a str),
}

/// Returns the credential that a text is, less the white space around it, or why it is none.
fn judged(read: Read<'_>) -> Result<String, Unusable> {
    let (Read::Whole(text) | Read::Replaced(text)) = read;
    let credential = text.trim_matches(spacious);
    if credential.is_empty() {
        return Err(Unusable::Empty);
    }
    if matches!(read, Read::Replaced(_)) {
        return Err(Unusable::NotUtf8);
    }
    if credential.len() > access::LONGEST_CREDENTIAL {
        return Err(Unusable::TooLong);
    }
    if credential.chars().any(spacious) {
        return Err(Unusable::SpaceInside);
    }
    if credential.chars().any(char::is_control) {
        return Err(Unusable::Control);
    }
    Ok(credential.to_owned())
}

/// Returns whether a character is white space, as Python's `str.isspace` takes it.
fn spacious(character: char) -> bool {
    character.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&character)
}
