// SPDX-License-Identifier: Apache-2.0
//! The adapter over a server of keys and a clock that a test moves, and what was signed for it.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use identity_provider_keys::IdentityProviderKeys as _;
use kinegraph_exchange::Place;
use kinegraph_identity_provider_keys_http::KeysOverHttp;
use kinegraph_principals::{Algorithm, Proof, Signed};
use serde_json::{Value, json};
use tokio::runtime::{Builder, Runtime};

use crate::giving::reply;
use crate::signing::Signing;

/// The first instant of a test's clock, in seconds from the first of 1970.
const BEGINNING: u64 = 1_800_000_000;

/// A clock that stands where a test puts it.
#[derive(Clone)]
pub(crate) struct Moved(Arc<AtomicU64>);

impl Moved {
    /// Returns a clock at the beginning.
    pub(crate) fn new() -> Self {
        Self(Arc::new(AtomicU64::new(BEGINNING)))
    }

    /// Puts the clock `seconds` after the beginning.
    pub(crate) fn to(&self, seconds: u64) {
        self.0.store(BEGINNING + seconds, Ordering::Relaxed);
    }

    /// Puts the clock `seconds` before the beginning.
    pub(crate) fn back(&self, seconds: u64) {
        self.0.store(BEGINNING - seconds, Ordering::Relaxed);
    }

    /// Returns where it stands.
    pub(crate) fn now(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.0.load(Ordering::Relaxed))
    }
}

/// The adapter of a test: its clock, and the runtime that carries its reads.
pub(crate) struct Arranged {
    /// The adapter.
    pub(crate) adapter: KeysOverHttp,
    /// Its clock.
    pub(crate) clock: Moved,
    /// Its runtime, of one thread.
    pub(crate) runtime: Runtime,
}

impl Arranged {
    /// Returns an adapter over the clock `clock` of the identity providers of `places`, each a prefix, the address of its server and the path of its keys.
    pub(crate) fn of(places: &[(&str, SocketAddr, &str)], clock: Moved) -> Self {
        let places = places.iter().map(|(prefix, address, path)| {
            let place = Place::parse(&format!("http://{address}{path}")).unwrap();
            (prefix.parse().unwrap(), place)
        });
        let told = clock.clone();
        Self {
            adapter: KeysOverHttp::new(places, Arc::new(move || told.now())),
            clock,
            runtime: Builder::new_current_thread().enable_all().build().unwrap(),
        }
    }

    /// Returns what the adapter says of `signed`, `seconds` after the beginning.
    pub(crate) fn at(&self, seconds: u64, signed: &Signed) -> Proof {
        self.clock.to(seconds);
        self.runtime.block_on(self.adapter.proof(signed))
    }
}

/// Returns a runtime whose clock is stopped, so that time passes only while a call waits.
pub(crate) fn stopped() -> Runtime {
    Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
}

/// Returns the proof that an adapter gives `seconds` after the beginning of the test's clock.
pub(crate) fn proved(seconds: u64) -> Proof {
    Proof::Proved {
        at: UNIX_EPOCH + Duration::from_secs(BEGINNING + seconds),
    }
}

/// Returns what `key` signed for the identity provider `ci`, by the `kid` `kid`.
pub(crate) fn signed(key: &Signing, kid: &str) -> Signed {
    let bytes = b"what was signed".to_vec();
    Signed {
        prefix: "ci".parse().unwrap(),
        kid: kid.to_owned(),
        algorithm: Algorithm::Es256,
        signature: key.sign(&bytes),
        bytes,
    }
}

/// Returns the reply that gives `keys` as a set of keys.
pub(crate) fn gives(keys: &[Value]) -> Vec<u8> {
    reply("200 OK", &[], &json!({"keys": keys}).to_string())
}
