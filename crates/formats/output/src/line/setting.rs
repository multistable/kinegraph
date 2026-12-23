// SPDX-License-Identifier: Apache-2.0
//! One setting that does not pass, as `settings_refused` names it among its details: the setting, the layer that its value came from, and the change that it needs (settings §1, §4; command line §5).

use std::fmt;

use schemars::JsonSchema;
use serde::Serialize;

/// The layer that a setting's value came from: one of the five, each read over the one before (settings §1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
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

/// One setting that does not pass: the setting, the layer that its value came from, and the change that it needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SettingRefusal {
    /// The setting's name, or, for a key of the file that names no setting, the key's, its tables' keys before it.
    pub setting: String,
    /// The layer that the value came from.
    pub layer: Layer,
    /// The change that it needs, as a sentence.
    pub change: String,
}

impl SettingRefusal {
    /// Returns the refusal of `setting`, whose value came from `layer`, which needs `change`.
    #[must_use]
    pub fn new(setting: &str, layer: Layer, change: String) -> Self {
        Self {
            setting: setting.to_owned(),
            layer,
            change,
        }
    }
}

impl fmt::Display for SettingRefusal {
    /// Writes the refusal on one line: the setting, its layer, and the change.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_output::{Layer, SettingRefusal};
    ///
    /// let refusal = SettingRefusal::new(
    ///     "mode",
    ///     Layer::Option,
    ///     "Give `--mode` `development` or `production`.".to_owned(),
    /// );
    /// assert_eq!(
    ///     refusal.to_string(),
    ///     "`mode` (option): Give `--mode` `development` or `production`."
    /// );
    /// assert_eq!(
    ///     serde_json::to_value(&refusal).unwrap()["layer"],
    ///     "option"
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
