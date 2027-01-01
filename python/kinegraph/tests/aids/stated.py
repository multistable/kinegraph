# SPDX-License-Identifier: Apache-2.0
"""The failures of the program of `packing.py`, in a module of their own, as an author has them.

The program imports it as any module, so the sandbox of Temporal's library imports it again for
each program, but for a worker whose runner passes it through by its list: there the program is
given the class of the process (`said` of `histories.py`).
"""

from pydantic import BaseModel, Field

from kinegraph import StatedFailure


class Window(BaseModel):
    """When the packing desk opens again."""

    opens_at: str = Field(alias="opensAt")


class Busy(StatedFailure):
    """The packing desk is busy."""

    error_type = "shop.busy"
    Details = Window


class Nameless(StatedFailure):
    """A failure whose class names no error type."""
