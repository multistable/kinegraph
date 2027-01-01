// SPDX-License-Identifier: Apache-2.0
//! What a state holds by a key, written as a list in the order of the keys. A list is read as it comes: the state's reader refuses one that this build would write otherwise, out of order or with a key twice among them.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use graphs::Name;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{Firing, Reached};

/// What a state holds for a firing, written as one object: the firing's node and tag beside its phase and what that phase holds.
#[derive(Serialize, Deserialize)]
struct FiringEntry<F, R> {
    /// The firing.
    #[serde(flatten)]
    firing: F,
    /// Its phase, and what that phase holds.
    #[serde(flatten)]
    reached: R,
}

/// What a state holds by a key that is one text, written as one object: the key under `key`, beside what it holds.
#[derive(Serialize, Deserialize)]
struct KeyedEntry<K, V> {
    /// The key.
    key: K,
    /// What it holds.
    #[serde(flatten)]
    value: V,
}

/// How many messages a receive admitted, written as one object: the receive's name under `receive`, beside the number.
#[derive(Serialize, Deserialize)]
struct AdmittedEntry<N> {
    /// The receive's name.
    receive: N,
    /// How many messages it admitted.
    admitted: NonZeroU32,
}

/// Writes the firings, each as one object, in the order of their keys.
pub(super) fn write_firings<S: Serializer>(
    firings: &BTreeMap<Firing, Reached>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer
        .collect_seq((firings.iter()).map(|(firing, reached)| FiringEntry { firing, reached }))
}

/// Reads the firings from a list.
pub(super) fn read_firings<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<Firing, Reached>, D::Error> {
    let entries = Vec::<FiringEntry<Firing, Reached>>::deserialize(deserializer)?;
    Ok((entries.into_iter())
        .map(|entry| (entry.firing, entry.reached))
        .collect())
}

/// Writes what is held by a key that is one text, each as one object, in the order of the keys.
pub(super) fn write_keyed<K: Serialize, V: Serialize, S: Serializer>(
    held: &BTreeMap<K, V>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(held.iter().map(|(key, value)| KeyedEntry { key, value }))
}

/// Reads what is held by a key that is one text from a list.
pub(super) fn read_keyed<'de, K, V, D>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
where
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
    D: Deserializer<'de>,
{
    let entries = Vec::<KeyedEntry<K, V>>::deserialize(deserializer)?;
    Ok((entries.into_iter())
        .map(|entry| (entry.key, entry.value))
        .collect())
}

/// Writes how many messages each receive admitted, each as one object, in the order of the receives' names.
pub(super) fn write_admitted<S: Serializer>(
    admitted: &BTreeMap<Name, NonZeroU32>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq((admitted.iter()).map(|(receive, admitted)| AdmittedEntry {
        receive,
        admitted: *admitted,
    }))
}

/// Reads how many messages each receive admitted from a list.
pub(super) fn read_admitted<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<Name, NonZeroU32>, D::Error> {
    let entries = Vec::<AdmittedEntry<Name>>::deserialize(deserializer)?;
    Ok((entries.into_iter())
        .map(|entry| (entry.receive, entry.admitted))
        .collect())
}
