# SPDX-License-Identifier: Apache-2.0
"""A client of a space, and what it raises when a call of it is refused.

- `kinegraph.client.runs`: `Runs`, the client of the runs of one space.
- `kinegraph.client.refusals`: an exception for each class of a refusal, and for each reason.

The folder gives `Runs` with the models of what it answers: `Started`, `Record`, and a class for
each verdict of a message, whose sum is `MessageReply`. It gives what it raises for a refused call
too: `Refusal`, an exception for each class under it, and one for each reason under its class.
"""

from kinegraph.client.refusals import (
    AnswerRefused,
    CredentialRefused,
    DeploymentRefused,
    Forbidden,
    ForeignOrigin,
    Generic,
    InternalError,
    InvalidInput,
    KeysUnavailable,
    Malformed,
    MethodNotAllowed,
    NotFound,
    NotOpen,
    Refusal,
    Refused,
    ReplyUnread,
    RunLive,
    SenderUnproven,
    ServerUnreachable,
    ServerUnverified,
    StartRefused,
    TooLarge,
    Transient,
    Unauthenticated,
    Unavailable,
    UnknownRoute,
    UnsupportedMediaType,
    VersionUnspoken,
)
from kinegraph.client.runs import MessageReply, Runs
from kinegraph.formats.runs.message import (
    MessageReplyAdmitted,
    MessageReplyDuplicate,
    MessageReplyFull,
    MessageReplyLater,
    MessageReplyNoReceive,
    MessageReplyRunEnded,
    MessageReplyTaken,
    MessageReplyViolated,
)
from kinegraph.formats.runs.read import Record
from kinegraph.formats.runs.start import Started

__all__ = [
    "AnswerRefused",
    "CredentialRefused",
    "DeploymentRefused",
    "Forbidden",
    "ForeignOrigin",
    "Generic",
    "InternalError",
    "InvalidInput",
    "KeysUnavailable",
    "Malformed",
    "MessageReply",
    "MessageReplyAdmitted",
    "MessageReplyDuplicate",
    "MessageReplyFull",
    "MessageReplyLater",
    "MessageReplyNoReceive",
    "MessageReplyRunEnded",
    "MessageReplyTaken",
    "MessageReplyViolated",
    "MethodNotAllowed",
    "NotFound",
    "NotOpen",
    "Record",
    "Refusal",
    "Refused",
    "ReplyUnread",
    "RunLive",
    "Runs",
    "SenderUnproven",
    "ServerUnreachable",
    "ServerUnverified",
    "StartRefused",
    "Started",
    "TooLarge",
    "Transient",
    "Unauthenticated",
    "Unavailable",
    "UnknownRoute",
    "UnsupportedMediaType",
    "VersionUnspoken",
]
