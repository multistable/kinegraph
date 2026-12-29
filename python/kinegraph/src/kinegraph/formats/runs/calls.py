# SPDX-License-Identifier: Apache-2.0
"""The worker's three calls, `take`, `beat` and `settle`: the body of each, and its reply.

Beside them, and in no call, stand the details of `secret.not_found` and of `given.violated`, a
violation (errors §3.1), as a failure's `details` hold them, and as a library writes them.

The calls' models are for two things: writing a body, through `Model.written`, and reading a
reply that the engine wrote. A reply's model reads past a member that it does not know (API §9),
and takes a word that a later build adds to a set as its text (versions §2); what `settle`
answers is read through its verdict, by the reader that `serving` holds. A body that someone else wrote is judged by its schema and never by
a model, since a model takes text for a number and reads null as left out.

Written from `contracts/schemas/worker.v1.json`, and never by hand, by:

    uv run --directory python --locked datamodel-codegen --profile worker
"""

from __future__ import annotations

from enum import StrEnum
from typing import Annotated, Literal

from pydantic import ConfigDict, Field, JsonValue, RootModel, StringConstraints

from kinegraph.formats.model import Model


class EffectGiven(Model):
    """What an effect's work is given."""

    config: dict[str, JsonValue]
    """The node's configuration, as it was resolved when the firing started, the same at every attempt. Each position that a secret fills holds null."""


class Beat(Model):
    """The body of `beat`."""

    model_config = ConfigDict(
        extra="forbid",
    )
    protocol: Literal[1]
    """The protocol's version, which is `1`."""
    key: str
    """The job's key, as the worker was handed it."""
    attempt: Annotated[int, Field(ge=1, le=4294967295)]
    """The attempt's number, as the worker was handed it."""


class BeatVerdict(StrEnum):
    """Whether a worker goes on with an attempt that it beats for."""

    go_on = "go_on"
    """The attempt is the worker's still."""
    stop = "stop"
    """The attempt has ended: the worker ends the work as soon as it can, and settles nothing."""
    unknown = "unknown"
    """The engine never handed the attempt out: the worker ends the work, and settles nothing."""


class SettleResult(Model):
    """The body of `settle` for an attempt whose work succeeded."""

    model_config = ConfigDict(
        extra="forbid",
    )
    protocol: Literal[1]
    """The protocol's version, which is `1`."""
    key: str
    """The job's key, as the worker was handed it."""
    attempt: Annotated[int, Field(ge=1, le=4294967295)]
    """The attempt's number, as the worker was handed it."""
    result: JsonValue
    """What the work gave. Of an effect, the payload that its node emits on `main`."""


class SettleReplyAccepted(Model):
    """The attempt is settled as the worker said."""

    verdict: Literal["accepted"]


class SettleReplyEnded(Model):
    """The attempt had ended before the settlement arrived, and the settlement changes nothing."""

    verdict: Literal["ended"]


class SettleReplyUnknown(Model):
    """The engine never handed the attempt out, and the settlement changes nothing."""

    verdict: Literal["unknown"]


class SettleReplyLater(Model):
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


class SecretWhat(StrEnum):
    """What was not found of a secret. It is written as its word, such as `folder`."""

    folder = "folder"
    """Nothing names a folder of secrets, or what is named is no folder that the library can enter."""
    space = "space"
    """The folder of secrets holds no folder of the job's space that the library can enter."""
    file = "file"
    """The space's folder holds no file of the secret's name that the library can read."""
    text = "text"
    """The secret's file is not UTF-8."""


class Violation(Model):
    """Where a value does not pass, what was expected there, and the kind of value that was found."""

    model_config = ConfigDict(
        extra="forbid",
    )
    at: Annotated[str, Field(pattern="^(/([^~/]|~[01])*)*$")]
    """A JSON Pointer (RFC 6901) to the position in the value, empty where the whole value is meant, as for a bound. Of a configuration that its kind's type refuses, it is the place that the library's reader names: the fault's own, or the nearest above it that the reader can say, and never a place beside the fault; `found` is said of that place (errors §1)."""
    expected: str
    """What the schema, the bound, the rule or the type expected there, as text. The wording is its writer's own, the engine's or the library's, and never text that a kind's code wrote."""
    found: Found
    """The kind of value that was found there, or `missing` where a required key, or the whole value, is not there."""


class Take(Model):
    """The body of `take`."""

    model_config = ConfigDict(
        extra="forbid",
    )
    protocol: Literal[1]
    """The protocol's version, which is `1`."""
    name: str
    """The worker's name, which the engine shows beside what the worker took, and reads for nothing else."""
    build: str
    """The worker's build, which the engine shows beside what the worker took, and reads for nothing else."""
    kinds: Annotated[
        list[
            Annotated[
                str,
                StringConstraints(
                    pattern=r"^([a-z][a-z0-9_]*\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})@[A-Za-z0-9_.-]{1,64}$"
                ),
            ]
        ],
        Field(min_length=1),
    ]
    """The kinds that the worker carries, each by its name and its version."""
    max_jobs: Annotated[int, Field(ge=1, le=100)]
    """How many jobs the worker will take."""
    wait_seconds: Annotated[int | None, Field(ge=0, le=60)] = None
    """How long the worker will wait for a job, in seconds. Left out, it waits for none."""


class SecretRead(Model):
    """A read of a secret: the secret's name, and the position in the configuration that its value fills, which is never the whole configuration, so a read at the whole is refused."""

    name: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+([-_][a-z0-9]+)*$")]
    """The secret's name."""
    at: Annotated[str, Field(min_length=1, pattern="^(/([^~/]|~[01])*)*$")]
    """A JSON Pointer (RFC 6901) into `config` to the position that the value fills, which is never the whole configuration, and so never empty."""


class BeatReply(Model):
    """What `beat` answers."""

    verdict: BeatVerdict | str
    """Whether the worker goes on with the attempt."""


class Failure(Model):
    """An error, with whether another attempt could help."""

    model_config = ConfigDict(
        extra="forbid",
    )
    type: Annotated[str, Field(pattern="^[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)+$")]
    """The error type (errors §2)."""
    message: str
    """Text for a person. Nothing decides by it."""
    details: dict[str, JsonValue] | None = None
    """An object with the keys that the error type states. An error whose type states none has none."""
    retryable: bool
    """False where another attempt could not help."""
    retry_after_seconds: Annotated[float | None, Field(ge=0.0, le=9007199254740991.0)] = None
    """How long to wait before another attempt, in seconds, where what failed said so."""


class ViolationRead(Model):
    """Where a value does not pass, what was expected there, and the kind of value that was found."""

    at: Annotated[str, Field(pattern="^(/([^~/]|~[01])*)*$")]
    """A JSON Pointer (RFC 6901) to the position in the value, empty where the whole value is meant, as for a bound. Of a configuration that its kind's type refuses, it is the place that the library's reader names: the fault's own, or the nearest above it that the reader can say, and never a place beside the fault; `found` is said of that place (errors §1)."""
    expected: str
    """What the schema, the bound, the rule or the type expected there, as text. The wording is its writer's own, the engine's or the library's, and never text that a kind's code wrote."""
    found: Found | str
    """The kind of value that was found there, or `missing` where a required key, or the whole value, is not there."""


class SecretNotFound(Model):
    """The details of `secret.not_found`: the secret, and what of it was not found."""

    model_config = ConfigDict(
        extra="forbid",
    )
    name: str
    """The secret's name."""
    what: SecretWhat
    """What was not found."""


class EffectJob(Model):
    """An attempt at an effect's work, as a worker is handed it."""

    key: str
    """The job's key (machine §4), the same for every attempt at the job. Work that must happen once is made safe to repeat by it."""
    attempt: Annotated[int, Field(ge=1, le=4294967295)]
    """The attempt's number, from 1. With `key` it names the attempt in the calls that follow."""
    kind: Annotated[
        str, Field(pattern="^([a-z][a-z0-9_]*\\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})$")
    ]
    """The kind whose code is asked for."""
    version: Annotated[str, Field(pattern="^[A-Za-z0-9_.-]{1,64}$")]
    """The kind's version."""
    run: str
    """The run's id."""
    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The firing's node."""
    tag: str
    """The firing's tag (machine §4), which a worker writes in its logs as its SHA-256."""
    space: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+([-_][a-z0-9]+)*$")]
    """The run's space."""
    given: EffectGiven
    """What the work is given."""
    connection: Annotated[str | None, Field(max_length=128, min_length=1)] = None
    """The connection that the node names, where it names one (providers §3)."""
    secrets: list[SecretRead]
    """Each read of a secret in the configuration, whose value the worker puts at its position."""
    deadline: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant by which the attempt must be settled, in the form of RFC 3339, in UTC and written with `Z`."""
    trace: Annotated[str, Field(pattern="^00-[0-9a-f]{32}-[0-9a-f]{16}-[0-9a-f]{2}$")]
    """The trace under which the runner asked for the attempt, as version `00` of the W3C's Trace Context writes it in `traceparent`: the version, the trace's id, the parent's id and the flags, in lower-case hexadecimal, joined by hyphens. The worker's spans join it."""


class SettleFailure(Model):
    """The body of `settle` for an attempt whose work did not succeed."""

    model_config = ConfigDict(
        extra="forbid",
    )
    protocol: Literal[1]
    """The protocol's version, which is `1`."""
    key: str
    """The job's key, as the worker was handed it."""
    attempt: Annotated[int, Field(ge=1, le=4294967295)]
    """The attempt's number, as the worker was handed it."""
    failure: Failure
    """Why the work did not succeed."""


class SettleReplyViolated(Model):
    """What was settled did not pass, and the attempt failed with `result.violated` or `failure.violated`."""

    verdict: Literal["violated"]
    violation: ViolationRead
    """Why what was settled did not pass."""


class Job(RootModel[EffectJob]):
    root: EffectJob
    """One attempt at a job, as a worker is handed it."""


class TakeReply(Model):
    """What `take` answers: the attempts that the worker is handed, which may be none."""

    jobs: list[Job]
    """The attempts that the worker is handed, at most as many as it said it would take."""


class WorkerCalls(
    RootModel[
        Take
        | TakeReply
        | Beat
        | BeatReply
        | SettleResult
        | SettleFailure
        | SettleReplyAccepted
        | SettleReplyEnded
        | SettleReplyUnknown
        | SettleReplyViolated
        | SettleReplyLater
    ]
):
    root: Annotated[
        Take
        | TakeReply
        | Beat
        | BeatReply
        | SettleResult
        | SettleFailure
        | SettleReplyAccepted
        | SettleReplyEnded
        | SettleReplyUnknown
        | SettleReplyViolated
        | SettleReplyLater,
        Field(title="WorkerCalls"),
    ]
    """What a worker and the engine say to each other in the worker's three calls, `take`, `beat` and `settle` (worker §3, API §7.1): the body of each and its reply, each under `$defs`. A body or a reply is judged by the definition of its own; any of them passes this one. A reply is read past a member that the worker does not know (API §9), and takes a word that a later build adds to a set, and a later case of what `settle` answers (versions §2); a body holds no member that its call does not take (API §1). Under `$defs` too, and in no call, stand the details of `secret.not_found` and of `given.violated`, a violation (errors §3.1), which a worker's library writes as a failure's `details`, each exact."""
