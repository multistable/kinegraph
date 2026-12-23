// SPDX-License-Identifier: Apache-2.0
//! A setting's value with the layer that it came from, of the five in which it is read, each over the one before (settings §1). The layers are named in the published language ([`Layer`]), since a refusal of the settings names them.

use crate::Layer;

/// A setting's value, and the layer that it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Read<T> {
    /// The value.
    pub(crate) value: T,
    /// The layer.
    pub(crate) layer: Layer,
}
