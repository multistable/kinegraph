// SPDX-License-Identifier: Apache-2.0
//! What the server answers of its reasons: `GET /v1/reasons`, and `GET /v1/reasons/{reason}` (API §2, §4).
//!
//! The list is every reason of [`Reason::ALL`], in its order, including a reason of which no problem can be made yet: what a reason means is stated before any code gives it.

use schemars::JsonSchema;
use serde::Serialize;

use crate::problem::REASON_PATTERN;
use crate::{Answers, Class, Reason};

/// What `GET /v1/reasons` answers: every reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Reasons {
    /// Each reason, in the order of the API's table.
    items: Vec<ReasonItem>,
}

impl Reasons {
    /// Returns every reason.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_output::{Reason, Reasons};
    ///
    /// let reasons = Reasons::all();
    /// assert_eq!(reasons.items().len(), Reason::ALL.len());
    /// ```
    #[must_use]
    pub fn all() -> Self {
        Self {
            items: Reason::ALL.into_iter().map(ReasonItem::from).collect(),
        }
    }

    /// Returns each reason's item, in the order of the API's table.
    #[must_use]
    pub fn items(&self) -> &[ReasonItem] {
        &self.items
    }
}

/// One reason, with what a problem of it says each time: what `GET /v1/reasons/{reason}` answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ReasonItem {
    /// The reason's name.
    #[schemars(with = "String", pattern(REASON_PATTERN))]
    reason: Reason,
    /// The status of a reply that refuses for it.
    #[schemars(range(min = Reason::LEAST_STATUS, max = Reason::MOST_STATUS))]
    status: u16,
    /// Its class.
    code: Class,
    /// Its sentence.
    title: &'static str,
    /// The keys that a problem of it may hold in its details.
    details: &'static [&'static str],
    /// Who can clear a refusal for it.
    answers: Answers,
    /// What the client does next.
    fix: &'static str,
}

impl ReasonItem {
    /// Returns the reason that the item is of: everything else that it says is the reason's own.
    #[must_use]
    pub const fn reason(self) -> Reason {
        self.reason
    }
}

impl From<Reason> for ReasonItem {
    fn from(reason: Reason) -> Self {
        Self {
            reason,
            status: reason.status(),
            code: reason.class(),
            title: reason.title(),
            details: reason.details(),
            answers: reason.answers(),
            fix: reason.fix(),
        }
    }
}
