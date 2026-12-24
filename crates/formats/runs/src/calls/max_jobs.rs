// SPDX-License-Identifier: Apache-2.0
//! How many jobs a worker asks `take` for: `max_jobs`, from 1 to 100 (API §7.1).
//!
//! One type states the bound, so that it is stated once. A [`MaxJobs`] is made only within the bound, and read only within it: a body that asks for none, or for more, is refused, as the server refuses it (`malformed`, API §4). It is read as the whole number where it is written with a zero fraction, as `100.0` is (types §2.6), and the bound is then the type's to judge. Its schema is written in place, in `take`'s own, as the plain integer that the bound makes it.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

/// How many jobs a worker asks `take` for, from 1 to 100 (API §7.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct MaxJobs(u8);

impl MaxJobs {
    /// The fewest jobs that a `take` may ask for: 1 (API §7.1).
    pub const FEWEST: Self = Self(1);

    /// The most jobs that a `take` may ask for: 100 (API §7.1).
    pub const MOST: Self = Self(100);

    /// Returns the count of `jobs`, or none where it is fewer than [`MaxJobs::FEWEST`] or more than [`MaxJobs::MOST`].
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::MaxJobs;
    ///
    /// assert_eq!(MaxJobs::new(1), Some(MaxJobs::FEWEST));
    /// assert_eq!(MaxJobs::new(100), Some(MaxJobs::MOST));
    /// assert_eq!(MaxJobs::MOST.jobs(), 100);
    /// assert_eq!(MaxJobs::new(0), None);
    /// assert_eq!(MaxJobs::new(101), None);
    /// ```
    #[must_use]
    pub const fn new(jobs: u8) -> Option<Self> {
        if jobs >= Self::FEWEST.0 && jobs <= Self::MOST.0 {
            Some(Self(jobs))
        } else {
            None
        }
    }

    /// Returns how many jobs it is.
    #[must_use]
    pub const fn jobs(self) -> u8 {
        self.0
    }
}

impl<'de> Deserialize<'de> for MaxJobs {
    /// Reads a count of jobs, written whole or with a zero fraction, and refuses one that is fewer than [`MaxJobs::FEWEST`] or more than [`MaxJobs::MOST`].
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(number::read_whole(deserializer)?).ok_or_else(|| {
            D::Error::custom(format_args!("no job, or more than {} jobs", Self::MOST.0))
        })
    }
}

impl JsonSchema for MaxJobs {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "MaxJobs".into()
    }

    /// States a count of jobs as the integer that it is, from [`MaxJobs::FEWEST`] to [`MaxJobs::MOST`]. `take`'s member says what its count is for in place of this description.
    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "integer",
            "description": "How many jobs a worker asks `take` for (API §7.1).",
            "minimum": Self::FEWEST.0,
            "maximum": Self::MOST.0,
        })
    }
}
