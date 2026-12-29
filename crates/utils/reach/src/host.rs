// SPDX-License-Identifier: Apache-2.0
//! The forms of a host's name, of a port, and of a host and a port, as a program is told where another is reached (settings §2, §7).

use std::net::{Ipv4Addr, Ipv6Addr};

/// The longest name of a host, in characters, as the domain name system takes it.
const LONGEST_HOST: usize = 253;

/// The longest label of a host's name, in characters.
const LONGEST_LABEL: usize = 63;

/// What [`is_host_and_port`] takes, as a refusal of another text says it.
pub const HOST_AND_PORT: &str = "a host and a port, as `127.0.0.1:7233`";

/// Returns whether `text` is a host's name, an IPv4 address or an IPv6 address in brackets, a colon, and a port of 1 to 65535 in digits with no leading zero.
///
/// A host whose last label is a number, as the URL standard reads one, digits alone or `0x` and hexadecimal digits, is read by that standard as an IPv4 address, so it is taken only where the whole host is an IPv4 address of four decimal parts, as [`Ipv4Addr`] reads one: of `999.0.0.1`, `10.0.0.256` or `1.2.3.4.5`, no URL can be written, and `1.2.3` or `1.0x2` would name another address than it says.
#[must_use]
pub fn is_host_and_port(text: &str) -> bool {
    let (named, port) = if let Some(bracketed) = text.strip_prefix('[') {
        let Some((ip, after)) = bracketed.split_once(']') else {
            return false;
        };
        (ip.parse::<Ipv6Addr>().is_ok(), after.strip_prefix(':'))
    } else {
        let Some((host, port)) = text.split_once(':') else {
            return false;
        };
        let named = is_host(host) && is_four_parts_where_a_number(host);
        (named, Some(port))
    };
    named && port.is_some_and(|port| is_port(port, 0))
}

/// Returns whether `host`, a host's name, ends in no number as the URL standard reads one, or is an IPv4 address of four decimal parts, as [`Ipv4Addr`] reads one.
fn is_four_parts_where_a_number(host: &str) -> bool {
    let last = host.rsplit('.').next().unwrap_or(host);
    let hexadecimal = last.strip_prefix("0x").or_else(|| last.strip_prefix("0X"));
    let number = match hexadecimal {
        Some(digits) => digits.bytes().all(|byte| byte.is_ascii_hexdigit()),
        None => last.bytes().all(|byte| byte.is_ascii_digit()),
    };
    !number || host.parse::<Ipv4Addr>().is_ok()
}

/// Returns whether `host` is a host's name: labels of letters, digits and `-`, joined by dots, none empty and none opening or ending with `-`. An IPv4 address is one.
#[must_use]
pub fn is_host(host: &str) -> bool {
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

/// Returns whether `port` is a port written as a browser writes it, in digits with no leading zero, and is not `own`, the scheme's own, which a browser leaves out; with an `own` of 0, which no port is, every port is one.
#[must_use]
pub fn is_port(port: &str, own: u16) -> bool {
    !port.starts_with('0')
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && port.parse::<u16>().is_ok_and(|port| port != own)
}
