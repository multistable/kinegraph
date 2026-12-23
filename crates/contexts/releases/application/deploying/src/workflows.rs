// SPDX-License-Identifier: Apache-2.0
//! `workflows`: a space's workflows, in pages, as a list of API §5 (API §7.2).

use std::num::NonZeroU8;

use access::Space;
use graphs::WorkflowName;
use kept_deployments::{KeptDeployments, NotRead};
use releases::{WorkflowsBody, WorkflowsReply};

/// How many workflows a page holds where `limit` is left out (API §5).
const LIMIT: u8 = 50;

/// The most workflows that a page holds (API §5).
const MOST: u8 = 100;

/// Why `workflows` answers no list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotListed {
    /// `after` is not written as a workflow's name, so it is no `next` that the server made: the calls answer `malformed` at `/after` (API §4, §5).
    AfterNotMade,
    /// What keeps the deployments did not serve the call: the calls answer `unavailable` (API §4).
    Unavailable,
    /// What keeps the deployments cannot read back what it holds: a fault of the server's own, which the calls answer `internal_error` (API §4).
    Unreadable,
}

/// Returns the page of the workflows of `space` that `body` asks for, from what `kept` keeps: the workflows in the order of their names, compared byte by byte, from the first past `after` where it is given, at most `limit`, 50 where it is left out; and `next`, the name of the last of the page, where more remain.
///
/// The calls refuse a `limit` outside 1 to 100 before, as the schema states the bound (API §5); one that reaches here so is read as the nearer bound.
///
/// # Errors
///
/// [`NotListed::AfterNotMade`] where `after` is not written as a workflow's name, before `kept` is asked; [`NotListed::Unavailable`] and [`NotListed::Unreadable`] as `kept` answers.
pub async fn workflows(
    kept: &impl KeptDeployments,
    space: &Space,
    body: &WorkflowsBody,
) -> Result<WorkflowsReply, NotListed> {
    let after = (body.after.as_deref())
        .map(|after| WorkflowName::written(after).ok_or(NotListed::AfterNotMade))
        .transpose()?;
    let limit = body.limit.unwrap_or(LIMIT).clamp(1, MOST);
    let asked = NonZeroU8::MIN.saturating_add(limit);
    let mut items = (kept.workflows(space, after.as_ref(), asked).await).map_err(not_listed)?;
    let more = items.len() > usize::from(limit);
    items.truncate(usize::from(limit));
    let next = (items.last())
        .filter(|_| more)
        .map(|last| last.name.as_str().to_owned());
    Ok(WorkflowsReply { items, next })
}

/// Returns why no list is answered where `kept` read none.
const fn not_listed(not_read: NotRead) -> NotListed {
    match not_read {
        NotRead::Unavailable => NotListed::Unavailable,
        NotRead::Unreadable => NotListed::Unreadable,
    }
}
