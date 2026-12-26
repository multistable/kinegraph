// SPDX-License-Identifier: Apache-2.0
//! How long a request asks the server to hold it: `wait_seconds`, which `take` and `read` take, from 0 to 60 (API §6).
//!
//! One type states the bound for both calls, so that it is stated once. A [`WaitSeconds`] is made only within the bound, and read only within it: a body that asks for more is refused, as the server refuses it (`malformed`, API §4). It is read as the whole number where it is written with a zero fraction, as `60.0` is (types §2.6), and the bound is then the type's to judge. Its schema is written in place, in each call's own, as the plain integer that the bound makes it.

use std::borrow::Cow;
use std::time::Duration;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

/// How long a request asks the server to hold it, in whole seconds, from 0 to 60 (API §6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct WaitSeconds(u8);

impl WaitSeconds {
    /// No wait: the request is answered at once.
    pub const ZERO: Self = Self(0);

    /// The longest that a request may ask to be held: 60 seconds (API §6).
    pub const MOST: Self = Self(60);

    /// Returns the wait of `seconds`, or none where it is longer than [`WaitSeconds::MOST`].
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::WaitSeconds;
    ///
    /// assert_eq!(WaitSeconds::new(60), Some(WaitSeconds::MOST));
    /// assert_eq!(WaitSeconds::new(0), Some(WaitSeconds::ZERO));
    /// assert_eq!(WaitSeconds::ZERO.seconds(), 0);
    /// assert_eq!(WaitSeconds::new(61), None);
    /// ```
    #[must_use]
    pub const fn new(seconds: u8) -> Option<Self> {
        if seconds <= Self::MOST.0 {
            Some(Self(seconds))
        } else {
            None
        }
    }

    /// Returns the wait's seconds.
    #[must_use]
    pub const fn seconds(self) -> u8 {
        self.0
    }

    /// Returns how long the wait holds a request: its seconds, as a duration.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use kinegraph_runs::WaitSeconds;
    ///
    /// assert_eq!(WaitSeconds::MOST.duration(), Duration::from_secs(60));
    /// assert!(WaitSeconds::ZERO.duration().is_zero());
    /// ```
    #[must_use]
    pub fn duration(self) -> Duration {
        Duration::from_secs(u64::from(self.0))
    }
}

impl Default for WaitSeconds {
    /// Returns [`WaitSeconds::ZERO`]: a request that gives no wait waits none.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::WaitSeconds;
    ///
    /// assert_eq!(WaitSeconds::default(), WaitSeconds::ZERO);
    /// ```
    fn default() -> Self {
        Self::ZERO
    }
}

impl<'de> Deserialize<'de> for WaitSeconds {
    /// Reads a wait from its seconds, written whole or with a zero fraction, and refuses one that is longer than [`WaitSeconds::MOST`].
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(number::read_whole(deserializer)?).ok_or_else(|| {
            D::Error::custom(format_args!("a wait longer than {} seconds", Self::MOST.0))
        })
    }
}

impl JsonSchema for WaitSeconds {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "WaitSeconds".into()
    }

    /// States a wait as the integer of its seconds, from 0 to [`WaitSeconds::MOST`]. A call's member that takes one says what its wait is for in place of this description.
    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "integer",
            "description": "How long a request asks the server to hold it, in whole seconds (API §6).",
            "minimum": 0,
            "maximum": Self::MOST.0,
        })
    }
}
