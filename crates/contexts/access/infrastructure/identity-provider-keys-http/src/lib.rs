// SPDX-License-Identifier: Apache-2.0
//! The identity providers' keys over HTTP: the adapter of the port by which access asks whether a key signed a credential (principals §2.1).
//!
//! It reads an identity provider's keys at the address that the settings name when a credential first needs one, and never as it is made, so a server starts where an identity provider is not reached. It keeps them, reads them again as the page says, and gives each call that needs the same read that one. What it reads is bounded in time and in bytes, a redirect is a reply that gives no keys, and the connection is verified as `exchange` verifies one.
//!
//! Where keys cannot be read, one line of the log says so, at the warning level, as that begins: the identity provider by its prefix, and why, in words of this crate's and the connection's own, which hold nothing of a credential and nothing of what came.

mod kept;
mod keys;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;
use std::time::SystemTime;

use exchange::Place;
use identity_provider_keys::IdentityProviderKeys;
use principals::{Prefix, Proof, Signed};

use crate::kept::Kept;
use crate::keys::Said;

/// What gives the instant: the host's clock.
pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// The identity providers' keys, each read at its own address.
#[derive(Clone)]
pub struct KeysOverHttp {
    /// The keys of each identity provider, by its prefix.
    kept: BTreeMap<Prefix, Arc<Kept>>,
    /// The clock.
    clock: Clock,
}

impl fmt::Debug for KeysOverHttp {
    /// Writes the identity providers alone.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { kept, clock: _ } = self;
        formatter
            .debug_struct("KeysOverHttp")
            .field("kept", &kept.keys())
            .finish_non_exhaustive()
    }
}

impl KeysOverHttp {
    /// Returns the keys of each identity provider of `places`, by its prefix, at its place, over the clock `clock`. None is read, but the machine's certificates are, once for each place that is `https://`.
    #[must_use]
    pub fn new(places: impl IntoIterator<Item = (Prefix, Place)>, clock: Clock) -> Self {
        let kept = (places.into_iter())
            .map(|(prefix, place)| (prefix.clone(), Arc::new(Kept::new(prefix, &place))))
            .collect();
        Self { kept, clock }
    }
}

impl IdentityProviderKeys for KeysOverHttp {
    /// Returns what the keys say of `signed`. It runs on tokio's runtime, which carries a read that its caller does not wait out.
    async fn proof(&self, signed: &Signed) -> Proof {
        let Some(kept) = self.kept.get(&signed.prefix) else {
            return Proof::Unread;
        };
        match kept.keys(&signed.kid, &self.clock).await {
            None => Proof::Unread,
            Some(keys) => match keys.say(signed) {
                Said::Proved => Proof::Proved { at: (self.clock)() },
                Said::NotProved => Proof::NotProved,
                Said::NoSuchKey => Proof::NoSuchKey,
            },
        }
    }
}
