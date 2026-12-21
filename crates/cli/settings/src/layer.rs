// SPDX-License-Identifier: Apache-2.0
//! The five layers in which a setting's value is read, each over the one before (settings §1).

/// Where a setting's value came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Its default.
    Default,
    /// Its mode's own default, where production's differs.
    Mode,
    /// The file that `--config` names.
    File,
    /// Its variable.
    Variable,
    /// Its option, in the invocation.
    Option,
}

impl Layer {
    /// Returns the layer's name, as a refusal writes it: `default`, `mode`, `file`, `variable` or `option`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Mode => "mode",
            Self::File => "file",
            Self::Variable => "variable",
            Self::Option => "option",
        }
    }
}

/// A setting's value, and the layer that it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Read<T> {
    /// The value.
    pub(crate) value: T,
    /// The layer.
    pub(crate) layer: Layer,
}
