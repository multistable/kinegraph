# SPDX-License-Identifier: Apache-2.0
"""What a kind states of itself, for one of its versions: its manifest (manifest §1 to §4).

The models are for writing a manifest, through `Model.written`, as a handler's library works one
out from the kind's code, and the lock file that holds a project's manifests (manifest §5). A
manifest that someone else wrote is judged by its schema and never by a model.

Written from `contracts/schemas/lock.v1.json`, which holds a manifest's schema whole, and never by
hand, by:

    uv run --directory python --locked datamodel-codegen --profile manifest
"""

from __future__ import annotations

from enum import StrEnum
from typing import Annotated, Literal, Optional

from pydantic import ConfigDict, Field, JsonValue, RootModel, StringConstraints

from kinegraph.formats.model import Model


class EffectPort(Model):
    """A port of an effect, which emits once."""

    model_config = ConfigDict(
        extra="forbid",
    )
    schema_: Annotated[dict[str, JsonValue], Field(alias="schema")]
    """The schema of what the port emits."""


class StatedFailure(Model):
    """What a kind states of one failure of its own code (errors §4)."""

    model_config = ConfigDict(
        extra="forbid",
    )
    description: str
    """What went wrong where the kind fails so, for whoever reads the error."""
    details: dict[str, JsonValue] | None = None
    """The schema of the error's `details`, which is an object's. Left out, the error has no `details`."""


class Exhausted(StrEnum):
    """What follows the last failed attempt of a node's work (document §2)."""

    fail = "fail"
    """The firing fails."""
    hold = "hold"
    """The firing becomes a held firing, which waits for a person."""


class ConnectionField(StrEnum):
    """Whether a node of a kind writes `connection` (providers §3)."""

    required = "required"
    """A node of the kind names a connection."""
    optional = "optional"
    """A node of the kind may name a connection."""


class LiteralModel(
    RootModel[
        Optional[
            bool
            | float
            | str
            | list[Optional["LiteralModel"]]
            | dict[str, Optional["LiteralModel"]]
        ]
    ]
):
    root: bool | float | str | list[LiteralModel | None] | dict[str, LiteralModel | None] | None
    """A literal at a position that takes no expression, so that none stands at any position inside it either: no object in it, at any depth, holds the key `$expr`. It gives itself (document §4)."""


class ProcessPort(Model):
    """A port of a process."""

    model_config = ConfigDict(
        extra="forbid",
    )
    schema_: Annotated[dict[str, JsonValue], Field(alias="schema")]
    """The schema of what the port emits."""
    closes: bool | None = None
    """`true` where an emission on the port is its firing's closing emission."""
    cap: Annotated[int | None, Field(ge=1, le=4294967295)] = None
    """The most emissions that one firing makes on a port that does not close. Left out, the port emits once."""


class NodePorts(Model):
    """The ports that a process leaves to each of its nodes (manifest §3)."""

    model_config = ConfigDict(
        extra="forbid",
    )
    stated_by: str
    """The field of `config` whose items each state one port."""
    schema_: Annotated[dict[str, JsonValue], Field(alias="schema")]
    """The schema of what each such port emits."""


class NodeKinds(Model):
    """The kinds that a process that takes turns leaves to each of its nodes (manifest §3)."""

    model_config = ConfigDict(
        extra="forbid",
    )
    stated_by: str
    """The field of `config` whose items each name one kind."""


class Runner(StrEnum):
    """A runner whose program the work of a mounted process is."""

    temporal = "temporal"
    """The Temporal runner."""


class Trigger(Model):
    """A kind of event, whose node is a trigger (providers §2)."""

    model_config = ConfigDict(
        extra="forbid",
    )
    shape: Literal["trigger"]
    manifest: Literal[1]
    """The version of this format, which is `1`."""
    kind: Annotated[str, Field(pattern="^[a-z][a-z0-9_]*\\.[A-Za-z0-9_.-]{1,128}$")]
    """The kind's name, which has a namespace."""
    version: Annotated[str, Field(pattern="^[A-Za-z0-9_.-]{1,64}$")]
    """The kind's version."""
    description: str
    """What an event of the kind is, for whoever chooses it."""
    config: dict[str, JsonValue]
    """The schema of what a node writes under `with` to say which events it wants."""
    event: dict[str, JsonValue]
    """The schema of the event."""
    connection: ConnectionField | None = None
    """Whether a node of the kind names a connection. Left out, it names none."""


class EffectPorts(Model):
    """The ports that an effect states: `main` alone. Its shape gives it `error`."""

    model_config = ConfigDict(
        extra="forbid",
    )
    main: EffectPort
    """The port on which the effect's firing succeeds."""


class Retry(Model):
    """How a node's work is tried again (document §2). A field that is left out takes what the kind's manifest says, and where it says nothing, the value that the document page gives."""

    model_config = ConfigDict(
        extra="forbid",
    )
    attempts: Annotated[int | None, Field(ge=1, le=4294967295)] = None
    """How many attempts the work gets. `1` means that it is never tried again."""
    first_seconds: Annotated[float | None, Field(ge=0.0, le=9007199254740991.0)] = None
    """The wait before the second attempt, in seconds."""
    factor: Annotated[float | None, Field(ge=1.0, le=9007199254740991.0)] = None
    """What each later wait is multiplied by."""
    non_retryable_error_types: list[str] | None = None
    """The types of error after which no further attempt is made."""
    exhausted: Exhausted | None = None
    """What follows the last failed attempt."""
    hold_seconds: Annotated[int | None, Field(ge=60, le=2592000)] = None
    """How long a held firing waits for a person, in seconds."""


class Example(Model):
    """What a kind gives for what it is given: a configuration, a port and what the port gave (manifest §4)."""

    model_config = ConfigDict(
        extra="forbid",
    )
    with_: Annotated[dict[str, JsonValue], Field(alias="with")]
    """A configuration whose reads are resolved, so it holds no expression: an object of literals."""
    port: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The port, one of the kind's own or one that the example's own `with` states."""
    output: JsonValue
    """What the port gave."""


class Effect(Model):
    """A kind whose work is done in attempts and settles once."""

    model_config = ConfigDict(
        extra="forbid",
    )
    shape: Literal["effect"]
    manifest: Literal[1]
    """The version of this format, which is `1`."""
    kind: Annotated[
        str, Field(pattern="^([a-z][a-z0-9_]*\\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})$")
    ]
    """The kind's name."""
    version: Annotated[str, Field(pattern="^[A-Za-z0-9_.-]{1,64}$")]
    """The kind's version."""
    description: str
    """What a node of the kind does, for whoever chooses it."""
    config: dict[str, JsonValue]
    """The schema of a node's configuration: what `with` takes (manifest §2)."""
    ports: EffectPorts
    """The effect's one port, `main`."""
    failures: (
        dict[
            Annotated[str, StringConstraints(pattern=r"^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$")],
            StatedFailure,
        ]
        | None
    ) = None
    """The failures of the kind's own code, each by its error type (errors §4). Left out, its code fails in no way of its own."""
    retry: Retry | None = None
    """What a node of the kind takes where it leaves `retry` out."""
    timeout_seconds: Annotated[int | None, Field(ge=1, le=4294967295)] = None
    """What a node of the kind takes where it leaves `timeout_seconds` out."""
    connection: ConnectionField | None = None
    """Whether a node of the kind names a connection. Left out, it names none."""
    examples: list[Example] | None = None
    """What the kind gives for what it is given (manifest §4)."""


class Process(Model):
    """A kind that stays open and waits for what happens to it."""

    model_config = ConfigDict(
        extra="forbid",
    )
    shape: Literal["process"]
    manifest: Literal[1]
    """The version of this format, which is `1`."""
    kind: Annotated[
        str, Field(pattern="^([a-z][a-z0-9_]*\\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})$")
    ]
    """The kind's name."""
    version: Annotated[str, Field(pattern="^[A-Za-z0-9_.-]{1,64}$")]
    """The kind's version."""
    description: str
    """What a node of the kind does, for whoever chooses it."""
    config: dict[str, JsonValue]
    """The schema of a node's configuration: what `with` takes (manifest §2)."""
    ports: dict[Annotated[str, StringConstraints(pattern=r"^[A-Za-z0-9_-]{1,63}$")], ProcessPort]
    """The ports that the process emits on, by name, but for those that it leaves to its nodes (manifest §3)."""
    node_ports: NodePorts | None = None
    """The ports that each node of the kind states for itself (manifest §3)."""
    node_kinds: NodeKinds | None = None
    """The kinds that each node of the kind names, whose jobs the process's turns may ask for (manifest §3)."""
    messages: (
        dict[
            Annotated[str, StringConstraints(pattern=r"^[A-Za-z0-9_-]{1,63}$")],
            dict[str, JsonValue],
        ]
        | None
    ) = None
    """The messages that the process takes, each a schema by its name."""
    state: dict[str, JsonValue] | None = None
    """The schema of what a process that takes turns keeps between its turns."""
    runner: Runner | None = None
    """The runner whose program the work of a mounted process is."""
    failures: (
        dict[
            Annotated[str, StringConstraints(pattern=r"^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$")],
            StatedFailure,
        ]
        | None
    ) = None
    """The failures of the kind's own code, each by its error type (errors §4). Left out, its code fails in no way of its own."""
    retry: Retry | None = None
    """What a node of the kind takes where it leaves `retry` out."""
    timeout_seconds: Annotated[int | None, Field(ge=1, le=4294967295)] = None
    """What a node of the kind takes where it leaves `timeout_seconds` out."""
    connection: ConnectionField | None = None
    """Whether a node of the kind names a connection. Left out, it names none."""
    examples: list[Example] | None = None
    """What the kind gives for what it is given (manifest §4)."""


class LockFile(Model):
    """The file in which a project keeps the manifests of its kinds, `kinds.lock.json` (manifest §5)."""

    model_config = ConfigDict(
        extra="forbid",
    )
    lock: Literal[1]
    """The version of this format, which is `1`."""
    kinds: list[Effect | Process | Trigger]
    """One manifest for each kind and version, sorted by kind and then by version, each compared as text."""


LiteralModel.model_rebuild()
