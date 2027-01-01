# SPDX-License-Identifier: Apache-2.0
"""A client's call `message` of the runs: its body, `MessageBody`, and its reply (API §7.1).

The reply is a sum: a model for each verdict of this build (foundations §2.5), and one for the
verdict of a later build, `MessageReplyLater`.

The models are for two things: writing a body, through `Model.written`, and reading a reply that
the engine wrote. A reply's model reads past a member that it does not know (API §9), and takes a
word that a later build adds to a set as its text (versions §2); what `message` answers is read
through its verdict, by the reader that `kinegraph.client.runs` holds.

Written from `contracts/schemas/message.v1.json`, and never by hand, by:

    uv run --directory python --locked datamodel-codegen --profile message
"""

from __future__ import annotations

from enum import StrEnum
from typing import Annotated, Literal

from pydantic import ConfigDict, Field, JsonValue, RootModel

from kinegraph.formats.model import Model


class ArrivalId(RootModel[str]):
    root: str
    """An arrival's id: the text that an emission's emitter, or a message's sender, gave it (machine §2). One set of ids serves every arrival of a run (foundations §2.5), and it comes from outside the run, so it is compared as it is written, and no part is read out of it."""


class MessageReplyRunEnded(Model):
    """The run has ended, or was asked to stop."""

    verdict: Literal["run_ended"]


class MessageReplyNoReceive(Model):
    """The run has no such receive."""

    verdict: Literal["no_receive"]


class MessageReplyDuplicate(Model):
    """An arrival with the message's id was taken before."""

    verdict: Literal["duplicate"]


class MessageReplyTaken(Model):
    """The receive takes one message, and has taken it."""

    verdict: Literal["taken"]


class MessageReplyFull(Model):
    """The receive is at its cap."""

    verdict: Literal["full"]


class MessageReplyAdmitted(Model):
    """The receive admitted the message."""

    verdict: Literal["admitted"]


class MessageReplyLater(Model):
    """Of a case that a later build adds: the members that every case holds."""

    verdict: str
    """The tag of a case that a later build adds to the union: a later word, which no case of this build holds (versions §2)."""


class Found(StrEnum):
    """The kind of value that stands at a position, or `missing` where no value stands, as at a key that a schema requires. It is written as its word, such as `boolean`."""

    null = "null"
    """`null`."""
    boolean = "boolean"
    """`true` or `false`."""
    number = "number"
    """A number, whole or not."""
    string = "string"
    """A string."""
    array = "array"
    """An array."""
    object = "object"
    """An object."""
    missing = "missing"
    """No value at all: a key that is required and not there, or no value where the whole value is meant."""


class MessageBody(Model):
    """The body of `message`: a message for a receive of the run."""

    model_config = ConfigDict(
        extra="forbid",
    )
    run: str
    """The id of the run that the message is for."""
    id: Annotated[str, Field(max_length=128, min_length=1)]
    """The message's id, which its sender gives: a text of 1 to 128 characters (API §7.1). A message sent again with the same id is given the first verdict that applies then: `duplicate` where the first was taken and the run has not ended and was not asked to stop, and `run_ended` where it has ended or was asked to stop since (API §8)."""
    receive: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The name of the receive that the message is for."""
    payload: JsonValue
    """What the message carries: any JSON value, null among them, held to a value's bound (bounds §1)."""


class Violation(Model):
    """Where a value does not pass, what was expected there, and the kind of value that was found."""

    at: Annotated[str, Field(pattern="^(/([^~/]|~[01])*)*$")]
    """A JSON Pointer (RFC 6901) to the position in the value, empty where the whole value is meant, as for a bound. Of a configuration that its kind's type refuses, it is the place that the library's reader names: the fault's own, or the nearest above it that the reader can say, and never a place beside the fault; `found` is said of that place (errors §1)."""
    expected: str
    """What the schema, the bound, the rule or the type expected there, as text. The wording is its writer's own, the engine's or the library's, and never text that a kind's code wrote."""
    found: Found | str
    """The kind of value that was found there, or `missing` where a required key, or the whole value, is not there."""


class MessageReplyViolated(Model):
    """The payload does not pass the receive's schema."""

    verdict: Literal["violated"]
    violation: Violation
    """Where the payload does not pass, and what was expected there (types §2.5)."""


class MessageCall(
    RootModel[
        MessageBody
        | MessageReplyRunEnded
        | MessageReplyNoReceive
        | MessageReplyViolated
        | MessageReplyDuplicate
        | MessageReplyTaken
        | MessageReplyFull
        | MessageReplyAdmitted
        | MessageReplyLater
    ]
):
    root: Annotated[
        MessageBody
        | MessageReplyRunEnded
        | MessageReplyNoReceive
        | MessageReplyViolated
        | MessageReplyDuplicate
        | MessageReplyTaken
        | MessageReplyFull
        | MessageReplyAdmitted
        | MessageReplyLater,
        Field(title="MessageCall"),
    ]
    """The call `message` of runs (API §7.1, foundations §2.5): its body, `MessageBody`, a message for a receive of the run, and its reply, `MessageReply`, the verdict with the violation beside `violated`, each under `$defs`. A body or a reply is judged by the definition of its own; either passes this one. A body holds no member that the call does not take (API §1); a reply's object takes a member that it does not state, which a client reads past (API §9)."""
