// SPDX-License-Identifier: Apache-2.0
//! A setting's value with the layer that it came from, of the five in which it is read, each over the one before (settings §1). The layers are named in the published language ([`Layer`]), since a refusal of the settings names them.

use crate::Layer;
use crate::read::Refused;

/// A setting's value, and the layer that it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Read<T> {
    /// The value.
    pub(crate) value: T,
    /// The layer.
    pub(crate) layer: Layer,
}

/// Returns a reading's value of a setting, or `default` where no layer gives one.
pub(crate) fn or<T>(default: Read<T>) -> impl FnOnce(Option<Read<T>>) -> Read<T> {
    move |given| given.unwrap_or(default)
}

/// Returns the layer of a setting that has no default, where it was read with no refusal and is given.
pub(crate) fn opened<T>(read: &Result<Option<Read<T>>, Refused>) -> Option<Layer> {
    read.as_ref().ok()?.as_ref().map(|read| read.layer)
}
