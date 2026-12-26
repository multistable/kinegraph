# SPDX-License-Identifier: Apache-2.0
"""What happens when a graph runs, as a worker takes part in it and a client starts and reads it.

`kinegraph.formats.runs.calls` holds the models of the worker's three calls and of the details of
`secret.not_found` and of `given.violated`, and `kinegraph.runs.secret`, written by hand, how a
secret's value is found, put in and withheld at each attempt. `kinegraph.runs.client`, written by
hand, holds `Runs`, the client of the runs of a space, which the package gives with the models of
what it answers, `Started` of `kinegraph.formats.runs.start` and `Record` of
`kinegraph.formats.runs.read`, and with what it raises for a refused call, of
`kinegraph.refusals`: `Refusal`, an exception for each class under it, and one for each reason
under its class.
"""

from kinegraph.formats.runs.read import Record
from kinegraph.formats.runs.start import Started
from kinegraph.refusals import (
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
from kinegraph.runs.client import Runs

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
