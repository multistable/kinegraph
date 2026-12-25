// SPDX-License-Identifier: Apache-2.0
//! One setting that does not pass, as `settings_refused` names it among its details: the setting, the layer that its value came from, and the change that it needs (settings §1, §4; command line §5).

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
