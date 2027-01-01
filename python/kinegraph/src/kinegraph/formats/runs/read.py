# SPDX-License-Identifier: Apache-2.0
"""A client's call `read` of the runs: its body, `Read`, and its reply, `Record` (API §6, §7.1).

The models are for two things: writing a body, through `Model.written`, and reading a reply that
the engine wrote. A reply's model reads past a member that it does not know (API §9), and takes a
word that a later build adds to a set, or a case that it adds to a union, as what every case holds
(versions §2).

Written from `contracts/schemas/read.v1.json`, and never by hand, by:

    uv run --directory python --locked datamodel-codegen --profile read
"""

from __future__ import annotations

from enum import Enum, StrEnum
from typing import Annotated, Literal

from pydantic import ConfigDict, Field, JsonValue, RootModel, StringConstraints

from kinegraph.formats.model import Model


class Edition1(RootModel[int]):
    root: Annotated[int, Field(ge=1, le=9007199254740991)]
    """A number that a later build adds to the set, which a reader takes as a name, and reads on (versions §2)."""


class Edition(Enum):
    """The edition of the engine's rules that a run keeps (versions §2), written as its number."""

    int_1 = 1


class WrittenBy(StrEnum):
    """Who wrote a run's status (record §3)."""

    machine = "machine"
    """The machine worked the status out."""


class TimerName(StrEnum):
    """A timer's name, which says what it is for (machine §4)."""

    wait = "wait"
    """A wait node's timer (machine §5.5)."""


class Worker(Model):
    """The worker that an attempt was handed out to (record §2.3): the name and the build that it gave with its `take` (worker §3), which the engine shows and reads for nothing else."""

    name: str
    """The worker's name."""
    build: str
    """The worker's build."""


class Failure(Model):
    """An error, with whether another attempt could help."""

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


class MessageForReceive(Model):
    """A receive of the run, by its name."""

    receive: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """A name in a document: 1 to 63 of letters, digits, `_` and `-`, as a node's id is written (document §2). A port, a message edge and a receive are named so too."""


class SenderPrincipal(Model):
    """A principal, by its name (principals §2), which is access's word, written as its text."""

    principal: str


class MessageVerdict(StrEnum):
    """The verdict of a message, by the name that foundations §2.5 gives it: the first of the seven that applies, in this order."""

    run_ended = "run_ended"
    """The run has ended, or was asked to stop."""
    no_receive = "no_receive"
    """The run has no such receive."""
    violated = "violated"
    """The payload does not pass the receive's schema."""
    duplicate = "duplicate"
    """An arrival with the message's id was taken before."""
    taken = "taken"
    """The receive takes one message, and has taken it."""
    full = "full"
    """The receive is at its cap."""
    admitted = "admitted"
    """The receive admitted the message."""


class Read(Model):
    """The body of `read`."""

    model_config = ConfigDict(
        extra="forbid",
    )
    run: str
    """The id of the run whose record is read."""
    after: Annotated[int | None, Field(ge=1, le=9007199254740991)] = None
    """A record's number. Given, the reply is the update after it: what changed after that number alone (record §7). Left out, the reply is the whole record."""
    wait_seconds: Annotated[int | None, Field(ge=0, le=60)] = None
    """How long the server holds the request until the record's number is greater than `after`, in seconds (API §6). It is given only with `after`. Left out, the server holds it for none."""


class Error(Model):
    """An error: its type, text for a person, and the details that its type states."""

    type: Annotated[str, Field(pattern="^[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)+$")]
    """The error type (errors §2)."""
    message: str
    """Text for a person. Nothing decides by it."""
    details: dict[str, JsonValue] | None = None
    """An object with the keys that the error type states. An error whose type states none has none."""


class OpenJob(Model):
    """A job: the work of a firing, done outside the machine."""

    open: Literal["job"]
    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The node of the job's firing."""
    tag: str
    """The tag of the job's firing."""
    key: str
    """The job's key."""
    kind: Annotated[
        str,
        Field(
            pattern="^([a-z][a-z0-9_]*\\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})@[A-Za-z0-9_.-]{1,64}$"
        ),
    ]
    """The kind and the version of the node."""
    handed_out: bool
    """Whether an attempt at the job is handed out (worker §4)."""


class OpenTimer(Model):
    """A timer that a firing set."""

    open: Literal["timer"]
    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The node of the firing that set the timer."""
    tag: str
    """The tag of the firing that set the timer."""
    key: str
    """The timer's key."""
    name: TimerName | str
    """The timer's name, which says what it is for."""
    at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the timer is due."""


class OpenLater(Model):
    """Of a case that a later build adds: the members that every case holds."""

    open: str
    """The tag of a case that a later build adds to the union: a later word, which no case of this build holds (versions §2)."""
    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """A name in a document: 1 to 63 of letters, digits, `_` and `-`, as a node's id is written (document §2). A port, a message edge and a receive are named so too."""
    tag: str
    """A firing's tag: the text that tells apart the firings of one node in one run (machine §4). It is `[]` for the root tag, and else the JSON list of the node, the port and the id of the token that made it. A worker writes it in its logs as its SHA-256 (worker §2), and reads no part out of it."""
    key: JsonValue


class SecretRead(Model):
    """A read of a secret: the secret's name, and the position in the configuration that its value fills, which is never the whole configuration, so a read at the whole is refused."""

    name: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+([-_][a-z0-9]+)*$")]
    """The secret's name."""
    at: Annotated[str, Field(min_length=1, pattern="^(/([^~/]|~[01])*)*$")]
    """A JSON Pointer (RFC 6901) into `config` to the position that the value fills, which is never the whole configuration, and so never empty."""


class Attempt(Model):
    """An attempt at a firing's work, as a record holds it (record §2.3). Its schema says that `worker` comes only with `handed_out_at`; `handed_out_at` may come with no `worker`, as at the server's own work, which no worker is handed (local §4)."""

    attempt: Annotated[int, Field(ge=1, le=4294967295)]
    """The attempt's number, from 1."""
    worker: Worker | None = None
    """The worker that it was handed out to, left out where it was not handed out to one."""
    ready_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant from which it could be handed out: for a first attempt, the instant of the step that asked for it; for another, the instant before which it must not start, which its command carried (machine §3, §5.3)."""
    handed_out_at: Annotated[
        str | None,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ] = None
    """The instant at which it was handed out, left out where it was not."""
    ended_at: Annotated[
        str | None,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ] = None
    """The instant at which it ended, left out where it has not."""
    failure: Failure | None = None
    """Where it failed: the failure as it was settled (errors §1)."""


class Token(Model):
    """A token, as a record holds it (record §2.4): one part of the record. A token never changes (law 3), and the record holds every token of the run, in the order in which the machine took them."""

    id: str
    """The token's id."""
    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The node that emitted it."""
    tag: str
    """The tag that it is under: that of the firing that emitted it or, of a message that a receive admitted, the tag that the token made."""
    port: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The port that it was emitted on."""
    payload: JsonValue
    """Its payload, whole."""
    at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the machine took it."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that added it."""


class Message(Model):
    """A message that arrived for the run while it was live, as a record holds it (record §2.5): one part of the record. It never changes, and the record holds every one, in the order in which the machine took them."""

    id: str
    """The message's id, which its sender gave. Several messages of a record may hold one id, since only one that is admitted takes it: one that was refused may be sent again under its id, and is then judged afresh."""
    for_: Annotated[MessageForReceive | dict[str, JsonValue], Field(alias="for")]
    """What the message is for."""
    sender: SenderPrincipal | dict[str, JsonValue]
    """Who sent it."""
    verdict: MessageVerdict | str
    """Its verdict, by the name that foundations §2.5 gives it."""
    at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the machine took it."""
    payload: JsonValue | None = None
    """Its payload, whole. It is left out where a receive admitted the message, whose payload is that of the token that the receive emitted."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that added it."""


class RunPending(Model):
    """The run's start is kept, and its first step is not made yet (record §1)."""

    run: str
    """The run's id."""
    workflow: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+(-[a-z0-9]+)*$")]
    """The workflow's name."""
    revision: Annotated[str, Field(max_length=71, min_length=71, pattern="^sha256:[0-9a-f]{64}$")]
    """The digest of the revision that the run started from (deployments §1)."""
    edition: Edition | Edition1 | None = None
    """The edition that the run keeps, from its first step on (versions §2): left out while the run is `pending`."""
    written_by: WrittenBy | str
    """Who wrote the status (record §3)."""
    trigger: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The id of the trigger that the run started from."""
    started_by: str | None = None
    """The name of the principal that started the run, for a start by name (record §2.1): a principal's name, which is access's word, written as its text. It is left out of a run that a request at the door, a provider's event or a call started."""
    key: Annotated[str | None, Field(min_length=1)] = None
    """The start's key (starts §3), left out where the start had none."""
    labels: (
        dict[
            Annotated[
                str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+([-_][a-z0-9]+)*$")
            ],
            Annotated[str, StringConstraints(pattern=r"^[^\x00]*$")],
        ]
        | None
    ) = None
    """The run's labels (starts §1), left out where it has none."""
    input: JsonValue
    """The run's input."""
    started_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the run started."""
    open: list[OpenJob | OpenTimer | OpenLater]
    """What the run waits for (record §2.6). A run that is live and whose `open` is empty is between two steps."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed these fields."""
    status: Literal["pending"]


class RunRunning(Model):
    """The run has started, and has not ended."""

    run: str
    """The run's id."""
    workflow: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+(-[a-z0-9]+)*$")]
    """The workflow's name."""
    revision: Annotated[str, Field(max_length=71, min_length=71, pattern="^sha256:[0-9a-f]{64}$")]
    """The digest of the revision that the run started from (deployments §1)."""
    edition: Edition | Edition1
    """The edition that the run keeps, from its first step on (versions §2): left out while the run is `pending`."""
    written_by: WrittenBy | str
    """Who wrote the status (record §3)."""
    trigger: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The id of the trigger that the run started from."""
    started_by: str | None = None
    """The name of the principal that started the run, for a start by name (record §2.1): a principal's name, which is access's word, written as its text. It is left out of a run that a request at the door, a provider's event or a call started."""
    key: Annotated[str | None, Field(min_length=1)] = None
    """The start's key (starts §3), left out where the start had none."""
    labels: (
        dict[
            Annotated[
                str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+([-_][a-z0-9]+)*$")
            ],
            Annotated[str, StringConstraints(pattern=r"^[^\x00]*$")],
        ]
        | None
    ) = None
    """The run's labels (starts §1), left out where it has none."""
    input: JsonValue
    """The run's input."""
    started_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the run started."""
    open: list[OpenJob | OpenTimer | OpenLater]
    """What the run waits for (record §2.6). A run that is live and whose `open` is empty is between two steps."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed these fields."""
    status: Literal["running"]


class RunCompleted(Model):
    """The run ended with its output worked out."""

    run: str
    """The run's id."""
    workflow: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+(-[a-z0-9]+)*$")]
    """The workflow's name."""
    revision: Annotated[str, Field(max_length=71, min_length=71, pattern="^sha256:[0-9a-f]{64}$")]
    """The digest of the revision that the run started from (deployments §1)."""
    edition: Edition | Edition1
    """The edition that the run keeps, from its first step on (versions §2): left out while the run is `pending`."""
    written_by: WrittenBy | str
    """Who wrote the status (record §3)."""
    trigger: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The id of the trigger that the run started from."""
    started_by: str | None = None
    """The name of the principal that started the run, for a start by name (record §2.1): a principal's name, which is access's word, written as its text. It is left out of a run that a request at the door, a provider's event or a call started."""
    key: Annotated[str | None, Field(min_length=1)] = None
    """The start's key (starts §3), left out where the start had none."""
    labels: (
        dict[
            Annotated[
                str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+([-_][a-z0-9]+)*$")
            ],
            Annotated[str, StringConstraints(pattern=r"^[^\x00]*$")],
        ]
        | None
    ) = None
    """The run's labels (starts §1), left out where it has none."""
    input: JsonValue
    """The run's input."""
    started_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the run started."""
    open: list[OpenJob | OpenTimer | OpenLater]
    """What the run waits for (record §2.6). A run that is live and whose `open` is empty is between two steps."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed these fields."""
    status: Literal["completed"]
    output: JsonValue
    """The run's output."""
    ended_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the run ended."""


class RunFailed(Model):
    """The run failed."""

    run: str
    """The run's id."""
    workflow: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+(-[a-z0-9]+)*$")]
    """The workflow's name."""
    revision: Annotated[str, Field(max_length=71, min_length=71, pattern="^sha256:[0-9a-f]{64}$")]
    """The digest of the revision that the run started from (deployments §1)."""
    edition: Edition | Edition1
    """The edition that the run keeps, from its first step on (versions §2): left out while the run is `pending`."""
    written_by: WrittenBy | str
    """Who wrote the status (record §3)."""
    trigger: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The id of the trigger that the run started from."""
    started_by: str | None = None
    """The name of the principal that started the run, for a start by name (record §2.1): a principal's name, which is access's word, written as its text. It is left out of a run that a request at the door, a provider's event or a call started."""
    key: Annotated[str | None, Field(min_length=1)] = None
    """The start's key (starts §3), left out where the start had none."""
    labels: (
        dict[
            Annotated[
                str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+([-_][a-z0-9]+)*$")
            ],
            Annotated[str, StringConstraints(pattern=r"^[^\x00]*$")],
        ]
        | None
    ) = None
    """The run's labels (starts §1), left out where it has none."""
    input: JsonValue
    """The run's input."""
    started_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the run started."""
    open: list[OpenJob | OpenTimer | OpenLater]
    """What the run waits for (record §2.6). A run that is live and whose `open` is empty is between two steps."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed these fields."""
    status: Literal["failed"]
    error: Error
    """Its error (errors §3.3)."""
    ended_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the run ended."""


class RunCancelled(Model):
    """The run was asked to stop, and stopped."""

    run: str
    """The run's id."""
    workflow: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+(-[a-z0-9]+)*$")]
    """The workflow's name."""
    revision: Annotated[str, Field(max_length=71, min_length=71, pattern="^sha256:[0-9a-f]{64}$")]
    """The digest of the revision that the run started from (deployments §1)."""
    edition: Edition | Edition1
    """The edition that the run keeps, from its first step on (versions §2): left out while the run is `pending`."""
    written_by: WrittenBy | str
    """Who wrote the status (record §3)."""
    trigger: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The id of the trigger that the run started from."""
    started_by: str | None = None
    """The name of the principal that started the run, for a start by name (record §2.1): a principal's name, which is access's word, written as its text. It is left out of a run that a request at the door, a provider's event or a call started."""
    key: Annotated[str | None, Field(min_length=1)] = None
    """The start's key (starts §3), left out where the start had none."""
    labels: (
        dict[
            Annotated[
                str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+([-_][a-z0-9]+)*$")
            ],
            Annotated[str, StringConstraints(pattern=r"^[^\x00]*$")],
        ]
        | None
    ) = None
    """The run's labels (starts §1), left out where it has none."""
    input: JsonValue
    """The run's input."""
    started_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the run started."""
    open: list[OpenJob | OpenTimer | OpenLater]
    """What the run waits for (record §2.6). A run that is live and whose `open` is empty is between two steps."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed these fields."""
    status: Literal["cancelled"]
    ended_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the run ended."""


class RunLater(Model):
    """Of a case that a later build adds: the members that every case holds, and `ended_at` where the run has ended."""

    run: str
    """The run's id."""
    workflow: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+(-[a-z0-9]+)*$")]
    """The workflow's name."""
    revision: Annotated[str, Field(max_length=71, min_length=71, pattern="^sha256:[0-9a-f]{64}$")]
    """The digest of the revision that the run started from (deployments §1)."""
    edition: Edition | Edition1 | None = None
    """The edition that the run keeps, from its first step on (versions §2): left out while the run is `pending`."""
    written_by: WrittenBy | str
    """Who wrote the status (record §3)."""
    trigger: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The id of the trigger that the run started from."""
    started_by: str | None = None
    """The name of the principal that started the run, for a start by name (record §2.1): a principal's name, which is access's word, written as its text. It is left out of a run that a request at the door, a provider's event or a call started."""
    key: Annotated[str | None, Field(min_length=1)] = None
    """The start's key (starts §3), left out where the start had none."""
    labels: (
        dict[
            Annotated[
                str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+([-_][a-z0-9]+)*$")
            ],
            Annotated[str, StringConstraints(pattern=r"^[^\x00]*$")],
        ]
        | None
    ) = None
    """The run's labels (starts §1), left out where it has none."""
    input: JsonValue
    """The run's input."""
    started_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the run started."""
    open: list[OpenJob | OpenTimer | OpenLater]
    """What the run waits for (record §2.6). A run that is live and whose `open` is empty is between two steps."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed these fields."""
    status: str
    """The tag of a case that a later build adds to the union: a later word, which no case of this build holds (versions §2)."""
    ended_at: Annotated[
        str | None,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ] = None
    """The instant at which the run ended, where it has ended. A reader that does not know the status reads this member: the run has ended where it is there, and is live otherwise (record §2, §3)."""


class FiringPending(Model):
    """The firing waits for its work to start."""

    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The firing's node."""
    tag: str
    """The firing's tag."""
    config: dict[str, JsonValue] | None = None
    """The firing's configuration, as it was resolved when the firing started. Each position that a secret fills holds null (law 17)."""
    secrets: list[SecretRead] | None = None
    """Each read of a secret in the configuration, written as an item of a job's `secrets` is (worker §2)."""
    attempts: list[Attempt] | None = None
    """The attempts at the firing's job, in the order of their numbers (record §2.3)."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed the firing."""
    phase: Literal["pending"]


class FiringRunning(Model):
    """Its work has started, and has not settled."""

    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The firing's node."""
    tag: str
    """The firing's tag."""
    config: dict[str, JsonValue] | None = None
    """The firing's configuration, as it was resolved when the firing started. Each position that a secret fills holds null (law 17)."""
    secrets: list[SecretRead] | None = None
    """Each read of a secret in the configuration, written as an item of a job's `secrets` is (worker §2)."""
    attempts: list[Attempt] | None = None
    """The attempts at the firing's job, in the order of their numbers (record §2.3)."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed the firing."""
    phase: Literal["running"]
    started_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the firing started."""


class FiringSucceeded(Model):
    """Its work succeeded."""

    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The firing's node."""
    tag: str
    """The firing's tag."""
    config: dict[str, JsonValue] | None = None
    """The firing's configuration, as it was resolved when the firing started. Each position that a secret fills holds null (law 17)."""
    secrets: list[SecretRead] | None = None
    """Each read of a secret in the configuration, written as an item of a job's `secrets` is (worker §2)."""
    attempts: list[Attempt] | None = None
    """The attempts at the firing's job, in the order of their numbers (record §2.3)."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed the firing."""
    phase: Literal["succeeded"]
    ports: list[Annotated[str, StringConstraints(pattern=r"^[A-Za-z0-9_-]{1,63}$")]]
    """The ports that it made active."""
    started_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the firing started."""
    ended_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which it settled."""


class FiringFailed(Model):
    """It failed."""

    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The firing's node."""
    tag: str
    """The firing's tag."""
    config: dict[str, JsonValue] | None = None
    """The firing's configuration, as it was resolved when the firing started. Each position that a secret fills holds null (law 17)."""
    secrets: list[SecretRead] | None = None
    """Each read of a secret in the configuration, written as an item of a job's `secrets` is (worker §2)."""
    attempts: list[Attempt] | None = None
    """The attempts at the firing's job, in the order of their numbers (record §2.3)."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed the firing."""
    phase: Literal["failed"]
    error: Error
    """Its error (errors §1)."""
    started_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which the firing started."""
    ended_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which it settled."""


class FiringSkipped(Model):
    """It did no work, and no in-edge failed."""

    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The firing's node."""
    tag: str
    """The firing's tag."""
    config: dict[str, JsonValue] | None = None
    """The firing's configuration, as it was resolved when the firing started. Each position that a secret fills holds null (law 17)."""
    secrets: list[SecretRead] | None = None
    """Each read of a secret in the configuration, written as an item of a job's `secrets` is (worker §2)."""
    attempts: list[Attempt] | None = None
    """The attempts at the firing's job, in the order of their numbers (record §2.3)."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed the firing."""
    phase: Literal["skipped"]


class FiringUpstreamFailed(Model):
    """It did no work, and an in-edge failed."""

    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The firing's node."""
    tag: str
    """The firing's tag."""
    config: dict[str, JsonValue] | None = None
    """The firing's configuration, as it was resolved when the firing started. Each position that a secret fills holds null (law 17)."""
    secrets: list[SecretRead] | None = None
    """Each read of a secret in the configuration, written as an item of a job's `secrets` is (worker §2)."""
    attempts: list[Attempt] | None = None
    """The attempts at the firing's job, in the order of their numbers (record §2.3)."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed the firing."""
    phase: Literal["upstream_failed"]


class FiringCancelled(Model):
    """It was cancelled, whether it had started or not (foundations §2.4)."""

    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The firing's node."""
    tag: str
    """The firing's tag."""
    config: dict[str, JsonValue] | None = None
    """The firing's configuration, as it was resolved when the firing started. Each position that a secret fills holds null (law 17)."""
    secrets: list[SecretRead] | None = None
    """Each read of a secret in the configuration, written as an item of a job's `secrets` is (worker §2)."""
    attempts: list[Attempt] | None = None
    """The attempts at the firing's job, in the order of their numbers (record §2.3)."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed the firing."""
    phase: Literal["cancelled"]
    started_at: Annotated[
        str | None,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ] = None
    """The instant at which the firing started, left out where it had not."""
    ended_at: Annotated[
        str,
        Field(
            pattern="^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{0,8}[1-9])?Z$"
        ),
    ]
    """The instant at which it settled."""


class FiringLater(Model):
    """Of a case that a later build adds: the members that every case holds."""

    node: Annotated[str, Field(pattern="^[A-Za-z0-9_-]{1,63}$")]
    """The firing's node."""
    tag: str
    """The firing's tag."""
    config: dict[str, JsonValue] | None = None
    """The firing's configuration, as it was resolved when the firing started. Each position that a secret fills holds null (law 17)."""
    secrets: list[SecretRead] | None = None
    """Each read of a secret in the configuration, written as an item of a job's `secrets` is (worker §2)."""
    attempts: list[Attempt] | None = None
    """The attempts at the firing's job, in the order of their numbers (record §2.3)."""
    changed: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number at the write that last changed the firing."""
    phase: str
    """The tag of a case that a later build adds to the union: a later word, which no case of this build holds (versions §2)."""


class Record(Model):
    """What `read` answers: the record, or the update after a number (API §7.1). The two are written alike."""

    number: Annotated[int, Field(ge=1, le=9007199254740991)]
    """The record's number."""
    run: RunPending | RunRunning | RunCompleted | RunFailed | RunCancelled | RunLater | None = None
    """The run's own fields, with their `changed` (record §2.1). Left out of an update where they did not change after its `after`."""
    firings: list[
        FiringPending
        | FiringRunning
        | FiringSucceeded
        | FiringFailed
        | FiringSkipped
        | FiringUpstreamFailed
        | FiringCancelled
        | FiringLater
    ]
    """The firings that the reply holds (record §2.2)."""
    tokens: list[Token]
    """The tokens that the reply holds (record §2.4)."""
    messages: list[Message]
    """The messages that the reply holds (record §2.5)."""
    receipts: list[JsonValue]
    """The receipts that the reply holds (record §2.5). No runner of this build writes one; where a store keeps one, the reply holds it as it was kept."""
    asked_jobs: list[JsonValue]
    """The jobs that a process asked for, which the reply holds (record §2.7). No runner of this build writes one; where a store keeps one, the reply holds it as it was kept."""
    asked_approvals: list[JsonValue]
    """The approvals that a process asked for, which the reply holds (record §2.7). No runner of this build writes one; where a store keeps one, the reply holds it as it was kept."""
    turn_summaries: list[JsonValue]
    """The summaries of turns that the reply holds (record §2.8). No runner of this build writes one; where a store keeps one, the reply holds it as it was kept."""


class ReadCall(RootModel[Read | Record]):
    root: Annotated[Read | Record, Field(title="ReadCall")]
    """The call `read` of runs (API §6, §7.1): its body, `Read`, and its reply, `ReadReply`, the record or an update, with the parts of a record as `record.v1.json` states them, each under `$defs`. A body or a reply is judged by the definition of its own; either passes this one. A reply's object takes a member that it does not state, which a client reads past (API §9)."""
