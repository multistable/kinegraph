# SPDX-License-Identifier: Apache-2.0
"""The description of the program: what `kinegraph describe` gives under `program`.

A server answers the same object at `GET /v1/describe`. Written from
`contracts/schemas/describe.v1.json`, and never by hand, by:

    uv run --directory python --locked datamodel-codegen
"""

from __future__ import annotations

from enum import StrEnum

from kinegraph.formats.model import Model


class Context(StrEnum):
    """A part of the program with its own words and its own code."""

    intake = "intake"
    """What arrives from outside, and what it starts."""
    rehearsals = "rehearsals"
    """What would happen."""
    runs = "runs"
    """What happens when a graph runs."""
    releases = "releases"
    """What is live, and how it got there."""
    graphs = "graphs"
    """What a workflow's document says, and whether it is right."""
    access = "access"
    """Who is asking, in which space, and may they."""


class Program(Model):
    """What the program says of itself."""

    name: str
    """The program's name."""
    version: str
    """The program's version."""
    licence: str
    """The program's licence, as an SPDX licence expression."""
    contexts: list[Context | str]
    """The contexts that the program is designed in, from the top down. One is listed before it has code."""
