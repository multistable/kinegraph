// SPDX-License-Identifier: Apache-2.0
//! What each call of both ports answers, written so that the answers of every call compare as one.

use std::collections::BTreeSet;
use std::num::{NonZeroU8, NonZeroU32};

use deployed_spaces::DeployedSpaces;
use kept_deployments::{KeptDeployments, NotKept, NotRead};
use kinegraph_releases_postgres::Tables;

use crate::store::{over, revision, shop};

/// What one call answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// It answered: with a value, or, a keep, that it has moved.
    Answered,
    /// It answered that it is unavailable.
    Unavailable,
    /// It answered that what it keeps cannot be read.
    Unreadable,
}

impl From<NotRead> for Answer {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

impl From<deployed_spaces::NotRead> for Answer {
    fn from(not_read: deployed_spaces::NotRead) -> Self {
        match not_read {
            deployed_spaces::NotRead::Unavailable => Self::Unavailable,
            deployed_spaces::NotRead::Unreadable => Self::Unreadable,
        }
    }
}

impl From<NotKept> for Answer {
    fn from(not_kept: NotKept) -> Self {
        match not_kept {
            NotKept::Unavailable => Self::Unavailable,
            NotKept::Unreadable => Self::Unreadable,
            NotKept::Moved => Self::Answered,
        }
    }
}

/// Returns how `answer` reads, whichever port's it is.
pub(crate) fn answered<T, E: Into<Answer>>(answer: Result<T, E>) -> Answer {
    answer.map_or_else(Into::into, |_| Answer::Answered)
}

/// Returns what `tables` answers of `shop`, in which one deployment made the revision of `orders` under the digest of 1 live: what is live, that revision, the workflows, the live revision of `orders`, the spaces, a keep over that deployment that changes nothing, and the deployment by its number.
pub(crate) async fn answers(tables: &Tables) -> [Answer; 7] {
    let space = shop();
    let made = revision("orders", 1, "{}", &[]);
    let asked = BTreeSet::from([(made.workflow.clone(), made.digest.clone())]);
    [
        answered(tables.live(&space).await),
        answered(tables.revisions(&space, &asked).await),
        answered(tables.workflows(&space, None, NonZeroU8::MAX).await),
        answered(tables.live_of(&space, &made.workflow).await),
        answered(tables.spaces().await),
        answered(tables.keep(&space, &over(1, &[])).await),
        answered(tables.deployment(&space, NonZeroU32::MIN).await),
    ]
}
