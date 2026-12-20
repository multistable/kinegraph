// SPDX-License-Identifier: Apache-2.0
//! What a start refuses that rests on more than one setting (settings §4, principals §6). Each refusal names the given setting that makes its rule apply.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use principals::ListedCredential;

use crate::Mode;
use crate::Refusal;
use crate::layer::Read;
use crate::table::{LISTEN, MODE};

/// The settings that the rules read, each where it was read with no refusal.
pub(crate) struct Ruled<'r> {
    /// `mode`.
    pub(crate) mode: Option<&'r Read<Mode>>,
    /// `listen`.
    pub(crate) listen: Option<&'r Read<SocketAddr>>,
    /// `access.credentials`.
    pub(crate) credentials: Option<&'r Read<Vec<ListedCredential>>>,
}

/// Puts a refusal in `refusals` for each rule that `ruled` breaks, of those whose settings were all read.
pub(crate) fn check(ruled: &Ruled<'_>, refusals: &mut Vec<Refusal>) {
    let mode = ruled.mode.map(|mode| mode.value);
    if let (Some(Mode::Development), Some(listen)) = (mode, ruled.listen) {
        let loopback = [
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
        ];
        if !loopback.contains(&listen.value.ip()) {
            let change = "Listen on `127.0.0.1` or `::1`, or run in `production`: in development a server gives the development identity, which has every permission, to every request that presents no credential, and another machine reaches this address.";
            refusals.push(Refusal::new(LISTEN.name, listen.layer, change.to_owned()));
        }
    }
    if let (Some(mode), Some(credentials)) = (ruled.mode, ruled.credentials)
        && mode.value == Mode::Production
        && credentials.value.is_empty()
    {
        let change = "List a credential in `access.credentials`: in production a server believes the credentials that its settings list and no other, so with none it would refuse every request.";
        refusals.push(Refusal::new(MODE.name, mode.layer, change.to_owned()));
    }
}
