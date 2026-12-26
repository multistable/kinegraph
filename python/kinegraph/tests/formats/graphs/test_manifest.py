# SPDX-License-Identifier: Apache-2.0
"""The models of a manifest: that they are what their schema says."""

from pathlib import Path

import pytest
from generated import Checked, checked

from kinegraph.formats.graphs import manifest

# The models that the generator writes.
MODEL = Path(manifest.__file__)


@pytest.mark.parametrize(
    ("there", "planted", "exits"),
    [("", "", 0), ("    port: Annotated", "    gate: Annotated", 1)],
)
def test_a_model_that_the_schema_does_not_say_is_stale(
    tmp_path: Path, there: str, planted: str, exits: int
) -> None:
    """A model that was edited by hand, or left behind by a change of its schema, fails the check.

    Scenario: the generator checks a copy of the committed models with the manifest's profile,
    first as they are, then with a field renamed.

    Expected behavior:
    - the copy as it is passes;
    - the other fails, and the check leaves it as it was.
    """
    assert checked(tmp_path, MODEL, "manifest", there, planted) == Checked(exits=exits, left=True)
