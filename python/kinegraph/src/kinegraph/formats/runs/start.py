# SPDX-License-Identifier: Apache-2.0
"""A client's call `start` of the runs: its body, `Start`, and its reply, `Started` (API §7.1).

The models are for two things: writing a body, through `Model.written`, and reading a reply that
the engine wrote. A reply's model reads past a member that it does not know (API §9), and takes a
word that a later build adds to a set as its text (versions §2).

Written from `contracts/schemas/start.v1.json`, and never by hand, by:

    uv run --directory python --locked datamodel-codegen --profile start
"""

from __future__ import annotations

from enum import StrEnum
from typing import Annotated

from pydantic import ConfigDict, Field, JsonValue, RootModel, StringConstraints

from kinegraph.formats.model import Model


class StartVerdict(StrEnum):
    """Whether a start made a run (starts §3, §4.3)."""

    started = "started"
    """The start made the run, which is written: it runs (starts §2)."""
    duplicate = "duplicate"
    """The start's key names a run of the workflow in the space already, and the start made none (starts §3)."""


class Started(Model):
    """What `start` answers: whether the start made a run, and the run's id (starts §4.3)."""

    verdict: StartVerdict | str
    """Whether the start made a run, or its key names one already."""
    run: str
    """The id of the run that the start made, or of the one that its key names."""


class Start(Model):
    """The body of `start`: a start by name (starts §1)."""

    model_config = ConfigDict(
        extra="forbid",
    )
    workflow: Annotated[str, Field(max_length=63, pattern="^[a-z0-9]+(-[a-z0-9]+)*$")]
    """The name of the workflow that the start asks for a run of."""
    event: dict[str, JsonValue] | None = None
    """The event that the start carries. Left out, it is an empty object (starts §1)."""
    key: Annotated[str | None, Field(min_length=1)] = None
    """The start's key: a text of at least one character (starts §3)."""
    labels: (
        dict[
            Annotated[
                str, StringConstraints(max_length=63, pattern=r"^[a-z0-9]+([-_][a-z0-9]+)*$")
            ],
            Annotated[str, StringConstraints(pattern=r"^[^\x00]*$")],
        ]
        | None
    ) = None
    """The labels that the run is to carry (starts §1)."""
    trigger: Annotated[str | None, Field(pattern="^[A-Za-z0-9_-]{1,63}$")] = None
    """The id of the trigger that the start comes by, where more than one of the workflow's triggers takes a start by name (starts §1)."""


class StartCall(RootModel[Start | Started]):
    root: Annotated[Start | Started, Field(title="StartCall")]
    """The call `start` of runs (API §7.1, starts §1 to §3): its body, `Start`, and its reply, `StartReply`, each under `$defs`. A body or a reply is judged by the definition of its own; either passes this one."""
