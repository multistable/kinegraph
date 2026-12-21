// SPDX-License-Identifier: Apache-2.0
//! What a state holds by a key, written as a list in the order of the keys, and read back only from a list in that order with no key twice.

use std::collections::{BTreeMap, BTreeSet};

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

/// Writes the firings, each as one object, in the order of their keys.
pub(super) fn write_firings<S: Serializer>(
    firings: &BTreeMap<Firing, Reached>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer
        .collect_seq((firings.iter()).map(|(firing, reached)| FiringEntry { firing, reached }))
}

/// Reads the firings from a list in the order of their keys.
pub(super) fn read_firings<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<Firing, Reached>, D::Error> {
    let entries = Vec::<FiringEntry<Firing, Reached>>::deserialize(deserializer)?;
    in_order(
        entries
            .into_iter()
            .map(|entry| (entry.firing, entry.reached)),
    )
}

/// Writes what is held by a key that is one text, each as one object, in the order of the keys.
pub(super) fn write_keyed<K: Serialize, V: Serialize, S: Serializer>(
    held: &BTreeMap<K, V>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(held.iter().map(|(key, value)| KeyedEntry { key, value }))
}

/// Reads what is held by a key that is one text from a list in the order of the keys.
pub(super) fn read_keyed<'de, K, V, D>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
where
    K: Deserialize<'de> + Ord,
    V: Deserialize<'de>,
    D: Deserializer<'de>,
{
    let entries = Vec::<KeyedEntry<K, V>>::deserialize(deserializer)?;
    in_order(entries.into_iter().map(|entry| (entry.key, entry.value)))
}

/// Writes a set as a list, in its order.
pub(super) fn write_set<T: Serialize, S: Serializer>(
    set: &BTreeSet<T>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(set)
}

/// Reads a set from a list in its order.
pub(super) fn read_set<'de, T, D>(deserializer: D) -> Result<BTreeSet<T>, D::Error>
where
    T: Deserialize<'de> + Ord,
    D: Deserializer<'de>,
{
    let items = Vec::<T>::deserialize(deserializer)?;
    let held = in_order(items.into_iter().map(|item| (item, ())))?;
    Ok(held.into_keys().collect())
}

/// Collects the pairs, and refuses them where a key does not come after the one before it: a list out of order, or one that names a key twice.
fn in_order<K: Ord, V, E: serde::de::Error>(
    pairs: impl Iterator<Item = (K, V)>,
) -> Result<BTreeMap<K, V>, E> {
    let mut held = BTreeMap::new();
    for (key, value) in pairs {
        if held.last_key_value().is_some_and(|(last, _)| *last >= key) {
            return Err(E::custom(
                "a list out of the order of its keys, or that names a key twice",
            ));
        }
        held.insert(key, value);
    }
    Ok(held)
}
