// SPDX-License-Identifier: Apache-2.0
//! What a start refuses that rests on more than one setting (settings §4, principals §6), but for the store's rules, which [`crate::store`] judges as it reads the store. Each refusal names the given setting that makes its rule apply.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use principals::Listed;

use crate::Mode;
use crate::SettingRefusal;
use crate::identity_providers::Named;
use crate::layer::Read;
use crate::table::{LISTEN, MODE};

/// The settings that the rules read, each where it was read with no refusal.
pub(crate) struct Ruled<'r> {
    /// `mode`.
    pub(crate) mode: Option<&'r Read<Mode>>,
    /// `listen`.
    pub(crate) listen: Option<&'r Read<SocketAddr>>,
    /// `access.identity_providers`.
    pub(crate) identity_providers: Option<&'r Read<Named>>,
    /// `access.credentials`.
    pub(crate) credentials: Option<&'r Read<Listed>>,
}

/// Puts a refusal in `refusals` for each rule that `ruled` breaks, of those whose settings were all read.
pub(crate) fn check(ruled: &Ruled<'_>, refusals: &mut Vec<SettingRefusal>) {
    let Some(mode) = ruled.mode else {
        return;
    };
    match mode.value {
        Mode::Development => {
            if let Some(listen) = ruled.listen
                && !is_loopback(listen.value)
            {
                let change = "Listen on `127.0.0.1` or `::1`, or run in `production`: in development a server gives the development identity, which has every permission, to every request that presents no credential, and another machine reaches this address.";
                refusals.push(SettingRefusal::new(
                    LISTEN.name,
                    listen.layer,
                    change.to_owned(),
                ));
            }
        }
        Mode::Production => {
            if let (Some(trusted), Some(credentials)) =
                (ruled.identity_providers, ruled.credentials)
                && trusted.value.providers.in_order().is_empty()
                && credentials.value.in_order().is_empty()
            {
                let change = "List a credential in `access.credentials`, or name an identity provider in `access.identity_providers`: in production a server believes the credentials that its settings name and no other, so with none it would refuse every request.";
                refusals.push(SettingRefusal::new(
                    MODE.name,
                    mode.layer,
                    change.to_owned(),
                ));
            }
        }
    }
}

/// Returns whether `listen` is on `127.0.0.1` or `::1`, which no other machine reaches.
fn is_loopback(listen: SocketAddr) -> bool {
    let loopback = [
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ];
    loopback.contains(&listen.ip())
}
