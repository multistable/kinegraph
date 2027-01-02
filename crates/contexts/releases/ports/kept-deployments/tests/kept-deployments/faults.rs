// SPDX-License-Identifier: Apache-2.0
//! The faults with which the adapter of `keeping.rs`, beside this file, can be told to keep, each of which the port's suite catches.

/// A fault that the adapter keeps with, each against one clause of the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It answers that it is unavailable, at every call.
    Unavailable,
    /// It answers that what it keeps cannot be read, at every call.
    Unreadable,
    /// It answers that it is unavailable at every keep, and reads as it should.
    KeepUnavailable,
    /// It answers that what a keep reads cannot be read, at every keep, and reads as it should.
    KeepUnreadable,
    /// It answers a space in which nothing was kept as one whose last deployment is numbered 1.
    NeverEmpty,
    /// It numbers each deployment two after the last.
    Gap,
    /// It keeps each text with its white space trimmed at its ends.
    Trimmed,
    /// It keeps each text with its byte order mark taken off and each carriage return before a line feed dropped.
    Normalised,
    /// It reads back the live revisions in the order in which they were made live.
    InOrderMade,
    /// It orders names as a collation does that skips `-`, in `live` and in `workflows`.
    HyphenSkipped,
    /// It keeps a deployment over any number.
    OverAny,
    /// It answers a deployment over a number that is not the last with the next number, and keeps nothing of it.
    Unrefused,
    /// It answers a deployment over a number that is not the last as moved, and keeps its revisions.
    MovedButKept,
    /// It refuses a deployment only over a number below the last, and keeps one over a number ahead.
    AheadTaken,
    /// It drops a revision when another of its workflow is made live.
    Dropped,
    /// It keeps a revision again each time it is made live.
    Twice,
    /// It keeps the texts given last of a revision made live again.
    Replaced,
    /// It finds a revision under its digest for any workflow.
    AnyWorkflow,
    /// It keeps every space's deployments as one space's.
    OneSpace,
    /// It numbers the deployments of every space from one counter.
    OneCounter,
    /// It finds a revision asked for by its digest in one space alone, the last, in the order of their names, that keeps it.
    FoundInOneSpace,
    /// It reads a revision's texts from the first space, in the order of their names, that keeps it.
    TextsOfAnySpace,
    /// It lists every workflow of a space, whatever it is asked.
    WholeList,
    /// It lists the workflows as a collation does that skips `-`, and reads back `live` in byte order.
    ListHyphenSkipped,
    /// It lists from the start where `after` names no workflow of the space.
    AfterUnknown,
    /// It lists each live workflow of a space with the digest of its live revision in the last space, in the order of their names, in which it has one.
    ListedOfAnySpace,
    /// It lists the workflows of every space past a name, each with its live revision in the space asked or with none, and from the first name those of that space alone.
    PagedOfAnySpace,
    /// It answers the live revision of a workflow by the digest of the revision of it kept last.
    LiveOfLastKept,
    /// It answers the live revision of a workflow by the digest of the revision of it kept first.
    LiveOfFirstKept,
    /// It answers the live revision of a workflow by that of the first live workflow whose name begins with the one asked.
    LiveOfBeginning,
    /// It answers the live revision of a workflow by that of the first space, in the order of their names, in which the workflow has one.
    LiveOfAnySpace,
    /// It answers that no workflow has a live revision.
    LiveOfNone,
    /// It leaves the live revision of a retired workflow live.
    RetiredStaysLive,
    /// It takes the live revision of a retired workflow away in every space.
    RetiredInEverySpace,
    /// It reads in `live_of` and in `workflows` that a workflow was retired of any space, so neither gives its live revision in another, and answers `live` as it should.
    RetiredOfAnySpace,
    /// It lists the live workflows alone, a retired one not among them.
    RetiredUnlisted,
    /// It drops the revisions of a workflow that it retires.
    RetiredDropped,
    /// It keeps evidence of no member as no evidence.
    EmptyEvidenceDropped,
    /// It keeps no label.
    LabelsDropped,
    /// It keeps the nodes that differ in a change of `changed` in the other order.
    DiffersReversed,
    /// It reads a deployment back by its number from the first space, in the order of their names, that kept one of that number.
    WholeOfAnySpace,
    /// It reads whether a deployment pruned from the first space, in the order of their names, that kept one of its number.
    PruneOfAnySpace,
    /// It reads a deployment's labels from the first space, in the order of their names, that kept one of its number.
    LabelsOfAnySpace,
    /// It reads a deployment's evidence from the first space, in the order of their names, that kept one of its number.
    EvidenceOfAnySpace,
    /// It reads what differs in a deployment's changes from every space that kept one of its number, so a workflow that the deployment added is read back as `changed` where another space's changed it.
    DiffersOfAnySpace,
    /// It answers a number past the space's last with its last deployment.
    PastLastAnswered,
}
