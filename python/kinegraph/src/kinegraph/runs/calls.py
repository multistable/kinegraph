# SPDX-License-Identifier: Apache-2.0
"""The worker's three calls, `take`, `beat` and `settle`: the body of each, and what it answers.

Written from `contracts/schemas/worker.v1.json`, and never by hand, by:

    uv run --directory python --locked datamodel-codegen --profile worker
"""

from __future__ import annotations

from enum import StrEnum
from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field, JsonValue, RootModel, StringConstraints


class EffectGiven(BaseModel):
    """What an effect's work is given."""

    config: dict[str, JsonValue]
    """The node's configuration, as it was resolved when the firing started, the same at every attempt. Each position that a secret fills holds null."""


class SecretRead(BaseModel):
    """A read of a secret: the secret's name, and the position in the configuration that its value fills."""

    name: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+([-_][a-z0-9]+)*$")]
    """The secret's name, written as a space's name is (document §4)."""
    at: str
    """A JSON Pointer (RFC 6901) into `config` to the position that the value fills."""


class Beat(BaseModel):
    """The body of `beat`."""

    model_config = ConfigDict(
        extra="forbid",
    )
    protocol: Literal[1]
    """The protocol's version, which is `1`."""
    key: str
    """The job's key, as the worker was handed it."""
    attempt: Annotated[int, Field(ge=1)]
    """The attempt's number, as the worker was handed it."""


class BeatVerdict(StrEnum):
    """Whether a worker goes on with an attempt that it beats for."""

    go_on = "go_on"
    """The attempt is the worker's still."""
    stop = "stop"
    """The attempt has ended: the worker ends the work as soon as it can, and settles nothing."""
    unknown = "unknown"
    """The engine never handed the attempt out: the worker ends the work, and settles nothing."""


class SettleResult(BaseModel):
    """The body of `settle` for an attempt whose work succeeded."""

    model_config = ConfigDict(
        extra="forbid",
    )
    protocol: Literal[1]
    """The protocol's version, which is `1`."""
    key: str
    """The job's key, as the worker was handed it."""
    attempt: Annotated[int, Field(ge=1)]
    """The attempt's number, as the worker was handed it."""
    result: JsonValue
    """What the work gave. Of an effect, the payload that its node emits on `main`."""


class SettleVerdict(StrEnum):
    """What became of a settlement."""

    accepted = "accepted"
    """The attempt is settled as the worker said."""
    ended = "ended"
    """The attempt had ended before the settlement arrived, and the settlement changes nothing."""
    unknown = "unknown"
    """The engine never handed the attempt out, and the settlement changes nothing."""
    violated = "violated"
    """What was settled did not pass, and the attempt failed."""


class Violation(BaseModel):
    """Where a value does not pass, what was expected there, and the kind of value that was found."""

    model_config = ConfigDict(
        extra="forbid",
    )
    at: str
    """A JSON Pointer (RFC 6901) to the position in the value, empty where the whole value is meant, as for a bound."""
    expected: str
    """What the schema, the bound or the rule expected there."""
    found: str
    """The kind of value that was found there, or `missing` where a required key, or the whole value, is not there."""


class Take(BaseModel):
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


class EffectJob(BaseModel):
    """An attempt at an effect's work, as a worker is handed it."""

    key: str
    """The job's key (machine §4), the same for every attempt at the job. Work that must happen once is made safe to repeat by it."""
    attempt: Annotated[int, Field(ge=1)]
    """The attempt's number, from 1. With `key` it names the attempt in the calls that follow."""
    kind: Annotated[
        str, Field(pattern="^([a-z][a-z0-9_]*\\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})$")
    ]
    """The kind whose code is asked for."""
    version: Annotated[str, Field(pattern="^[A-Za-z0-9_.-]{1,64}$")]
    """The kind's version."""
    run: str
    """The run's id."""
    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]+$")]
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
    deadline: str
    """The instant by which the attempt must be settled."""
    trace: str
    """The trace under which the runner asked for the attempt, as the W3C's Trace Context writes it in `traceparent`, so that the worker's spans join it."""


class BeatReply(BaseModel):
    """What `beat` answers."""

    verdict: BeatVerdict
    """Whether the worker goes on with the attempt."""


class Failure(BaseModel):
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
    retry_after_seconds: Annotated[float | None, Field(ge=0.0)] = None
    """How long to wait before another attempt, in seconds, where what failed said so."""


class SettleReply(BaseModel):
    """What `settle` answers."""

    verdict: SettleVerdict
    """What became of the settlement."""
    violation: Violation | None = None
    """Why what was settled did not pass, beside `violated` alone."""


class Job(RootModel[EffectJob]):
    root: EffectJob
    """One attempt at a job, as a worker is handed it."""


class SettleFailure(BaseModel):
    """The body of `settle` for an attempt whose work did not succeed."""

    model_config = ConfigDict(
        extra="forbid",
    )
    protocol: Literal[1]
    """The protocol's version, which is `1`."""
    key: str
    """The job's key, as the worker was handed it."""
    attempt: Annotated[int, Field(ge=1)]
    """The attempt's number, as the worker was handed it."""
    failure: Failure
    """Why the work did not succeed."""


class TakeReply(BaseModel):
    """What `take` answers: the attempts that the worker is handed, which may be none."""

    jobs: list[Job]
    """The attempts that the worker is handed, at most as many as it said it would take."""


class WorkerCalls(
    RootModel[Take | TakeReply | Beat | BeatReply | SettleReply | SettleResult | SettleFailure]
):
    root: Annotated[
        Take | TakeReply | Beat | BeatReply | SettleReply | SettleResult | SettleFailure,
        Field(title="WorkerCalls"),
    ]
    """What a worker and the engine say to each other in the worker's three calls, `take`, `beat` and `settle` (worker §3, API §7.1): the body of each and what it answers, each under `$defs`. A body or an answer passes the definition of its own, and any of them passes this one."""
