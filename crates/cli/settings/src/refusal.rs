// SPDX-License-Identifier: Apache-2.0
//! One thing of the settings that a start refuses (settings §4).

use std::fmt;

use crate::Layer;

/// One thing of the settings that does not pass: the setting, the layer that its value came from, and the change that it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The setting's name, or, for a key of the file that names no setting, the key's, its tables' keys before it.
    pub setting: String,
    /// The layer that the value came from.
    pub layer: Layer,
    /// The change that it needs, as a sentence.
    pub change: String,
}

impl Refusal {
    /// Returns the refusal of `setting`, whose value came from `layer`, which needs `change`.
    pub(crate) fn new(setting: &str, layer: Layer, change: String) -> Self {
        Self {
            setting: setting.to_owned(),
            layer,
            change,
        }
    }
}

impl fmt::Display for Refusal {
    /// Writes the refusal on one line: the setting, its layer, and the change.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_settings::{Layer, Refusal};
    ///
    /// let refusal = Refusal {
    ///     setting: "mode".to_owned(),
    ///     layer: Layer::Option,
    ///     change: "Give `--mode` `development` or `production`.".to_owned(),
    /// };
    /// assert_eq!(
    ///     refusal.to_string(),
    ///     "`mode` (option): Give `--mode` `development` or `production`."
    /// );
    /// ```
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            setting,
            layer,
            change,
        } = self;
        write!(formatter, "`{setting}` ({}): {change}", layer.name())
    }
}
