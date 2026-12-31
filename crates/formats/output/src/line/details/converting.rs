// SPDX-License-Identifier: Apache-2.0
//! The details of the reason of `convert`, `not_converted`, under the keys that its row of converting §5 gives.
//!
//! The `why` is the tag of its cases, which [`NotConvertedWhy::WHYS`] lists in the order of the page's cell, each with the keys that its case writes beside it.

use std::num::NonZeroU32;

use schemars::JsonSchema;
use serde::Serialize;

/// The details of `not_converted`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct NotConverted {
    /// The file that `convert` is given, as the system resolves it.
    pub path: String,
    /// Why it cannot be converted, with the keys that its case writes beside it.
    #[serde(flatten)]
    pub why: NotConvertedWhy,
}

/// Why a file that is text cannot be converted (converting §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum NotConvertedWhy {
    /// It is not JSON, names a key twice, or nests deeper than a file may (document §7).
    NotJson {
        /// The line where it stops being such a file, counted from 1.
        line: NonZeroU32,
        /// The column of that place, counted from 1 in code points (types §3).
        column: NonZeroU32,
    },
    /// It is JSON, is not of this format, and is none that the invocation converts: given without `--document`, it is no document of the old format, and given with it, no old scenario.
    NotOld,
    /// It is a scenario whose trigger makes the run's input from its event by a mapping (converting §6).
    InputByMapping {
        /// The trigger's id.
        trigger: String,
    },
}

impl NotConvertedWhy {
    /// The name of each case, in the order of the page's cell.
    pub const WHYS: [&'static str; 3] = ["not_json", "not_old", "input_by_mapping"];
}
